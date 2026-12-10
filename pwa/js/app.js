import { PulseStore, EQ_FREQUENCIES, EQ_PRESETS, sanitizeEqBands } from "./store.js";
import {
  LIVE_THEMES,
  STATIC_THEMES,
  getThemeById,
  generateHeartbeatWaveform,
  LiveBackdropRenderer
} from "./themes.js";
import {
  DeezerCatalogClient,
  isHomeFeedEmpty,
  resolveArtistNavigationTarget,
  trackRadioKey
} from "./deezer.js";
import {
  importExportifyCsv,
  importSpotifyGdprJson,
  importBulkSpotifyTrackLinks
} from "./spotify.js";
import { StandaloneAudioResolver, PlaybackController } from "./audio.js";
import { LyricsClient, findActiveLyricIndex } from "./lyrics.js";
import { SponsorBlockClient } from "./sponsorblock.js";
import { formatListeningDuration, formatPeakHour, renderWrappedShareCard } from "./stats.js";

const store = new PulseStore();
const catalog = new DeezerCatalogClient();
const lyricsClient = new LyricsClient();
const sponsorBlockClient = new SponsorBlockClient();
const resolver = new StandaloneAudioResolver(store);
const playback = new PlaybackController(store, resolver);
const backdrop = new LiveBackdropRenderer(document.getElementById("live-canvas"));

const state = {
  tab: "home",
  routeStack: [],
  homeRegion: "all",
  statsRange: "week",
  homeFeed: null,
  homeLoading: true,
  homeError: null,
  searchQuery: "",
  searchResults: null,
  searchLoading: false,
  searchDebounce: null,
  searchRequestId: 0,
  pendingPlaylistTrack: null,
  nowPlayingOpen: false,
  npLyricsOpen: false,
  lyricsTrackKey: "",
  lyricsReqId: 0,
  lyricsLoading: false,
  lyricsData: null,
  lyricsActiveIndex: -1,
  currentWaveformTrackId: null,
  isScrubbing: false,
  scrubPreviewSec: 0,
  lastPlayBtnState: "",
  lastMiniArt: "",
  lastNpArt: "",
  pickerPlaylistId: null,
  pickerQuery: "",
  pickerReqId: 0,
  pickerDebounce: null,
  backupImportMode: "merge",
  lanSyncUrl: "",
  lanSyncCode: ""
};

const dom = {
  mainScroll: document.getElementById("main-scroll"),
  installBanner: document.getElementById("install-banner"),
  btnDismissInstall: document.getElementById("btn-dismiss-install"),
  miniPlayer: document.getElementById("mini-player"),
  miniProgressFill: document.getElementById("mini-progress-fill"),
  miniArt: document.getElementById("mini-art"),
  miniTitle: document.getElementById("mini-title"),
  miniSub: document.getElementById("mini-sub"),
  btnMiniAddPl: document.getElementById("btn-mini-add-pl"),
  btnMiniLike: document.getElementById("btn-mini-like"),
  btnMiniPlay: document.getElementById("btn-mini-play"),
  btnOpenNowPlaying: document.getElementById("btn-open-now-playing"),
  npSheet: document.getElementById("now-playing-sheet"),
  npStreamBadge: document.getElementById("np-stream-badge"),
  npArt: document.getElementById("np-art"),
  npArtStage: document.getElementById("np-art-stage"),
  npLyricsStage: document.getElementById("np-lyrics-stage"),
  npArtFrame: document.getElementById("np-art-frame"),
  npPulseRing: document.getElementById("np-pulse-ring"),
  npSpectrum: document.getElementById("np-spectrum"),
  npTitle: document.getElementById("np-title"),
  btnNpArtist: document.getElementById("btn-np-artist"),
  btnNpSleep: document.getElementById("btn-np-sleep"),
  btnNpLyrics: document.getElementById("btn-np-lyrics"),
  btnNpLike: document.getElementById("btn-np-like"),
  btnNpAddPl: document.getElementById("btn-np-add-pl"),
  npError: document.getElementById("np-error"),
  npWaveform: document.getElementById("np-waveform"),
  npTimeCur: document.getElementById("np-time-cur"),
  npTimeDur: document.getElementById("np-time-dur"),
  btnNpShuffle: document.getElementById("btn-np-shuffle"),
  btnNpPrev: document.getElementById("btn-np-prev"),
  btnNpPlay: document.getElementById("btn-np-play"),
  btnNpNext: document.getElementById("btn-np-next"),
  btnNpRepeat: document.getElementById("btn-np-repeat"),
  btnNpClose: document.getElementById("btn-np-close"),
  btnNpQueue: document.getElementById("btn-np-queue"),
  sheetOverlay: document.getElementById("sheet-overlay"),
  sheetTitle: document.getElementById("sheet-title"),
  sheetBody: document.getElementById("sheet-body"),
  btnSheetClose: document.getElementById("btn-sheet-close"),
  spotifyFileInput: document.getElementById("spotify-file-input"),
  backupFileInput: document.getElementById("backup-file-input"),
  toast: document.getElementById("toast"),
  metaThemeColor: document.getElementById("meta-theme-color")
};

const SVG_PLAY = `<svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>`;
const SVG_PAUSE = `<svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor"><path d="M6 5h4v14H6zm8 0h4v14h-4z"/></svg>`;
const SVG_SPINNER = `<span class="spinner" aria-hidden="true"></span>`;
const SVG_HEART = `<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M10 16.5L4.2 11C2.6 9.4 2.6 6.8 4.3 5.2C5.9 3.7 8.4 4 10 5.8C11.6 4 14.1 3.7 15.7 5.2C17.4 6.8 17.4 9.4 15.8 11L10 16.5Z"/></svg>`;
const SVG_PLUS = `<svg viewBox="0 0 20 20" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><line x1="10" y1="4.5" x2="10" y2="15.5"/><line x1="4.5" y1="10" x2="15.5" y2="10"/></svg>`;
const SVG_PLAYLIST_ADD = `<svg viewBox="0 0 22 22" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><line x1="3" y1="6" x2="14" y2="6"/><line x1="3" y1="11" x2="14" y2="11"/><line x1="3" y1="16" x2="10" y2="16"/><line x1="16.5" y1="12" x2="16.5" y2="18.5"/><line x1="13.2" y1="15.2" x2="19.8" y2="15.2"/></svg>`;
const SVG_RADIO = `<svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="10" cy="10" r="2" fill="currentColor" stroke="none"/><path d="M6.8 6.8a4.6 4.6 0 0 0 0 6.4M13.2 6.8a4.6 4.6 0 0 1 0 6.4"/><path d="M4.2 4.2a8.2 8.2 0 0 0 0 11.6M15.8 4.2a8.2 8.2 0 0 1 0 11.6"/></svg>`;
const SVG_BACK = `<svg viewBox="0 0 22 22" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="14 5 8 11 14 17"/></svg>`;

playback.setAutoplayProvider(async (seedTrack, queue) => {
  const excludeIds = [];
  const excludeKeys = [];
  for (const t of [...(queue || []), ...(store.history?.recentTracks || []).slice(0, 30)]) {
    if (t?.id) excludeIds.push(t.id);
    const k = trackRadioKey(t);
    if (k) excludeKeys.push(k);
  }
  const tracks = await catalog.getAutoplayTracks(seedTrack, { excludeIds, excludeKeys, limit: 12 });
  if (tracks.length > 0) {
    showToast(`Endless Radio queued ${tracks.length} similar songs`);
  }
  return tracks;
});

async function startPwaTrackRadio(track) {
  if (!track) return;
  showToast(`Starting radio from "${track.title}"...`);
  try {
    const related = await catalog.getAutoplayTracks(track, {
      excludeIds: track.id ? [track.id] : [],
      excludeKeys: [trackRadioKey(track)],
      limit: 15
    });
    const tagged = related.map((t) => ({ ...t, autoQueued: true }));
    await playback.playTrack(track, [track, ...tagged]);
    showToast(`Started "${track.title}" Radio (${tagged.length + 1} tracks)`);
  } catch (err) {
    showToast(err?.message || "Could not start track radio", true);
  }
}

