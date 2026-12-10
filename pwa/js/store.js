const STORAGE_KEYS = {
  library: "pulseplay_pwa_library_v1",
  history: "pulseplay_pwa_history_v1",
  settings: "pulseplay_pwa_settings_v1",
  audioCache: "pulseplay_pwa_audio_cache_v1",
  installBannerDismissed: "pulseplay_pwa_install_dismissed_v1"
};

export const EQ_FREQUENCIES = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export const EQ_PRESETS = {
  flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "bass-boost": [6, 5, 4, 2, 0, 0, 1, 2, 2.5, 2],
  vocal: [-2, -1, 0, 2, 4, 4.5, 3, 1.5, 0, -1],
  electronic: [5, 4, 2, 0, -1, 1.5, 3, 4, 4.5, 3.5],
  acoustic: [2, 1.5, 1, 0.5, 1.5, 1.5, 2, 2.5, 2, 1],
  "late-night": [-4, -2.5, -1, 1, 2, 1.5, 0, -1.5, -3, -4]
};

export function sanitizeEqPreset(raw) {
  const clean = String(raw || "flat").trim().toLowerCase();
  if (clean === "custom" || Object.prototype.hasOwnProperty.call(EQ_PRESETS, clean)) {
    return clean;
  }
  return "flat";
}

export function sanitizeEqBands(bands) {
  const out = [];
  for (let i = 0; i < EQ_FREQUENCIES.length; i++) {
    const num = Number(Array.isArray(bands) ? bands[i] : 0);
    out.push(Number.isFinite(num) ? Math.max(-12, Math.min(12, Math.round(num * 10) / 10)) : 0);
  }
  return out;
}

export const DEFAULT_SETTINGS = {
  themeId: "cosmic-drift",
  motionEnabled: true,
  visualizerEnabled: true,
  favoriteArtists: [],
  customProxyUrl: "",
  eqEnabled: false,
  eqPreset: "flat",
  eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
};

function safeParse(raw, fallback) {
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" ? parsed : fallback;
  } catch {
    return fallback;
  }
}

export class PulseStore {
  constructor(storage = typeof localStorage !== "undefined" ? localStorage : null) {
    this.storage = storage;
    this.listeners = new Set();
    this.library = this._load(STORAGE_KEYS.library, { likedTracks: [], playlists: [], savedAlbums: [] });
    this.history = this._load(STORAGE_KEYS.history, { recentTracks: [] });
    this.settings = { ...DEFAULT_SETTINGS, ...this._load(STORAGE_KEYS.settings, {}) };
    this.audioCache = this._load(STORAGE_KEYS.audioCache, { ytMap: {}, streams: {} });
  }

