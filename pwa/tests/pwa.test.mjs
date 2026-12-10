import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { PulseStore, EQ_PRESETS, sanitizeEqBands, sanitizeEqPreset } from "../js/store.js";
import { parseLrc, findActiveLyricIndex } from "../js/lyrics.js";
import {
  normalizeSponsorSegments,
  findActiveSkipSegment,
  SponsorBlockClient
} from "../js/sponsorblock.js";
import {
  upsertListeningEvent,
  computeListeningStats,
  formatListeningDuration,
  formatPeakHour
} from "../js/stats.js";
import {
  PULSE_THEMES,
  LIVE_THEMES,
  STATIC_THEMES,
  getThemeById,
  generateHeartbeatWaveform
} from "../js/themes.js";
import {
  isValidDeezerId,
  extractDeezerNumericId,
  dedupeRadioTracks,
  isHomeFeedEmpty,
  resolveArtistNavigationTarget,
  extractUserTopArtists,
  normalizeDeezerTrack,
  DeezerCatalogClient
} from "../js/deezer.js";
import {
  parseSpotifyUrl,
  extractBulkTrackIds,
  importExportifyCsv,
  importSpotifyGdprJson
} from "../js/spotify.js";
import {
  makeLookupKey,
  extractVideoId,
  parseStreamExpiryMs,
  scoreCandidate,
  reconcileAudioDuration,
  createTimeoutSignal,
  PlaybackController
} from "../js/audio.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pwaRoot = path.resolve(__dirname, "..");

function makeMemoryStorage() {
  const map = new Map();
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
    removeItem: (k) => map.delete(k)
  };
}

