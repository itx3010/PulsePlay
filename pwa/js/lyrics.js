import { createTimeoutSignal } from "./audio.js";

const LRCLIB_GET = "https://lrclib.net/api/get";
const LRCLIB_SEARCH = "https://lrclib.net/api/search";
const MAX_CACHE = 120;

export function parseLrc(raw) {
  if (!raw || typeof raw !== "string") return [];
  const out = [];
  for (const rawLine of raw.split(/\r?\n/)) {
    let rest = rawLine.trim();
    const times = [];
    while (rest.startsWith("[")) {
      const close = rest.indexOf("]");
      if (close < 0) break;
      const tag = rest.slice(1, close);
      const match = /^(\d+):(\d+)(?:\.(\d+))?$/.exec(tag);
      if (!match) break;
      const mins = Number(match[1]);
      const secs = Number(match[2]);
      const fracRaw = match[3] || "";
      const fracMs =
        fracRaw.length === 0
          ? 0
          : fracRaw.length === 1
            ? Number(fracRaw) * 100
            : fracRaw.length === 2
              ? Number(fracRaw) * 10
              : Number(fracRaw.slice(0, 3));
      times.push(mins * 60000 + secs * 1000 + fracMs);
      rest = rest.slice(close + 1);
    }
    if (!times.length) continue;
    const text = rest.trim();
    for (const timeMs of times) {
      out.push({ timeMs, text });
    }
  }
  out.sort((a, b) => a.timeMs - b.timeMs);
  return out;
}

export function findActiveLyricIndex(lines, currentMs) {
  if (!Array.isArray(lines) || lines.length === 0) return -1;
  const t = Number(currentMs) || 0;
  let lo = 0;
  let hi = lines.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].timeMs <= t + 180) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return ans;
}

function normalizeText(input) {
  return String(input || "")
    .toLowerCase()
    .replace(/\([^)]*\)|\[[^\]]*\]/g, " ")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

function recordToResult(rec) {
  if (!rec) return null;
  const lines = parseLrc(rec.syncedLyrics || "");
  const plainLyrics = String(rec.plainLyrics || "").trim();
  const synced = lines.length > 0;
  const instrumental = Boolean(rec.instrumental) && !synced && !plainLyrics;
  const found = synced || Boolean(plainLyrics) || instrumental;
  if (!found) return null;
  return { found, synced, instrumental, lines, plainLyrics, source: "lrclib" };
}

export class LyricsClient {
  constructor() {
    this.cache = new Map();
  }

  async fetch(track) {
    if (!track || !track.title || !track.artist) {
      return { found: false, synced: false, instrumental: false, lines: [], plainLyrics: "", source: "lrclib" };
    }
    const primaryArtist = String(track.artist).split(",")[0].trim();
    const key = `${normalizeText(primaryArtist)}::${normalizeText(track.title)}`;
    if (this.cache.has(key)) return this.cache.get(key);

    const durSec = track.durationMs && track.durationMs >= 1000 ? Math.round(track.durationMs / 1000) : null;
    let result = await this._fetchExact(track.title, primaryArtist, track.album, durSec);
    if (!result) {
      result = await this._fetchSearch(track.title, primaryArtist, durSec);
    }
    if (!result) {
      return { found: false, synced: false, instrumental: false, lines: [], plainLyrics: "", source: "lrclib" };
    }
    if (this.cache.size >= MAX_CACHE) {
      const oldest = this.cache.keys().next().value;
      if (oldest !== undefined) this.cache.delete(oldest);
    }
    this.cache.set(key, result);
    return result;
  }

  async _fetchExact(title, artist, album, durSec) {
    const params = new URLSearchParams({ track_name: title, artist_name: artist });
    if (album) params.set("album_name", album);
    if (durSec) params.set("duration", String(durSec));
    try {
      const res = await fetch(`${LRCLIB_GET}?${params.toString()}`, { signal: createTimeoutSignal(8000) });
      if (!res.ok) return null;
      return recordToResult(await res.json());
    } catch {
      return null;
    }
  }

  async _fetchSearch(title, artist, durSec) {
    const params = new URLSearchParams({ track_name: title, artist_name: artist });
    try {
      const res = await fetch(`${LRCLIB_SEARCH}?${params.toString()}`, { signal: createTimeoutSignal(8000) });
      if (!res.ok) return null;
      const items = await res.json();
      if (!Array.isArray(items) || !items.length) return null;
      const wantTitle = normalizeText(title);
      const wantArtist = normalizeText(artist);
      let best = null;
      let bestScore = -1e9;
      for (const item of items) {
        let score = 0;
        const rt = normalizeText(item.trackName);
        const ra = normalizeText(item.artistName);
        if (rt === wantTitle) score += 120;
        else if (rt.includes(wantTitle) || wantTitle.includes(rt)) score += 60;
        if (ra === wantArtist) score += 100;
        else if (ra.includes(wantArtist) || wantArtist.includes(ra)) score += 50;
        if (durSec && Number.isFinite(item.duration)) {
          const diff = Math.abs(item.duration - durSec);
          if (diff <= 3) score += 40;
          else if (diff <= 10) score += 15;
          else if (diff > 30) score -= 40;
        }
        if (item.syncedLyrics) score += 50;
        else if (item.plainLyrics) score += 20;
        if (score > bestScore) {
          bestScore = score;
          best = item;
        }
      }
      return recordToResult(best);
    } catch {
      return null;
    }
  }
}
