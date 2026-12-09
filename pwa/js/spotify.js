export function parseSpotifyUrl(raw) {
  const input = String(raw || "").trim();
  if (!input) return null;

  const uriMatch = input.match(/^spotify:(track|playlist|album):([A-Za-z0-9]{10,32})$/i);
  if (uriMatch) {
    return { kind: uriMatch[1].toLowerCase(), id: uriMatch[2] };
  }

  const urlMatch = input.match(
    /open\.spotify\.com\/(?:intl-[a-z-]+\/)?(?:embed\/)?(track|playlist|album)\/([A-Za-z0-9]{10,32})/i
  );
  if (urlMatch) {
    return { kind: urlMatch[1].toLowerCase(), id: urlMatch[2] };
  }
  return null;
}

export function extractBulkTrackIds(rawText, maxCount = 100) {
  const input = String(rawText || "");
  const regex = /(?:open\.spotify\.com\/(?:intl-[a-z-]+\/)?(?:embed\/)?track\/|spotify:track:)([A-Za-z0-9]{10,32})/gi;
  const seen = new Set();
  const ids = [];
  let match;
  while ((match = regex.exec(input)) !== null) {
    const id = match[1];
    if (!seen.has(id)) {
      seen.add(id);
      ids.push(id);
      if (ids.length >= maxCount) break;
    }
  }
  return ids;
}

export function parseCsvRows(rawContent) {
  const text = String(rawContent || "").replace(/^\uFEFF/, "");
  const rows = [];
  let row = [];
  let field = "";
  let inQuotes = false;

  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQuotes) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          field += '"';
          i++;
        } else {
          inQuotes = false;
        }
      } else {
        field += ch;
      }
    } else if (ch === '"') {
      inQuotes = true;
    } else if (ch === ",") {
      row.push(field);
      field = "";
    } else if (ch === "\r" || ch === "\n") {
      if (ch === "\r" && text[i + 1] === "\n") i++;
      row.push(field);
      if (row.some((cell) => cell.trim() !== "")) rows.push(row);
      row = [];
      field = "";
    } else {
      field += ch;
    }
  }
  if (field.length > 0 || row.length > 0) {
    row.push(field);
    if (row.some((cell) => cell.trim() !== "")) rows.push(row);
  }
  return rows;
}

export function importExportifyCsv(fileName, rawContent) {
  const rows = parseCsvRows(rawContent);
  if (rows.length < 2) throw new Error("CSV file has no tracks");

  const header = rows[0].map((h) => h.trim().toLowerCase());
  const col = (candidates) => header.findIndex((h) => candidates.some((c) => h === c || h.includes(c)));

  const idxTitle = col(["track name", "title", "song"]);
  const idxArtist = col(["artist name(s)", "artist name", "artist"]);
  const idxAlbum = col(["album name", "album"]);
  const idxDuration = col(["duration (ms)", "duration_ms", "duration"]);
  const idxUri = col(["track uri", "spotify id", "uri", "id"]);

  if (idxTitle < 0) throw new Error("Could not find 'Track Name' column in CSV");

  const tracks = [];
  for (let i = 1; i < rows.length; i++) {
    const r = rows[i];
    const title = (r[idxTitle] || "").trim();
    if (!title) continue;
    const artist = (idxArtist >= 0 ? r[idxArtist] || "" : "")
      .replace(/;/g, ", ")
      .replace(/\s+/g, " ")
      .trim() || "Unknown Artist";
    const album = idxAlbum >= 0 ? (r[idxAlbum] || "").trim() : "";
    const durationMs = idxDuration >= 0 ? parseInt(r[idxDuration], 10) || 0 : 0;
    const rawUri = idxUri >= 0 ? (r[idxUri] || "").trim() : "";
    const parsed = parseSpotifyUrl(rawUri);
    const id = parsed ? `sp_${parsed.id}` : `csv_${i}_${title.toLowerCase().replace(/[^a-z0-9]/g, "").slice(0, 14)}`;

    tracks.push({
      id,
      title,
      artist,
      album,
      durationMs,
      image: "",
      previewUrl: "",
      source: "spotify-csv"
    });
  }

  if (tracks.length === 0) throw new Error("No valid tracks found in CSV");

  const cleanName = String(fileName || "Spotify Import")
    .replace(/\.csv$/i, "")
    .replace(/[_-]+/g, " ")
    .trim() || "Spotify Import";

  return {
    id: `pl_csv_${Date.now()}`,
    name: cleanName,
    origin: "spotify-csv",
    image: "",
    tracks,
    createdAt: Date.now()
  };
}