function esc(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function fmtTime(sec) {
  const s = Math.max(0, Math.floor(Number(sec) || 0));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}:${rem < 10 ? "0" : ""}${rem}`;
}

function fmtDurationMs(ms) {
  if (!ms || ms <= 0) return "--:--";
  return fmtTime(ms / 1000);
}

let toastTimer = null;
function showToast(msg, isError = false, action = null) {
  dom.toast.textContent = "";
  dom.toast.append(document.createTextNode(msg));
  if (action && action.label && typeof action.onClick === "function") {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "toast-undo-btn";
    btn.textContent = action.label;
    btn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      action.onClick();
      dom.toast.classList.add("hidden");
    });
    dom.toast.append(btn);
  }
  dom.toast.classList.toggle("error", Boolean(isError));
  dom.toast.classList.remove("hidden");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => dom.toast.classList.add("hidden"), action ? 5200 : 2600);
}

playback.setSponsorBlockClient(sponsorBlockClient, ({ segment }) => {
  showToast(`Skipped ${segment.label}`, false, {
    label: "Undo",
    onClick: () => playback.undoLastSkip()
  });
});

function renderPwaSkipMarkers(ps) {
  if (!dom.npWaveform) return;
  let layer = dom.npWaveform.querySelector(".sb-markers-layer");
  const segs = Array.isArray(ps.skipSegments) ? ps.skipSegments : [];
  const dur = Number(ps.durationSec) || 0;
  if (segs.length === 0 || dur <= 0 || store.settings.sponsorblockEnabled === false) {
    if (layer) layer.remove();
    return;
  }
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "sb-markers-layer";
    dom.npWaveform.appendChild(layer);
  }
  layer.innerHTML = segs
    .map((s) => {
      const left = Math.max(0, Math.min(100, (s.startSec / dur) * 100));
      const width = Math.max(1.2, Math.min(100 - left, ((s.endSec - s.startSec) / dur) * 100));
      const cls = s.category === "music_offtopic" ? "sb-marker-band" : "sb-marker-band promo";
      return `<span class="${cls}" style="left:${left.toFixed(2)}%;width:${width.toFixed(2)}%;"></span>`;
    })
    .join("");
}

function applyTheme() {
  const theme = getThemeById(store.settings.themeId);
  document.documentElement.setAttribute("data-theme", theme.id);
  if (dom.metaThemeColor) dom.metaThemeColor.setAttribute("content", theme.bgOuter);
  backdrop.setConfig(theme.id, store.settings.motionEnabled);
}

function maybeShowInstallBanner() {
  const isStandalone = window.matchMedia?.("(display-mode: standalone)")?.matches || window.navigator.standalone === true;
  if (!isStandalone && !store.isInstallBannerDismissed()) {
    dom.installBanner.classList.remove("hidden");
  }
}

// Navigation
function switchTab(tab) {
  state.tab = tab;
  state.routeStack = [];
  document.querySelectorAll(".nav-tab").forEach((b) => {
    b.classList.toggle("active", b.dataset.tab === tab);
  });
  dom.mainScroll.scrollTop = 0;
  renderMain();
}

function pushRoute(route) {
  if (state.nowPlayingOpen) closeNowPlaying();
  state.routeStack.push(route);
  dom.mainScroll.scrollTop = 0;
  renderMain();
}

function popRoute() {
  state.routeStack.pop();
  dom.mainScroll.scrollTop = 0;
  renderMain();
}

// Track Registry for fast lookup on clicks
const trackRegistry = new Map();
const queueRegistry = new Map();

function registerTracks(listKey, tracks) {
  queueRegistry.set(listKey, tracks);
  for (const t of tracks) {
    if (t && t.id) trackRegistry.set(t.id, t);
  }
}

function renderTrackListHtml(tracks, listKey, opts = {}) {
  registerTracks(listKey, tracks);
  const currentId = playback.state.currentTrack?.id;
  const removePlId = opts.removePlaylistId || "";
  return `<div class="track-list" data-list-key="${esc(listKey)}">
    ${tracks.map((t) => {
      const liked = store.isLiked(t.id);
      const playing = currentId === t.id;
      const art = t.image || "./icons/icon-192.png";
      return `
        <div class="track-row ${playing ? "playing" : ""}" data-play-track="${esc(t.id)}" data-list-key="${esc(listKey)}">
          <img class="track-art" src="${esc(art)}" alt="" loading="lazy" />
          <div class="track-text">
            <div class="track-title">${esc(t.title)}</div>
            <div class="track-artist">${esc(t.artist)}${t.album ? ` · ${esc(t.album)}` : ""}</div>
          </div>
          <div class="track-right">
            <span class="track-dur">${fmtDurationMs(t.durationMs)}</span>
            <button type="button" class="icon-btn sm" data-start-radio="${esc(t.id)}" aria-label="Start radio" title="Start Radio">${SVG_RADIO}</button>
            <button type="button" class="icon-btn sm ${liked ? "liked" : ""}" data-like-track="${esc(t.id)}" aria-label="Like track">${SVG_HEART}</button>
            ${removePlId
              ? `<button type="button" class="icon-btn sm" data-remove-pl-track="${esc(t.id)}" data-remove-pl-id="${esc(removePlId)}" aria-label="Remove from playlist" title="Remove from playlist">×</button>`
              : `<button type="button" class="icon-btn sm" data-add-pl="${esc(t.id)}" aria-label="Add to playlist" title="Add to playlist">${SVG_PLAYLIST_ADD}</button>`}
          </div>
        </div>
      `;
    }).join("")}
  </div>`;
}

// Renderers
function renderMain() {
  const activeRoute = state.routeStack[state.routeStack.length - 1];
  if (activeRoute) {
    renderRoute(activeRoute);
    return;
  }
  if (state.tab === "home") renderHome();
  else if (state.tab === "search") renderSearch();
  else if (state.tab === "library") renderLibrary();
  else if (state.tab === "themes") renderThemes();
}

function renderHome() {
  const region = state.homeRegion;
  const feed = state.homeFeed;
  const filterItem = (item) => region === "all" || item.region === region || item.region === "all";

  let bodyHtml = "";
  if (state.homeLoading) {
    bodyHtml = `
      <div class="skeleton-row"></div>
      <div class="skeleton-row"></div>
      <div class="skeleton-row"></div>
      <div class="skeleton-row"></div>
    `;
  } else if (state.homeError || !feed) {
    bodyHtml = `
      <div class="empty-state">
        <strong>Could not load catalog</strong>
        <p>${esc(state.homeError || "Check your connection and retry.")}</p>
        <button type="button" class="pill-btn" id="btn-retry-home">Retry</button>
      </div>
    `;
  } else {
    const picks = feed.quickPicks.filter(filterItem);
    const mixes = feed.mixes.filter(filterItem);
    const stations = feed.stations.filter(filterItem);
    const artists = feed.artists.filter(filterItem);

    bodyHtml = `
      <div class="section-head"><h2>Quick Picks</h2><span>Tap to play full song</span></div>
      ${renderTrackListHtml(picks.slice(0, 6), "home_picks")}

      <div class="section-head"><h2>Made For You</h2><span>${mixes.length} mixes</span></div>
      <div class="h-rail">
        ${mixes.map((m) => `
          <button type="button" class="mix-card" data-open-station="${esc(m.artistId)}" data-station-kind="mix" data-station-title="${esc(m.title)}">
            <div class="mix-cover">
              <img src="${esc(m.image || "./icons/icon-192.png")}" alt="" loading="lazy" />
              <div class="mix-badge">${esc(m.title)}</div>
              <div class="mix-stripe" style="background:${esc(m.accent)}"></div>
            </div>
            <div class="card-title">${esc(m.title)}</div>
            <div class="card-sub">${esc(m.subtitle)}</div>
          </button>
        `).join("")}
      </div>

      <div class="section-head"><h2>Artist Radio</h2><span>Endless stations</span></div>
      <div class="h-rail">
        ${stations.map((s) => `
          <button type="button" class="station-card" data-open-station="${esc(s.artistId)}" data-station-kind="radio" data-station-title="${esc(s.title)}">
            <div class="station-art" style="background:${esc(s.pastel)}">
              <span class="station-eyebrow">RADIO</span>
              <div class="station-avatars">
                ${s.avatars.slice(0, 3).map((av) => `<img src="${esc(av)}" alt="" loading="lazy" />`).join("")}
              </div>
              <div class="station-label">${esc(s.title)}</div>
            </div>
            <div class="card-title">${esc(s.title)}</div>
            <div class="card-sub">${esc(s.subtitle)}</div>
          </button>
        `).join("")}
      </div>

      <div class="section-head"><h2>Featured Artists</h2><span>${artists.length} artists</span></div>
      <div class="h-rail">
        ${artists.map((a) => `
          <button type="button" class="artist-card" data-open-artist="${esc(a.id)}" data-artist-name="${esc(a.name)}">
            <img class="artist-avatar" src="${esc(a.image || "./icons/icon-192.png")}" alt="" loading="lazy" />
            <div class="card-title">${esc(a.name)}</div>
          </button>
        `).join("")}
      </div>

      <div class="section-head"><h2>Trending Now</h2><span>Global charts</span></div>
      ${renderTrackListHtml(feed.trending.slice(0, 10), "home_trending")}
    `;
  }

  dom.mainScroll.innerHTML = `
    <div class="top-brand-row">
      <div class="brand-lockup">
        <div class="pulse-ekg" aria-hidden="true">
          <svg viewBox="0 0 28 24" width="22" height="19" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
            <path d="M1.5 12 H6.5 L9.5 4 L13 20 L16.2 8.5 L18.6 12 H26.5"/>
          </svg>
        </div>
        <div class="brand-name">Pulse<span>Play</span></div>
      </div>
      <button type="button" class="pill-btn secondary" id="btn-home-import" style="padding:7px 13px;font-size:12.5px;">Import</button>
    </div>

    <div class="chip-row" role="tablist" aria-label="Region filter">
      <button type="button" class="chip ${region === "all" ? "active" : ""}" data-region="all">All</button>
      <button type="button" class="chip ${region === "arab" ? "active" : ""}" data-region="arab">Arab</button>
      <button type="button" class="chip ${region === "global" ? "active" : ""}" data-region="global">Global</button>
    </div>
    ${bodyHtml}
  `;
}

function buildSearchResultsHtml() {
  const q = state.searchQuery;
  const res = state.searchResults;

  if (!q.trim()) {
    const suggestions = ["Amr Diab", "AL SHAMI", "The Weeknd", "Siilawy", "Cairokee", "Billie Eilish", "Sherine", "Drake"];
    return `
      <div class="section-head"><h2>Quick Searches</h2><span>Tap to explore</span></div>
      <div class="chip-row" style="flex-wrap:wrap;overflow:visible;">
        ${suggestions.map((s) => `<button type="button" class="chip" data-quick-search="${esc(s)}">${esc(s)}</button>`).join("")}
      </div>
      <div class="empty-state" style="margin-top:16px;">
        <strong>Search millions of tracks</strong>
        <p>Find songs, Arab &amp; Global artists, albums — or fallback directly to YouTube Audio.</p>
      </div>
    `;
  }
  if (state.searchLoading) {
    return `<div class="skeleton-row"></div><div class="skeleton-row"></div><div class="skeleton-row"></div>`;
  }
  if (!res) return "";

  const hasAny = res.tracks.length || res.artists.length || res.albums.length;
  if (!hasAny) {
    return `
      <div class="empty-state">
        <strong>No matches for "${esc(q)}"</strong>
        <p>Try searching YouTube Audio directly.</p>
        <button type="button" class="pill-btn" id="btn-yt-search-fallback">Search YouTube Audio</button>
      </div>
    `;
  }

  return `
    ${res.artists.length ? `
      <div class="section-head"><h2>Artists</h2></div>
      <div class="h-rail">
        ${res.artists.map((a) => `
          <button type="button" class="artist-card" data-open-artist="${esc(a.id)}" data-artist-name="${esc(a.name)}">
            <img class="artist-avatar" src="${esc(a.image || "./icons/icon-192.png")}" alt="" loading="lazy" />
            <div class="card-title">${esc(a.name)}</div>
          </button>
        `).join("")}
      </div>
    ` : ""}

    ${res.tracks.length ? `
      <div class="section-head"><h2>Songs</h2><span>${res.source === "youtube" ? "YouTube Audio" : `${res.tracks.length} results`}</span></div>
      ${renderTrackListHtml(res.tracks, "search_tracks")}
    ` : ""}

    ${res.albums.length ? `
      <div class="section-head"><h2>Albums</h2></div>
      <div class="h-rail">
        ${res.albums.map((al) => `
          <button type="button" class="mix-card" data-open-album="${esc(al.id)}" data-album-title="${esc(al.title)}">
            <div class="mix-cover"><img src="${esc(al.image || "./icons/icon-192.png")}" alt="" loading="lazy" /></div>
            <div class="card-title">${esc(al.title)}</div>
            <div class="card-sub">${esc(al.artist)}</div>
          </button>
        `).join("")}
      </div>
    ` : ""}
  `;
}

function updateSearchResultsOnly() {
  const resultsRoot = document.getElementById("search-results-root");
  if (!resultsRoot) {
    renderSearch();
    return;
  }
  const clearBtn = document.getElementById("btn-clear-search");
  if (clearBtn) {
    clearBtn.classList.toggle("hidden", !state.searchQuery);
  }
  resultsRoot.innerHTML = buildSearchResultsHtml();
}

function renderSearch() {
  const existingRoot = document.getElementById("search-results-root");
  const existingInput = document.getElementById("search-input");
  if (existingRoot && existingInput) {
    if (existingInput.value !== state.searchQuery) {
      existingInput.value = state.searchQuery;
    }
    updateSearchResultsOnly();
    return;
  }

  const q = state.searchQuery;
  dom.mainScroll.innerHTML = `
    <h1 class="page-title">Search</h1>
    <form class="search-bar" id="search-form">
      <svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="var(--text-muted)" stroke-width="1.9"><circle cx="9" cy="9" r="5.5"/><line x1="13.2" y1="13.2" x2="17" y2="17"/></svg>
      <input type="search" id="search-input" value="${esc(q)}" placeholder="Songs, artists, albums..." autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" enterkeyhint="search" />
      <button type="button" class="icon-btn sm ${q ? "" : "hidden"}" id="btn-clear-search" aria-label="Clear">×</button>
    </form>
    <div id="search-results-root">${buildSearchResultsHtml()}</div>
  `;

  const input = document.getElementById("search-input");
  if (input) {
    input.addEventListener("input", (e) => {
      state.searchQuery = e.target.value;
      clearTimeout(state.searchDebounce);
      const clearBtn = document.getElementById("btn-clear-search");
      if (clearBtn) clearBtn.classList.toggle("hidden", !state.searchQuery);
      if (!state.searchQuery.trim()) {
        state.searchRequestId++;
        state.searchLoading = false;
        state.searchResults = null;
        updateSearchResultsOnly();
        return;
      }
      state.searchDebounce = setTimeout(() => runSearch(state.searchQuery), 360);
    });
  }
}

async function runSearch(query, forceYouTube = false) {
  const clean = String(query || "").trim();
  if (!clean) return;
  const reqId = ++state.searchRequestId;
  state.searchLoading = true;
  if (state.tab === "search" && state.routeStack.length === 0) {
    updateSearchResultsOnly();
  }
  let nextResults = { tracks: [], artists: [], albums: [], source: "deezer" };
  try {
    if (forceYouTube) {
      const ytTracks = await resolver.searchTracksFallback(clean);
      nextResults = { tracks: ytTracks, artists: [], albums: [], source: "youtube" };
    } else {
      const res = await catalog.searchAll(clean);
      if (res.tracks.length === 0 && res.artists.length === 0) {
        const ytTracks = await resolver.searchTracksFallback(clean);
        nextResults = { tracks: ytTracks, artists: [], albums: [], source: "youtube" };
      } else {
        nextResults = res;
      }
    }
  } catch {
    try {
      const ytTracks = await resolver.searchTracksFallback(clean);
      nextResults = { tracks: ytTracks, artists: [], albums: [], source: "youtube" };
    } catch {
      nextResults = { tracks: [], artists: [], albums: [], source: "deezer" };
    }
  }
  if (reqId !== state.searchRequestId) return;
  state.searchResults = nextResults;
  state.searchLoading = false;
  if (state.tab === "search" && state.routeStack.length === 0) {
    updateSearchResultsOnly();
  }
}

function renderLibrary() {
  const likedCount = store.library.likedTracks.length;
  const recentCount = store.history.recentTracks.length;
  const playlists = store.library.playlists;
  const albums = store.library.savedAlbums;

  dom.mainScroll.innerHTML = `
    <div class="top-brand-row">
      <h1 class="page-title" style="margin:0;">Library</h1>
      <div style="display:flex;gap:8px;">
        <button type="button" class="pill-btn secondary" id="btn-new-playlist" style="padding:7px 12px;font-size:12.5px;">+ Playlist</button>
        <button type="button" class="pill-btn" id="btn-open-import" style="padding:7px 12px;font-size:12.5px;">Spotify Import</button>
      </div>
    </div>

    <button type="button" class="lib-card-row" data-open-liked="1">
      <div class="lib-thumb liked-grad">${SVG_HEART}</div>
      <div class="track-text">
        <div class="track-title">Liked Songs</div>
        <div class="track-artist">${likedCount} song${likedCount === 1 ? "" : "s"}</div>
      </div>
    </button>

    <button type="button" class="lib-card-row" data-open-recent="1">
      <div class="lib-thumb recent-grad">
        <svg viewBox="0 0 20 20" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="10" cy="10" r="6.5"/><polyline points="10 6.5 10 10 12.8 11.5"/></svg>
      </div>
      <div class="track-text">
        <div class="track-title">Recently Played</div>
        <div class="track-artist">${recentCount} track${recentCount === 1 ? "" : "s"}</div>
      </div>
    </button>

    <button type="button" class="lib-card-row" data-open-stats="1">
      <div class="lib-thumb stats-grad">
        <svg viewBox="0 0 20 20" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><line x1="5" y1="15.5" x2="5" y2="10.5"/><line x1="10" y1="15.5" x2="10" y2="5.5"/><line x1="15" y1="15.5" x2="15" y2="8.5"/></svg>
      </div>
      <div class="track-text">
        <div class="track-title">Pulse Wrapped</div>
        <div class="track-artist">${(() => {
          const summary = store.getListeningStats("week");
          if (summary.totalPlays > 0) {
            return `${summary.totalPlays} play${summary.totalPlays === 1 ? "" : "s"} · ${formatListeningDuration(summary.totalSeconds)} this week`;
          }
          const allSummary = store.getListeningStats("all");
          return allSummary.totalPlays > 0
            ? `${allSummary.totalPlays} total play${allSummary.totalPlays === 1 ? "" : "s"}`
            : "Local listening stats & share card";
        })()}</div>
      </div>
    </button>

    <div class="section-head"><h2>Playlists</h2><span>${playlists.length}</span></div>
    ${playlists.length ? playlists.map((pl) => `
      <button type="button" class="lib-card-row" data-open-playlist="${esc(pl.id)}">
        <div class="lib-thumb">
          ${pl.image ? `<img src="${esc(pl.image)}" alt="" />` : `<svg viewBox="0 0 20 20" width="20" height="20" fill="none" stroke="var(--text-muted)" stroke-width="1.8"><path d="M8 15a2 2 0 1 1-4 0 2 2 0 0 1 4 0zm0 0V5l8-1.5V13"/><circle cx="14" cy="13" r="2"/></svg>`}
        </div>
        <div class="track-text">
          <div class="track-title">${esc(pl.name)}</div>
          <div class="track-artist">${pl.tracks.length} tracks · ${esc(pl.origin || "playlist")}</div>
        </div>
      </button>
    `).join("") : `
      <div class="empty-state">
        <strong>No playlists yet</strong>
        <p>Create a playlist or import your Spotify library via Exportify CSV, GDPR JSON, or track links.</p>
        <button type="button" class="pill-btn" id="btn-empty-import">Import from Spotify</button>
      </div>
    `}

    ${albums.length ? `
      <div class="section-head"><h2>Saved Albums</h2><span>${albums.length}</span></div>
      <div class="h-rail">
        ${albums.map((al) => `
          <button type="button" class="mix-card" data-open-album="${esc(al.id)}" data-album-title="${esc(al.title)}">
            <div class="mix-cover"><img src="${esc(al.image || "./icons/icon-192.png")}" alt="" loading="lazy" /></div>
            <div class="card-title">${esc(al.title)}</div>
            <div class="card-sub">${esc(al.artist)}</div>
          </button>
        `).join("")}
      </div>
    ` : ""}
  `;
}

const PWA_EQ_LABELS = ["32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"];
const PWA_EQ_PRESETS = [
  { id: "flat", label: "Flat" },
  { id: "bass-boost", label: "Bass Boost" },
  { id: "vocal", label: "Vocal" },
  { id: "electronic", label: "Electronic" },
  { id: "acoustic", label: "Acoustic" },
  { id: "late-night", label: "Late Night" }
];

function formatSleepStatus(ps) {
  if (ps.sleepTimerMode === "end-of-track") return "End of Track";
  if (ps.sleepTimerMode === "timed" && ps.sleepTimerEndsAt > Date.now()) {
    const sec = Math.max(0, Math.ceil((ps.sleepTimerEndsAt - Date.now()) / 1000));
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    return `${m}:${String(s).padStart(2, "0")}`;
  }
  return "Off";
}

function renderThemes() {
  const curTheme = store.settings.themeId;
  const stats = store.cacheStats();
  const eqBands = sanitizeEqBands(store.settings.eqBands);
  const sleepStatus = formatSleepStatus(playback.state);

  const renderCard = (t) => `
    <button type="button" class="theme-card ${curTheme === t.id ? "active" : ""}" data-select-theme="${esc(t.id)}">
      <div class="theme-swatch" style="background:linear-gradient(135deg, ${esc(t.bgOuter)} 25%, ${esc(t.accent)} 115%);">
        <div class="theme-dots">
          <span style="background:${esc(t.accent)}"></span>
          <span style="background:${esc(t.secondary)}"></span>
        </div>
      </div>
      <div class="theme-name">${esc(t.name)}</div>
      <div class="theme-sub">${esc(t.subtitle)}</div>
    </button>
  `;

  dom.mainScroll.innerHTML = `
    <h1 class="page-title">Themes &amp; Settings</h1>

    <div class="section-head" style="margin-top:8px;"><h2>Live Animated Themes</h2><span>11 GPU themes</span></div>
    <div class="theme-grid">${LIVE_THEMES.map(renderCard).join("")}</div>

    <div class="section-head"><h2>Static Themes</h2><span>6 studio palettes</span></div>
    <div class="theme-grid">${STATIC_THEMES.map(renderCard).join("")}</div>

    <div class="section-head"><h2>Audio &amp; Equalizer</h2></div>
    <div class="setting-group">
      <div class="setting-row">
        <div>
          <strong>Sleep Timer</strong>
          <span class="tabular" id="themes-sleep-status">${esc(sleepStatus)}</span>
        </div>
        <button type="button" class="pill-btn secondary" id="btn-open-sleep-sheet" style="padding:7px 12px;font-size:12px;">Set Timer</button>
      </div>
      <div class="setting-row">
        <div>
          <strong>10-Band Equalizer</strong>
          <span>Applies on Web Audio compatible streams</span>
        </div>
        <button type="button" class="toggle ${store.settings.eqEnabled ? "on" : ""}" id="toggle-eq" aria-label="Toggle equalizer"></button>
      </div>
      <div class="pwa-eq-presets">
        ${PWA_EQ_PRESETS.map(
          (p) =>
            `<button type="button" class="pwa-chip ${store.settings.eqPreset === p.id && store.settings.eqEnabled ? "active" : ""}" data-eq-preset="${esc(p.id)}">${esc(p.label)}</button>`
        ).join("")}
      </div>
      <div class="pwa-eq-grid ${store.settings.eqEnabled ? "" : "disabled"}">
        ${EQ_FREQUENCIES.map(
          (_, idx) => `
            <div class="pwa-eq-col">
              <span class="pwa-eq-db tabular" data-eq-val="${idx}">${eqBands[idx] > 0 ? `+${eqBands[idx].toFixed(0)}` : eqBands[idx].toFixed(0)}</span>
              <input type="range" class="pwa-eq-slider" data-eq-band="${idx}" min="-12" max="12" step="1" value="${eqBands[idx]}" aria-label="${PWA_EQ_LABELS[idx]} Hz" />
              <span class="pwa-eq-freq">${PWA_EQ_LABELS[idx]}</span>
            </div>
          `
        ).join("")}
      </div>
    </div>

    <div class="section-head"><h2>Playback &amp; Performance</h2></div>
    <div class="setting-group">
      <div class="setting-row">
        <div>
          <strong>Endless Radio / Autoplay</strong>
          <span>Auto-queue similar tracks when the queue ends</span>
        </div>
        <button type="button" class="toggle ${store.settings.autoplayEnabled !== false ? "on" : ""}" id="toggle-autoplay" aria-label="Toggle Endless Radio autoplay"></button>
      </div>
      <div class="setting-row">
        <div>
          <strong>SponsorBlock Auto-Skip</strong>
          <span>Skip non-music intros, outros &amp; sponsor segments with Undo</span>
        </div>
        <button type="button" class="toggle ${store.settings.sponsorblockEnabled !== false ? "on" : ""}" id="toggle-sponsorblock" aria-label="Toggle SponsorBlock auto-skip"></button>
      </div>
      <div class="setting-row">
        <div>
          <strong>Volume Normalization</strong>
          <span>Level quiet and loud tracks smoothly with Web Audio</span>
        </div>
        <button type="button" class="toggle ${store.settings.loudnessNormEnabled ? "on" : ""}" id="toggle-loudness" aria-label="Toggle volume normalization"></button>
      </div>
      <div class="setting-row">
        <div>
          <strong>Live Backdrop Motion</strong>
          <span>Pause animated themes to save iPhone battery</span>
        </div>
        <button type="button" class="toggle ${store.settings.motionEnabled ? "on" : ""}" id="toggle-motion" aria-label="Toggle live motion"></button>
      </div>
      <div class="setting-row">
        <div>
          <strong>48-Bar Beat Visualizer</strong>
          <span>Show live spectrum on the Now Playing screen</span>
        </div>
        <button type="button" class="toggle ${store.settings.visualizerEnabled ? "on" : ""}" id="toggle-visualizer" aria-label="Toggle visualizer"></button>
      </div>
      <div class="setting-row">
        <div>
          <strong>Audio Resolution Cache</strong>
          <span class="tabular">${stats.mappedVideos} mapped tracks · ${stats.liveStreams} live streams</span>
        </div>
        <button type="button" class="pill-btn secondary" id="btn-clear-cache" style="padding:7px 12px;font-size:12px;">Clear</button>
      </div>
    </div>

    <div class="section-head"><h2>Backup &amp; Wi-Fi Sync</h2></div>
    <div class="setting-group">
      <div class="setting-row">
        <div>
          <strong>Library Backup (.json)</strong>
          <span>Export or restore playlists, liked songs, and EQ</span>
        </div>
        <div class="pwa-sync-btn-row">
          <button type="button" class="pill-btn secondary" id="btn-pwa-export-backup" style="padding:7px 12px;font-size:12px;">Export</button>
          <button type="button" class="pill-btn" id="btn-pwa-import-merge" style="padding:7px 12px;font-size:12px;">Import</button>
        </div>
      </div>
      <div class="pwa-lan-box">
        <div class="pwa-lan-title">Sync with Desktop over Wi-Fi</div>
        <input type="url" class="input-field" id="pwa-lan-url" placeholder="http://192.168.1.10:54321" value="${esc(state.lanSyncUrl)}" />
        <input type="text" inputmode="numeric" maxlength="6" class="input-field" id="pwa-lan-code" placeholder="6-digit pairing code" value="${esc(state.lanSyncCode)}" />
        <div class="pwa-sync-btn-row">
          <button type="button" class="pill-btn" id="btn-pwa-lan-pull" style="padding:8px 14px;font-size:12.5px;flex:1;">Pull from Desktop</button>
          <button type="button" class="pill-btn secondary" id="btn-pwa-lan-push" style="padding:8px 14px;font-size:12.5px;flex:1;">Push to Desktop</button>
        </div>
      </div>
    </div>
  `;
}

// Route detail pages
async function renderRoute(route) {
  const headerBar = (label) => `
    <div class="detail-topbar">
      <button type="button" class="icon-btn" id="btn-route-back" aria-label="Back">${SVG_BACK}</button>
      <span style="font-size:13px;font-weight:700;color:var(--text-secondary);">${esc(label)}</span>
    </div>
  `;

  if (route.type === "liked") {
    const tracks = store.library.likedTracks;
    dom.mainScroll.innerHTML = `
      ${headerBar("Library")}
      <div class="detail-hero">
        <div class="detail-art liked-grad" style="display:grid;place-items:center;color:#fff;">
          <svg viewBox="0 0 24 24" width="44" height="44" fill="currentColor"><path d="M12 20.5l-1.4-1.3C5.4 14.4 2 11.3 2 7.5 2 4.4 4.4 2 7.5 2c1.7 0 3.4.8 4.5 2.1C13.1 2.8 14.8 2 16.5 2 19.6 2 22 4.4 22 7.5c0 3.8-3.4 6.9-8.6 11.7L12 20.5z"/></svg>
        </div>
        <div class="detail-meta">
          <div class="detail-eyebrow">COLLECTION</div>
          <h1 class="detail-title">Liked Songs</h1>
          <div class="detail-sub">${tracks.length} song${tracks.length === 1 ? "" : "s"}</div>
        </div>
      </div>
      ${tracks.length ? `
        <div class="detail-actions">
          <button type="button" class="pill-btn" data-play-list="liked_tracks">Play All</button>
        </div>
        ${renderTrackListHtml(tracks, "liked_tracks")}
      ` : `<div class="empty-state"><strong>No liked songs yet</strong><p>Tap the heart on any track to save it here.</p></div>`}
    `;
    return;
  }

  if (route.type === "recent") {
    const tracks = store.history.recentTracks;
    dom.mainScroll.innerHTML = `
      ${headerBar("Library")}
      <h1 class="page-title">Recently Played</h1>
      ${tracks.length ? `
        <div class="detail-actions">
          <button type="button" class="pill-btn" data-play-list="recent_tracks">Play All</button>
        </div>
        ${renderTrackListHtml(tracks, "recent_tracks")}
      ` : `<div class="empty-state"><strong>No listening history</strong><p>Tracks you play will appear here.</p></div>`}
    `;
    return;
  }

  if (route.type === "stats") {
    const range = state.statsRange || "week";
    const summary = store.getListeningStats(range);
    const hasOtherEvents = summary.totalEvents > 0 && range !== "all";
    const daily = summary.dailyActivity || [];
    const maxSec = Math.max(1, ...daily.map((d) => Number(d.seconds) || 0));
    const playableTopTracks = (summary.topTracks || []).map((t) => ({
      id: t.trackId,
      title: t.title,
      artist: t.artist,
      artistId: t.artistId || "",
      album: t.album || "",
      image: t.image || ""
    }));
    registerTracks("stats_top_tracks", playableTopTracks);

    dom.mainScroll.innerHTML = `
      ${headerBar("Library")}
      <div class="pwa-wrapped-head">
        <div>
          <div class="detail-eyebrow">LOCAL LISTENING STATS</div>
          <h1 class="page-title" style="margin:2px 0 4px;">Pulse Wrapped</h1>
          <div class="detail-sub">100% private · Stored only on this device</div>
        </div>
        <button type="button" class="pill-btn" id="btn-pwa-export-wrapped" ${summary.totalPlays === 0 ? "disabled" : ""}>Share Card</button>
      </div>

      <div class="chip-row pwa-wrapped-ranges" role="tablist" aria-label="Timeframe">
        ${[
          { id: "week", label: "This Week" },
          { id: "month", label: "This Month" },
          { id: "all", label: "All Time" }
        ].map((item) => `
          <button type="button" class="chip ${range === item.id ? "active" : ""}" role="tab" aria-selected="${range === item.id ? "true" : "false"}" data-stats-range="${item.id}">${item.label}</button>
        `).join("")}
      </div>

      ${summary.totalPlays === 0 ? `
        <div class="empty-state">
          <strong>${hasOtherEvents ? "No plays in this timeframe" : "Your Pulse Wrapped starts next"}</strong>
          <p>${hasOtherEvents
            ? "Switch to All Time to view earlier listening activity, or play a song now."
            : "Listen to any song for at least 10 seconds to build your plays, streaks, and top artists locally."}</p>
          ${hasOtherEvents
            ? `<button type="button" class="pill-btn" data-stats-range="all">View All Time</button>`
            : `<button type="button" class="pill-btn" id="btn-wrapped-browse-home">Browse Home</button>`}
        </div>
      ` : `
        <div class="pwa-wrapped-kpis">
          <div class="pwa-kpi-card accent">
            <span class="pwa-kpi-label">Listening Time</span>
            <span class="pwa-kpi-value tabular">${esc(formatListeningDuration(summary.totalSeconds))}</span>
            <span class="pwa-kpi-foot tabular">Avg ${esc(formatListeningDuration(Math.round(summary.totalSeconds / summary.totalPlays)))}/play</span>
          </div>
          <div class="pwa-kpi-card">
            <span class="pwa-kpi-label">Tracks Played</span>
            <span class="pwa-kpi-value tabular">${summary.totalPlays}</span>
            <span class="pwa-kpi-foot tabular">${summary.uniqueTracks} unique</span>
          </div>
          <div class="pwa-kpi-card">
            <span class="pwa-kpi-label">Streak</span>
            <span class="pwa-kpi-value tabular">${summary.currentStreakDays}d</span>
            <span class="pwa-kpi-foot tabular">Best ${summary.longestStreakDays}d</span>
          </div>
          <div class="pwa-kpi-card">
            <span class="pwa-kpi-label">Artists</span>
            <span class="pwa-kpi-value tabular">${summary.uniqueArtists}</span>
            <span class="pwa-kpi-foot tabular">Peak ${esc(formatPeakHour(summary.peakHour))}</span>
          </div>
        </div>

        <div class="pwa-wrapped-card">
          <div class="pwa-wrapped-card-head">
            <h2>Listening Rhythm</h2>
            <span class="tabular">Last ${daily.length}d</span>
          </div>
          <div class="pwa-wrapped-bars">
            ${daily.map((d, idx) => {
              const sec = Number(d.seconds) || 0;
              const pct = sec > 0 ? Math.max(8, Math.round((sec / maxSec) * 100)) : 0;
              const peak = sec > 0 && sec === maxSec;
              const showLbl = daily.length <= 7 || idx % 3 === 0 || idx === daily.length - 1;
              return `
                <div class="pwa-bar-col ${peak ? "peak" : ""} ${sec === 0 ? "empty" : ""}" title="${esc(d.dayKey)}: ${esc(formatListeningDuration(sec))}">
                  <div class="pwa-bar-track"><div class="pwa-bar-fill" style="height:${pct}%"></div></div>
                  <span class="pwa-bar-lbl">${showLbl ? esc(d.label) : ""}</span>
                </div>
              `;
            }).join("")}
          </div>
        </div>

        <div class="pwa-wrapped-card">
          <div class="pwa-wrapped-card-head">
            <h2>Top Artists</h2>
            <span class="tabular">${summary.topArtists.length} ranked</span>
          </div>
          <div class="pwa-rank-list">
            ${summary.topArtists.map((a, idx) => `
              <button type="button" class="pwa-rank-row" data-open-artist="${esc(a.artistId || a.artist)}" data-artist-name="${esc(a.artist)}">
                <span class="pwa-rank-num tabular">${idx + 1}</span>
                <span class="pwa-rank-art round">${a.image ? `<img src="${esc(a.image)}" alt="" loading="lazy" />` : esc((a.artist || "?").slice(0, 2).toUpperCase())}</span>
                <span class="pwa-rank-info">
                  <span class="pwa-rank-name">${esc(a.artist)}</span>
                  <span class="pwa-share-track"><span class="pwa-share-fill" style="width:${Math.max(4, a.sharePct || 0)}%"></span></span>
                </span>
                <span class="pwa-rank-metric tabular">
                  <strong>${esc(formatListeningDuration(a.seconds))}</strong>
                  <span>${a.plays} play${a.plays === 1 ? "" : "s"}</span>
                </span>
              </button>
            `).join("")}
          </div>
        </div>

        <div class="pwa-wrapped-card">
          <div class="pwa-wrapped-card-head">
            <h2>Top Tracks</h2>
            <span>Tap to play</span>
          </div>
          <div class="pwa-rank-list">
            ${summary.topTracks.map((t, idx) => `
              <button type="button" class="pwa-rank-row" data-play-track="${esc(t.trackId)}" data-list-key="stats_top_tracks">
                <span class="pwa-rank-num tabular">${idx + 1}</span>
                <span class="pwa-rank-art">${t.image ? `<img src="${esc(t.image)}" alt="" loading="lazy" />` : esc((t.title || "?").slice(0, 2).toUpperCase())}</span>
                <span class="pwa-rank-info">
                  <span class="pwa-rank-name">${esc(t.title)}</span>
                  <span class="pwa-rank-sub">${esc(t.artist)}</span>
                </span>
                <span class="pwa-rank-metric tabular">
                  <strong>${t.plays} play${t.plays === 1 ? "" : "s"}</strong>
                  <span>${esc(formatListeningDuration(t.seconds))}</span>
                </span>
              </button>
            `).join("")}
          </div>
        </div>

        <div class="pwa-wrapped-footer">
          <span>${summary.totalEvents} local play event${summary.totalEvents === 1 ? "" : "s"}</span>
          <button type="button" class="pill-btn danger-outline" id="btn-pwa-clear-stats">Reset Stats</button>
        </div>
      `}
    `;
    return;
  }

  if (route.type === "playlist") {
    const pl = store.library.playlists.find((p) => p.id === route.id);
    if (!pl) { popRoute(); return; }
    const showFilter = pl.tracks.length > 15;
    dom.mainScroll.innerHTML = `
      ${headerBar("Playlist")}
      <div class="detail-hero">
        <img class="detail-art" src="${esc(pl.image || "./icons/icon-192.png")}" alt="" />
        <div class="detail-meta">
          <div class="detail-eyebrow">${esc(pl.origin || "PLAYLIST")}</div>
          <h1 class="detail-title">${esc(pl.name)}</h1>
          <div class="detail-sub">${pl.tracks.length} track${pl.tracks.length === 1 ? "" : "s"}</div>
        </div>
      </div>
      <div class="detail-actions">
        ${pl.tracks.length ? `<button type="button" class="pill-btn" data-play-list="pl_${esc(pl.id)}">Play All</button>` : ""}
        <button type="button" class="pill-btn ${pl.tracks.length ? "secondary" : ""}" id="btn-pl-add-songs" data-pl-add-songs="${esc(pl.id)}">+ Add Songs</button>
        <button type="button" class="pill-btn danger" data-delete-playlist="${esc(pl.id)}">Delete</button>
      </div>
      ${showFilter ? `
        <div class="search-bar" style="margin-bottom:12px;">
          <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="var(--text-muted)" stroke-width="1.9"><circle cx="9" cy="9" r="5.5"/><line x1="13.2" y1="13.2" x2="17" y2="17"/></svg>
          <input type="search" id="pl-filter-input" placeholder="Filter ${pl.tracks.length} songs..." autocomplete="off" autocorrect="off" spellcheck="false" />
        </div>
      ` : ""}
      <div id="playlist-tracks-root">
        ${pl.tracks.length ? renderTrackListHtml(pl.tracks, `pl_${pl.id}`, { removePlaylistId: pl.id }) : `<div class="empty-state"><strong>Empty playlist</strong><p>Tap + on any track in Home or Search to add songs here.</p></div>`}
      </div>
    `;
    const filterInput = document.getElementById("pl-filter-input");
    if (filterInput) {
      filterInput.addEventListener("input", () => {
        const q = filterInput.value.trim().toLowerCase();
        const filtered = q
          ? pl.tracks.filter((t) =>
              (t.title || "").toLowerCase().includes(q) ||
              (t.artist || "").toLowerCase().includes(q) ||
              (t.album || "").toLowerCase().includes(q)
            )
          : pl.tracks;
        const root = document.getElementById("playlist-tracks-root");
        if (root) {
          root.innerHTML = filtered.length
            ? renderTrackListHtml(filtered, `pl_${pl.id}`, { removePlaylistId: pl.id })
            : `<div class="empty-state"><strong>No matching songs</strong><p>Try a different filter.</p></div>`;
        }
      });
    }
    return;
  }

  // Async catalog routes: artist, album, station
  dom.mainScroll.innerHTML = `
    ${headerBar(route.type === "artist" ? "Artist" : route.type === "album" ? "Album" : "Station")}
    <div class="skeleton-row"></div><div class="skeleton-row"></div><div class="skeleton-row"></div>
  `;

  try {
    if (route.type === "artist") {
      const prof = await catalog.getArtistProfile(route.id);
      if (state.routeStack[state.routeStack.length - 1] !== route) return;
      dom.mainScroll.innerHTML = `
        ${headerBar("Artist")}
        <div class="detail-hero">
          <img class="detail-art round" src="${esc(prof.artist?.image || "./icons/icon-192.png")}" alt="" />
          <div class="detail-meta">
            <div class="detail-eyebrow">ARTIST</div>
            <h1 class="detail-title">${esc(prof.artist?.name || route.name)}</h1>
            <div class="detail-sub">${prof.artist?.fans ? `${prof.artist.fans.toLocaleString()} fans` : "Verified Artist"}</div>
          </div>
        </div>
        <div class="detail-actions">
          ${prof.topTracks.length ? `<button type="button" class="pill-btn" data-play-list="artist_${esc(route.id)}">Play Top</button>` : ""}
          <button type="button" class="pill-btn secondary" data-open-station="${esc(route.id)}" data-station-kind="radio" data-station-title="${esc((prof.artist?.name || route.name) + " Radio")}">Start Radio</button>
        </div>
        <div class="section-head"><h2>Popular</h2></div>
        ${renderTrackListHtml(prof.topTracks, `artist_${route.id}`)}
        ${prof.albums.length ? `
          <div class="section-head"><h2>Albums</h2></div>
          <div class="h-rail">
            ${prof.albums.map((al) => `
              <button type="button" class="mix-card" data-open-album="${esc(al.id)}" data-album-title="${esc(al.title)}">
                <div class="mix-cover"><img src="${esc(al.image || "./icons/icon-192.png")}" alt="" loading="lazy" /></div>
                <div class="card-title">${esc(al.title)}</div>
                <div class="card-sub">${esc(al.year || "Album")}</div>
              </button>
            `).join("")}
          </div>
        ` : ""}
        ${prof.related.length ? `
          <div class="section-head"><h2>Fans Also Like</h2></div>
          <div class="h-rail">
            ${prof.related.map((a) => `
              <button type="button" class="artist-card" data-open-artist="${esc(a.id)}" data-artist-name="${esc(a.name)}">
                <img class="artist-avatar" src="${esc(a.image || "./icons/icon-192.png")}" alt="" loading="lazy" />
                <div class="card-title">${esc(a.name)}</div>
              </button>
            `).join("")}
          </div>
        ` : ""}
      `;
    } else if (route.type === "album") {
      const details = await catalog.getAlbumDetails(route.id);
      if (state.routeStack[state.routeStack.length - 1] !== route) return;
      const saved = store.isAlbumSaved(route.id);
      dom.mainScroll.innerHTML = `
        ${headerBar("Album")}
        <div class="detail-hero">
          <img class="detail-art" src="${esc(details.album?.image || "./icons/icon-192.png")}" alt="" />
          <div class="detail-meta">
            <div class="detail-eyebrow">ALBUM ${details.album?.year ? `· ${esc(details.album.year)}` : ""}</div>
            <h1 class="detail-title">${esc(details.album?.title || route.title)}</h1>
            <div class="detail-sub">${esc(details.album?.artist || "")} · ${details.tracks.length} tracks</div>
          </div>
        </div>
        <div class="detail-actions">
          ${details.tracks.length ? `<button type="button" class="pill-btn" data-play-list="album_${esc(route.id)}">Play Album</button>` : ""}
          <button type="button" class="pill-btn secondary" id="btn-save-album">${saved ? "Saved" : "Save Album"}</button>
        </div>
        ${renderTrackListHtml(details.tracks, `album_${route.id}`)}
      `;
      document.getElementById("btn-save-album")?.addEventListener("click", () => {
        const nowSaved = store.toggleSaveAlbum(details.album);
        showToast(nowSaved ? "Album saved to Library" : "Removed from Library");
        renderRoute(route);
      });
    } else if (route.type === "station") {
      const station = await catalog.getArtistStation(route.artistId, route.kind);
      if (state.routeStack[state.routeStack.length - 1] !== route) return;
      dom.mainScroll.innerHTML = `
        ${headerBar(route.kind === "mix" ? "Mix" : "Radio")}
        <div class="detail-hero">
          <img class="detail-art" src="${esc(station.artist?.image || "./icons/icon-192.png")}" alt="" />
          <div class="detail-meta">
            <div class="detail-eyebrow">${route.kind === "mix" ? "PERSONAL MIX" : "ARTIST RADIO"}</div>
            <h1 class="detail-title">${esc(station.title)}</h1>
            <div class="detail-sub">${esc(station.subtitle)}</div>
          </div>
        </div>
        <div class="detail-actions">
          ${station.tracks.length ? `<button type="button" class="pill-btn" data-play-list="station_${esc(route.artistId)}">Play Radio</button>` : ""}
        </div>
        ${renderTrackListHtml(station.tracks, `station_${route.artistId}`)}
      `;
    }
  } catch (err) {
    dom.mainScroll.innerHTML = `
      ${headerBar("Back")}
      <div class="empty-state">
        <strong>Could not load details</strong>
        <p>${esc(err?.message || "Please try again.")}</p>
      </div>
    `;
  }
}

function renderBeatFrame(ps) {
  backdrop.setBeatEnergy(ps.beatEnergy);
  if (state.nowPlayingOpen) {
    const scale = 1 + ps.beatEnergy * 0.035;
    dom.npArtFrame.style.transform = `scale(${scale.toFixed(4)})`;
    dom.npPulseRing.style.transform = `scale(${(1 + ps.beatEnergy * 0.09).toFixed(4)})`;
    dom.npPulseRing.style.opacity = String((0.18 + ps.beatEnergy * 0.55).toFixed(2));
    drawSpectrum(ps.spectrum);
  }
}

function updateWaveformVisual(displayPos, dur) {
  const progress = dur > 0 ? Math.max(0, Math.min(100, (displayPos / dur) * 100)) : 0;
  dom.miniProgressFill.style.width = `${progress.toFixed(2)}%`;
  dom.npTimeCur.textContent = fmtTime(displayPos);
  dom.npTimeDur.textContent = fmtTime(dur);
  const bars = dom.npWaveform.querySelectorAll(".wf-bar");
  const filledCount = Math.round((progress / 100) * bars.length);
  for (let i = 0; i < bars.length; i++) {
    bars[i].classList.toggle("filled", i < filledCount);
  }
  dom.npWaveform.setAttribute("aria-valuenow", String(Math.round(progress)));
}

function renderPlaybackUi(ps, kind = "state") {
  if (kind === "beat") {
    renderBeatFrame(ps);
    return;
  }

  const track = ps.currentTrack;
  dom.miniPlayer.classList.toggle("hidden", !track);

  if (!track) return;

  const displayPos = state.isScrubbing ? state.scrubPreviewSec : ps.positionSec;
  const miniArtUrl = track.image || "./icons/icon-192.png";
  if (state.lastMiniArt !== miniArtUrl) {
    state.lastMiniArt = miniArtUrl;
    dom.miniArt.src = miniArtUrl;
  }
  dom.miniTitle.textContent = track.title;
  dom.miniSub.textContent = ps.isLoading ? "Resolving audio..." : `${track.artist}${ps.streamBadge ? ` · ${ps.streamBadge}` : ""}`;
  dom.btnMiniLike.classList.toggle("liked", store.isLiked(track.id));

  const playBtnState = ps.isLoading ? "loading" : ps.isPlaying ? "playing" : "paused";
  if (state.lastPlayBtnState !== playBtnState) {
    state.lastPlayBtnState = playBtnState;
    const iconHtml = playBtnState === "loading" ? SVG_SPINNER : playBtnState === "playing" ? SVG_PAUSE : SVG_PLAY;
    const btnLabel = playBtnState === "loading" ? "Loading" : playBtnState === "playing" ? "Pause" : "Play";
    dom.btnMiniPlay.innerHTML = iconHtml;
    dom.btnMiniPlay.setAttribute("aria-label", btnLabel);
    dom.btnNpPlay.innerHTML = iconHtml;
    dom.btnNpPlay.setAttribute("aria-label", btnLabel);
  }

  dom.npStreamBadge.textContent = ps.streamBadge || "HD M4A";
  const npArtUrl = track.image || "./icons/icon-512.png";
  if (state.lastNpArt !== npArtUrl) {
    state.lastNpArt = npArtUrl;
    dom.npArt.src = npArtUrl;
  }
  dom.npTitle.textContent = track.title;
  dom.btnNpArtist.textContent = track.artist;
  dom.btnNpLike.classList.toggle("liked", store.isLiked(track.id));
  dom.btnNpShuffle.classList.toggle("active", ps.shuffle);
  dom.btnNpRepeat.classList.toggle("active", ps.repeatMode !== "off");
  dom.btnNpRepeat.title = `Repeat: ${ps.repeatMode}`;

  if (ps.error) {
    dom.npError.textContent = ps.error;
    dom.npError.classList.remove("hidden");
  } else {
    dom.npError.classList.add("hidden");
  }

  dom.btnNpSleep?.classList.toggle("active", ps.sleepTimerMode !== "off");
  const themesSleepEl = document.getElementById("themes-sleep-status");
  if (themesSleepEl) themesSleepEl.textContent = formatSleepStatus(ps);

  if (state.currentWaveformTrackId !== track.id) {
    state.currentWaveformTrackId = track.id;
    const heights = generateHeartbeatWaveform(track.id, 72);
    dom.npWaveform.innerHTML = heights
      .map((h, idx) => `<span class="wf-bar" data-idx="${idx}" style="height:${Math.round(h * 100)}%"></span>`)
      .join("");
  }
  updateWaveformVisual(displayPos, ps.durationSec);
  renderPwaSkipMarkers(ps);

  renderBeatFrame(ps);
  if (state.nowPlayingOpen) {
    syncPwaLyrics(ps);
  }
}

function pwaLyricsKey(track) {
  return track ? `${(track.artist || "").toLowerCase()}::${(track.title || "").toLowerCase()}` : "";
}

function renderPwaLyricsStage() {
  if (!dom.npLyricsStage) return;
  const track = playback.state.currentTrack;
  if (!track) {
    dom.npLyricsStage.innerHTML = `<div class="np-lyrics-empty"><strong>No track playing</strong><span>Tap a song to view synced lyrics.</span></div>`;
    return;
  }
  if (state.lyricsLoading) {
    dom.npLyricsStage.innerHTML = `<div class="np-lyrics-empty"><strong>Loading lyrics...</strong><span>Searching LRCLIB</span></div>`;
    return;
  }
  const data = state.lyricsData;
  if (!data || !data.found) {
    dom.npLyricsStage.innerHTML = `<div class="np-lyrics-empty"><strong>No lyrics found</strong><span>No lyrics matched "${esc(track.title)}".</span></div>`;
    return;
  }
  if (data.instrumental) {
    dom.npLyricsStage.innerHTML = `<div class="np-lyrics-empty"><strong>Instrumental track</strong><span>No vocals on this track.</span></div>`;
    return;
  }
  if (data.synced && data.lines.length) {
    dom.npLyricsStage.innerHTML = data.lines
      .map(
        (line, idx) =>
          `<button type="button" class="np-lyric-line" dir="auto" data-lyric-ms="${line.timeMs}" data-lyric-idx="${idx}">${esc(line.text || "♪")}</button>`
      )
      .join("");
    state.lyricsActiveIndex = -1;
    syncPwaLyrics(playback.state);
    return;
  }
  dom.npLyricsStage.innerHTML = `<div class="np-lyrics-plain" dir="auto">${esc(data.plainLyrics)}</div>`;
}

async function loadPwaLyrics(track) {
  const key = pwaLyricsKey(track);
  if (!key) {
    state.lyricsTrackKey = "";
    state.lyricsData = null;
    state.lyricsLoading = false;
    renderPwaLyricsStage();
    return;
  }
  if (key === state.lyricsTrackKey && (state.lyricsLoading || state.lyricsData)) return;
  const reqId = ++state.lyricsReqId;
  state.lyricsTrackKey = key;
  state.lyricsLoading = true;
  state.lyricsData = null;
  state.lyricsActiveIndex = -1;
  renderPwaLyricsStage();
  const data = await lyricsClient.fetch(track);
  if (reqId !== state.lyricsReqId) return;
  state.lyricsLoading = false;
  state.lyricsData = data;
  renderPwaLyricsStage();
}

function syncPwaLyrics(ps) {
  if (!state.nowPlayingOpen || !state.npLyricsOpen || !ps.currentTrack) return;
  const key = pwaLyricsKey(ps.currentTrack);
  if (key !== state.lyricsTrackKey) {
    loadPwaLyrics(ps.currentTrack);
    return;
  }
  const data = state.lyricsData;
  if (!data || !data.synced || !data.lines.length || !dom.npLyricsStage) return;
  const idx = findActiveLyricIndex(data.lines, (ps.positionSec || 0) * 1000);
  if (idx === state.lyricsActiveIndex) return;
  state.lyricsActiveIndex = idx;
  const nodes = dom.npLyricsStage.querySelectorAll(".np-lyric-line");
  nodes.forEach((node, i) => {
    node.classList.toggle("active", i === idx);
    node.classList.toggle("past", idx >= 0 && i < idx);
  });
  if (idx >= 0 && nodes[idx]) {
    nodes[idx].scrollIntoView({ behavior: "smooth", block: "center" });
  }
}

function setPwaLyricsOpen(open) {
  state.npLyricsOpen = open;
  dom.npArtStage?.classList.toggle("hidden", open);
  dom.npLyricsStage?.classList.toggle("hidden", !open);
  dom.btnNpLyrics?.classList.toggle("active", open);
  if (open && playback.state.currentTrack) {
    loadPwaLyrics(playback.state.currentTrack);
  }
}

function drawSpectrum(spectrum) {
  const canvas = dom.npSpectrum;
  if (!canvas) return;
  if (!store.settings.visualizerEnabled) {
    canvas.classList.add("hidden");
    return;
  }
  canvas.classList.remove("hidden");
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#8b7dff";
  const count = spectrum.length;
  const gap = 2.5;
  const barW = (w - gap * (count - 1)) / count;
  ctx.fillStyle = accent;
  for (let i = 0; i < count; i++) {
    const val = spectrum[i] || 0.06;
    const bh = Math.max(3, val * (h - 4));
    const x = i * (barW + gap);
    const y = (h - bh) / 2;
    ctx.globalAlpha = 0.35 + val * 0.65;
    ctx.beginPath();
    ctx.roundRect ? ctx.roundRect(x, y, barW, bh, 3) : ctx.rect(x, y, barW, bh);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

function openNowPlaying() {
  if (!playback.state.currentTrack) return;
  state.nowPlayingOpen = true;
  dom.npSheet.classList.remove("hidden");
  renderPlaybackUi(playback.state);
}

function closeNowPlaying() {
  state.nowPlayingOpen = false;
  dom.npSheet.classList.add("hidden");
}

// Bottom Sheets (Queue, Spotify Import, Add to Playlist, New Playlist)
function openSheet(title, html) {
  dom.sheetTitle.textContent = title;
  dom.sheetBody.innerHTML = html;
  dom.sheetOverlay.classList.remove("hidden");
}

function closeSheet() {
  dom.sheetOverlay.classList.add("hidden");
}

function openSleepTimerSheet() {
  const status = formatSleepStatus(playback.state);
  const options = [
    { id: "off", label: "Off", minutes: 0 },
    { id: "15", label: "15 minutes", minutes: 15 },
    { id: "30", label: "30 minutes", minutes: 30 },
    { id: "60", label: "60 minutes", minutes: 60 },
    { id: "end-of-track", label: "End of current track", minutes: 0 }
  ];
  openSheet(
    "Sleep Timer",
    `
      <div class="sleep-sheet-status tabular">Current: <strong>${esc(status)}</strong></div>
      <div class="sleep-option-list">
        ${options
          .map(
            (opt) => `
              <button type="button" class="sleep-option-btn" data-sleep-opt="${esc(opt.id)}" data-sleep-min="${opt.minutes}">
                <span>${esc(opt.label)}</span>
              </button>
            `
          )
          .join("")}
      </div>
    `
  );
}

function openQueueSheet() {
  const q = playback.state.queue;
  const curIdx = playback.state.currentIndex;
  const autoplayOn = store.settings.autoplayEnabled !== false;
  registerTracks("queue_sheet", q);
  openSheet(
    `Up Next (${q.length})`,
    `<div class="setting-group" style="margin-top:0;margin-bottom:8px;">
      <div class="setting-row">
        <div>
          <strong>Endless Radio</strong>
          <span>Auto-queue related songs when queue ends</span>
        </div>
        <button type="button" class="toggle ${autoplayOn ? "on" : ""}" id="sheet-toggle-autoplay" aria-label="Toggle Endless Radio"></button>
      </div>
    </div>` +
      (q.length
        ? q.map((t, idx) => `
          <div class="track-row ${idx === curIdx ? "playing" : ""}" data-queue-idx="${idx}">
            <img class="track-art" src="${esc(t.image || "./icons/icon-192.png")}" alt="" />
            <div class="track-text">
              <div class="track-title">${esc(t.title)}${t.autoQueued ? `<span class="pwa-radio-chip">Radio</span>` : ""}</div>
              <div class="track-artist">${esc(t.artist)}</div>
            </div>
            <div class="track-right">
              <span class="track-dur">${fmtDurationMs(t.durationMs)}</span>
              <button type="button" class="icon-btn sm" data-sheet-add-pl="${esc(t.id)}" aria-label="Add to playlist" title="Add to playlist">${SVG_PLAYLIST_ADD}</button>
            </div>
          </div>
        `).join("")
        : `<div class="empty-state"><strong>Queue is empty</strong><p>Tap any song to start playing.</p></div>`)
  );
}

function openImportSheet() {
  openSheet(
    "Import from Spotify",
    `
      <div style="font-size:13px;color:var(--text-secondary);">
        Zero Spotify Premium or login required. Everything stays saved locally on your iPhone.
      </div>
      <div class="setting-group" style="margin-top:0;">
        <div class="setting-row">
          <div>
            <strong>Exportify CSV or Spotify GDPR JSON</strong>
            <span>Pick a .csv (from exportify.net) or Playlist1.json / YourLibrary.json</span>
          </div>
          <button type="button" class="pill-btn" id="btn-pick-spotify-file" style="padding:8px 14px;font-size:12.5px;">Choose File</button>
        </div>
      </div>
      <label style="font-size:12.5px;font-weight:700;color:var(--text-secondary);margin-top:4px;">Or paste Spotify Track Links (up to 60)</label>
      <input type="text" class="input-field" id="import-pl-name" placeholder="Playlist name (optional)" />
      <textarea class="textarea-field" id="import-links-text" placeholder="https://open.spotify.com/track/...\nspotify:track:..."></textarea>
      <button type="button" class="pill-btn" id="btn-import-links">Import Track Links</button>
    `
  );

  document.getElementById("btn-pick-spotify-file")?.addEventListener("click", () => {
    dom.spotifyFileInput.value = "";
    dom.spotifyFileInput.click();
  });

  document.getElementById("btn-import-links")?.addEventListener("click", async (e) => {
    const btn = e.currentTarget;
    const raw = document.getElementById("import-links-text")?.value || "";
    const name = document.getElementById("import-pl-name")?.value || "";
    btn.disabled = true;
    btn.textContent = "Importing...";
    try {
      const pl = await importBulkSpotifyTrackLinks(raw, catalog, name);
      store.upsertImportedPlaylist(pl);
      closeSheet();
      showToast(`Imported "${pl.name}" (${pl.tracks.length} tracks)`);
      if (state.tab === "library") renderMain();
    } catch (err) {
      showToast(err?.message || "Import failed", true);
      btn.disabled = false;
      btn.textContent = "Import Track Links";
    }
  });
}

function refreshLibraryViewsIfActive(changeType = "all") {
  const activeRoute = state.routeStack[state.routeStack.length - 1];
  if (activeRoute) {
    if (activeRoute.type === "playlist" || activeRoute.type === "liked") {
      if (changeType !== "library" && changeType !== "all") return;
      const prevScroll = dom.mainScroll.scrollTop;
      const prevFilter = activeRoute.type === "playlist"
        ? (document.getElementById("pl-filter-input")?.value || "")
        : "";
      renderRoute(activeRoute);
      if (prevFilter) {
        const nextInput = document.getElementById("pl-filter-input");
        if (nextInput) {
          nextInput.value = prevFilter;
          nextInput.dispatchEvent(new Event("input"));
        }
      }
      dom.mainScroll.scrollTop = prevScroll;
      return;
    }
    if (activeRoute.type === "recent") {
      if (changeType !== "history" && changeType !== "all") return;
      const prevScroll = dom.mainScroll.scrollTop;
      renderRoute(activeRoute);
      dom.mainScroll.scrollTop = prevScroll;
    }
    if (activeRoute.type === "stats") {
      if (changeType !== "stats" && changeType !== "all") return;
      const prevScroll = dom.mainScroll.scrollTop;
      renderRoute(activeRoute);
      dom.mainScroll.scrollTop = prevScroll;
    }
    return;
  }
  if (state.tab === "library") {
    if (changeType === "settings" || changeType === "cache") return;
    const prevScroll = dom.mainScroll.scrollTop;
    renderLibrary();
    dom.mainScroll.scrollTop = prevScroll;
  }
}

function openAddToPlaylistSheet(track) {
  if (!track) return;
  state.pendingPlaylistTrack = { ...track };
  const playlists = store.library.playlists;
  openSheet(
    "Add to Playlist",
    `
      <div class="pl-add-track-banner">
        <img src="${esc(track.image || "./icons/icon-192.png")}" alt="" />
        <div class="track-text">
          <div class="track-title">${esc(track.title)}</div>
          <div class="track-artist">${esc(track.artist)}</div>
        </div>
      </div>
      ${playlists.length ? `
        <div style="font-size:12px;font-weight:700;color:var(--text-secondary);">Choose a playlist</div>
        ${playlists.map((pl) => {
          const alreadyIn = (pl.tracks || []).some((t) => t.id === track.id);
          return `
            <button type="button" class="lib-card-row" data-pick-pl="${esc(pl.id)}">
              <div class="lib-thumb">${pl.image ? `<img src="${esc(pl.image)}" alt="" />` : SVG_PLAYLIST_ADD}</div>
              <div class="track-text">
                <div class="track-title">${esc(pl.name)}</div>
                <div class="track-artist">${(pl.tracks || []).length} track${(pl.tracks || []).length === 1 ? "" : "s"}</div>
              </div>
              <span class="pl-add-pill ${alreadyIn ? "added" : ""}">${alreadyIn ? "Added ✓" : "+ Add"}</span>
            </button>
          `;
        }).join("")}
      ` : `<div style="font-size:12.5px;color:var(--text-secondary);">No playlists yet — create one below to add this song right away.</div>`}
      <div style="font-size:12px;font-weight:700;color:var(--text-secondary);margin-top:${playlists.length ? "6px" : "0"};">Create new playlist</div>
      <form id="quick-create-pl-form" style="display:flex;gap:8px;">
        <input type="text" class="input-field" id="quick-new-pl-name" placeholder="New playlist name..." />
        <button type="submit" class="pill-btn" id="btn-quick-create-pl">Create</button>
      </form>
    `
  );

  document.getElementById("quick-create-pl-form")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const pending = state.pendingPlaylistTrack;
    if (!pending) return;
    const rawName = (document.getElementById("quick-new-pl-name")?.value || "").trim() || "My Playlist";
    const existing = store.findPlaylistByName(rawName);
    if (existing) {
      const added = store.addTrackToPlaylist(existing.id, pending);
      state.pendingPlaylistTrack = null;
      closeSheet();
      refreshLibraryViewsIfActive();
      showToast(added ? `Added to "${existing.name}"` : `Already in "${existing.name}"`);
      return;
    }
    const pl = store.createPlaylist(rawName, [pending]);
    state.pendingPlaylistTrack = null;
    closeSheet();
    refreshLibraryViewsIfActive();
    showToast(`Added to "${pl.name}"`);
  });
}

function buildPlaylistPickerListHtml(playlistId, tracks) {
  const pl = store.library.playlists.find((p) => p.id === playlistId);
  if (!pl) return "";
  if (!tracks.length) {
    return `<div class="empty-state"><strong>No matching songs</strong><p>Search any song or artist above to add it.</p></div>`;
  }
  registerTracks("pl_picker_tracks", tracks);
  const existingIds = new Set((pl.tracks || []).map((t) => t.id));
  return `<div class="pl-picker-list">
    ${tracks.slice(0, 24).map((t) => {
      const inPl = existingIds.has(t.id);
      return `
        <div class="pl-picker-row">
          <img class="track-art" src="${esc(t.image || "./icons/icon-192.png")}" alt="" loading="lazy" />
          <div class="track-text">
            <div class="track-title">${esc(t.title)}</div>
            <div class="track-artist">${esc(t.artist)}</div>
          </div>
          <button type="button" class="pl-add-pill ${inPl ? "added" : ""}" data-picker-add-track="${esc(t.id)}" data-picker-pl-id="${esc(playlistId)}">${inPl ? "Added ✓" : "+ Add"}</button>
        </div>
      `;
    }).join("")}
  </div>`;
}

function collectSuggestedTracksForPicker() {
  const seen = new Set();
  const out = [];
  const pushAll = (list) => {
    for (const t of list || []) {
      if (t && t.id && !seen.has(t.id)) {
        seen.add(t.id);
        out.push(t);
      }
    }
  };
  pushAll(store.library.likedTracks);
  pushAll(store.history.recentTracks);
  if (state.homeFeed) {
    pushAll(state.homeFeed.quickPicks);
    pushAll(state.homeFeed.trending);
  }
  return out;
}

function openAddSongsToPlaylistSheet(playlistId) {
  const pl = store.library.playlists.find((p) => p.id === playlistId);
  if (!pl) return;
  state.pickerPlaylistId = playlistId;
  state.pickerQuery = "";
  const initialTracks = collectSuggestedTracksForPicker();

  openSheet(
    `Add Songs to ${pl.name}`,
    `
      <div class="search-bar" style="margin-bottom:4px;">
        <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="var(--text-muted)" stroke-width="1.9"><circle cx="9" cy="9" r="5.5"/><line x1="13.2" y1="13.2" x2="17" y2="17"/></svg>
        <input type="search" id="pl-picker-search" placeholder="Search songs to add..." autocomplete="off" autocorrect="off" autocapitalize="none" spellcheck="false" />
      </div>
      <div id="pl-picker-results">${buildPlaylistPickerListHtml(playlistId, initialTracks)}</div>
    `
  );

  const inp = document.getElementById("pl-picker-search");
  if (inp) {
    inp.addEventListener("input", () => {
      const q = inp.value.trim();
      state.pickerQuery = q;
      clearTimeout(state.pickerDebounce);
      const root = document.getElementById("pl-picker-results");
      if (!q) {
        state.pickerReqId++;
        if (root) root.innerHTML = buildPlaylistPickerListHtml(playlistId, collectSuggestedTracksForPicker());
        return;
      }
      if (root) root.innerHTML = `<div class="skeleton-row"></div><div class="skeleton-row"></div>`;
      state.pickerDebounce = setTimeout(async () => {
        const reqId = ++state.pickerReqId;
        try {
          const res = await catalog.searchAll(q);
          const tracks = res.tracks.length ? res.tracks : await resolver.searchTracksFallback(q);
          if (reqId !== state.pickerReqId) return;
          const targetRoot = document.getElementById("pl-picker-results");
          if (targetRoot) targetRoot.innerHTML = buildPlaylistPickerListHtml(playlistId, tracks);
        } catch {
          if (reqId !== state.pickerReqId) return;
          const targetRoot = document.getElementById("pl-picker-results");
          if (targetRoot) targetRoot.innerHTML = `<div class="empty-state"><strong>Search failed</strong><p>Check your connection and try again.</p></div>`;
        }
      }, 320);
    });
  }
}

function openCreatePlaylistSheet() {
  openSheet(
    "New Playlist",
    `
      <input type="text" class="input-field" id="create-pl-input" placeholder="Late Night Drive, Gym Mix..." />
      <button type="button" class="pill-btn" id="btn-confirm-create-pl">Create Playlist</button>
    `
  );
  document.getElementById("btn-confirm-create-pl")?.addEventListener("click", () => {
    const name = document.getElementById("create-pl-input")?.value?.trim();
    if (!name) { showToast("Enter a playlist name", true); return; }
    store.createPlaylist(name, []);
    closeSheet();
    showToast(`Created "${name}"`);
    renderMain();
  });
}

// Event delegation
document.querySelectorAll(".nav-tab").forEach((btn) => {
  btn.addEventListener("click", () => switchTab(btn.dataset.tab));
});

dom.btnDismissInstall.addEventListener("click", () => {
  store.dismissInstallBanner();
  dom.installBanner.classList.add("hidden");
});

dom.btnOpenNowPlaying.addEventListener("click", openNowPlaying);
dom.btnNpClose.addEventListener("click", closeNowPlaying);
dom.btnNpQueue.addEventListener("click", openQueueSheet);
dom.btnSheetClose.addEventListener("click", closeSheet);
dom.sheetOverlay.addEventListener("click", (e) => {
  if (e.target === dom.sheetOverlay) closeSheet();
});

dom.btnMiniPlay.addEventListener("click", () => {
  playback.unlockAudioOnGesture();
  playback.togglePlayPause();
});
dom.btnNpPlay.addEventListener("click", () => {
  playback.unlockAudioOnGesture();
  playback.togglePlayPause();
});
dom.btnNpPrev.addEventListener("click", () => playback.previous());
dom.btnNpNext.addEventListener("click", () => playback.next());
dom.btnNpShuffle.addEventListener("click", () => playback.toggleShuffle());
dom.btnNpRepeat.addEventListener("click", () => playback.cycleRepeat());

const toggleCurrentLike = () => {
  const t = playback.state.currentTrack;
  if (!t) return;
  const liked = store.toggleLike(t);
  showToast(liked ? "Saved to Liked Songs" : "Removed from Liked Songs");
  renderPlaybackUi(playback.state);
};
dom.btnMiniAddPl?.addEventListener("click", () => openAddToPlaylistSheet(playback.state.currentTrack));
dom.btnMiniLike.addEventListener("click", toggleCurrentLike);
dom.btnNpLike.addEventListener("click", toggleCurrentLike);
dom.btnNpAddPl.addEventListener("click", () => openAddToPlaylistSheet(playback.state.currentTrack));
dom.btnNpSleep?.addEventListener("click", openSleepTimerSheet);
dom.btnNpLyrics?.addEventListener("click", () => setPwaLyricsOpen(!state.npLyricsOpen));
dom.npLyricsStage?.addEventListener("click", (e) => {
  const btn = e.target.closest("[data-lyric-ms]");
  if (!btn) return;
  const ms = Number(btn.dataset.lyricMs);
  if (Number.isFinite(ms)) playback.seek(ms / 1000);
});
dom.btnNpArtist.addEventListener("click", async () => {
  const t = playback.state.currentTrack;
  if (!t) return;
  const target = await resolveArtistNavigationTarget(t, catalog);
  if (!target) return;
  if (target.kind === "artist") {
    pushRoute({ type: "artist", id: target.id, name: target.name });
  } else {
    closeNowPlaying();
    state.searchQuery = target.query;
    switchTab("search");
    runSearch(target.query);
  }
});

function previewScrubFromEvent(e) {
  const rect = dom.npWaveform.getBoundingClientRect();
  const clientX = e.touches ? e.touches[0].clientX : e.clientX;
  const pct = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
  if (playback.state.durationSec > 0) {
    state.scrubPreviewSec = pct * playback.state.durationSec;
    updateWaveformVisual(state.scrubPreviewSec, playback.state.durationSec);
  }
}
dom.npWaveform.addEventListener("pointerdown", (e) => {
  if (playback.state.durationSec <= 0) return;
  state.isScrubbing = true;
  dom.npWaveform.setPointerCapture?.(e.pointerId);
  previewScrubFromEvent(e);
});
dom.npWaveform.addEventListener("pointermove", (e) => {
  if (state.isScrubbing) previewScrubFromEvent(e);
});
dom.npWaveform.addEventListener("pointerup", (e) => {
  if (!state.isScrubbing) return;
  previewScrubFromEvent(e);
  state.isScrubbing = false;
  if (playback.state.durationSec > 0) {
    playback.seek(state.scrubPreviewSec);
  }
});
dom.npWaveform.addEventListener("pointercancel", () => {
  state.isScrubbing = false;
  renderPlaybackUi(playback.state);
});

dom.backupFileInput?.addEventListener("change", async (e) => {
  const file = e.target.files?.[0];
  e.target.value = "";
  if (!file) return;
  try {
    const parsed = JSON.parse(await file.text());
    const summary = store.importBackupBundle(parsed, state.backupImportMode);
    applyTheme();
    playback.applyEq(store.settings.eqEnabled, store.settings.eqBands);
    renderMain();
    showToast(`Restored ${summary.playlists} playlists, ${summary.likedTracks} liked songs`);
  } catch (err) {
    showToast(err?.message || "Invalid backup JSON", true);
  }
});

dom.spotifyFileInput.addEventListener("change", async (e) => {
  const file = e.target.files?.[0];
  if (!file) return;
  try {
    const raw = await file.text();
    if (file.name.toLowerCase().endsWith(".json")) {
      const lists = importSpotifyGdprJson(file.name, raw);
      let count = 0;
      for (const pl of lists) {
        store.upsertImportedPlaylist(pl);
        count += pl.tracks.length;
      }
      closeSheet();
      showToast(`Imported ${lists.length} playlist(s) (${count} tracks)`);
    } else {
      const pl = importExportifyCsv(file.name, raw);
      store.upsertImportedPlaylist(pl);
      closeSheet();
      showToast(`Imported "${pl.name}" (${pl.tracks.length} tracks)`);
    }
    if (state.tab === "library") renderMain();
  } catch (err) {
    showToast(err?.message || "Could not parse file", true);
  }
});

dom.sheetBody.addEventListener("click", (e) => {
  if (e.target.closest("#sheet-toggle-autoplay")) {
    const next = store.settings.autoplayEnabled === false;
    store.updateSettings({ autoplayEnabled: next });
    openQueueSheet();
    showToast(next ? "Endless Radio enabled" : "Endless Radio paused");
    return;
  }

  const sheetAddPl = e.target.closest("[data-sheet-add-pl]");
  if (sheetAddPl) {
    e.stopPropagation();
    const track = trackRegistry.get(sheetAddPl.dataset.sheetAddPl);
    if (track) openAddToPlaylistSheet(track);
    return;
  }

  const pickerAddBtn = e.target.closest("[data-picker-add-track]");
  if (pickerAddBtn) {
    e.stopPropagation();
    const track = trackRegistry.get(pickerAddBtn.dataset.pickerAddTrack);
    const plId = pickerAddBtn.dataset.pickerPlId;
    const pl = store.library.playlists.find((p) => p.id === plId);
    if (track && pl) {
      const added = store.addTrackToPlaylist(plId, track);
      pickerAddBtn.classList.add("added");
      pickerAddBtn.textContent = "Added ✓";
      refreshLibraryViewsIfActive();
      showToast(added ? `Added to "${pl.name}"` : `Already in "${pl.name}"`);
    }
    return;
  }

  const row = e.target.closest("[data-queue-idx]");
  if (row) {
    playback.playQueueAt(Number(row.dataset.queueIdx));
    closeSheet();
    return;
  }

  const sleepOpt = e.target.closest("[data-sleep-opt]");
  if (sleepOpt) {
    const mode = sleepOpt.dataset.sleepOpt;
    const mins = Number(sleepOpt.dataset.sleepMin) || 0;
    const onDone = (kind) => {
      showToast(kind === "end-of-track" ? "Sleep timer finished after track" : "Sleep timer paused playback");
    };
    if (mode === "off") {
      playback.clearSleepTimer();
      showToast("Sleep timer off");
    } else if (mode === "end-of-track") {
      playback.setSleepTimer("end-of-track", 0, onDone);
      showToast("Sleep timer: End of track");
    } else {
      playback.setSleepTimer("timed", mins, onDone);
      showToast(`Sleep timer set for ${mins}m`);
    }
    closeSheet();
    if (state.tab === "themes") renderThemes();
    return;
  }

  const pickPl = e.target.closest("[data-pick-pl]");
  if (pickPl && state.pendingPlaylistTrack) {
    const plId = pickPl.dataset.pickPl;
    const pl = store.library.playlists.find((p) => p.id === plId);
    const added = store.addTrackToPlaylist(plId, state.pendingPlaylistTrack);
    state.pendingPlaylistTrack = null;
    closeSheet();
    refreshLibraryViewsIfActive();
    showToast(added ? `Added to "${pl?.name || "playlist"}"` : `Already in "${pl?.name || "playlist"}"`);
  }
});

// Main view delegated click handlers
dom.mainScroll.addEventListener("click", (e) => {
  const likeBtn = e.target.closest("[data-like-track]");
  if (likeBtn) {
    e.stopPropagation();
    const track = trackRegistry.get(likeBtn.dataset.likeTrack);
    if (track) {
      const liked = store.toggleLike(track);
      likeBtn.classList.toggle("liked", liked);
      showToast(liked ? "Saved to Liked Songs" : "Removed from Liked Songs");
    }
    return;
  }

  const addPlBtn = e.target.closest("[data-add-pl]");
  if (addPlBtn) {
    e.stopPropagation();
    const track = trackRegistry.get(addPlBtn.dataset.addPl);
    if (track) openAddToPlaylistSheet(track);
    return;
  }

  const startRadioBtn = e.target.closest("[data-start-radio]");
  if (startRadioBtn) {
    e.stopPropagation();
    const track = trackRegistry.get(startRadioBtn.dataset.startRadio);
    if (track) startPwaTrackRadio(track);
    return;
  }

  const removePlBtn = e.target.closest("[data-remove-pl-track]");
  if (removePlBtn) {
    e.stopPropagation();
    store.removeTrackFromPlaylist(removePlBtn.dataset.removePlId, removePlBtn.dataset.removePlTrack);
    refreshLibraryViewsIfActive();
    showToast("Removed from playlist");
    return;
  }

  const playRow = e.target.closest("[data-play-track]");
  if (playRow) {
    const track = trackRegistry.get(playRow.dataset.playTrack);
    const queue = queueRegistry.get(playRow.dataset.listKey) || (track ? [track] : []);
    if (track) {
      playback.playTrack(track, queue);
    }
    return;
  }

  const playListBtn = e.target.closest("[data-play-list]");
  if (playListBtn) {
    const queue = queueRegistry.get(playListBtn.dataset.playList) || [];
    if (queue.length > 0) playback.playTrack(queue[0], queue);
    return;
  }

  const regionBtn = e.target.closest("[data-region]");
  if (regionBtn) {
    state.homeRegion = regionBtn.dataset.region;
    renderHome();
    return;
  }

  const stationBtn = e.target.closest("[data-open-station]");
  if (stationBtn) {
    pushRoute({
      type: "station",
      artistId: stationBtn.dataset.openStation,
      kind: stationBtn.dataset.stationKind || "radio",
      title: stationBtn.dataset.stationTitle || "Radio"
    });
    return;
  }

  const artistBtn = e.target.closest("[data-open-artist]");
  if (artistBtn) {
    pushRoute({ type: "artist", id: artistBtn.dataset.openArtist, name: artistBtn.dataset.artistName || "Artist" });
    return;
  }

  const albumBtn = e.target.closest("[data-open-album]");
  if (albumBtn) {
    pushRoute({ type: "album", id: albumBtn.dataset.openAlbum, title: albumBtn.dataset.albumTitle || "Album" });
    return;
  }

  if (e.target.closest("[data-open-liked]")) { pushRoute({ type: "liked" }); return; }
  if (e.target.closest("[data-open-recent]")) { pushRoute({ type: "recent" }); return; }
  if (e.target.closest("[data-open-stats]")) {
    playback._flushListeningSession(5);
    pushRoute({ type: "stats" });
    return;
  }
  const statsRangeBtn = e.target.closest("[data-stats-range]");
  if (statsRangeBtn) {
    state.statsRange = statsRangeBtn.dataset.statsRange || "week";
    renderMain();
    return;
  }
  if (e.target.closest("#btn-wrapped-browse-home")) {
    switchTab("home");
    return;
  }
  if (e.target.closest("#btn-pwa-export-wrapped")) {
    exportPwaWrappedShareCard();
    return;
  }
  if (e.target.closest("#btn-pwa-clear-stats")) {
    if (!window.confirm("Clear all local listening stats and streaks? This cannot be undone.")) return;
    playback._statsSession = null;
    store.clearListeningStats();
    showToast("Cleared local listening stats");
    return;
  }

  const plBtn = e.target.closest("[data-open-playlist]");
  if (plBtn) { pushRoute({ type: "playlist", id: plBtn.dataset.openPlaylist }); return; }

  const delPlBtn = e.target.closest("[data-delete-playlist]");
  if (delPlBtn) {
    store.deletePlaylist(delPlBtn.dataset.deletePlaylist);
    showToast("Playlist deleted");
    popRoute();
    return;
  }

  const quickSearch = e.target.closest("[data-quick-search]");
  if (quickSearch) {
    state.searchQuery = quickSearch.dataset.quickSearch;
    const inp = document.getElementById("search-input");
    if (inp) inp.value = state.searchQuery;
    runSearch(state.searchQuery);
    return;
  }

  const themeBtn = e.target.closest("[data-select-theme]");
  if (themeBtn) {
    store.updateSettings({ themeId: themeBtn.dataset.selectTheme });
    applyTheme();
    renderThemes();
    showToast(`Theme: ${getThemeById(themeBtn.dataset.selectTheme).name}`);
    return;
  }

  const plAddSongsBtn = e.target.closest("[data-pl-add-songs]");
  if (plAddSongsBtn) { openAddSongsToPlaylistSheet(plAddSongsBtn.dataset.plAddSongs); return; }
  if (e.target.closest("#btn-route-back")) { popRoute(); return; }
  if (e.target.closest("#btn-pl-go-search")) { switchTab("search"); return; }
  if (e.target.closest("#btn-retry-home")) { loadHomeFeed(); return; }
  if (e.target.closest("#btn-home-import") || e.target.closest("#btn-open-import") || e.target.closest("#btn-empty-import")) {
    openImportSheet();
    return;
  }
  if (e.target.closest("#btn-new-playlist")) { openCreatePlaylistSheet(); return; }
  if (e.target.closest("#btn-clear-search")) {
    clearTimeout(state.searchDebounce);
    state.searchRequestId++;
    state.searchQuery = "";
    state.searchLoading = false;
    state.searchResults = null;
    const inp = document.getElementById("search-input");
    if (inp) {
      inp.value = "";
      inp.focus();
    }
    updateSearchResultsOnly();
    return;
  }
  if (e.target.closest("#btn-yt-search-fallback")) { runSearch(state.searchQuery, true); return; }
  if (e.target.closest("#btn-open-sleep-sheet")) {
    openSleepTimerSheet();
    return;
  }
  if (e.target.closest("#toggle-eq")) {
    const enabled = !store.settings.eqEnabled;
    store.updateSettings({ eqEnabled: enabled });
    playback.applyEq(enabled, store.settings.eqBands);
    renderThemes();
    return;
  }
  const eqPresetBtn = e.target.closest("[data-eq-preset]");
  if (eqPresetBtn) {
    const preset = eqPresetBtn.dataset.eqPreset;
    const bands = (EQ_PRESETS[preset] || EQ_PRESETS.flat).slice();
    const enabled = preset !== "flat" ? true : store.settings.eqEnabled;
    store.updateSettings({ eqEnabled: enabled, eqPreset: preset, eqBands: bands });
    playback.applyEq(enabled, bands);
    renderThemes();
    showToast(`EQ: ${eqPresetBtn.textContent}`);
    return;
  }
  if (e.target.closest("#toggle-autoplay")) {
    const next = store.settings.autoplayEnabled === false;
    store.updateSettings({ autoplayEnabled: next });
    renderThemes();
    showToast(next ? "Endless Radio enabled" : "Endless Radio paused");
    return;
  }
  if (e.target.closest("#toggle-sponsorblock")) {
    const next = store.settings.sponsorblockEnabled === false;
    store.updateSettings({ sponsorblockEnabled: next });
    renderThemes();
    renderPwaSkipMarkers(playback.state);
    showToast(next ? "SponsorBlock auto-skip enabled" : "SponsorBlock auto-skip paused");
    return;
  }
  if (e.target.closest("#toggle-loudness")) {
    const next = !store.settings.loudnessNormEnabled;
    store.updateSettings({ loudnessNormEnabled: next });
    playback.applyLoudnessNormalization(next);
    renderThemes();
    showToast(next ? "Volume normalization enabled" : "Volume normalization off");
    return;
  }
  if (e.target.closest("#toggle-motion")) {
    store.updateSettings({ motionEnabled: !store.settings.motionEnabled });
    applyTheme();
    renderThemes();
    return;
  }
  if (e.target.closest("#toggle-visualizer")) {
    store.updateSettings({ visualizerEnabled: !store.settings.visualizerEnabled });
    renderThemes();
    return;
  }
  if (e.target.closest("#btn-clear-cache")) {
    store.clearAudioCache();
    renderThemes();
    showToast("Cleared audio cache");
    return;
  }
  if (e.target.closest("#btn-pwa-export-backup")) {
    const bundle = store.exportBackupBundle();
    const blob = new Blob([JSON.stringify(bundle, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `pulseplay-backup-${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast("Exported backup JSON");
    return;
  }
  if (e.target.closest("#btn-pwa-import-merge")) {
    state.backupImportMode = "merge";
    dom.backupFileInput?.click();
    return;
  }
  if (e.target.closest("#btn-pwa-lan-pull") || e.target.closest("#btn-pwa-lan-push")) {
    const isPush = Boolean(e.target.closest("#btn-pwa-lan-push"));
    const baseUrl = String(document.getElementById("pwa-lan-url")?.value || "").trim().replace(/\/+$/, "");
    const code = String(document.getElementById("pwa-lan-code")?.value || "").replace(/\D/g, "").slice(0, 6);
    state.lanSyncUrl = baseUrl;
    state.lanSyncCode = code;
    if (!/^https?:\/\/[^/\s]+/i.test(baseUrl) || code.length !== 6) {
      showToast("Enter desktop URL and 6-digit code", true);
      return;
    }
    (async () => {
      try {
        if (isPush) {
          const r = await fetch(`${baseUrl}/sync/import`, {
            method: "POST",
            headers: { "Content-Type": "application/json", "X-Sync-Code": code },
            body: JSON.stringify({ mode: "merge", backup: store.exportBackupBundle() })
          });
          const data = await r.json();
          if (!r.ok) throw new Error(data.error || "Push failed");
          showToast(`Pushed to desktop (${data.summary?.playlists || 0} playlists)`);
        } else {
          const r = await fetch(`${baseUrl}/sync/export`, {
            headers: { "X-Sync-Code": code }
          });
          const data = await r.json();
          if (!r.ok) throw new Error(data.error || "Pull failed");
          const summary = store.importBackupBundle(data, "merge");
          applyTheme();
          playback.applyEq(store.settings.eqEnabled, store.settings.eqBands);
          renderMain();
          showToast(`Pulled ${summary.playlists} playlists, ${summary.likedTracks} liked songs`);
        }
      } catch (err) {
        showToast(err?.message || "LAN sync failed", true);
      }
    })();
  }
});

