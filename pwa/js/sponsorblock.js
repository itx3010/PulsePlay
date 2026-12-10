export const SPONSORBLOCK_CATEGORIES = [
  "music_offtopic",
  "intro",
  "outro",
  "sponsor",
  "selfpromo",
  "interaction"
];

export const CATEGORY_LABELS = {
  music_offtopic: "Non-Music",
  intro: "Intro",
  outro: "Outro",
  sponsor: "Sponsor",
  selfpromo: "Self-Promo",
  interaction: "Interaction"
};

const API_BASE = "https://sponsor.ajay.app/api/skipSegments";
const HIT_TTL_MS = 24 * 60 * 60 * 1000;
const EMPTY_TTL_MS = 6 * 60 * 60 * 1000;
const MIN_SEG_DURATION_SEC = 0.6;

export function isValidYouTubeId(id) {
  return typeof id === "string" && /^[A-Za-z0-9_-]{11}$/.test(id.trim());
}

export async function sha256Prefix4(input) {
  const bytes = new TextEncoder().encode(String(input || ""));
  if (globalThis.crypto?.subtle?.digest) {
    const hashBuf = await globalThis.crypto.subtle.digest("SHA-256", bytes);
    const view = new Uint8Array(hashBuf);
    return (
      view[0].toString(16).padStart(2, "0") +
      view[1].toString(16).padStart(2, "0")
    );
  }
  return "";
}

function parseSingleSegment(seg) {
  if (!seg || typeof seg !== "object") return null;
  if (seg.actionType && seg.actionType !== "skip") return null;
  const category = String(seg.category || "").trim();
  if (!SPONSORBLOCK_CATEGORIES.includes(category)) return null;
  if (!Array.isArray(seg.segment) || seg.segment.length < 2) return null;
  const start = Number(seg.segment[0]);
  const end = Number(seg.segment[1]);
  if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || end - start < MIN_SEG_DURATION_SEC) {
    return null;
  }
  const uuid = String(seg.UUID || seg.uuid || "").trim() || `${category}-${start.toFixed(2)}-${end.toFixed(2)}`;
  return {
    uuid,
    category,
    label: CATEGORY_LABELS[category] || "Segment",
    startSec: Math.round(start * 100) / 100,
    endSec: Math.round(end * 100) / 100
  };
}

export function normalizeSponsorSegments(payload, videoId) {
  if (!Array.isArray(payload)) return [];
  const raw = [];
  for (const item of payload) {
    if (item && typeof item === "object" && typeof item.videoID === "string") {
      if (item.videoID !== videoId) continue;
      for (const s of item.segments || []) {
        const parsed = parseSingleSegment(s);
        if (parsed) raw.push(parsed);
      }
    } else {
      const parsed = parseSingleSegment(item);
      if (parsed) raw.push(parsed);
    }
  }
  raw.sort((a, b) => a.startSec - b.startSec);
  const merged = [];
  for (const seg of raw) {
    const last = merged[merged.length - 1];
    if (last && seg.startSec <= last.endSec + 0.25) {
      if (seg.endSec > last.endSec) last.endSec = seg.endSec;
      continue;
    }
    merged.push(seg);
  }
  return merged;
}

export function findActiveSkipSegment(segments, positionSec, ignoredIds) {
  if (!Array.isArray(segments) || !Number.isFinite(positionSec) || positionSec < 0) {
    return null;
  }
  for (const seg of segments) {
    if (ignoredIds && ignoredIds.has(seg.uuid)) continue;
    if (positionSec >= seg.startSec && positionSec < seg.endSec - 0.35) {
      return seg;
    }
  }
  return null;
}

export class SponsorBlockClient {
  constructor(fetcher = globalThis.fetch?.bind(globalThis)) {
    this.fetcher = fetcher;
    this.cache = new Map();
  }

  async getSegments(videoId) {
    const clean = String(videoId || "").trim();
    if (!isValidYouTubeId(clean) || typeof this.fetcher !== "function") {
      return [];
    }
    const hit = this.cache.get(clean);
    if (hit && hit.expiresAt > Date.now()) {
      return hit.segments;
    }

    try {
      const prefix = await sha256Prefix4(clean);
      const cats = encodeURIComponent(JSON.stringify(SPONSORBLOCK_CATEGORIES));
      const url = prefix
        ? `${API_BASE}/${prefix}?categories=${cats}`
        : `${API_BASE}?videoID=${encodeURIComponent(clean)}&categories=${cats}`;

      const controller = typeof AbortController !== "undefined" ? new AbortController() : null;
      const timer = controller ? setTimeout(() => controller.abort(), 5000) : null;
      try {
        const res = await this.fetcher(url, controller ? { signal: controller.signal } : undefined);
        if (res.status === 404) {
          this._setCache(clean, [], EMPTY_TTL_MS);
          return [];
        }
        if (!res.ok) return [];
        const data = await res.json();
        const segments = normalizeSponsorSegments(data, clean);
        this._setCache(clean, segments, segments.length ? HIT_TTL_MS : EMPTY_TTL_MS);
        return segments;
      } finally {
        if (timer) clearTimeout(timer);
      }
    } catch {
      return [];
    }
  }

  _setCache(videoId, segments, ttlMs) {
    this.cache.set(videoId, { segments, expiresAt: Date.now() + ttlMs });
    if (this.cache.size > 300) {
      const oldest = this.cache.keys().next().value;
      this.cache.delete(oldest);
    }
  }
}
