export const PWA_STATS_SCHEMA_VERSION = 1;
export const MAX_PWA_STATS_EVENTS = 5000;
export const MAX_EVENT_LISTENED_SEC = 14400;
const DAY_MS = 86400000;
const HOUR_MS = 3600000;
const TOP_LIST_LIMIT = 10;

export function normalizeStatsRange(raw) {
  const clean = String(raw || "week").trim().toLowerCase();
  if (clean === "month" || clean === "30d") return "month";
  if (clean === "all" || clean === "all-time" || clean === "alltime") return "all";
  return "week";
}

function clampTzOffsetMin(raw) {
  const num = Number(raw);
  if (!Number.isFinite(num)) return 0;
  return Math.max(-840, Math.min(840, Math.trunc(num)));
}

function trimCap(raw, maxLen) {
  return String(raw || "").trim().slice(0, maxLen);
}

export function sanitizeListeningEvent(input) {
  if (!input || typeof input !== "object") return null;
  const track = input.track && typeof input.track === "object" ? input.track : input;
  const title = trimCap(track.title, 240);
  const artist = trimCap(track.artist, 240);
  if (!title || !artist) return null;

  const rawSec = Number(input.listenedSec);
  if (!Number.isFinite(rawSec) || rawSec < 1) return null;
  const listenedSec = Math.min(MAX_EVENT_LISTENED_SEC, Math.floor(rawSec));

  const rawTrackId = trimCap(track.trackId || track.id, 240);
  const trackId = rawTrackId || `${title.toLowerCase()}::${artist.toLowerCase()}`;
  const rawTs = Number(input.playedAtMs);
  const playedAtMs = Number.isFinite(rawTs) && rawTs > 0 ? Math.floor(rawTs) : Date.now();

  return {
    sessionId: trimCap(input.sessionId, 96),
    trackId,
    title,
    artist,
    artistId: trimCap(track.artistId, 240),
    album: trimCap(track.album, 240),
    image: trimCap(track.image, 512),
    playedAtMs,
    listenedSec
  };
}

export function upsertListeningEvent(events, incoming, maxEvents = MAX_PWA_STATS_EVENTS) {
  const list = Array.isArray(events) ? events.slice() : [];
  const clean = sanitizeListeningEvent(incoming);
  if (!clean) return list;

  if (clean.sessionId) {
    const startIdx = Math.max(0, list.length - 64);
    for (let i = list.length - 1; i >= startIdx; i--) {
      const existing = list[i];
      if (existing && existing.sessionId === clean.sessionId && existing.trackId === clean.trackId) {
        list[i] = {
          ...existing,
          listenedSec: Math.max(Number(existing.listenedSec) || 0, clean.listenedSec),
          image: existing.image || clean.image,
          artistId: existing.artistId || clean.artistId,
          album: existing.album || clean.album
        };
        return list;
      }
    }
  }

  list.push(clean);
  if (list.length > maxEvents) {
    list.splice(0, list.length - maxEvents);
  }
  return list;
}

function localDayAndHour(tsMs, tzOffsetMin) {
  const localMs = tsMs - tzOffsetMin * 60000;
  const day = Math.floor(localMs / DAY_MS);
  const rem = ((localMs % DAY_MS) + DAY_MS) % DAY_MS;
  const hour = Math.floor(rem / HOUR_MS);
  return { day, hour };
}

function civilFromDays(zIn) {
  const z = zIn + 719468;
  const era = Math.floor((z >= 0 ? z : z - 146096) / 146097);
  const doe = z - era * 146097;
  const yoe = Math.floor((doe - Math.floor(doe / 1460) + Math.floor(doe / 36524) - Math.floor(doe / 146096)) / 365);
  const y = yoe + era * 400;
  const doy = doe - (365 * yoe + Math.floor(yoe / 4) - Math.floor(yoe / 100));
  const mp = Math.floor((5 * doy + 2) / 153);
  const d = doy - Math.floor((153 * mp + 2) / 5) + 1;
  const m = mp < 10 ? mp + 3 : mp - 9;
  const year = y + (m <= 2 ? 1 : 0);
  return { year, month: m, day: d };
}