test("manifest.webmanifest is valid JSON and references existing icons", () => {
  const manifestPath = path.join(pwaRoot, "manifest.webmanifest");
  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  assert.equal(manifest.display, "standalone");
  assert.equal(manifest.start_url, "./");
  assert.ok(Array.isArray(manifest.icons) && manifest.icons.length >= 2);
  for (const icon of manifest.icons) {
    const resolved = path.join(pwaRoot, icon.src.replace(/^\.\//, ""));
    assert.ok(fs.existsSync(resolved), `Missing icon: ${resolved}`);
  }
  assert.ok(fs.existsSync(path.join(pwaRoot, "icons/apple-touch-icon-180.png")));
});

test("PulseStore persists likes, playlists, history, and TTL audio cache", () => {
  const storage = makeMemoryStorage();
  const store = new PulseStore(storage);
  const track = { id: "dz_101", title: "Tamally Maak", artist: "Amr Diab", durationMs: 268000 };

  assert.equal(store.toggleLike(track), true);
  assert.equal(store.isLiked("dz_101"), true);
  store.recordPlay(track);
  assert.equal(store.history.recentTracks.length, 1);

  const pl = store.createPlaylist("Night Drive", [track]);
  assert.equal(pl.tracks.length, 1);
  assert.equal(store.library.playlists.length, 1);

  store.setMappedVideoId("amr diab::tamally maak", "EgmXTmj62ic");
  store.setCachedStream("EgmXTmj62ic", { url: "https://example.com/a.m4a", expiresAtMs: Date.now() + 60_000 });
  assert.equal(store.getMappedVideoId("amr diab::tamally maak"), "EgmXTmj62ic");
  assert.equal(store.cacheStats().mappedVideos, 1);
  assert.equal(store.cacheStats().liveStreams, 1);

  // Reload from same storage verifies persistence
  const reloaded = new PulseStore(storage);
  assert.equal(reloaded.isLiked("dz_101"), true);
  assert.equal(reloaded.library.playlists[0].name, "Night Drive");

  // Add second track to existing playlist, verify dedupe & remove
  const track2 = { id: "dz_202", title: "Starboy", artist: "The Weeknd", durationMs: 230000 };
  const found = reloaded.findPlaylistByName("  night drive ");
  assert.ok(found);
  assert.equal(reloaded.addTrackToPlaylist(found.id, track2), true);
  assert.equal(reloaded.addTrackToPlaylist(found.id, track2), false);
  assert.equal(reloaded.library.playlists[0].tracks.length, 2);

  const reloaded2 = new PulseStore(storage);
  assert.equal(reloaded2.library.playlists[0].tracks.length, 2);
  assert.equal(reloaded2.library.playlists[0].tracks[0].id, "dz_202");

  reloaded2.removeTrackFromPlaylist(found.id, "dz_202");
  assert.equal(reloaded2.library.playlists[0].tracks.length, 1);
});

test("Search renders results in #search-results-root without remounting #search-input", () => {
  const appSrc = fs.readFileSync(path.join(pwaRoot, "js/app.js"), "utf8");
  assert.ok(appSrc.includes('id="search-results-root"'));
  assert.ok(appSrc.includes("updateSearchResultsOnly()"));
  assert.ok(appSrc.includes("refreshLibraryViewsIfActive()"));
});

test("Theme registry has 11 live + 6 static unique themes and deterministic waveform", () => {
  assert.equal(LIVE_THEMES.length, 11);
  assert.equal(STATIC_THEMES.length, 6);
  assert.equal(PULSE_THEMES.length, 17);
  assert.equal(new Set(PULSE_THEMES.map((t) => t.id)).size, 17);
  assert.equal(getThemeById("nonexistent").id, "cosmic-drift");
  for (const id of ["velvet-synthwave", "emerald-matrix", "crimson-eclipse", "glacial-prism", "golden-mirage"]) {
    const theme = getThemeById(id);
    assert.equal(theme.id, id);
    assert.equal(theme.isLive, true);
  }

  const w1 = generateHeartbeatWaveform("dz_12345", 72);
  const w2 = generateHeartbeatWaveform("dz_12345", 72);
  const w3 = generateHeartbeatWaveform("dz_99999", 72);
  assert.equal(w1.length, 72);
  assert.deepEqual(w1, w2);
  assert.notDeepEqual(w1, w3);
  assert.ok(w1.every((v) => v >= 0.16 && v <= 1.0));
});

test("SpotifyImporter parses URLs, bulk links, Exportify CSV, and GDPR JSON", () => {
  assert.deepEqual(
    parseSpotifyUrl("https://open.spotify.com/intl-ar/playlist/37i9dQZF1DXcBWIGoYBM5M?si=1"),
    { kind: "playlist", id: "37i9dQZF1DXcBWIGoYBM5M" }
  );
  assert.deepEqual(
    parseSpotifyUrl("spotify:track:0VjIjW4GlUZAMYd2vXMi3b"),
    { kind: "track", id: "0VjIjW4GlUZAMYd2vXMi3b" }
  );
  assert.equal(parseSpotifyUrl("https://example.com/foo"), null);

  const ids = extractBulkTrackIds(
    "https://open.spotify.com/track/0VjIjW4GlUZAMYd2vXMi3b\n" +
    "spotify:track:7MXVkk9YMctZqd1Srtv4MB\n" +
    "https://open.spotify.com/embed/track/0VjIjW4GlUZAMYd2vXMi3b"
  );
  assert.deepEqual(ids, ["0VjIjW4GlUZAMYd2vXMi3b", "7MXVkk9YMctZqd1Srtv4MB"]);

  const csv =
    '\uFEFFTrack Name,Artist Name(s),Album Name,Duration (ms),Track URI\r\n' +
    '"Blinding Lights, Live","The Weeknd; Metro Boomin","After Hours",200040,spotify:track:0VjIjW4GlUZAMYd2vXMi3b\r\n' +
    '"Sabra","AL SHAMI","Single",210000,spotify:track:1234567890abcd\r\n';
  const pl = importExportifyCsv("My_Mix.csv", csv);
  assert.equal(pl.name, "My Mix");
  assert.equal(pl.tracks.length, 2);
  assert.equal(pl.tracks[0].title, "Blinding Lights, Live");
  assert.equal(pl.tracks[0].artist, "The Weeknd, Metro Boomin");
  assert.equal(pl.tracks[0].durationMs, 200040);

  const gdpr = importSpotifyGdprJson(
    "Playlist1.json",
    JSON.stringify({
      playlists: [
        { name: "Late Night", items: [{ track: { trackName: "Starboy", artistName: "The Weeknd", albumName: "Starboy" } }] }
      ],
      tracks: [{ track: "Tamally Maak", artist: "Amr Diab", album: "Tamally Maak" }]
    })
  );
  assert.equal(gdpr.length, 2);
  assert.equal(gdpr[0].name, "Late Night");
  assert.equal(gdpr[1].tracks[0].artist, "Amr Diab");
});

test("Audio resolver helpers extract IDs, score candidates accurately, and parse expiry", () => {
  assert.equal(extractVideoId("EgmXTmj62ic"), "EgmXTmj62ic");
  assert.equal(extractVideoId("https://youtu.be/EgmXTmj62ic?t=5"), "EgmXTmj62ic");
  assert.equal(extractVideoId("https://www.youtube.com/watch?v=34Na4j8AVgA&list=RD"), "34Na4j8AVgA");
  assert.equal(makeLookupKey("The Weeknd, Daft Punk", "Starboy (Official Video)"), "the weeknd::starboy");

  const good = scoreCandidate({
    candidateTitle: "The Weeknd - Blinding Lights (Official Audio)",
    candidateUploader: "The Weeknd - Topic",
    candidateDurationSec: 200,
    targetArtist: "The Weeknd",
    targetTitle: "Blinding Lights",
    targetDurationMs: 200_000
  });
  const bad = scoreCandidate({
    candidateTitle: "Blinding Lights Karaoke Slowed #shorts",
    candidateUploader: "Random Channel",
    candidateDurationSec: 28,
    targetArtist: "The Weeknd",
    targetTitle: "Blinding Lights",
    targetDurationMs: 200_000
  });
  assert.ok(good > bad + 60, `Expected good (${good}) > bad + 60 (${bad + 60})`);

  const expireSec = 1700010000;
  const parsed = parseStreamExpiryMs(`https://rr1.googlevideo.com/videoplayback?itag=140&expire=${expireSec}`, 1700000000000);
  assert.equal(parsed, expireSec * 1000 - 5 * 60 * 1000);
});

test("DeezerCatalogClient validates IDs, ranks top artists, and builds HomeFeed", async () => {
  assert.equal(isValidDeezerId("4050205"), true);
  assert.equal(isValidDeezerId("abc"), false);

  const ranked = extractUserTopArtists({
    favoriteArtists: ["Siilawy"],
    history: { recentTracks: [{ artist: "AL SHAMI feat. X" }, { artist: "AL SHAMI" }] },
    library: { likedTracks: [{ artist: "Amr Diab" }], playlists: [] }
  });
  assert.deepEqual(ranked.slice(0, 3), ["Siilawy", "AL SHAMI", "Amr Diab"]);

  const norm = normalizeDeezerTrack({
    id: 123,
    title: "Starboy",
    duration: 230,
    artist: { id: 4050205, name: "The Weeknd" },
    album: { id: 99, title: "Starboy", cover_big: "https://img/cover.jpg" },
    preview: "https://preview.mp3"
  });
  assert.equal(norm.id, "dz_123");
  assert.equal(norm.durationMs, 230000);

  const mockFetcher = async (p) => {
    if (p.startsWith("/chart/")) return { data: [{ id: 1, title: "Hit 1", duration: 180, artist: { id: 10, name: "The Weeknd" }, album: { id: 20, title: "A" } }] };
    if (p.startsWith("/search/artist")) return { data: [{ id: 10, name: "Amr Diab", picture_big: "https://img/a.jpg", nb_fan: 5000 }] };
    if (p.includes("/top")) return { data: [{ id: 2, title: "Tamally Maak", duration: 240, artist: { id: 10, name: "Amr Diab" }, album: { id: 21, title: "TM" } }] };
    return { data: [] };
  };
  const client = new DeezerCatalogClient(mockFetcher);
  const feed = await client.buildHomeFeed({ favoriteArtists: ["Amr Diab"] });
  assert.ok(feed.artists.length > 0);
  assert.ok(feed.quickPicks.length > 0);
  assert.ok(feed.mixes.length > 0);
  assert.ok(feed.stations.length > 0);
  assert.ok(feed.trending.length > 0);
});

function makeMockAudio() {
  const listeners = new Map();
  return {
    src: "",
    currentTime: 0,
    duration: 200,
    preload: "",
    playsInline: false,
    playCalls: [],
    setAttribute() {},
    addEventListener(name, fn) {
      if (!listeners.has(name)) listeners.set(name, []);
      listeners.get(name).push(fn);
    },
    dispatch(name) {
      for (const fn of listeners.get(name) || []) fn();
    },
    pause() {},
    play() {
      this.playCalls.push(this.src);
      return Promise.resolve();
    }
  };
}

test("PlaybackController ignores silent WAV unlock playing and ended events while resolving track 0", async () => {
  const store = new PulseStore(makeMemoryStorage());
  const mockAudio = makeMockAudio();
  let finishResolve;
  const resolver = {
    prefetchTracks() {},
    resolveTrack() {
      return new Promise((resolve) => {
        finishResolve = resolve;
      });
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  const track0 = { id: "dz_1", title: "Track Zero", artist: "Artist A", durationMs: 180000 };
  const track1 = { id: "dz_2", title: "Track One", artist: "Artist B", durationMs: 200000 };

  const playPromise = controller.playTrack(track0, [track0, track1]);
  mockAudio.dispatch("playing");
  mockAudio.dispatch("ended");

  assert.equal(controller.state.currentIndex, 0);
  assert.equal(controller.state.currentTrack.id, "dz_1");
  assert.equal(controller.state.isLoading, true);

  finishResolve({ mode: "audio", videoId: "abc12345678", url: "https://example.com/t0.m4a", bitrateKbps: 128, durationSec: 180 });
  await playPromise;

  mockAudio.dispatch("playing");
  assert.equal(controller.state.isPlaying, true);
  assert.equal(controller.state.isLoading, false);
  assert.equal(controller.state.currentIndex, 0);
  controller._stopBeatLoop();
});

test("PlaybackController evicts broken cached stream URL on audio error and falls back to preview", async () => {
  const store = new PulseStore(makeMemoryStorage());
  store.setCachedStream("vid12345678", { url: "https://expired.example/a.m4a", expiresAtMs: Date.now() + 60_000 });
  const mockAudio = makeMockAudio();
  const resolver = {
    prefetchTracks() {},
    async resolveTrack() {
      return { mode: "audio", videoId: "vid12345678", url: "https://expired.example/a.m4a", bitrateKbps: 128, durationSec: 180 };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  controller._playViaYouTubeIframe = () => Promise.reject(new Error("no iframe in test"));

  const track = { id: "dz_9", title: "Broken Stream", artist: "Artist", durationMs: 180000, previewUrl: "https://preview.example/p.mp3" };
  await controller.playTrack(track, [track]);
  assert.ok(store.getCachedStream("vid12345678"));

  mockAudio.dispatch("error");
  await new Promise((r) => setTimeout(r, 10));

  assert.equal(store.getCachedStream("vid12345678"), null);
  assert.equal(controller.activeMode, "preview");
  assert.equal(mockAudio.src, "https://preview.example/p.mp3");
});

test("createTimeoutSignal returns an AbortSignal and sw.js only falls back to index.html for navigations", () => {
  const sig = createTimeoutSignal(2500);
  assert.ok(sig && typeof sig.aborted === "boolean");

  const swSrc = fs.readFileSync(path.join(pwaRoot, "sw.js"), "utf8");
  assert.ok(swSrc.includes('req.mode === "navigate"'));
  assert.ok(swSrc.includes("status: 503"));
});

test("isHomeFeedEmpty detects offline empty feed and PulseStore tags history vs library notifications", async () => {
  const offlineClient = new DeezerCatalogClient(async () => {
    throw new Error("offline");
  });
  const emptyFeed = await offlineClient.buildHomeFeed({});
  assert.equal(isHomeFeedEmpty(emptyFeed), true);
  assert.equal(isHomeFeedEmpty({ artists: [{ id: "1" }], quickPicks: [], mixes: [], stations: [], trending: [] }), false);

  const store = new PulseStore(makeMemoryStorage());
  const events = [];
  store.subscribe((_, changeType) => events.push(changeType));
  const track = { id: "dz_500", title: "Song", artist: "Artist" };
  store.recordPlay(track);
  store.toggleLike(track);
  store.updateSettings({ motionEnabled: false });
  store.clearAudioCache();
  assert.deepEqual(events, ["history", "library", "settings", "cache"]);
});

test("resolveArtistNavigationTarget resolves non-numeric artistId via name lookup and falls back to search", async () => {
  const direct = await resolveArtistNavigationTarget(
    { artistId: "4050205", artist: "The Weeknd" },
    { searchArtistByName: async () => { throw new Error("should not call"); } }
  );
  assert.deepEqual(direct, { kind: "artist", id: "4050205", name: "The Weeknd" });

  const lookedUp = await resolveArtistNavigationTarget(
    { artistId: "spotify_artist_abc", artist: "Amr Diab feat. Guest" },
    {
      searchArtistByName: async (name) => {
        assert.equal(name, "Amr Diab");
        return { id: "2792", name: "Amr Diab" };
      }
    }
  );
  assert.deepEqual(lookedUp, { kind: "artist", id: "2792", name: "Amr Diab" });

  const searchFallback = await resolveArtistNavigationTarget(
    { artistId: "yt_channel_xyz", artist: "Indie Artist" },
    { searchArtistByName: async () => null }
  );
  assert.deepEqual(searchFallback, { kind: "search", query: "Indie Artist" });
});

test("parseLrc parses multi-timestamp LRC lines and findActiveLyricIndex tracks playback", () => {
  const lines = parseLrc("[ar:Test]\n[00:10.5]Line A\n[00:02.10][00:20.250]Chorus\n[invalid]skip");
  assert.deepEqual(lines, [
    { timeMs: 2100, text: "Chorus" },
    { timeMs: 10500, text: "Line A" },
    { timeMs: 20250, text: "Chorus" }
  ]);
  assert.equal(findActiveLyricIndex(lines, 1000), -1);
  assert.equal(findActiveLyricIndex(lines, 2000), 0);
  assert.equal(findActiveLyricIndex(lines, 15000), 1);
  assert.equal(findActiveLyricIndex(lines, 25000), 2);
});

test("PulseStore persists sanitized 10-band EQ settings and PlaybackController handles sleep timer modes", async () => {
  const storage = makeMemoryStorage();
  const store = new PulseStore(storage);
  assert.equal(sanitizeEqPreset("BASS-BOOST"), "bass-boost");
  assert.equal(sanitizeEqPreset("unknown"), "flat");
  assert.deepEqual(sanitizeEqBands([20, -20, Number.NaN, 3.25]), [12, -12, 0, 3.3, 0, 0, 0, 0, 0, 0]);

  store.updateSettings({ eqEnabled: true, eqPreset: "bass-boost", eqBands: EQ_PRESETS["bass-boost"] });
  const reloaded = new PulseStore(storage);
  assert.equal(reloaded.settings.eqEnabled, true);
  assert.equal(reloaded.settings.eqPreset, "bass-boost");
  assert.equal(reloaded.settings.eqBands.length, 10);

  let pausedCount = 0;
  const mockAudio = makeMockAudio();
  mockAudio.volume = 1;
  mockAudio.pause = () => { pausedCount++; };
  const resolver = {
    prefetchTracks() {},
    async resolveTrack(t) {
      return { mode: "audio", videoId: "vid12345678", url: `https://example.com/${t.id}.m4a`, bitrateKbps: 128, durationSec: 180 };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  const t1 = { id: "dz_1", title: "First", artist: "Artist", durationMs: 180000 };
  const t2 = { id: "dz_2", title: "Second", artist: "Artist", durationMs: 180000 };
  await controller.playTrack(t1, [t1, t2]);

  let endedReason = "";
  controller.setSleepTimer("end-of-track", 0, (reason) => { endedReason = reason; });
  assert.equal(controller.state.sleepTimerMode, "end-of-track");
  mockAudio.dispatch("ended");
  assert.equal(endedReason, "end-of-track");
  assert.equal(controller.state.sleepTimerMode, "off");
  assert.equal(controller.state.currentIndex, 0);
  assert.ok(pausedCount >= 1);

  let timedReason = "";
  const t0 = 1_700_000_000_000;
  controller.setSleepTimer("timed", 1, (reason) => { timedReason = reason; }, t0);
  assert.equal(controller.state.sleepTimerMode, "timed");
  controller.tickSleepTimer(t0 + 57_500);
  assert.ok(mockAudio.volume < 0.6 && mockAudio.volume > 0.3);
  const fired = controller.tickSleepTimer(t0 + 60_500);
  assert.equal(fired, true);
  assert.equal(timedReason, "timed");
  assert.equal(controller.state.sleepTimerMode, "off");
  assert.equal(mockAudio.volume, 1);
  controller.clearSleepTimer();
});

test("PulseStore exportBackupBundle and importBackupBundle handle merge, replace, and schema validation", () => {
  const s1 = new PulseStore(makeMemoryStorage());
  s1.toggleLike({ id: "dz_10", title: "Track A", artist: "Artist A", durationMs: 200000 });
  s1.createPlaylist("Roadtrip", [{ id: "dz_10", title: "Track A", artist: "Artist A" }]);
  s1.updateSettings({ themeId: "cyber-rain", eqEnabled: true, eqPreset: "vocal", eqBands: EQ_PRESETS.vocal });

  const exported = s1.exportBackupBundle();
  assert.equal(exported.schemaVersion, 1);
  assert.equal(exported.library.likedTracks.length, 1);
  assert.equal(exported.library.playlists.length, 1);
  assert.equal(exported.settings.theme, "cyber-rain");

  const s2 = new PulseStore(makeMemoryStorage());
  s2.toggleLike({ id: "dz_20", title: "Track B", artist: "Artist B", durationMs: 180000 });
  const merged = s2.importBackupBundle(exported, "merge");
  assert.equal(merged.likedTracks, 2);
  assert.equal(merged.playlists, 1);
  assert.equal(s2.settings.themeId, "cyber-rain");
  assert.equal(s2.settings.eqPreset, "vocal");

  const mergedAgain = s2.importBackupBundle(exported, "merge");
  assert.equal(mergedAgain.likedTracks, 2);

  const replaced = s2.importBackupBundle(exported, "replace");
  assert.equal(replaced.likedTracks, 1);
  assert.equal(s2.library.likedTracks[0].id, "dz_10");

  assert.throws(() => s2.importBackupBundle({ schemaVersion: 2, library: {} }, "merge"));
});

test("PlaybackController keeps loaded audio URL on unlockAudioOnGesture, reconciles stuck loading, and syncs finite duration", async () => {
  const store = new PulseStore(makeMemoryStorage());
  const mockAudio = makeMockAudio();
  mockAudio.paused = true;
  mockAudio.readyState = 4;
  mockAudio.duration = Number.POSITIVE_INFINITY;
  mockAudio.play = () => {
    mockAudio.paused = false;
    mockAudio.playCalls.push(mockAudio.src);
    return Promise.resolve();
  };
  mockAudio.pause = () => {
    mockAudio.paused = true;
  };
  const resolver = {
    prefetchTracks() {},
    async resolveTrack() {
      return { mode: "audio", videoId: "vid99999999", url: "https://example.com/full.m4a", bitrateKbps: 128, durationSec: 215 };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  const track = { id: "dz_77", title: "Safari Fix", artist: "Artist", durationMs: 215000 };

  await controller.playTrack(track, [track]);
  assert.equal(mockAudio.src, "https://example.com/full.m4a");
  assert.equal(controller.state.isPlaying, true);
  assert.equal(controller.state.isLoading, false);
  assert.equal(controller.state.durationSec, 215);

  controller.audioUnlocked = false;
  controller.unlockAudioOnGesture();
  assert.equal(mockAudio.src, "https://example.com/full.m4a");

  mockAudio.dispatch("waiting");
  assert.equal(controller.state.isLoading, true);
  mockAudio.currentTime = 42.5;
  mockAudio.duration = 214.2;
  mockAudio.dispatch("timeupdate");
  assert.equal(controller.state.isLoading, false);
  assert.equal(controller.state.isPlaying, true);
  assert.equal(controller.state.positionSec, 42.5);
  assert.equal(controller.state.durationSec, 214.2);

  controller.pause();
  assert.equal(controller.state.isPlaying, false);
  assert.equal(controller.state.isLoading, false);

  controller.resume();
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(controller.state.isPlaying, true);
  assert.equal(controller.state.isLoading, false);
  controller.pause();
});

test("Safari PWA caches play button DOM state, syncs lyrics from positionSec, and exposes playlist add controls", () => {
  const appSrc = fs.readFileSync(path.join(pwaRoot, "js/app.js"), "utf8");
  const htmlSrc = fs.readFileSync(path.join(pwaRoot, "index.html"), "utf8");
  assert.ok(appSrc.includes("state.lastPlayBtnState"));
  assert.ok(appSrc.includes("ps.positionSec"));
  assert.ok(!appSrc.includes("ps.currentTimeSec"));
  assert.ok(appSrc.includes("openAddSongsToPlaylistSheet"));
  assert.ok(appSrc.includes("data-pl-add-songs"));
  assert.ok(htmlSrc.includes('id="btn-mini-add-pl"'));
  assert.ok(htmlSrc.includes('id="btn-np-add-pl"'));
});

test("reconcileAudioDuration fixes Safari 2x HE-AAC/fMP4 inflated duration and advances at real end", async () => {
  const inflated = reconcileAudioDuration({
    rawDuration: 360,
    resolvedDurationSec: 180,
    trackDurationMs: 180000,
    mode: "audio"
  });
  assert.equal(inflated.durationSec, 180);
  assert.equal(inflated.isInflated, true);

  const normal = reconcileAudioDuration({
    rawDuration: 184,
    resolvedDurationSec: 182,
    trackDurationMs: 180000,
    mode: "audio"
  });
  assert.equal(normal.durationSec, 184);
  assert.equal(normal.isInflated, false);

  const preview = reconcileAudioDuration({
    rawDuration: 60,
    resolvedDurationSec: 30,
    trackDurationMs: 180000,
    mode: "preview"
  });
  assert.equal(preview.durationSec, 30);
  assert.equal(preview.isInflated, true);

  const store = new PulseStore(makeMemoryStorage());
  const mockAudio = makeMockAudio();
  mockAudio.paused = true;
  mockAudio.readyState = 4;
  mockAudio.duration = 360;
  mockAudio.play = () => {
    mockAudio.paused = false;
    mockAudio.playCalls.push(mockAudio.src);
    return Promise.resolve();
  };
  mockAudio.pause = () => {
    mockAudio.paused = true;
  };
  const resolver = {
    prefetchTracks() {},
    async resolveTrack(t) {
      return {
        mode: "audio",
        videoId: t.id === "dz_1" ? "vid11111111" : "vid22222222",
        url: `https://example.com/${t.id}.m4a`,
        bitrateKbps: 128,
        durationSec: 180
      };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  const t1 = { id: "dz_1", title: "Three Min Song", artist: "Artist", durationMs: 180000 };
  const t2 = { id: "dz_2", title: "Next Song", artist: "Artist", durationMs: 200000 };

  await controller.playTrack(t1, [t1, t2]);
  assert.equal(controller.state.durationSec, 180);

  mockAudio.currentTime = 95;
  mockAudio.duration = 360;
  mockAudio.dispatch("timeupdate");
  assert.equal(controller.state.durationSec, 180);
  assert.equal(controller.state.positionSec, 95);

  mockAudio.currentTime = 179.8;
  mockAudio.dispatch("timeupdate");
  await new Promise((r) => setTimeout(r, 15));
  assert.equal(controller.state.currentTrack.id, "dz_2");
  controller.pause();
});

test("Endless Radio dedupes related tracks and continues playback when queue ends with repeat off", async () => {
  assert.equal(extractDeezerNumericId("dz_55501"), "55501");
  assert.equal(extractDeezerNumericId("sp_abc"), "");

  const deduped = dedupeRadioTracks(
    [
      { id: "dz_1", title: "Tamally Maak", artist: "Amr Diab" },
      { id: "dz_2", title: "Tamally Maak (Live)", artist: "Amr Diab" },
      { id: "dz_3", title: "Nour El Ein", artist: "Amr Diab feat. Guest" },
      { id: "dz_4", title: "Nour El Ein", artist: "Amr Diab" },
      { id: "dz_5", title: "Sabry Aalil", artist: "Sherine" }
    ],
    ["dz_1"],
    ["amr diab::tamally maak"],
    5
  );
  assert.deepEqual(deduped.map((t) => t.id), ["dz_3", "dz_5"]);

  const fakeClient = new DeezerCatalogClient(async (urlPath) => {
    if (urlPath.startsWith("/track/100/related")) {
      return {
        data: [
          { id: 100, title: "Seed Song", duration: 200, artist: { id: 7, name: "Seed Artist" }, album: { id: 1, title: "A" } },
          { id: 101, title: "Related One", duration: 190, artist: { id: 8, name: "Artist B" }, album: { id: 2, title: "B" } }
        ]
      };
    }
    if (urlPath.startsWith("/artist/7/radio")) {
      return {
        data: [
          { id: 101, title: "Related One", duration: 190, artist: { id: 8, name: "Artist B" }, album: { id: 2, title: "B" } },
          { id: 102, title: "Radio Gem", duration: 210, artist: { id: 9, name: "Artist C" }, album: { id: 3, title: "C" } }
        ]
      };
    }
    return { data: [] };
  });
  const seed = { id: "dz_100", title: "Seed Song", artist: "Seed Artist", artistId: "7" };
  const autoTracks = await fakeClient.getAutoplayTracks(seed, { limit: 10 });
  assert.deepEqual(autoTracks.map((t) => t.id), ["dz_101", "dz_102"]);

  const store = new PulseStore(makeMemoryStorage());
  const mockAudio = makeMockAudio();
  mockAudio.play = () => {
    mockAudio.paused = false;
    return Promise.resolve();
  };
  const resolver = {
    prefetchTracks() {},
    async resolveTrack(t) {
      return { mode: "audio", videoId: "vid11111111", url: `https://example.com/${t.id}.m4a`, bitrateKbps: 128, durationSec: 180 };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  controller.setAutoplayProvider(async () => [
    { id: "dz_101", title: "Related One", artist: "Artist B", durationMs: 190000 }
  ]);

  await controller.playTrack(seed, [seed]);
  controller.next();
  await new Promise((r) => setTimeout(r, 25));
  assert.equal(controller.state.queue.length, 2);
  assert.equal(controller.state.currentTrack.id, "dz_101");
  assert.equal(controller.state.queue[1].autoQueued, true);

  store.updateSettings({ autoplayEnabled: false });
  controller.next();
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(controller.state.queue.length, 2);
  assert.equal(controller.state.isPlaying, false);
});

test("SponsorBlock client normalizes segments, auto-skips with undo, and loudness setting persists", async () => {
  const payload = [
    {
      videoID: "dQw4w9WgXcQ",
      segments: [
        { UUID: "s-outro", category: "outro", actionType: "skip", segment: [170, 180] },
        { UUID: "s-intro", category: "music_offtopic", actionType: "skip", segment: [0, 12] },
        { UUID: "s-overlap", category: "intro", actionType: "skip", segment: [11.9, 15] },
        { UUID: "s-sponsor", category: "sponsor", actionType: "skip", segment: [40, 55] },
        { UUID: "s-mute", category: "sponsor", actionType: "mute", segment: [60, 70] }
      ]
    }
  ];
  const segs = normalizeSponsorSegments(payload, "dQw4w9WgXcQ");
  assert.equal(segs.length, 3);
  assert.equal(segs[0].startSec, 0);
  assert.equal(segs[0].endSec, 15);
  assert.equal(findActiveSkipSegment(segs, 5, new Set())?.uuid, "s-intro");
  assert.equal(findActiveSkipSegment(segs, 5, new Set(["s-intro"])), null);

  let fetchCount = 0;
  const sbClient = new SponsorBlockClient(async () => {
    fetchCount += 1;
    return { ok: true, status: 200, json: async () => payload };
  });
  const first = await sbClient.getSegments("dQw4w9WgXcQ");
  const second = await sbClient.getSegments("dQw4w9WgXcQ");
  assert.equal(first.length, 3);
  assert.equal(second.length, 3);
  assert.equal(fetchCount, 1);

  const store = new PulseStore(makeMemoryStorage());
  assert.equal(store.settings.sponsorblockEnabled, true);
  assert.equal(store.settings.loudnessNormEnabled, false);
  store.updateSettings({ loudnessNormEnabled: true });
  assert.equal(store.settings.loudnessNormEnabled, true);

  const mockAudio = makeMockAudio();
  mockAudio.play = () => {
    mockAudio.paused = false;
    return Promise.resolve();
  };
  const resolver = {
    prefetchTracks() {},
    async resolveTrack() {
      return { mode: "audio", videoId: "dQw4w9WgXcQ", url: "https://example.com/song.m4a", bitrateKbps: 128, durationSec: 180 };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  const skippedEvents = [];
  controller.setSponsorBlockClient(sbClient, (info) => skippedEvents.push(info));
  controller.applyLoudnessNormalization(true);
  assert.equal(controller._loudnessNormEnabled, true);

  const track = { id: "dz_sb_1", title: "Music Video", artist: "Artist", durationMs: 180000 };
  await controller.playTrack(track, [track]);
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(controller.state.skipSegments.length, 3);
  assert.equal(mockAudio.currentTime, 15);
  assert.equal(skippedEvents.length, 1);

  mockAudio.currentTime = 42;
  mockAudio.duration = 180;
  mockAudio.dispatch("timeupdate");
  assert.equal(mockAudio.currentTime, 55);
  assert.equal(skippedEvents.length, 2);

  assert.equal(controller.undoLastSkip(), true);
  assert.ok(mockAudio.currentTime < 42.1);
  mockAudio.currentTime = 44;
  mockAudio.dispatch("timeupdate");
  assert.equal(mockAudio.currentTime, 44);
  controller.pause();
});

test("Local listening stats compute timeframes, streaks, top rankings, and session deduplication", () => {
  const nowMs = 1_735_689_600_000 + 14 * 3_600_000;
  const day = 86_400_000;
  let events = [];
  events = upsertListeningEvent(events, {
    sessionId: "s1",
    track: { id: "dz_1", title: "Tamally Maak", artist: "Amr Diab", artistId: "100" },
    playedAtMs: nowMs,
    listenedSec: 15
  });
  events = upsertListeningEvent(events, {
    sessionId: "s1",
    track: { id: "dz_1", title: "Tamally Maak", artist: "Amr Diab", artistId: "100" },
    playedAtMs: nowMs,
    listenedSec: 210
  });
  events = upsertListeningEvent(events, {
    sessionId: "s2",
    track: { id: "dz_2", title: "Nour El Ain", artist: "Amr Diab", artistId: "100" },
    playedAtMs: nowMs - day,
    listenedSec: 190
  });
  events = upsertListeningEvent(events, {
    sessionId: "s3",
    track: { id: "dz_3", title: "Midnight Pulse", artist: "Synth Artist", artistId: "200" },
    playedAtMs: nowMs - 14 * day,
    listenedSec: 140
  });
  events = upsertListeningEvent(events, {
    sessionId: "s4",
    track: { id: "dz_4", title: "Archive Song", artist: "Classic Band", artistId: "300" },
    playedAtMs: nowMs - 45 * day,
    listenedSec: 300
  });

  assert.equal(events.length, 4);
  const week = computeListeningStats(events, "week", nowMs, 0);
  assert.equal(week.totalPlays, 2);
  assert.equal(week.totalSeconds, 400);
  assert.equal(week.currentStreakDays, 2);
  assert.equal(week.longestStreakDays, 2);
  assert.equal(week.peakHour, 14);
  assert.equal(week.dailyActivity.length, 7);
  assert.equal(week.topArtists[0].artist, "Amr Diab");
  assert.equal(week.topArtists[0].sharePct, 100);

  const month = computeListeningStats(events, "month", nowMs, 0);
  assert.equal(month.totalPlays, 3);
  assert.equal(month.uniqueArtists, 2);

  const all = computeListeningStats(events, "all", nowMs, 0);
  assert.equal(all.totalPlays, 4);
  assert.equal(all.totalSeconds, 840);
  assert.equal(formatListeningDuration(3665), "1h 1m");
  assert.equal(formatPeakHour(14), "2 PM");
  assert.equal(formatPeakHour(0), "12 AM");
});

test("PulseStore and PlaybackController track real listening seconds without inflating on seeks", async () => {
  const storage = makeMemoryStorage();
  const store = new PulseStore(storage);
  const mockAudio = makeMockAudio();
  mockAudio.play = () => {
    mockAudio.paused = false;
    return Promise.resolve();
  };
  mockAudio.pause = () => {
    mockAudio.paused = true;
  };
  const resolver = {
    prefetchTracks() {},
    async resolveTrack() {
      return { mode: "audio", videoId: "statsVid001", url: "https://example.com/wrapped.m4a", bitrateKbps: 128, durationSec: 200 };
    }
  };
  const controller = new PlaybackController(store, resolver, mockAudio);
  const track = { id: "dz_wrap_1", title: "Pulse Anthem", artist: "Neon Drift", artistId: "77", durationMs: 200000 };

  await controller.playTrack(track, [track]);
  mockAudio.duration = 200;
  for (let sec = 0; sec <= 12; sec += 1) {
    mockAudio.currentTime = sec;
    mockAudio.dispatch("timeupdate");
  }
  controller.seek(120);
  mockAudio.currentTime = 121;
  mockAudio.dispatch("timeupdate");
  controller.pause();

  const summary = store.getListeningStats("all", Date.now(), 0);
  assert.equal(summary.totalPlays, 1);
  assert.ok(summary.totalSeconds >= 10 && summary.totalSeconds <= 15);
  assert.equal(summary.topTracks[0].title, "Pulse Anthem");

  const reloaded = new PulseStore(storage);
  assert.equal(reloaded.getListeningStats("all", Date.now(), 0).totalPlays, 1);
  reloaded.clearListeningStats();
  assert.equal(reloaded.getListeningStats("all", Date.now(), 0).totalPlays, 0);
});
