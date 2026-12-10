export const ARAB_SEED_ARTISTS = [
  "AL SHAMI", "Amr Diab", "Siilawy", "Nassif Zeytoun",
  "Amjad Jomaa", "Marwan Pablo", "Cairokee", "Ramy Sabry",
  "TUL8TE", "Sherine", "Elissa", "Tamer Hosny"
];

export const GLOBAL_SEED_ARTISTS = [
  "The Weeknd", "Eminem", "Drake", "Adele", "Travis Scott", "Billie Eilish"
];

const MIX_ACCENTS = [
  "#4ade80", "#c084fc", "#fb7185", "#38bdf8",
  "#facc15", "#fb923c", "#2dd4bf", "#a78bfa"
];

const RADIO_PASTELS = [
  "#b8b8ff", "#ff99c8", "#c7a4ff", "#f896d8",
  "#ffe047", "#7bdcb5", "#ffb385", "#90dbf4"
];

export function isValidDeezerId(id) {
  const s = String(id || "").trim();
  return s.length > 0 && s.length <= 20 && /^[0-9]+$/.test(s);
}

export function extractDeezerNumericId(raw) {
  const s = String(raw || "").trim().replace(/^dz_/, "");
  return isValidDeezerId(s) ? s : "";
}

export function trackRadioKey(track) {
  if (!track) return "";
  const artist = primaryArtistName(track.artist).toLowerCase();
  const title = String(track.title || "").split("(")[0].split("[")[0].trim().toLowerCase();
  return `${artist}::${title}`.replace(/\s+/g, " ").trim();
}

export function dedupeRadioTracks(tracks, excludeIds = [], excludeKeys = [], limit = 12) {
  const seenIds = new Set(Array.from(excludeIds || []).map((x) => String(x || "").trim()).filter(Boolean));
  const seenKeys = new Set(Array.from(excludeKeys || []).map((x) => String(x || "").trim().toLowerCase()).filter(Boolean));
  const out = [];
  for (const t of tracks || []) {
    if (!t || !t.id || !t.title) continue;
    const key = trackRadioKey(t);
    if (seenIds.has(t.id) || (key && seenKeys.has(key))) continue;
    seenIds.add(t.id);
    if (key) seenKeys.add(key);
    out.push(t);
    if (out.length >= limit) break;
  }
  return out;
}

export function primaryArtistName(raw) {
  let primary = String(raw || "");
  for (const sep of [",", "&", "feat.", "ft.", " x "]) {
    const idx = primary.toLowerCase().indexOf(sep);
    if (idx > 0) primary = primary.slice(0, idx);
  }
  return primary.trim();
}

export function isHomeFeedEmpty(feed) {
  if (!feed || typeof feed !== "object") return true;
  return (
    (feed.artists?.length || 0) === 0 &&
    (feed.quickPicks?.length || 0) === 0 &&
    (feed.mixes?.length || 0) === 0 &&
    (feed.stations?.length || 0) === 0 &&
    (feed.trending?.length || 0) === 0
  );
}

export async function resolveArtistNavigationTarget(track, catalogClient) {
  if (!track) return null;
  if (isValidDeezerId(track.artistId)) {
    return { kind: "artist", id: String(track.artistId).trim(), name: track.artist || "Artist" };
  }
  const queryName = primaryArtistName(track.artist) || String(track.artist || "").trim();
  if (queryName && catalogClient && typeof catalogClient.searchArtistByName === "function") {
    try {
      const matched = await catalogClient.searchArtistByName(queryName);
      if (matched && isValidDeezerId(matched.id)) {
        return { kind: "artist", id: String(matched.id), name: matched.name || queryName };
      }
    } catch {}
  }
  return queryName ? { kind: "search", query: queryName } : null;
}

export function extractUserTopArtists({ favoriteArtists = [], history = { recentTracks: [] }, library = { likedTracks: [], playlists: [] }, limit = 8 }) {
  const scores = new Map();
  const bump = (raw, pts) => {
    if (!raw) return;
    let primary = String(raw);
    for (const sep of [",", "&", "feat.", "ft.", " x "]) {
      const idx = primary.toLowerCase().indexOf(sep);
      if (idx > 0) primary = primary.slice(0, idx);
    }
    primary = primary.trim();
    if (primary.length < 2 || primary.toLowerCase() === "unknown artist") return;
    const key = primary.toLowerCase();
    const cur = scores.get(key);
    if (cur) cur.score += pts;
    else scores.set(key, { name: primary, score: pts });
  };

  for (const a of favoriteArtists) bump(a, 8);
  for (const t of history.recentTracks || []) bump(t.artist, 4);
  for (const t of library.likedTracks || []) bump(t.artist, 3);
  for (const pl of library.playlists || []) {
    for (const t of (pl.tracks || []).slice(0, 40)) bump(t.artist, 1);
  }

  return [...scores.values()]
    .sort((a, b) => b.score - a.score)
    .slice(0, limit)
    .map((x) => x.name);
}