export function importSpotifyGdprJson(fileName, rawJson) {
  let data;
  try {
    data = JSON.parse(String(rawJson || "").replace(/^\uFEFF/, ""));
  } catch {
    throw new Error("Invalid JSON file");
  }

  const playlists = [];

  if (Array.isArray(data?.playlists)) {
    for (const pl of data.playlists) {
      const tracks = [];
      for (const item of pl.items || []) {
        const tr = item?.track || item;
        const title = String(tr?.trackName || tr?.track || tr?.name || "").trim();
        if (!title) continue;
        const artist = String(tr?.artistName || tr?.artist || "Unknown Artist").trim();
        const album = String(tr?.albumName || tr?.album || "").trim();
        const parsed = parseSpotifyUrl(tr?.trackUri || tr?.uri || "");
        tracks.push({
          id: parsed ? `sp_${parsed.id}` : `gdpr_${tracks.length}_${title.slice(0, 12)}`,
          title,
          artist,
          album,
          durationMs: 0,
          image: "",
          previewUrl: "",
          source: "spotify-json"
        });
      }
      if (tracks.length > 0) {
        playlists.push({
          id: `pl_gdpr_${playlists.length}_${Date.now()}`,
          name: String(pl.name || "Spotify Playlist").trim(),
          origin: "spotify-json",
          image: "",
          tracks,
          createdAt: Date.now()
        });
      }
    }
  }

  if (Array.isArray(data?.tracks) && data.tracks.length > 0) {
    const tracks = [];
    for (const tr of data.tracks) {
      const title = String(tr?.track || tr?.trackName || tr?.name || "").trim();
      if (!title) continue;
      const artist = String(tr?.artist || tr?.artistName || "Unknown Artist").trim();
      const album = String(tr?.album || tr?.albumName || "").trim();
      const parsed = parseSpotifyUrl(tr?.uri || tr?.trackUri || "");
      tracks.push({
        id: parsed ? `sp_${parsed.id}` : `gdpr_lib_${tracks.length}_${title.slice(0, 12)}`,
        title,
        artist,
        album,
        durationMs: 0,
        image: "",
        previewUrl: "",
        source: "spotify-json"
      });
    }
    if (tracks.length > 0) {
      playlists.push({
        id: `pl_gdpr_lib_${Date.now()}`,
        name: String(fileName || "Spotify Library").replace(/\.json$/i, "") || "Spotify Library",
        origin: "spotify-json",
        image: "",
        tracks,
        createdAt: Date.now()
      });
    }
  }

  if (playlists.length === 0) {
    throw new Error("No playlists or tracks found in Spotify JSON (use Playlist1.json or YourLibrary.json)");
  }
  return playlists;
}

export async function importBulkSpotifyTrackLinks(rawText, catalogClient, playlistName = "Spotify Links") {
  const ids = extractBulkTrackIds(rawText, 60);
  if (ids.length === 0) {
    throw new Error("Paste one or more Spotify track URLs (open.spotify.com/track/...)");
  }

  const tracks = [];
  for (const id of ids) {
    try {
      const oembedRes = await fetch(
        `https://open.spotify.com/oembed?url=${encodeURIComponent(`https://open.spotify.com/track/${id}`)}`
      );
      if (!oembedRes.ok) continue;
      const meta = await oembedRes.json();
      const title = String(meta?.title || "").trim();
      if (!title) continue;
      let track = {
        id: `sp_${id}`,
        title,
        artist: "Spotify Track",
        album: "",
        durationMs: 0,
        image: meta?.thumbnail_url || "",
        previewUrl: "",
        source: "spotify-oembed"
      };
      // Enrich artist & duration from Deezer JSONP
      if (catalogClient) {
        try {
          const found = await catalogClient.searchAll(title);
          const best = found.tracks[0];
          if (best) {
            track = {
              ...best,
              id: `sp_${id}`,
              image: best.image || track.image
            };
          }
        } catch {}
      }
      tracks.push(track);
    } catch {}
  }

  if (tracks.length === 0) {
    throw new Error("Could not resolve those Spotify links. Try Exportify .csv for full playlists.");
  }

  return {
    id: `pl_sp_links_${Date.now()}`,
    name: String(playlistName || "").trim() || `Spotify Mix (${tracks.length})`,
    origin: "spotify-links",
    image: tracks.find((t) => t.image)?.image || "",
    tracks,
    createdAt: Date.now()
  };
}