dom.mainScroll.addEventListener("input", (e) => {
  const slider = e.target.closest("[data-eq-band]");
  if (!slider) return;
  const idx = Number(slider.dataset.eqBand);
  const val = Number(slider.value) || 0;
  const bands = sanitizeEqBands(store.settings.eqBands);
  bands[idx] = val;
  store.updateSettings({ eqEnabled: true, eqPreset: "custom", eqBands: bands });
  playback.applyEq(true, bands);
  const lbl = dom.mainScroll.querySelector(`[data-eq-val="${idx}"]`);
  if (lbl) lbl.textContent = val > 0 ? `+${val}` : String(val);
});

dom.mainScroll.addEventListener("submit", (e) => {
  if (e.target.id === "search-form") {
    e.preventDefault();
    clearTimeout(state.searchDebounce);
    const inp = document.getElementById("search-input");
    if (inp) {
      state.searchQuery = inp.value;
      inp.blur();
    }
    runSearch(state.searchQuery);
  }
});

playback.subscribe((ps, kind) => {
  renderPlaybackUi(ps, kind);
  if (kind === "beat") return;
  const curId = ps.currentTrack?.id;
  dom.mainScroll.querySelectorAll(".track-row").forEach((el) => {
    el.classList.toggle("playing", Boolean(curId && el.dataset.playTrack === curId));
  });
});