export function normalizeDeezerTrack(raw) {
  if (!raw || !raw.id) return null;
  const artistName = raw.artist?.name || "Unknown Artist";
  const albumTitle = raw.album?.title || "";
  const image = raw.album?.cover_big || raw.album?.cover_medium || raw.album?.cover || raw.artist?.picture_big || "";
  return {
    id: `dz_${raw.id}`,
    deezerId: String(raw.id),
    title: raw.title || "Untitled",
    artist: artistName,
    artistId: raw.artist?.id ? String(raw.artist.id) : "",
    album: albumTitle,
    albumId: raw.album?.id ? String(raw.album.id) : "",
    durationMs: (Number(raw.duration) || 0) * 1000,
    image,
    previewUrl: raw.preview || "",
    source: "deezer"
  };
}

export function normalizeDeezerArtist(raw) {
  if (!raw || !raw.id) return null;
  return {
    id: String(raw.id),
    name: raw.name || "Unknown Artist",
    image: raw.picture_big || raw.picture_medium || raw.picture || "",
    fans: Number(raw.nb_fan) || 0
  };
}

export function normalizeDeezerAlbum(raw, fallbackArtist = "") {
  if (!raw || !raw.id) return null;
  return {
    id: String(raw.id),
    title: raw.title || "Album",
    artist: raw.artist?.name || fallbackArtist || "Unknown Artist",
    artistId: raw.artist?.id ? String(raw.artist.id) : "",
    image: raw.cover_big || raw.cover_medium || raw.cover || "",
    year: raw.release_date ? String(raw.release_date).slice(0, 4) : ""
  };
}

let jsonpCounter = 0;

export function deezerJsonp(path, timeoutMs = 9000) {
  return new Promise((resolve, reject) => {
    if (typeof document === "undefined") {
      // Node test fallback via fetch
      fetch(`https://api.deezer.com${path}`)
        .then((r) => r.json())
        .then(resolve)
        .catch(reject);
      return;
    }

    const cbName = `__pp_dz_${Date.now()}_${++jsonpCounter}`;
    const sep = path.includes("?") ? "&" : "?";
    const url = `https://api.deezer.com${path}${sep}output=jsonp&callback=${cbName}`;
    const script = document.createElement("script");
    let settled = false;

    const cleanup = () => {
      if (script.parentNode) script.parentNode.removeChild(script);
      try { delete window[cbName]; } catch { window[cbName] = undefined; }
    };

    const timer = setTimeout(() => {
      if (settled) return;
      settled = true;
      cleanup();
      reject(new Error("Deezer request timed out"));
    }, timeoutMs);

    window[cbName] = (data) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      cleanup();
      if (data && data.error) {
        reject(new Error(data.error.message || "Deezer API error"));
      } else {
        resolve(data);
      }
    };

    script.src = url;
    script.async = true;
    script.onerror = () => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      cleanup();
      reject(new Error("Failed to reach Deezer catalog"));
    };
    document.head.appendChild(script);
  });
}

export class DeezerCatalogClient {
  constructor(fetcher = deezerJsonp) {
    this.fetcher = fetcher;
    this.cache = new Map();
  }

  async _cached(key, ttlMs, fn) {
    const hit = this.cache.get(key);
    if (hit && hit.expiresAt > Date.now()) return hit.value;
    const value = await fn();
    this.cache.set(key, { value, expiresAt: Date.now() + ttlMs });
    if (this.cache.size > 300) {
      const oldest = this.cache.keys().next().value;
      this.cache.delete(oldest);
    }
    return value;
  }

  async searchArtistByName(name) {
    const q = encodeURIComponent(name);
    return this._cached(`artist_name:${name.toLowerCase()}`, 1000 * 60 * 30, async () => {
      const res = await this.fetcher(`/search/artist?q=${q}&limit=3`);
      const list = (res?.data || []).map(normalizeDeezerArtist).filter(Boolean);
      const exact = list.find((a) => a.name.toLowerCase() === name.toLowerCase());
      return exact || list[0] || null;
    });
  }

