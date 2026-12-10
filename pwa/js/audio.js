import { EQ_FREQUENCIES, sanitizeEqBands } from "./store.js";
import { findActiveSkipSegment } from "./sponsorblock.js";

const SEED_INVIDIOUS_MIRRORS = [
  "https://yt.chocolatemoo53.com",
  "https://inv.nadeko.net",
  "https://invidious.nerdvpn.de",
  "https://yewtu.be",
  "https://inv.perditum.com"
];

const SEED_PIPED_MIRRORS = [
  "https://api.piped.private.coffee",
  "https://pipedapi.kavin.rocks",
  "https://pipedapi.darkness.services"
];

const SILENT_WAV_DATA_URI =
  "data:audio/wav;base64,UklGRigAAABXQVZFZm10IBIAAAABAAEARKwAAIhYAQACABAAAABkYXRhAgAAAAEA";

export function createTimeoutSignal(timeoutMs) {
  if (typeof AbortSignal !== "undefined" && typeof AbortSignal.timeout === "function") {
    return AbortSignal.timeout(timeoutMs);
  }
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  if (typeof timer.unref === "function") timer.unref();
  return controller.signal;
}

export function normalizeQueryToken(raw) {
  return String(raw || "")
    .toLowerCase()
    .replace(/\([^)]*\)/g, " ")
    .replace(/\[[^\]]*\]/g, " ")
    .replace(/\b(official|video|audio|lyric|lyrics|hd|4k|hq|visualizer|mv|remastered|feat\.?|ft\.?)\b/g, " ")
    .replace(/[^a-z0-9\u0600-\u06FF\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export function makeLookupKey(artist, title) {
  let primaryArtist = String(artist || "");
  for (const sep of [",", "&", "feat.", "ft.", " x "]) {
    const idx = primaryArtist.toLowerCase().indexOf(sep);
    if (idx > 0) primaryArtist = primaryArtist.slice(0, idx);
  }
  return `${normalizeQueryToken(primaryArtist)}::${normalizeQueryToken(title)}`;
}

export function extractVideoId(input) {
  const s = String(input || "").trim();
  if (/^[A-Za-z0-9_-]{11}$/.test(s)) return s;
  const m = s.match(/(?:v=|youtu\.be\/|\/embed\/|\/shorts\/)([A-Za-z0-9_-]{11})/);
  return m ? m[1] : null;
}

export function parseStreamExpiryMs(streamUrl, nowMs = Date.now()) {
  const m = String(streamUrl || "").match(/[?&]expire=(\d{9,12})/);
  if (m) {
    const expSec = parseInt(m[1], 10);
    if (Number.isFinite(expSec)) {
      return expSec * 1000 - 5 * 60 * 1000;
    }
  }
  return nowMs + 2 * 60 * 60 * 1000;
}

export function scoreCandidate({
  candidateTitle,
  candidateUploader,
  candidateDurationSec,
  targetArtist,
  targetTitle,
  targetDurationMs
}) {
  const cTitle = String(candidateTitle || "").toLowerCase();
  const cUploader = String(candidateUploader || "").toLowerCase();
  const tTitle = normalizeQueryToken(targetTitle);
  const tArtist = normalizeQueryToken(targetArtist);

  let score = 0;
  if (tTitle && cTitle.includes(tTitle)) score += 45;
  else if (tTitle) {
    const words = tTitle.split(" ").filter((w) => w.length > 2);
    const hits = words.filter((w) => cTitle.includes(w)).length;
    if (words.length > 0) score += Math.round((hits / words.length) * 34);
  }

  if (tArtist && (cTitle.includes(tArtist) || cUploader.includes(tArtist))) score += 28;
  if (cUploader.includes("- topic")) score += 24;
  if (cTitle.includes("official audio") || cTitle.includes("audio")) score += 16;
  if (cTitle.includes("official music video") || cTitle.includes("official video")) score += 8;

  const penalties = [
    ["karaoke", -60], ["instrumental", -45], ["slowed", -45], ["reverb", -35],
    ["nightcore", -45], ["8d audio", -40], ["8d", -28], ["cover", -35],
    ["remix", -20], ["#shorts", -55], ["shorts", -35], ["reaction", -55],
    ["tutorial", -55], ["piano", -30], ["live at", -18], ["1 hour", -55]
  ];
  for (const [kw, pen] of penalties) {
    if (cTitle.includes(kw) && !String(targetTitle || "").toLowerCase().includes(kw)) {
      score += pen;
    }
  }

  if (candidateDurationSec > 0) {
    if (candidateDurationSec < 45 || candidateDurationSec > 900) score -= 45;
    if (targetDurationMs > 20_000) {
      const targetSec = Math.round(targetDurationMs / 1000);
      const diff = Math.abs(candidateDurationSec - targetSec);
      if (diff <= 6) score += 24;
      else if (diff <= 15) score += 12;
      else if (candidateDurationSec >= targetSec * 1.6 || diff > 60) score -= 65;
      else if (diff > 45) score -= 35;
    }
  }
  return score;
}

export function reconcileAudioDuration({
  rawDuration = NaN,
  resolvedDurationSec = 0,
  trackDurationMs = 0,
  mode = "audio",
  fallbackDuration = 0
} = {}) {
  const raw = Number(rawDuration);
  const finiteRaw = Number.isFinite(raw) && raw > 0.5 ? raw : 0;
  if (mode === "preview") {
    if (finiteRaw > 0 && finiteRaw <= 45) {
      return { durationSec: finiteRaw, isInflated: false };
    }
    return { durationSec: 30, isInflated: finiteRaw > 45 };
  }
  const resolvedSec = Number(resolvedDurationSec) > 0.5 ? Number(resolvedDurationSec) : 0;
  const metaSec = Number(trackDurationMs) > 0 ? Number(trackDurationMs) / 1000 : 0;
  const expectedSec = resolvedSec > 0 ? resolvedSec : metaSec;
  if (finiteRaw > 0) {
    if (expectedSec > 10) {
      if (finiteRaw > expectedSec * 1.35) {
        return { durationSec: expectedSec, isInflated: true };
      }
      if (finiteRaw < expectedSec * 0.45) {
        return { durationSec: expectedSec, isInflated: false };
      }
    }
    return { durationSec: finiteRaw, isInflated: false };
  }
  if (expectedSec > 0) {
    return { durationSec: expectedSec, isInflated: false };
  }
  const fb = Number(fallbackDuration);
  return { durationSec: Number.isFinite(fb) && fb > 0 ? fb : 0, isInflated: false };
}

export class StandaloneAudioResolver {
  constructor(store) {
    this.store = store;
    this.invidiousMirrors = [...SEED_INVIDIOUS_MIRRORS];
    this.pipedMirrors = [...SEED_PIPED_MIRRORS];
    this.preferredInvidious = SEED_INVIDIOUS_MIRRORS[0];
    this.inflight = new Map();
    this.mirrorsLoaded = false;
  }

  async discoverMirrors() {
    if (this.mirrorsLoaded) return;
    this.mirrorsLoaded = true;
    try {
      const res = await fetch("https://api.invidious.io/instances.json?sort_by=health", {
        signal: createTimeoutSignal(5000)
      });
      if (!res.ok) return;
      const list = await res.json();
      const fresh = list
        .filter(([, info]) => info?.type === "https" && info?.api === true)
        .map(([, info]) => info.uri)
        .filter((u) => typeof u === "string" && u.startsWith("https://"));
      const merged = [...new Set([...SEED_INVIDIOUS_MIRRORS, ...fresh])];
      this.invidiousMirrors = merged.slice(0, 10);
    } catch {}
  }

  async searchYouTubeCandidates(query) {
    await this.discoverMirrors();
    const q = encodeURIComponent(query);

    // Try preferred Invidious first, then rest of Invidious mirrors
    const invOrder = [
      this.preferredInvidious,
      ...this.invidiousMirrors.filter((m) => m !== this.preferredInvidious)
    ];

    for (const base of invOrder) {
      try {
        const r = await fetch(`${base}/api/v1/search?q=${q}&type=video`, {
          signal: createTimeoutSignal(5500)
        });
        if (!r.ok) continue;
        const arr = await r.json();
        if (Array.isArray(arr) && arr.length > 0) {
          this.preferredInvidious = base;
          return arr.slice(0, 8).map((v) => ({
            videoId: v.videoId,
            title: v.title || "",
            uploader: v.author || "",
            durationSec: Number(v.lengthSeconds) || 0,
            thumbnail: v.videoThumbnails?.[0]?.url || `https://i.ytimg.com/vi/${v.videoId}/hqdefault.jpg`,
            mirror: base
          })).filter((c) => Boolean(c.videoId));
        }
      } catch {}
    }

    // Fallback: Piped search mirrors
    for (const base of this.pipedMirrors) {
      try {
        const r = await fetch(`${base}/search?q=${q}&filter=music_songs`, {
          signal: createTimeoutSignal(5500)
        });
        if (!r.ok) continue;
        const data = await r.json();
        const items = data?.items || [];
        if (items.length > 0) {
          return items.slice(0, 8).map((v) => {
            const vid = extractVideoId(v.url || "");
            return {
              videoId: vid,
              title: v.title || "",
              uploader: v.uploaderName || "",
              durationSec: Number(v.duration) || 0,
              thumbnail: v.thumbnail || (vid ? `https://i.ytimg.com/vi/${vid}/hqdefault.jpg` : ""),
              mirror: null
            };
          }).filter((c) => Boolean(c.videoId));
        }
      } catch {}
    }

    return [];
  }

  async searchTracksFallback(query) {
    const candidates = await this.searchYouTubeCandidates(query);
    return candidates.slice(0, 10).map((c) => ({
      id: `yt_${c.videoId}`,
      videoId: c.videoId,
      title: c.title,
      artist: c.uploader.replace(/\s*-\s*Topic$/i, "").trim() || "YouTube",
      album: "YouTube Audio",
      durationMs: c.durationSec * 1000,
      image: c.thumbnail,
      previewUrl: "",
      source: "youtube"
    }));
  }

  async resolveDirectAudioForVideo(videoId) {
    const cached = this.store.getCachedStream(videoId);
    if (cached && cached.url) return cached;

    await this.discoverMirrors();
    const invOrder = [
      this.preferredInvidious,
      ...this.invidiousMirrors.filter((m) => m !== this.preferredInvidious)
    ];

    for (const base of invOrder) {
      try {
        const r = await fetch(`${base}/api/v1/videos/${videoId}?fields=adaptiveFormats,formatStreams,lengthSeconds`, {
          signal: createTimeoutSignal(6500)
        });
        if (!r.ok) continue;
        const data = await r.json();
        const adaptive = Array.isArray(data?.adaptiveFormats) ? data.adaptiveFormats : [];
        const formats = Array.isArray(data?.formatStreams) ? data.formatStreams : [];

        const aacLcAudio = adaptive
          .filter((f) => {
            const t = String(f.type || "").toLowerCase();
            return t.includes("audio/mp4") && t.includes("mp4a.40.2") && f.url;
          })
          .sort((a, b) => (parseInt(b.bitrate, 10) || 0) - (parseInt(a.bitrate, 10) || 0));
        const anyMp4Audio = adaptive
          .filter((f) => String(f.type || "").toLowerCase().includes("audio/mp4") && f.url)
          .sort((a, b) => (parseInt(b.bitrate, 10) || 0) - (parseInt(a.bitrate, 10) || 0));
        const m4a =
          adaptive.find((f) => String(f.itag) === "140" && f.url) ||
          aacLcAudio[0] ||
          formats.find((f) => String(f.itag) === "18" && f.url) ||
          anyMp4Audio[0];

        if (m4a?.url) {
          this.preferredInvidious = base;
          const resolved = {
            videoId,
            url: m4a.url,
            mimeType: m4a.type || "audio/mp4",
            bitrateKbps: Math.round((parseInt(m4a.bitrate, 10) || 128000) / 1000),
            durationSec: Number(data.lengthSeconds) || 0,
            expiresAtMs: parseStreamExpiryMs(m4a.url),
            mode: "audio"
          };
          this.store.setCachedStream(videoId, resolved);
          return resolved;
        }
      } catch {}
    }

    return null;
  }

  async resolveTrack(track) {
    if (!track) throw new Error("No track provided");
    const key = track.videoId ? `vid:${track.videoId}` : makeLookupKey(track.artist, track.title);
    if (this.inflight.has(key)) return this.inflight.get(key);

    const promise = this._resolveTrackInner(track, key).finally(() => {
      this.inflight.delete(key);
    });
    this.inflight.set(key, promise);
    return promise;
  }

  async _resolveTrackInner(track, key) {
    let videoId = track.videoId || extractVideoId(track.id?.replace(/^yt_/, "")) || this.store.getMappedVideoId(key);

    if (!videoId) {
      const query = `${track.artist} ${track.title} official audio`.trim();
      const candidates = await this.searchYouTubeCandidates(query);
      if (candidates.length > 0) {
        candidates.sort((a, b) =>
          scoreCandidate({
            candidateTitle: b.title,
            candidateUploader: b.uploader,
            candidateDurationSec: b.durationSec,
            targetArtist: track.artist,
            targetTitle: track.title,
            targetDurationMs: track.durationMs
          }) -
          scoreCandidate({
            candidateTitle: a.title,
            candidateUploader: a.uploader,
            candidateDurationSec: a.durationSec,
            targetArtist: track.artist,
            targetTitle: track.title,
            targetDurationMs: track.durationMs
          })
        );
        videoId = candidates[0].videoId;
        this.store.setMappedVideoId(key, videoId);
      }
    }

    if (videoId) {
      const direct = await this.resolveDirectAudioForVideo(videoId);
      if (direct) return direct;
      // Direct stream unavailable -> return YouTube IFrame full-song fallback!
      return {
        videoId,
        url: "",
        bitrateKbps: 128,
        mode: "youtube-iframe"
      };
    }

    if (track.previewUrl) {
      return {
        videoId: null,
        url: track.previewUrl,
        bitrateKbps: 128,
        mode: "preview"
      };
    }

    throw new Error("Could not resolve audio stream right now — tap Retry");
  }

  prefetchTracks(tracks) {
    for (const t of (tracks || []).slice(0, 2)) {
      this.resolveTrack(t).catch(() => {});
    }
  }
}

export class PlaybackController {
  constructor(store, resolver, audioElement = null) {
    this.store = store;
    this.resolver = resolver;
    this.listeners = new Set();

    this.audio = audioElement || (typeof Audio !== "undefined" ? new Audio() : null);
    if (this.audio) {
      this.audio.preload = "auto";
      this.audio.playsInline = true;
      if (typeof this.audio.setAttribute === "function") {
        this.audio.setAttribute("playsinline", "");
        this.audio.setAttribute("webkit-playsinline", "");
      }
    }

    this.ytPlayer = null;
    this.ytReadyPromise = null;
    this.activeMode = "audio";
    this.activeVideoId = null;
    this.audioUnlocked = false;
    this._unlockingAudio = false;

    this.state = {
      currentTrack: null,
      queue: [],
      currentIndex: -1,
      isPlaying: false,
      isLoading: false,
      positionSec: 0,
      durationSec: 0,
      shuffle: false,
      repeatMode: "off", // "off" | "all" | "one"
      streamBadge: "",
      error: null,
      beatEnergy: 0,
      spectrum: new Array(48).fill(0),
      sleepTimerMode: "off",
      sleepTimerEndsAt: 0
    };

    this._playToken = 0;
    this._beatInterval = null;
    this._ytPollInterval = null;
    this._audioTimeInterval = null;
    this._ytStallTimer = null;
    this._ytTrackStarted = false;
    this._resolvedDurationSec = 0;
    this._lastMediaSessionPosSync = 0;
    this._sleepInterval = null;
    this._onSleepFinished = null;
    this._beatPhase = 0;
    this._audioCtx = null;
    this._eqFilters = [];
    this._compressor = null;
    this._normGain = null;
    this._eqEnabled = Boolean(store?.settings?.eqEnabled);
    this._eqBands = sanitizeEqBands(store?.settings?.eqBands);
    this._loudnessNormEnabled = Boolean(store?.settings?.loudnessNormEnabled);
    this._autoplayProvider = null;
    this._autoplayInFlight = false;
    this._sponsorClient = null;
    this._onSponsorSkipped = null;
    this._skippedSegmentIds = new Set();
    this._undoneSegmentIds = new Set();
    this._lastSkippedInfo = null;
    this.state.skipSegments = [];

    this._bindAudioEvents();
    this._bindMediaSession();
  }

  subscribe(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  _emit(kind = "state") {
    for (const fn of this.listeners) {
      try { fn(this.state, kind); } catch {}
    }
  }

  _setState(patch, kind = "state") {
    Object.assign(this.state, patch);
    this._emit(kind);
  }

  _hasRealAudioSrc() {
    const src = String(this.audio?.src || "");
    return Boolean(src) && src !== SILENT_WAV_DATA_URI;
  }

  _isSilentUnlockActive() {
    return this._unlockingAudio || this.audio?.src === SILENT_WAV_DATA_URI;
  }

  unlockAudioOnGesture() {
    if (!this.audio || this.audioUnlocked || this._hasRealAudioSrc()) return;
    try {
      this._unlockingAudio = true;
      this.audio.src = SILENT_WAV_DATA_URI;
      const p = this.audio.play();
      if (p && typeof p.then === "function") {
        p.then(() => {
          this.audioUnlocked = true;
        }).catch(() => {
          this._unlockingAudio = false;
        });
      }
    } catch {
      this._unlockingAudio = false;
    }
  }

  _computeDurationInfo(rawDuration = NaN) {
    return reconcileAudioDuration({
      rawDuration,
      resolvedDurationSec: this._resolvedDurationSec,
      trackDurationMs: this.state.currentTrack?.durationMs,
      mode: this.activeMode,
      fallbackDuration: this.state.durationSec
    });
  }

  _computeEffectiveDuration(rawDuration = NaN) {
    return this._computeDurationInfo(rawDuration).durationSec;
  }

  _syncAudioProgress(forceMediaSession = false) {
    if (!this.audio || this._isSilentUnlockActive() || this.activeMode === "youtube-iframe" || !this._hasRealAudioSrc()) {
      return;
    }
    const rawPos = Number.isFinite(this.audio.currentTime) && this.audio.currentTime >= 0
      ? this.audio.currentTime
      : this.state.positionSec;
    const { durationSec, isInflated } = this._computeDurationInfo(this.audio.duration);
    let dur = durationSec;
    if (isInflated && dur > 10 && rawPos >= dur - 0.35 && this.audio.paused === false && this.audio.ended !== true) {
      this._stopBeatLoop();
      this._stopAudioTimePoll();
      try { this.audio.pause(); } catch {}
      this._handleTrackEnded();
      return;
    }
    if (!isInflated && dur > 0 && rawPos > dur) {
      dur = rawPos;
    }
    const clampedPos = isInflated && dur > 0 ? Math.min(rawPos, dur) : rawPos;
    const patch = { positionSec: clampedPos, durationSec: dur };
    const isActivelyPlaying =
      this.audio.paused === false &&
      this.audio.ended !== true &&
      (this.audio.readyState === undefined || this.audio.readyState >= 2);
    if (isActivelyPlaying && (!this.state.isPlaying || this.state.isLoading)) {
      patch.isPlaying = true;
      patch.isLoading = false;
      patch.error = null;
      this._startBeatLoop();
      this._startAudioTimePoll();
      this._updateMediaSessionPlaybackState("playing");
    }
    this._setState(patch);
    this._tickListeningSession(clampedPos, isActivelyPlaying);
    this._updateMediaSessionPosition(forceMediaSession);
    this._checkSponsorSkip(clampedPos, dur);
  }

  _beginListeningSession(track) {
    this._flushListeningSession(5);
    if (!track || !track.title || !track.artist) {
      this._statsSession = null;
      return;
    }
    this._statsSession = {
      sessionId: `pwa_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`,
      track: { ...track },
      playedAtMs: Date.now(),
      listenedSec: 0,
      lastFlushedSec: 0,
      lastPosSec: null
    };
  }

  _tickListeningSession(posSec, isPlayingNow) {
    const sess = this._statsSession;
    if (!sess || !isPlayingNow) return;
    if (!Number.isFinite(posSec) || posSec < 0) return;
    if (sess.lastPosSec !== null) {
      const delta = posSec - sess.lastPosSec;
      if (delta > 0 && delta <= 2.5) {
        sess.listenedSec += delta;
      }
    }
    sess.lastPosSec = posSec;
    if (sess.listenedSec >= 10 && (sess.lastFlushedSec === 0 || sess.listenedSec - sess.lastFlushedSec >= 20)) {
      this._flushListeningSession(10);
    }
  }

  _flushListeningSession(minSec = 10) {
    const sess = this._statsSession;
    if (!sess || !sess.track || !this.store?.recordListeningSession) return false;
    const rounded = Math.floor(sess.listenedSec);
    if (rounded < minSec || rounded <= sess.lastFlushedSec) return false;
    sess.lastFlushedSec = rounded;
    return this.store.recordListeningSession({
      sessionId: sess.sessionId,
      track: sess.track,
      playedAtMs: sess.playedAtMs,
      listenedSec: rounded
    });
  }

  _startAudioTimePoll() {
    if (this._audioTimeInterval) return;
    this._audioTimeInterval = setInterval(() => {
      if (this.activeMode === "youtube-iframe" || !this.state.isPlaying) return;
      this._syncAudioProgress(false);
    }, 250);
    if (typeof this._audioTimeInterval.unref === "function") this._audioTimeInterval.unref();
  }

  _stopAudioTimePoll() {
    if (this._audioTimeInterval) {
      clearInterval(this._audioTimeInterval);
      this._audioTimeInterval = null;
    }
  }

  _clearYtStallTimer() {
    if (this._ytStallTimer) {
      clearTimeout(this._ytStallTimer);
      this._ytStallTimer = null;
    }
  }

  _bindAudioEvents() {
    if (!this.audio) return;
    this.audio.addEventListener("play", () => {
      if (this._isSilentUnlockActive() || this.activeMode === "youtube-iframe") return;
      if (this.audio.readyState === undefined || this.audio.readyState >= 2) {
        this._setState({ isPlaying: true, isLoading: false, error: null });
        this._startBeatLoop();
        this._startAudioTimePoll();
        this._updateMediaSessionPlaybackState("playing");
      }
    });
    this.audio.addEventListener("playing", () => {
      if (this._isSilentUnlockActive() || this.activeMode === "youtube-iframe") return;
      this._setState({ isPlaying: true, isLoading: false, error: null });
      this._startBeatLoop();
      this._startAudioTimePoll();
      this._updateMediaSessionPlaybackState("playing");
      this._syncAudioProgress(true);
    });
    this.audio.addEventListener("pause", () => {
      if (this._isSilentUnlockActive() || this.activeMode === "youtube-iframe") return;
      this._stopBeatLoop();
      this._stopAudioTimePoll();
      this._setState({ isPlaying: false, isLoading: false });
      this._updateMediaSessionPlaybackState("paused");
      this._updateMediaSessionPosition(true);
    });
    this.audio.addEventListener("waiting", () => {
      if (this._isSilentUnlockActive() || this.activeMode === "youtube-iframe") return;
      if (this.audio.paused === true) return;
      this._setState({ isLoading: true });
    });
    this.audio.addEventListener("loadedmetadata", () => {
      this._syncAudioProgress(true);
    });
    this.audio.addEventListener("durationchange", () => {
      this._syncAudioProgress(true);
    });
    this.audio.addEventListener("canplay", () => {
      this._syncAudioProgress(false);
    });
    this.audio.addEventListener("seeked", () => {
      this._syncAudioProgress(true);
    });
    this.audio.addEventListener("timeupdate", () => {
      this._syncAudioProgress(false);
    });
    this.audio.addEventListener("ended", () => {
      if (this._isSilentUnlockActive()) {
        this._unlockingAudio = false;
        return;
      }
      if (this.activeMode === "youtube-iframe") return;
      this._stopBeatLoop();
      this._stopAudioTimePoll();
      this._handleTrackEnded();
    });
    this.audio.addEventListener("error", () => {
      if (this._isSilentUnlockActive()) {
        this._unlockingAudio = false;
        return;
      }
      if (this.activeMode !== "audio" || !this.state.currentTrack) return;
      this._stopAudioTimePoll();
      if (this.activeVideoId) {
        this.store.invalidateCachedStream?.(this.activeVideoId);
        this._playViaYouTubeIframe(this.activeVideoId, this._playToken).catch(() => {
          this._fallbackToPreview();
        });
      } else {
        this._fallbackToPreview();
      }
    });
  }

  _bindMediaSession() {
    if (typeof navigator === "undefined" || !("mediaSession" in navigator)) return;
    const ms = navigator.mediaSession;
    try {
      ms.setActionHandler("play", () => this.resume());
      ms.setActionHandler("pause", () => this.pause());
      ms.setActionHandler("previoustrack", () => this.previous());
      ms.setActionHandler("nexttrack", () => this.next());
      ms.setActionHandler("seekto", (d) => {
        if (typeof d.seekTime === "number") this.seek(d.seekTime);
      });
    } catch {}
  }

  _updateMediaSessionPlaybackState(playbackState) {
    if (typeof navigator === "undefined" || !("mediaSession" in navigator)) return;
    try {
      navigator.mediaSession.playbackState = playbackState;
    } catch {}
  }

  _updateMediaSessionMeta(track) {
    if (typeof navigator === "undefined" || !("mediaSession" in navigator) || !track) return;
    try {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: track.title || "PulsePlay",
        artist: track.artist || "PulsePlay",
        album: track.album || "PulsePlay",
        artwork: track.image
          ? [
              { src: track.image, sizes: "256x256", type: "image/jpeg" },
              { src: track.image, sizes: "512x512", type: "image/jpeg" }
            ]
          : [{ src: "./icons/icon-512.png", sizes: "512x512", type: "image/png" }]
      });
    } catch {}
  }

  _updateMediaSessionPosition(force = false) {
    if (typeof navigator === "undefined" || !("mediaSession" in navigator)) return;
    const now = Date.now();
    if (!force && now - this._lastMediaSessionPosSync < 950) return;
    this._lastMediaSessionPosSync = now;
    try {
      const dur = Number(this.state.durationSec);
      const pos = Number(this.state.positionSec);
      if (Number.isFinite(dur) && dur > 0 && Number.isFinite(pos) && typeof navigator.mediaSession.setPositionState === "function") {
        navigator.mediaSession.setPositionState({
          duration: dur,
          playbackRate: this.state.isPlaying ? 1 : 0,
          position: Math.max(0, Math.min(pos, dur))
        });
      }
    } catch {}
  }

  async playTrack(track, queue = null) {
    if (!track) return;
    this.unlockAudioOnGesture();
    const nextQueue = Array.isArray(queue) && queue.length > 0 ? queue : [track];
    let idx = nextQueue.findIndex((t) => t.id === track.id);
    if (idx < 0) {
      nextQueue.unshift(track);
      idx = 0;
    }
    this._setState({
      queue: nextQueue,
      currentIndex: idx,
      currentTrack: track,
      isLoading: true,
      isPlaying: false,
      positionSec: 0,
      durationSec: (track.durationMs || 0) / 1000,
      error: null,
      streamBadge: "Resolving..."
    });
    await this._loadCurrentTrack();
  }

  async playQueueAt(index) {
    if (index < 0 || index >= this.state.queue.length) return;
    this.unlockAudioOnGesture();
    const track = this.state.queue[index];
    this._setState({
      currentIndex: index,
      currentTrack: track,
      isLoading: true,
      isPlaying: false,
      positionSec: 0,
      durationSec: (track.durationMs || 0) / 1000,
      error: null,
      streamBadge: "Resolving..."
    });
    await this._loadCurrentTrack();
  }

  addToQueue(track) {
    if (!track) return;
    const queue = [...this.state.queue, track];
    this._setState({ queue });
  }

  async _loadCurrentTrack() {
    const token = ++this._playToken;
    const track = this.state.currentTrack;
    if (!track) return;

    this._stopYouTube();
    this._stopBeatLoop();
    this._stopAudioTimePoll();
    this._resolvedDurationSec = 0;
    this._ytTrackStarted = false;
    this._skippedSegmentIds = new Set();
    this._undoneSegmentIds = new Set();
    this._lastSkippedInfo = null;
    this._setState({ skipSegments: [] });
    if (this.audio) {
      try { this.audio.pause(); } catch {}
    }

    this.store.recordPlay(track);
    this._beginListeningSession(track);
    this._updateMediaSessionMeta(track);

    const upcoming = this.state.queue.slice(this.state.currentIndex + 1, this.state.currentIndex + 3);
    if (upcoming.length > 0) this.resolver.prefetchTracks(upcoming);

    try {
      const resolved = await this.resolver.resolveTrack(track);
      if (token !== this._playToken) return;

      this.activeVideoId = resolved.videoId || null;
      this._loadSponsorSegments(this.activeVideoId, token);

      if (resolved.mode === "audio" && resolved.url && this.audio) {
        this.activeMode = "audio";
        this._resolvedDurationSec = Number(resolved.durationSec) > 0 ? Number(resolved.durationSec) : 0;
        const initialDur = this._computeEffectiveDuration(NaN);
        this._setState({
          streamBadge: `HD M4A · ${resolved.bitrateKbps || 128}k`,
          positionSec: 0,
          durationSec: initialDur
        });
        this._unlockingAudio = false;
        this.audio.src = resolved.url;
        try { this.audio.currentTime = 0; } catch {}
        try {
          await this.audio.play();
          if (token !== this._playToken) return;
          if (this.audio.paused === false) {
            this._setState({ isPlaying: true, isLoading: false, error: null });
            this._startBeatLoop();
            this._startAudioTimePoll();
            this._updateMediaSessionPlaybackState("playing");
            this._syncAudioProgress(true);
          }
        } catch (err) {
          if (token !== this._playToken) return;
          if (err?.name === "NotAllowedError") {
            this._setState({ isLoading: false, isPlaying: false, error: "Tap Play to start audio" });
          } else if (this.activeVideoId) {
            this.store.invalidateCachedStream?.(this.activeVideoId);
            await this._playViaYouTubeIframe(this.activeVideoId, token);
          } else {
            this._fallbackToPreview();
          }
        }
      } else if (resolved.mode === "youtube-iframe" && resolved.videoId) {
        await this._playViaYouTubeIframe(resolved.videoId, token);
      } else if (resolved.url && this.audio) {
        this._fallbackToPreview(resolved.url);
      } else {
        throw new Error("No playable stream found");
      }
    } catch (err) {
      if (token !== this._playToken) return;
      if (track.previewUrl && this.audio) {
        this._fallbackToPreview(track.previewUrl);
      } else {
        this._setState({
          isLoading: false,
          isPlaying: false,
          streamBadge: "Error",
          error: err?.message || "Playback failed"
        });
      }
    }
  }

  _fallbackToPreview(urlOverride = null) {
    const url = urlOverride || this.state.currentTrack?.previewUrl;
    if (!url || !this.audio) {
      this._setState({ isLoading: false, isPlaying: false, error: "Stream unavailable — try another track" });
      return;
    }
    this.activeMode = "preview";
    this._unlockingAudio = false;
    this._resolvedDurationSec = 30;
    this._setState({ streamBadge: "Deezer Preview", positionSec: 0, durationSec: 30, error: null });
    this.audio.src = url;
    try { this.audio.currentTime = 0; } catch {}
    const playRes = this.audio.play();
    if (playRes && typeof playRes.then === "function") {
      playRes.then(() => {
        if (this.audio.paused === false) {
          this._setState({ isPlaying: true, isLoading: false, error: null });
          this._startBeatLoop();
          this._startAudioTimePoll();
          this._updateMediaSessionPlaybackState("playing");
          this._syncAudioProgress(true);
        }
      }).catch(() => {
        this._setState({ isLoading: false, isPlaying: false, error: "Tap Play to start audio" });
      });
    }
  }

  _ensureYouTubeApi() {
    if (typeof window === "undefined") return Promise.reject(new Error("No window"));
    if (window.YT && window.YT.Player) return Promise.resolve();
    if (this.ytReadyPromise) return this.ytReadyPromise;

    this.ytReadyPromise = new Promise((resolve, reject) => {
      const prev = window.onYouTubeIframeAPIReady;
      window.onYouTubeIframeAPIReady = () => {
        if (typeof prev === "function") prev();
        resolve();
      };
      const s = document.createElement("script");
      s.src = "https://www.youtube.com/iframe_api";
      s.async = true;
      s.onerror = () => reject(new Error("YouTube API unavailable"));
      document.head.appendChild(s);
    });
    return this.ytReadyPromise;
  }

  _armYtStallGuard(token) {
    this._clearYtStallTimer();
    this._ytStallTimer = setTimeout(() => {
      if (token !== this._playToken || this.activeMode !== "youtube-iframe" || this._ytTrackStarted) return;
      if (this.state.currentTrack?.previewUrl && this.audio) {
        this._stopYouTube();
        this._fallbackToPreview(this.state.currentTrack.previewUrl);
      } else {
        this._setState({ isLoading: false, isPlaying: false, error: "Tap Play to start audio" });
      }
    }, 4500);
    if (typeof this._ytStallTimer.unref === "function") this._ytStallTimer.unref();
  }

  async _playViaYouTubeIframe(videoId, token) {
    this.activeMode = "youtube-iframe";
    this._ytTrackStarted = false;
    this._setState({
      streamBadge: "YouTube Full",
      isLoading: true,
      isPlaying: false,
      positionSec: 0,
      error: null
    });
    await this._ensureYouTubeApi();
    if (token !== this._playToken) return;

    const host = document.getElementById("yt-fallback-host");
    if (!host) throw new Error("Missing YouTube host");

    if (this.ytPlayer && typeof this.ytPlayer.loadVideoById === "function") {
      this.ytPlayer.loadVideoById(videoId);
      this.ytPlayer.playVideo();
      this._startYtPolling();
      this._armYtStallGuard(token);
      return;
    }

    await new Promise((resolve) => {
      let settled = false;
      const finish = () => {
        if (settled) return;
        settled = true;
        resolve();
      };
      this.ytPlayer = new window.YT.Player(host, {
        height: "1",
        width: "1",
        videoId,
        playerVars: {
          autoplay: 1,
          controls: 0,
          playsinline: 1,
          rel: 0,
          modestbranding: 1
        },
        events: {
          onReady: (e) => {
            if (token !== this._playToken || this.activeMode !== "youtube-iframe") {
              try { e.target.stopVideo?.(); } catch {}
              finish();
              return;
            }
            e.target.playVideo();
            this._startYtPolling();
            this._armYtStallGuard(token);
            finish();
          },
          onStateChange: (e) => {
            if (this.activeMode !== "youtube-iframe") return;
            const YTState = window.YT?.PlayerState;
            if (e.data === YTState?.PLAYING) {
              this._ytTrackStarted = true;
              this._clearYtStallTimer();
              const dur = Number(this.ytPlayer?.getDuration?.() || 0);
              const nextDur = Number.isFinite(dur) && dur > 0 ? dur : this.state.durationSec;
              this._setState({ isPlaying: true, isLoading: false, error: null, durationSec: nextDur });
              this._startBeatLoop();
              this._updateMediaSessionPlaybackState("playing");
              this._updateMediaSessionPosition(true);
            } else if (e.data === YTState?.PAUSED) {
              this._clearYtStallTimer();
              this._stopBeatLoop();
              this._setState({ isPlaying: false, isLoading: false });
              this._updateMediaSessionPlaybackState("paused");
              this._updateMediaSessionPosition(true);
            } else if (e.data === YTState?.BUFFERING) {
              this._setState({ isLoading: true });
            } else if (e.data === YTState?.CUED) {
              this._clearYtStallTimer();
              this._stopBeatLoop();
              this._setState({ isPlaying: false, isLoading: false });
            } else if (e.data === YTState?.ENDED) {
              this._clearYtStallTimer();
              this._stopBeatLoop();
              this._handleTrackEnded();
            }
          },
          onError: () => {
            this._clearYtStallTimer();
            if (token === this._playToken && this.activeMode === "youtube-iframe") {
              this._fallbackToPreview();
            }
            finish();
          }
        }
      });
    });
  }

  _startYtPolling() {
    this._stopYtPolling();
    this._ytPollInterval = setInterval(() => {
      if (this.activeMode !== "youtube-iframe" || !this.ytPlayer || !this._ytTrackStarted) return;
      try {
        const rawPos = Number(this.ytPlayer.getCurrentTime?.());
        const rawDur = Number(this.ytPlayer.getDuration?.());
        const dur = Number.isFinite(rawDur) && rawDur > 0 ? rawDur : this.state.durationSec;
        const pos = Number.isFinite(rawPos) && rawPos >= 0
          ? (dur > 0 ? Math.min(rawPos, dur) : rawPos)
          : this.state.positionSec;
        const ytState = this.ytPlayer.getPlayerState?.();
        const YTState = typeof window !== "undefined" ? window.YT?.PlayerState : null;
        const patch = { positionSec: pos, durationSec: dur };
        if (YTState && ytState === YTState.PLAYING && (!this.state.isPlaying || this.state.isLoading)) {
          patch.isPlaying = true;
          patch.isLoading = false;
          this._startBeatLoop();
        } else if (YTState && ytState === YTState.PAUSED && (this.state.isPlaying || this.state.isLoading)) {
          patch.isPlaying = false;
          patch.isLoading = false;
          this._stopBeatLoop();
        }
        this._setState(patch);
        this._tickListeningSession(pos, Boolean(this.state.isPlaying));
        this._updateMediaSessionPosition(false);
      } catch {}
    }, 300);
    if (typeof this._ytPollInterval.unref === "function") this._ytPollInterval.unref();
  }

  _stopYtPolling() {
    if (this._ytPollInterval) {
      clearInterval(this._ytPollInterval);
      this._ytPollInterval = null;
    }
  }

  _stopYouTube() {
    this._stopYtPolling();
    this._clearYtStallTimer();
    this._ytTrackStarted = false;
    if (this.ytPlayer && typeof this.ytPlayer.pauseVideo === "function") {
      try { this.ytPlayer.pauseVideo(); } catch {}
    }
  }

  togglePlayPause() {
    if (!this.state.currentTrack) return;
    if (this.state.isPlaying) this.pause();
    else this.resume();
  }

  pause() {
    this._flushListeningSession(10);
    if (this._statsSession) this._statsSession.lastPosSec = null;
    this._stopBeatLoop();
    this._stopAudioTimePoll();
    this._clearYtStallTimer();
    if (this.activeMode === "youtube-iframe" && this.ytPlayer) {
      try { this.ytPlayer.pauseVideo(); } catch {}
      this._setState({ isPlaying: false, isLoading: false });
      this._updateMediaSessionPlaybackState("paused");
      this._updateMediaSessionPosition(true);
      return;
    }
    if (this.audio) {
      try { this.audio.pause(); } catch {}
    }
    this._setState({ isPlaying: false, isLoading: false });
    this._updateMediaSessionPlaybackState("paused");
    this._updateMediaSessionPosition(true);
  }

  resume() {
    if (!this.state.currentTrack) return;
    this._setState({ error: null });
    if (this.activeMode === "youtube-iframe" && this.ytPlayer) {
      try {
        this.ytPlayer.playVideo();
        this._startYtPolling();
      } catch {}
      return;
    }
    if (this._hasRealAudioSrc()) {
      this._unlockingAudio = false;
      const playRes = this.audio.play();
      if (playRes && typeof playRes.then === "function") {
        playRes.then(() => {
          if (this.audio.paused === false) {
            this._setState({ isPlaying: true, isLoading: false, error: null });
            this._startBeatLoop();
            this._startAudioTimePoll();
            this._updateMediaSessionPlaybackState("playing");
            this._syncAudioProgress(true);
          }
        }).catch(() => {
          this._setState({ isPlaying: false, isLoading: false, error: "Tap Play to start audio" });
        });
      }
    } else {
      this._loadCurrentTrack();
    }
  }

  seek(seconds) {
    const dur = this.state.durationSec || this._computeEffectiveDuration(this.audio?.duration);
    const clamped = Math.max(0, dur > 0 ? Math.min(seconds, dur) : seconds);
    if (!Number.isFinite(clamped)) return;
    if (this._statsSession) this._statsSession.lastPosSec = clamped;
    if (this.activeMode === "youtube-iframe" && this.ytPlayer) {
      try { this.ytPlayer.seekTo(clamped, true); } catch {}
      this._setState({ positionSec: clamped });
      this._updateMediaSessionPosition(true);
      return;
    }
    if (this._hasRealAudioSrc()) {
      try { this.audio.currentTime = clamped; } catch {}
      this._setState({ positionSec: clamped });
      this._updateMediaSessionPosition(true);
    }
  }

  setAutoplayProvider(fn) {
    this._autoplayProvider = typeof fn === "function" ? fn : null;
  }

  async _tryAutoplayNext(seedTrack) {
    if (!seedTrack || !this._autoplayProvider || this._autoplayInFlight) return false;
    this._autoplayInFlight = true;
    try {
      const nextTracks = await this._autoplayProvider(seedTrack, this.state.queue);
      if (!Array.isArray(nextTracks) || nextTracks.length === 0) return false;
      const tagged = nextTracks.map((t) => ({ ...t, autoQueued: true }));
      const firstNewIdx = this.state.queue.length;
      this.state.queue = [...this.state.queue, ...tagged];
      this._emit("state");
      await this.playQueueAt(firstNewIdx);
      return true;
    } catch {
      return false;
    } finally {
      this._autoplayInFlight = false;
    }
  }

  next() {
    const q = this.state.queue;
    if (q.length === 0) return;
    if (this.state.shuffle && q.length > 1) {
      let rand = Math.floor(Math.random() * q.length);
      if (rand === this.state.currentIndex) rand = (rand + 1) % q.length;
      this.playQueueAt(rand);
      return;
    }
    const nextIdx = this.state.currentIndex + 1;
    if (nextIdx < q.length) {
      this.playQueueAt(nextIdx);
    } else if (this.state.repeatMode === "all") {
      this.playQueueAt(0);
    } else if (this.store?.settings?.autoplayEnabled !== false && this._autoplayProvider) {
      const seed = this.state.currentTrack || q[q.length - 1];
      this._tryAutoplayNext(seed).then((continued) => {
        if (!continued) this.pause();
      });
    } else {
      this.pause();
    }
  }

  previous() {
    if (this.state.positionSec > 3.5) {
      this.seek(0);
      return;
    }
    const prevIdx = this.state.currentIndex - 1;
    if (prevIdx >= 0) {
      this.playQueueAt(prevIdx);
    } else if (this.state.repeatMode === "all" && this.state.queue.length > 0) {
      this.playQueueAt(this.state.queue.length - 1);
    } else {
      this.seek(0);
    }
  }

  toggleShuffle() {
    this._setState({ shuffle: !this.state.shuffle });
  }

  cycleRepeat() {
    const order = ["off", "all", "one"];
    const next = order[(order.indexOf(this.state.repeatMode) + 1) % order.length];
    this._setState({ repeatMode: next });
  }

  _ensureEqGraph() {
    if (this._audioCtx) {
      if (this._audioCtx.state === "suspended") {
        this._audioCtx.resume().catch(() => {});
      }
      return true;
    }
    if (typeof window === "undefined" || !this.audio || typeof HTMLAudioElement === "undefined" || !(this.audio instanceof HTMLAudioElement)) {
      return false;
    }
    const src = String(this.audio.src || "");
    if (src.startsWith("http") && !src.startsWith(window.location?.origin || "") && this.audio.crossOrigin !== "anonymous") {
      return false;
    }
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return false;
    try {
      this._audioCtx = new AudioCtx();
      const source = this._audioCtx.createMediaElementSource(this.audio);
      this._eqFilters = EQ_FREQUENCIES.map((freq, idx) => {
        const node = this._audioCtx.createBiquadFilter();
        if (idx === 0) node.type = "lowshelf";
        else if (idx === EQ_FREQUENCIES.length - 1) node.type = "highshelf";
        else {
          node.type = "peaking";
          node.Q.value = 1.4;
        }
        node.frequency.value = freq;
        node.gain.value = 0;
        return node;
      });
      let chain = source;
      for (const f of this._eqFilters) {
        chain.connect(f);
        chain = f;
      }
      if (typeof this._audioCtx.createDynamicsCompressor === "function") {
        this._compressor = this._audioCtx.createDynamicsCompressor();
        this._normGain = this._audioCtx.createGain();
        this._normGain.gain.value = 1;
        chain.connect(this._compressor);
        this._compressor.connect(this._normGain);
        this._normGain.connect(this._audioCtx.destination);
      } else {
        chain.connect(this._audioCtx.destination);
      }
      this._applyLoudnessNodes(true);
      return true;
    } catch {
      this._audioCtx = null;
      this._eqFilters = [];
      this._compressor = null;
      this._normGain = null;
      return false;
    }
  }

  _applyLoudnessNodes(immediate = false) {
    if (!this._audioCtx || !this._compressor || !this._normGain) return;
    const now = this._audioCtx.currentTime;
    const on = this._loudnessNormEnabled;
    const threshold = on ? -18 : 0;
    const knee = on ? 16 : 0;
    const ratio = on ? 4 : 1;
    const makeup = on ? 1.22 : 1.0;
    if (immediate) {
      this._compressor.threshold.setValueAtTime(threshold, now);
      this._compressor.knee.setValueAtTime(knee, now);
      this._compressor.ratio.setValueAtTime(ratio, now);
      this._compressor.attack.setValueAtTime(0.006, now);
      this._compressor.release.setValueAtTime(0.18, now);
      this._normGain.gain.setValueAtTime(makeup, now);
    } else {
      this._compressor.threshold.setTargetAtTime(threshold, now, 0.03);
      this._compressor.knee.setTargetAtTime(knee, now, 0.03);
      this._compressor.ratio.setTargetAtTime(ratio, now, 0.03);
      this._compressor.attack.setTargetAtTime(0.006, now, 0.03);
      this._compressor.release.setTargetAtTime(0.18, now, 0.03);
      this._normGain.gain.setTargetAtTime(makeup, now, 0.03);
    }
  }

  applyLoudnessNormalization(enabled) {
    this._loudnessNormEnabled = Boolean(enabled);
    if (this._loudnessNormEnabled) {
      this._ensureEqGraph();
    }
    this._applyLoudnessNodes(false);
  }

  setSponsorBlockClient(client, onSkipped = null) {
    this._sponsorClient = client || null;
    this._onSponsorSkipped = typeof onSkipped === "function" ? onSkipped : null;
  }

  async _loadSponsorSegments(videoId, token) {
    if (!videoId || !this._sponsorClient || this.store?.settings?.sponsorblockEnabled === false) {
      return;
    }
    try {
      const segs = await this._sponsorClient.getSegments(videoId);
      if (token !== this._playToken) return;
      this._setState({ skipSegments: Array.isArray(segs) ? segs : [] });
    } catch {}
  }

  _checkSponsorSkip(posSec, durSec) {
    if (this.store?.settings?.sponsorblockEnabled === false) return;
    const segs = this.state.skipSegments;
    if (!Array.isArray(segs) || segs.length === 0) return;
    const ignored = new Set([...this._skippedSegmentIds, ...this._undoneSegmentIds]);
    const active = findActiveSkipSegment(segs, posSec, ignored);
    if (!active) return;
    this._skippedSegmentIds.add(active.uuid);
    this._lastSkippedInfo = { segment: active, fromSec: posSec };
    if (durSec > 0 && active.endSec >= durSec - 1.2) {
      this.next();
    } else {
      const target = durSec > 0 ? Math.min(durSec - 0.25, active.endSec) : active.endSec;
      this.seek(target);
    }
    if (this._onSponsorSkipped) {
      try { this._onSponsorSkipped(this._lastSkippedInfo); } catch {}
    }
  }

  undoLastSkip() {
    const info = this._lastSkippedInfo;
    if (!info || !info.segment) return false;
    this._undoneSegmentIds.add(info.segment.uuid);
    this._lastSkippedInfo = null;
    this.seek(Math.max(0, info.fromSec - 0.2));
    return true;
  }

  applyEq(enabled, bands) {
    this._eqEnabled = Boolean(enabled);
    this._eqBands = sanitizeEqBands(bands);
    if (this._eqEnabled) {
      this._ensureEqGraph();
    }
    if (!this._audioCtx || this._eqFilters.length !== EQ_FREQUENCIES.length) return;
    const now = this._audioCtx.currentTime;
    for (let i = 0; i < this._eqFilters.length; i++) {
      const target = this._eqEnabled ? this._eqBands[i] : 0;
      this._eqFilters[i].gain.setTargetAtTime(target, now, 0.02);
    }
  }

  setSleepTimer(mode, minutes = 0, onFinished = null, nowMs = Date.now()) {
    if (this._sleepInterval) {
      clearInterval(this._sleepInterval);
      this._sleepInterval = null;
    }
    if (this.audio && typeof this.audio.volume === "number") {
      this.audio.volume = 1;
    }
    this._onSleepFinished = typeof onFinished === "function" ? onFinished : null;

    if (mode === "off") {
      this._setState({ sleepTimerMode: "off", sleepTimerEndsAt: 0 });
      return;
    }
    if (mode === "end-of-track") {
      this._setState({ sleepTimerMode: "end-of-track", sleepTimerEndsAt: 0 });
      return;
    }

    const durationMs = Math.max(1000, Math.round(Number(minutes) * 60 * 1000));
    const endsAt = nowMs + durationMs;
    this._setState({ sleepTimerMode: "timed", sleepTimerEndsAt: endsAt });
    this._sleepInterval = setInterval(() => this.tickSleepTimer(), 500);
    if (typeof this._sleepInterval.unref === "function") this._sleepInterval.unref();
  }

  clearSleepTimer() {
    this.setSleepTimer("off");
  }

  tickSleepTimer(nowMs = Date.now()) {
    if (this.state.sleepTimerMode !== "timed") return false;
    const remMs = this.state.sleepTimerEndsAt - nowMs;
    if (remMs <= 0) {
      if (this._sleepInterval) {
        clearInterval(this._sleepInterval);
        this._sleepInterval = null;
      }
      this.pause();
      if (this.audio && typeof this.audio.volume === "number") {
        this.audio.volume = 1;
      }
      const cb = this._onSleepFinished;
      this._onSleepFinished = null;
      this._setState({ sleepTimerMode: "off", sleepTimerEndsAt: 0 });
      if (cb) cb("timed");
      return true;
    }
    if (remMs <= 5000 && this.audio && typeof this.audio.volume === "number") {
      this.audio.volume = Math.max(0.05, Math.min(1, remMs / 5000));
    }
    this._emit();
    return false;
  }

  _handleTrackEnded() {
    this._flushListeningSession(5);
    this._statsSession = null;
    if (this.state.sleepTimerMode === "end-of-track") {
      this.pause();
      const cb = this._onSleepFinished;
      this._onSleepFinished = null;
      this._setState({ sleepTimerMode: "off", sleepTimerEndsAt: 0 });
      if (cb) cb("end-of-track");
      return;
    }
    if (this.state.repeatMode === "one") {
      this._beginListeningSession(this.state.currentTrack);
      this.seek(0);
      this.resume();
    } else {
      this.next();
    }
  }

  _startBeatLoop() {
    if (this._beatInterval) return;
    this._beatInterval = setInterval(() => {
      if (!this.state.isPlaying) return;
      this._beatPhase += 0.22;
      const t = this._beatPhase;
      const kick = Math.pow(0.5 + 0.5 * Math.sin(t * 2.1), 3);
      const snare = Math.pow(0.5 + 0.5 * Math.cos(t * 1.05), 4) * 0.5;
      const energy = Math.min(1, kick * 0.8 + snare);
      const spectrum = new Array(48);
      for (let i = 0; i < 48; i++) {
        const band = i / 47;
        const bass = (1 - band) * kick;
        const mid = Math.sin(band * Math.PI) * (0.45 + 0.45 * Math.sin(t * 1.7 + i * 0.35));
        const treb = band * (0.3 + 0.5 * Math.abs(Math.sin(t * 3.2 + i * 0.7)));
        spectrum[i] = Math.max(0.08, Math.min(1, bass * 0.75 + mid * 0.55 + treb * 0.35));
      }
      this._setState({ beatEnergy: energy, spectrum }, "beat");
    }, 50);
    if (typeof this._beatInterval.unref === "function") this._beatInterval.unref();
  }

  _stopBeatLoop() {
    if (this._beatInterval) {
      clearInterval(this._beatInterval);
      this._beatInterval = null;
    }
    this._setState({ beatEnergy: 0, spectrum: new Array(48).fill(0) }, "beat");
  }
}