store.subscribe((_, changeType) => {
  renderPlaybackUi(playback.state);
  refreshLibraryViewsIfActive(changeType);
});

async function loadHomeFeed() {
  state.homeLoading = true;
  state.homeError = null;
  if (state.tab === "home" && state.routeStack.length === 0) renderHome();
  try {
    const feed = await catalog.buildHomeFeed({
      favoriteArtists: store.settings.favoriteArtists,
      history: store.history,
      library: store.library
    });
    if (isHomeFeedEmpty(feed)) {
      state.homeFeed = null;
      state.homeError = "Could not reach catalog. Check your connection and retry.";
    } else {
      state.homeFeed = feed;
    }
    state.homeLoading = false;
  } catch (err) {
    state.homeLoading = false;
    state.homeError = err?.message || "Network error";
  }
  if (state.tab === "home" && state.routeStack.length === 0) renderHome();
}

// Register Service Worker for offline shell & instant launch
if ("serviceWorker" in navigator) {
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("./sw.js").catch(() => {});
  });
}

async function exportPwaWrappedShareCard() {
  const summary = store.getListeningStats(state.statsRange || "week");
  if (!summary || summary.totalPlays === 0) {
    showToast("Play a song first to generate your Wrapped card", true);
    return;
  }
  const canvas = document.createElement("canvas");
  const cs = getComputedStyle(document.documentElement);
  const tok = (name, fallback) => cs.getPropertyValue(name).trim() || fallback;
  const ok = renderWrappedShareCard(canvas, summary, {
    bgOuter: tok("--bg-outer", "#090a0f"),
    bgCard: tok("--bg-card", "#141722"),
    bgElevated: tok("--bg-elevated", "#1c2130"),
    stroke: tok("--stroke-strong", "#32394f"),
    textPrimary: tok("--text-primary", "#f6f7fb"),
    textSecondary: tok("--text-secondary", "#a2a8bc"),
    textMuted: tok("--text-muted", "#6f768c"),
    accent: tok("--accent", "#ff3d68"),
    secondary: tok("--secondary", "#22f0c4"),
    accentFg: tok("--accent-fg", "#ffffff")
  });
  if (!ok) {
    showToast("Canvas export unavailable", true);
    return;
  }
  const filename = `pulseplay-wrapped-${summary.timeframe}.png`;
  try {
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
    if (blob && typeof File !== "undefined" && navigator.share) {
      const file = new File([blob], filename, { type: "image/png" });
      if (!navigator.canShare || navigator.canShare({ files: [file] })) {
        await navigator.share({ files: [file], title: "PulsePlay Wrapped" });
        showToast("Shared Pulse Wrapped card");
        return;
      }
    }
    const url = blob ? URL.createObjectURL(blob) : canvas.toDataURL("image/png");
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    if (blob) setTimeout(() => URL.revokeObjectURL(url), 5000);
    showToast("Saved Pulse Wrapped PNG card");
  } catch (err) {
    if (err?.name === "AbortError") return;
    showToast("Could not export share card", true);
  }
}

window.addEventListener("pagehide", () => {
  playback._flushListeningSession(5);
});

applyTheme();
maybeShowInstallBanner();
renderMain();
loadHomeFeed();
resolver.discoverMirrors().catch(() => {});