  subscribe(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  _notify(changeType = "all") {
    for (const fn of this.listeners) {
      try { fn(this, changeType); } catch {}
    }
  }

  _load(key, fallback) {
    if (!this.storage) return structuredClone(fallback);
    return safeParse(this.storage.getItem(key), structuredClone(fallback));
  }

  _save(key, value) {
    if (!this.storage) return;
    try {
      this.storage.setItem(key, JSON.stringify(value));
    } catch {
      // Storage quota exceeded: trim stream cache first
      if (key !== STORAGE_KEYS.audioCache) {
        this.audioCache.streams = {};
        try {
          this.storage.setItem(STORAGE_KEYS.audioCache, JSON.stringify(this.audioCache));
          this.storage.setItem(key, JSON.stringify(value));
        } catch {}
      }
    }
  }

  isInstallBannerDismissed() {
    if (!this.storage) return true;
    return this.storage.getItem(STORAGE_KEYS.installBannerDismissed) === "1";
  }

  dismissInstallBanner() {
    if (!this.storage) return;
    try { this.storage.setItem(STORAGE_KEYS.installBannerDismissed, "1"); } catch {}
  }

  isLiked(trackId) {
    return this.library.likedTracks.some((t) => t.id === trackId);
  }

  toggleLike(track) {
    if (!track || !track.id) return false;
    const idx = this.library.likedTracks.findIndex((t) => t.id === track.id);
    let liked = false;
    if (idx >= 0) {
      this.library.likedTracks.splice(idx, 1);
      liked = false;
    } else {
      this.library.likedTracks.unshift({ ...track });
      if (this.library.likedTracks.length > 1000) this.library.likedTracks.length = 1000;
      liked = true;
    }
    this._save(STORAGE_KEYS.library, this.library);
    this._notify("library");
    return liked;
  }

  recordPlay(track) {
    if (!track || !track.id) return;
    this.history.recentTracks = this.history.recentTracks.filter((t) => t.id !== track.id);
    this.history.recentTracks.unshift({
      ...track,
      playedAt: Date.now()
    });
    if (this.history.recentTracks.length > 120) {
      this.history.recentTracks.length = 120;
    }
    this._save(STORAGE_KEYS.history, this.history);
    this._notify("history");
  }

  createPlaylist(name, tracks = [], origin = "custom", image = "") {
    const cleanName = String(name || "").trim() || "Untitled Playlist";
    const pl = {
      id: `pl_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
      name: cleanName,
      origin,
      image: image || tracks.find((t) => t.image)?.image || "",
      tracks: tracks.map((t) => ({ ...t })),
      createdAt: Date.now()
    };
    this.library.playlists.unshift(pl);
    this._save(STORAGE_KEYS.library, this.library);
    this._notify("library");
    return pl;
  }

  upsertImportedPlaylist(playlist) {
    if (!playlist || !playlist.name) return null;
    const existingIdx = this.library.playlists.findIndex(
      (p) => p.id === playlist.id || (p.name.toLowerCase() === playlist.name.toLowerCase() && p.origin === playlist.origin)
    );
    const normalized = {
      id: playlist.id || `pl_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
      name: playlist.name,
      origin: playlist.origin || "spotify",
      image: playlist.image || playlist.tracks.find((t) => t.image)?.image || "",
      tracks: playlist.tracks || [],
      createdAt: playlist.createdAt || Date.now()
    };
    if (existingIdx >= 0) {
      this.library.playlists[existingIdx] = normalized;
    } else {
      this.library.playlists.unshift(normalized);
    }
    this._save(STORAGE_KEYS.library, this.library);
    this._notify("library");
    return normalized;
  }

  findPlaylistByName(name) {
    const target = String(name || "").trim().toLowerCase();
    if (!target) return null;
    return this.library.playlists.find((p) => String(p.name || "").trim().toLowerCase() === target) || null;
  }

  addTrackToPlaylist(playlistId, track) {
    const pl = this.library.playlists.find((p) => p.id === playlistId);
    if (!pl || !track) return false;
    if (!Array.isArray(pl.tracks)) pl.tracks = [];
    const normalizedTrack = {
      ...track,
      id: track.id || `tr_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`
    };
    if (!pl.tracks.some((t) => t.id === normalizedTrack.id)) {
      pl.tracks.unshift(normalizedTrack);
      if (!pl.image && normalizedTrack.image) pl.image = normalizedTrack.image;
      this._save(STORAGE_KEYS.library, this.library);
      this._notify("library");
      return true;
    }
    return false;
  }

  removeTrackFromPlaylist(playlistId, trackId) {
    const pl = this.library.playlists.find((p) => p.id === playlistId);
    if (!pl) return;
    pl.tracks = pl.tracks.filter((t) => t.id !== trackId);
    this._save(STORAGE_KEYS.library, this.library);
    this._notify("library");
  }

  deletePlaylist(playlistId) {
    this.library.playlists = this.library.playlists.filter((p) => p.id !== playlistId);
    this._save(STORAGE_KEYS.library, this.library);
    this._notify("library");
  }

  isAlbumSaved(albumId) {
    return this.library.savedAlbums.some((a) => a.id === albumId);
  }

  toggleSaveAlbum(album) {
    if (!album || !album.id) return false;
    const idx = this.library.savedAlbums.findIndex((a) => a.id === album.id);
    let saved = false;
    if (idx >= 0) {
      this.library.savedAlbums.splice(idx, 1);
    } else {
      this.library.savedAlbums.unshift({
        id: album.id,
        title: album.title,
        artist: album.artist,
        artistId: album.artistId || "",
        image: album.image || "",
        year: album.year || ""
      });
      saved = true;
    }
    this._save(STORAGE_KEYS.library, this.library);
    this._notify("library");
    return saved;
  }

  updateSettings(patch) {
    this.settings = { ...this.settings, ...patch };
    this._save(STORAGE_KEYS.settings, this.settings);
    this._notify("settings");
  }

  getMappedVideoId(lookupKey) {
    return this.audioCache.ytMap[lookupKey] || null;
  }

  setMappedVideoId(lookupKey, videoId) {
    if (!lookupKey || !videoId) return;
    this.audioCache.ytMap[lookupKey] = videoId;
    const keys = Object.keys(this.audioCache.ytMap);
    if (keys.length > 600) {
      for (const k of keys.slice(0, keys.length - 500)) {
        delete this.audioCache.ytMap[k];
      }
    }
    this._save(STORAGE_KEYS.audioCache, this.audioCache);
  }

  getCachedStream(videoId, nowMs = Date.now()) {
    const entry = this.audioCache.streams[videoId];
    if (!entry) return null;
    if (entry.expiresAtMs && entry.expiresAtMs <= nowMs) {
      delete this.audioCache.streams[videoId];
      return null;
    }
    return entry;
  }

  setCachedStream(videoId, stream) {
    if (!videoId || !stream?.url) return;
    this.audioCache.streams[videoId] = stream;
    const keys = Object.keys(this.audioCache.streams);
    if (keys.length > 120) {
      for (const k of keys.slice(0, keys.length - 80)) {
        delete this.audioCache.streams[k];
      }
    }
    this._save(STORAGE_KEYS.audioCache, this.audioCache);
  }

  invalidateCachedStream(videoId) {
    if (!videoId || !this.audioCache.streams[videoId]) return false;
    delete this.audioCache.streams[videoId];
    this._save(STORAGE_KEYS.audioCache, this.audioCache);
    return true;
  }

  cacheStats(nowMs = Date.now()) {
    const mappedVideos = Object.keys(this.audioCache.ytMap || {}).length;
    const liveStreams = Object.values(this.audioCache.streams || {}).filter(
      (s) => !s.expiresAtMs || s.expiresAtMs > nowMs
    ).length;
    return { mappedVideos, liveStreams };
  }

  clearAudioCache() {
    this.audioCache = { ytMap: {}, streams: {} };
    this._save(STORAGE_KEYS.audioCache, this.audioCache);
    this._notify("cache");
  }
}