function formatDayKey(dayNum) {
  const { year, month, day } = civilFromDays(dayNum);
  return `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

function formatDayLabel(dayNum, bucketDays) {
  if (bucketDays <= 7) {
    const names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const idx = (((dayNum + 4) % 7) + 7) % 7;
    return names[idx];
  }
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const { month, day } = civilFromDays(dayNum);
  return `${months[month - 1] || ""} ${day}`;
}

function computeStreaks(daySet, todayDay) {
  if (daySet.size === 0) return { currentStreakDays: 0, longestStreakDays: 0 };
  const sorted = Array.from(daySet).sort((a, b) => a - b);
  let longest = 0;
  let run = 0;
  let prev = null;
  for (const d of sorted) {
    if (prev !== null && d === prev + 1) run += 1;
    else run = 1;
    if (run > longest) longest = run;
    prev = d;
  }

  let current = 0;
  let cursor = daySet.has(todayDay) ? todayDay : daySet.has(todayDay - 1) ? todayDay - 1 : null;
  while (cursor !== null && daySet.has(cursor)) {
    current += 1;
    cursor -= 1;
  }
  return { currentStreakDays: current, longestStreakDays: longest };
}

export function computeListeningStats(events, rawRange = "week", nowMs = Date.now(), tzOffsetMin = 0) {
  const list = Array.isArray(events) ? events : [];
  const timeframe = normalizeStatsRange(rawRange);
  const tz = clampTzOffsetMin(tzOffsetMin);
  const { day: todayDay } = localDayAndHour(nowMs, tz);
  const windowDays = timeframe === "week" ? 7 : timeframe === "month" ? 30 : null;
  const minDay = windowDays !== null ? todayDay - (windowDays - 1) : null;

  const allDays = new Set();
  for (const ev of list) {
    if (ev && ev.playedAtMs > 0 && ev.listenedSec > 0) {
      const { day } = localDayAndHour(ev.playedAtMs, tz);
      if (day <= todayDay + 1) allDays.add(day);
    }
  }
  const { currentStreakDays, longestStreakDays } = computeStreaks(allDays, todayDay);

  let totalPlays = 0;
  let totalSeconds = 0;
  const hourSeconds = new Array(24).fill(0);
  const dayMap = new Map();
  const artistsMap = new Map();
  const tracksMap = new Map();

  for (const ev of list) {
    if (!ev || !(ev.listenedSec > 0) || !String(ev.title || "").trim() || !String(ev.artist || "").trim()) {
      continue;
    }
    const { day, hour } = localDayAndHour(ev.playedAtMs, tz);
    if (minDay !== null && day < minDay) continue;

    const sec = Math.floor(Number(ev.listenedSec) || 0);
    totalPlays += 1;
    totalSeconds += sec;
    hourSeconds[Math.min(23, Math.max(0, hour))] += sec;

    const existingDay = dayMap.get(day) || { seconds: 0, plays: 0 };
    existingDay.seconds += sec;
    existingDay.plays += 1;
    dayMap.set(day, existingDay);

    const artistKey = String(ev.artist).trim().toLowerCase();
    const artistAcc = artistsMap.get(artistKey) || {
      artist: ev.artist,
      artistId: ev.artistId || "",
      image: ev.image || "",
      plays: 0,
      seconds: 0
    };
    artistAcc.plays += 1;
    artistAcc.seconds += sec;
    if (!artistAcc.artistId && ev.artistId) artistAcc.artistId = ev.artistId;
    if (!artistAcc.image && ev.image) artistAcc.image = ev.image;
    artistsMap.set(artistKey, artistAcc);

    const trackKey = String(ev.trackId || "").trim().toLowerCase()
      || `${String(ev.title).trim().toLowerCase()}::${artistKey}`;
    const trackAcc = tracksMap.get(trackKey) || {
      trackId: ev.trackId || trackKey,
      title: ev.title,
      artist: ev.artist,
      artistId: ev.artistId || "",
      album: ev.album || "",
      image: ev.image || "",
      plays: 0,
      seconds: 0
    };
    trackAcc.plays += 1;
    trackAcc.seconds += sec;
    if (!trackAcc.image && ev.image) trackAcc.image = ev.image;
    if (!trackAcc.artistId && ev.artistId) trackAcc.artistId = ev.artistId;
    if (!trackAcc.album && ev.album) trackAcc.album = ev.album;
    tracksMap.set(trackKey, trackAcc);
  }

  let peakHour = null;
  let peakSec = 0;
  for (let h = 0; h < 24; h++) {
    if (hourSeconds[h] > peakSec) {
      peakSec = hourSeconds[h];
      peakHour = h;
    }
  }

  const bucketDays = timeframe === "week" ? 7 : 14;
  const startDay = todayDay - (bucketDays - 1);
  const dailyActivity = [];
  for (let d = startDay; d <= todayDay; d++) {
    const b = dayMap.get(d) || { seconds: 0, plays: 0 };
    dailyActivity.push({
      dayKey: formatDayKey(d),
      label: formatDayLabel(d, bucketDays),
      seconds: b.seconds,
      plays: b.plays
    });
  }

  const topArtists = Array.from(artistsMap.values())
    .sort((a, b) => (b.seconds - a.seconds) || (b.plays - a.plays) || a.artist.localeCompare(b.artist))
    .slice(0, TOP_LIST_LIMIT)
    .map((a) => ({
      ...a,
      sharePct: totalSeconds > 0 ? Math.min(100, Math.round((a.seconds * 100) / totalSeconds)) : 0
    }));

  const topTracks = Array.from(tracksMap.values())
    .sort((a, b) => (b.plays - a.plays) || (b.seconds - a.seconds) || a.title.localeCompare(b.title))
    .slice(0, TOP_LIST_LIMIT);

  return {
    timeframe,
    totalEvents: list.length,
    totalPlays,
    totalSeconds,
    uniqueTracks: tracksMap.size,
    uniqueArtists: artistsMap.size,
    currentStreakDays,
    longestStreakDays,
    peakHour,
    dailyActivity,
    topArtists,
    topTracks
  };
}

export function formatListeningDuration(totalSeconds) {
  const sec = Math.max(0, Math.floor(Number(totalSeconds) || 0));
  if (sec < 60) return `${sec}s`;
  const mins = Math.floor(sec / 60);
  if (mins < 60) return `${mins}m`;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  return remMins > 0 ? `${hours}h ${remMins}m` : `${hours}h`;
}

export function formatPeakHour(hour) {
  if (hour === null || hour === undefined || Number.isNaN(Number(hour))) return "—";
  const h = ((Number(hour) % 24) + 24) % 24;
  const suffix = h >= 12 ? "PM" : "AM";
  const hr12 = h % 12 === 0 ? 12 : h % 12;
  return `${hr12} ${suffix}`;
}

function drawRoundedRect(ctx, x, y, w, h, r) {
  const radius = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + radius, y);
  ctx.arcTo(x + w, y, x + w, y + h, radius);
  ctx.arcTo(x + w, y + h, x, y + h, radius);
  ctx.arcTo(x, y + h, x, y, radius);
  ctx.arcTo(x, y, x + w, y, radius);
  ctx.closePath();
}

function fitText(ctx, text, maxWidth) {
  const raw = String(text || "");
  if (ctx.measureText(raw).width <= maxWidth) return raw;
  let out = raw;
  while (out.length > 1 && ctx.measureText(`${out}…`).width > maxWidth) {
    out = out.slice(0, -1);
  }
  return `${out}…`;
}

export function renderWrappedShareCard(canvas, summary, tokens = {}) {
  const w = 1080;
  const h = 1350;
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) return false;

  const bgOuter = tokens.bgOuter || "#090a0f";
  const bgCard = tokens.bgCard || "#141722";
  const bgElevated = tokens.bgElevated || "#1c2130";
  const stroke = tokens.stroke || "#32394f";
  const textPrimary = tokens.textPrimary || "#f6f7fb";
  const textSecondary = tokens.textSecondary || "#a2a8bc";
  const textMuted = tokens.textMuted || "#6f768c";
  const accent = tokens.accent || "#ff3d68";
  const secondary = tokens.secondary || "#22f0c4";
  const accentFg = tokens.accentFg || "#ffffff";

  const bgGrad = ctx.createLinearGradient(0, 0, w, h);
  bgGrad.addColorStop(0, bgOuter);
  bgGrad.addColorStop(1, bgCard);
  ctx.fillStyle = bgGrad;
  ctx.fillRect(0, 0, w, h);

  const glowA = ctx.createRadialGradient(160, 140, 20, 160, 140, 560);
  glowA.addColorStop(0, accent);
  glowA.addColorStop(1, "rgba(0,0,0,0)");
  ctx.save();
  ctx.globalAlpha = 0.22;
  ctx.fillStyle = glowA;
  ctx.fillRect(0, 0, w, h);
  const glowB = ctx.createRadialGradient(w - 140, h - 180, 20, w - 140, h - 180, 520);
  glowB.addColorStop(0, secondary);
  glowB.addColorStop(1, "rgba(0,0,0,0)");
  ctx.fillStyle = glowB;
  ctx.fillRect(0, 0, w, h);
  ctx.restore();

  const pad = 72;
  ctx.strokeStyle = accent;
  ctx.lineWidth = 4.5;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(pad, 96);
  ctx.lineTo(pad + 18, 96);
  ctx.lineTo(pad + 28, 76);
  ctx.lineTo(pad + 40, 114);
  ctx.lineTo(pad + 50, 86);
  ctx.lineTo(pad + 58, 96);
  ctx.lineTo(pad + 78, 96);
  ctx.stroke();

  ctx.fillStyle = textPrimary;
  ctx.font = '800 32px "Syne", "Plus Jakarta Sans", sans-serif';
  ctx.fillText("PulsePlay", pad + 94, 106);

  const rangeLabel = summary.timeframe === "week" ? "THIS WEEK" : summary.timeframe === "month" ? "THIS MONTH" : "ALL TIME";
  ctx.font = '700 20px "Plus Jakarta Sans", sans-serif';
  const badgeW = ctx.measureText(rangeLabel).width + 40;
  drawRoundedRect(ctx, w - pad - badgeW, 72, badgeW, 44, 22);
  ctx.fillStyle = accent;
  ctx.fill();
  ctx.fillStyle = accentFg;
  ctx.textAlign = "center";
  ctx.fillText(rangeLabel, w - pad - badgeW / 2, 101);
  ctx.textAlign = "left";

  ctx.fillStyle = textSecondary;
  ctx.font = '700 22px "Plus Jakarta Sans", sans-serif';
  ctx.fillText("PULSE WRAPPED", pad, 178);

  ctx.fillStyle = textPrimary;
  ctx.font = '800 84px "Syne", "Plus Jakarta Sans", sans-serif';
  ctx.fillText(formatListeningDuration(summary.totalSeconds), pad, 268);

  ctx.fillStyle = textSecondary;
  ctx.font = '500 26px "Plus Jakarta Sans", sans-serif';
  ctx.fillText("total listening time on this device", pad, 310);

  const kpis = [
    { label: "TRACKS PLAYED", value: String(summary.totalPlays) },
    { label: "STREAK", value: `${summary.currentStreakDays}d` },
    { label: "ARTISTS", value: String(summary.uniqueArtists) },
    { label: "PEAK HOUR", value: formatPeakHour(summary.peakHour) }
  ];
  const kpiGap = 20;
  const kpiW = (w - pad * 2 - kpiGap * 3) / 4;
  kpis.forEach((item, idx) => {
    const kx = pad + idx * (kpiW + kpiGap);
    const ky = 352;
    drawRoundedRect(ctx, kx, ky, kpiW, 118, 20);
    ctx.fillStyle = bgCard;
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.fillStyle = textMuted;
    ctx.font = '700 16px "Plus Jakarta Sans", sans-serif';
    ctx.fillText(item.label, kx + 20, ky + 36);
    ctx.fillStyle = idx === 1 ? accent : textPrimary;
    ctx.font = '800 38px "Syne", "Plus Jakarta Sans", sans-serif';
    ctx.fillText(item.value, kx + 20, ky + 88);
  });

  const chartY = 502;
  const chartH = 170;
  drawRoundedRect(ctx, pad, chartY, w - pad * 2, chartH, 22);
  ctx.fillStyle = bgCard;
  ctx.fill();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = 1.5;
  ctx.stroke();

  ctx.fillStyle = textPrimary;
  ctx.font = '700 22px "Plus Jakarta Sans", sans-serif';
  ctx.fillText("Listening Rhythm", pad + 26, chartY + 38);

  const days = summary.dailyActivity || [];
  const maxSec = Math.max(1, ...days.map((d) => Number(d.seconds) || 0));
  const innerW = w - pad * 2 - 52;
  const barGap = 10;
  const barW = days.length > 0 ? Math.max(8, (innerW - barGap * (days.length - 1)) / days.length) : 20;
  days.forEach((d, idx) => {
    const bx = pad + 26 + idx * (barW + barGap);
    const sec = Number(d.seconds) || 0;
    const bh = sec > 0 ? Math.max(8, Math.round((sec / maxSec) * 86)) : 4;
    const by = chartY + chartH - 28 - bh;
    drawRoundedRect(ctx, bx, by, barW, bh, 6);
    ctx.fillStyle = sec === maxSec && sec > 0 ? accent : sec > 0 ? secondary : bgElevated;
    ctx.fill();
  });

  const colTop = 704;
  const colGap = 24;
  const colW = (w - pad * 2 - colGap) / 2;
  const colH = 516;

  const drawTopCard = (x, title, rows, isArtist) => {
    drawRoundedRect(ctx, x, colTop, colW, colH, 22);
    ctx.fillStyle = bgCard;
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.fillStyle = textPrimary;
    ctx.font = '700 24px "Plus Jakarta Sans", sans-serif';
    ctx.fillText(title, x + 28, colTop + 44);

    rows.slice(0, 5).forEach((row, idx) => {
      const ry = colTop + 90 + idx * 82;
      ctx.fillStyle = idx === 0 ? accent : textMuted;
      ctx.font = '800 24px "Syne", "Plus Jakarta Sans", sans-serif';
      ctx.fillText(String(idx + 1), x + 28, ry + 26);

      ctx.fillStyle = textPrimary;
      ctx.font = '700 22px "Plus Jakarta Sans", sans-serif';
      ctx.fillText(fitText(ctx, isArtist ? row.artist : row.title, colW - 110), x + 68, ry + 22);

      ctx.fillStyle = textSecondary;
      ctx.font = '500 18px "Plus Jakarta Sans", sans-serif';
      const subText = isArtist
        ? `${row.plays} ${row.plays === 1 ? "play" : "plays"} • ${formatListeningDuration(row.seconds)}`
        : `${row.artist} • ${row.plays} ${row.plays === 1 ? "play" : "plays"}`;
      ctx.fillText(fitText(ctx, subText, colW - 110), x + 68, ry + 48);

      if (isArtist) {
        const trackW = colW - 96;
        drawRoundedRect(ctx, x + 68, ry + 58, trackW, 6, 3);
        ctx.fillStyle = bgElevated;
        ctx.fill();
        drawRoundedRect(ctx, x + 68, ry + 58, Math.max(10, (trackW * (row.sharePct || 0)) / 100), 6, 3);
        ctx.fillStyle = idx === 0 ? accent : secondary;
        ctx.fill();
      }
    });
  };

  drawTopCard(pad, "Top Artists", summary.topArtists || [], true);
  drawTopCard(pad + colW + colGap, "Top Tracks", summary.topTracks || [], false);

  ctx.fillStyle = textMuted;
  ctx.font = '600 20px "Plus Jakarta Sans", sans-serif';
  ctx.fillText("100% Local • Private on your device", pad, h - 54);
  ctx.textAlign = "right";
  ctx.fillStyle = textSecondary;
  ctx.fillText("PulsePlay PWA", w - pad, h - 54);
  ctx.textAlign = "left";
  return true;
}