  async searchAll(query) {
    const clean = String(query || "").trim();
    if (!clean) return { tracks: [], artists: [], albums: [], source: "deezer" };
    const q = encodeURIComponent(clean);
    return this._cached(`search:${clean.toLowerCase()}`, 1000 * 60 * 5, async () => {
      const [tracksRes, artistsRes, albumsRes] = await Promise.all([
        this.fetcher(`/search/track?q=${q}&limit=18`).catch(() => ({ data: [] })),
        this.fetcher(`/search/artist?q=${q}&limit=8`).catch(() => ({ data: [] })),
        this.fetcher(`/search/album?q=${q}&limit=8`).catch(() => ({ data: [] }))
      ]);
      return {
        tracks: (tracksRes?.data || []).map(normalizeDeezerTrack).filter(Boolean),
        artists: (artistsRes?.data || []).map(normalizeDeezerArtist).filter(Boolean),
        albums: (albumsRes?.data || []).map((a) => normalizeDeezerAlbum(a)).filter(Boolean),
        source: "deezer"
      };
    });
  }

  async getArtistProfile(artistId) {
    if (!isValidDeezerId(artistId)) throw new Error("Invalid artist ID");
    return this._cached(`artist:${artistId}`, 1000 * 60 * 15, async () => {
      const [artistRaw, topRaw, albumsRaw, relatedRaw] = await Promise.all([
        this.fetcher(`/artist/${artistId}`),
        this.fetcher(`/artist/${artistId}/top?limit=15`).catch(() => ({ data: [] })),
        this.fetcher(`/artist/${artistId}/albums?limit=12`).catch(() => ({ data: [] })),
        this.fetcher(`/artist/${artistId}/related?limit=10`).catch(() => ({ data: [] }))
      ]);
      const artist = normalizeDeezerArtist(artistRaw);
      const topTracks = (topRaw?.data || []).map(normalizeDeezerTrack).filter(Boolean);
      const albums = (albumsRaw?.data || []).map((a) => normalizeDeezerAlbum(a, artist?.name)).filter(Boolean);
      const related = (relatedRaw?.data || []).map(normalizeDeezerArtist).filter(Boolean);
      return { artist, topTracks, albums, related };
    });
  }

  async getAlbumDetails(albumId) {
    if (!isValidDeezerId(albumId)) throw new Error("Invalid album ID");
    return this._cached(`album:${albumId}`, 1000 * 60 * 20, async () => {
      const raw = await this.fetcher(`/album/${albumId}`);
      const album = normalizeDeezerAlbum(raw);
      const tracks = (raw?.tracks?.data || []).map((t) =>
        normalizeDeezerTrack({
          ...t,
          artist: t.artist || raw.artist,
          album: { id: raw.id, title: raw.title, cover_big: raw.cover_big, cover_medium: raw.cover_medium }
        })
      ).filter(Boolean);
      return { album, tracks };
    });
  }

  async getArtistStation(artistId, kind = "radio") {
    if (!isValidDeezerId(artistId)) throw new Error("Invalid station artist ID");
    return this._cached(`station:${artistId}:${kind}`, 1000 * 60 * 12, async () => {
      const [artistRaw, radioRaw, relatedRaw] = await Promise.all([
        this.fetcher(`/artist/${artistId}`),
        this.fetcher(`/artist/${artistId}/radio?limit=25`).catch(() => ({ data: [] })),
        this.fetcher(`/artist/${artistId}/related?limit=4`).catch(() => ({ data: [] }))
      ]);
      const artist = normalizeDeezerArtist(artistRaw);
      let tracks = (radioRaw?.data || []).map(normalizeDeezerTrack).filter(Boolean);
      if (tracks.length < 6) {
        const topRaw = await this.fetcher(`/artist/${artistId}/top?limit=15`).catch(() => ({ data: [] }));
        const extra = (topRaw?.data || []).map(normalizeDeezerTrack).filter(Boolean);
        const seen = new Set(tracks.map((t) => t.id));
        for (const t of extra) if (!seen.has(t.id)) tracks.push(t);
      }
      const related = (relatedRaw?.data || []).map(normalizeDeezerArtist).filter(Boolean);
      return {
        artist,
        title: kind === "mix" ? `${artist?.name || "Artist"} Mix` : `${artist?.name || "Artist"} Radio`,
        subtitle: related.length
          ? `With ${related.slice(0, 3).map((r) => r.name).join(", ")}`
          : `Inspired by ${artist?.name || "your vibe"}`,
        tracks,
        avatars: [artist?.image, ...related.slice(0, 2).map((r) => r.image)].filter(Boolean)
      };
    });
  }

  async getAutoplayTracks(seedTrack, { excludeIds = [], excludeKeys = [], limit = 12 } = {}) {
    if (!seedTrack) return [];
    const capped = Math.max(1, Math.min(25, Number(limit) || 12));
    const dzTrackId = extractDeezerNumericId(seedTrack.deezerId || seedTrack.id);
    let artistId = isValidDeezerId(seedTrack.artistId) ? String(seedTrack.artistId).trim() : "";

    if (!artistId && seedTrack.artist) {
      const name = primaryArtistName(seedTrack.artist);
      if (name) {
        const matched = await this.searchArtistByName(name).catch(() => null);
        if (matched && isValidDeezerId(matched.id)) artistId = matched.id;
      }
    }

    const reqs = [];
    if (dzTrackId) {
      reqs.push(this.fetcher(`/track/${dzTrackId}/related?limit=20`).catch(() => ({ data: [] })));
    }
    if (artistId) {
      reqs.push(this.fetcher(`/artist/${artistId}/radio?limit=25`).catch(() => ({ data: [] })));
      reqs.push(this.fetcher(`/artist/${artistId}/top?limit=15`).catch(() => ({ data: [] })));
    }
    const responses = await Promise.all(reqs);
    const candidates = [];
    for (const res of responses) {
      for (const raw of res?.data || []) {
        const norm = normalizeDeezerTrack(raw);
        if (norm) candidates.push(norm);
      }
    }

    const allExclIds = [...excludeIds];
    if (seedTrack.id) allExclIds.push(seedTrack.id);
    const allExclKeys = [...excludeKeys];
    const seedKey = trackRadioKey(seedTrack);
    if (seedKey) allExclKeys.push(seedKey);

    return dedupeRadioTracks(candidates, allExclIds, allExclKeys, capped);
  }

  async buildHomeFeed({ favoriteArtists = [], history = { recentTracks: [] }, library = { likedTracks: [], playlists: [] } }) {
    const topUser = extractUserTopArtists({ favoriteArtists, history, library, limit: 4 });
    const seedNames = [
      ...topUser,
      ...ARAB_SEED_ARTISTS.slice(0, 6),
      ...GLOBAL_SEED_ARTISTS.slice(0, 4)
    ];
    const uniqueNames = [];
    const seen = new Set();
    for (const n of seedNames) {
      const k = n.toLowerCase();
      if (!seen.has(k)) {
        seen.add(k);
        uniqueNames.push(n);
      }
      if (uniqueNames.length >= 10) break;
    }

    const [chartRes, resolvedArtists] = await Promise.all([
      this.fetcher("/chart/0/tracks?limit=16").catch(() => ({ data: [] })),
      Promise.all(uniqueNames.map((n) => this.searchArtistByName(n).catch(() => null)))
    ]);

    const artists = resolvedArtists.filter(Boolean);
    const arabSet = new Set(ARAB_SEED_ARTISTS.map((x) => x.toLowerCase()));
    const globalSet = new Set(GLOBAL_SEED_ARTISTS.map((x) => x.toLowerCase()));

    const regionOf = (name) => {
      const low = String(name || "").toLowerCase();
      if (arabSet.has(low)) return "arab";
      if (globalSet.has(low)) return "global";
      return "all";
    };

    // Fetch top tracks for first 6 artists to power Quick Picks & Showcase
    const topBundles = await Promise.all(
      artists.slice(0, 6).map(async (artist) => {
        const top = await this.fetcher(`/artist/${artist.id}/top?limit=5`).catch(() => ({ data: [] }));
        return {
          artist,
          tracks: (top?.data || []).map(normalizeDeezerTrack).filter(Boolean)
        };
      })
    );

    const quickPicks = [];
    const pickSeen = new Set();
    for (const b of topBundles) {
      for (const t of b.tracks.slice(0, 2)) {
        if (!pickSeen.has(t.id)) {
          pickSeen.add(t.id);
          quickPicks.push({ ...t, region: regionOf(b.artist.name) });
        }
      }
    }

    const mixes = artists.slice(0, 8).map((a, idx) => ({
      id: `mix_${a.id}`,
      artistId: a.id,
      title: `${a.name} Mix`,
      subtitle: idx < topUser.length ? "Based on your listening" : "Essential hits & deep cuts",
      image: a.image,
      accent: MIX_ACCENTS[idx % MIX_ACCENTS.length],
      region: regionOf(a.name)
    }));

    const stations = artists.slice(0, 8).map((a, idx) => {
      const partner1 = artists[(idx + 1) % artists.length];
      const partner2 = artists[(idx + 2) % artists.length];
      return {
        id: `radio_${a.id}`,
        artistId: a.id,
        title: `${a.name} Radio`,
        subtitle: `With ${partner1?.name || "top hits"}, ${partner2?.name || "more"}`,
        avatars: [a.image, partner1?.image, partner2?.image].filter(Boolean),
        pastel: RADIO_PASTELS[idx % RADIO_PASTELS.length],
        region: regionOf(a.name)
      };
    });

    const trending = (chartRes?.data || []).map(normalizeDeezerTrack).filter(Boolean);

    return {
      artists: artists.map((a) => ({ ...a, region: regionOf(a.name) })),
      quickPicks: quickPicks.slice(0, 12),
      mixes,
      stations,
      trending: trending.slice(0, 15)
    };
  }
}
