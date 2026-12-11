import {
    PulseEngine,
    ThemeBackdrop,
    attachTapRipple,
    extractAlbumAccentRgb,
    EQ_FREQUENCIES,
    EQ_PRESETS,
} from './pulse-engine.js';

const THEMES = [
    { id: 'cosmic-drift', name: 'Cosmic Drift', sub: 'Stars & asteroids', color: '#8b7dff', rgb: '139, 125, 255', live: true },
    { id: 'aurora-borealis', name: 'Aurora Borealis', sub: 'Northern lights', color: '#2ef2b8', rgb: '46, 242, 184', live: true },
    { id: 'cyber-rain', name: 'Cyber Rain', sub: 'Neon rain & bokeh', color: '#00e5ff', rgb: '0, 229, 255', live: true },
    { id: 'sakura-breeze', name: 'Sakura Breeze', sub: 'Petals & fireflies', color: '#ff8fb8', rgb: '255, 143, 184', live: true },
    { id: 'solar-ember', name: 'Solar Ember', sub: 'Rising fire sparks', color: '#ff6a2b', rgb: '255, 106, 43', live: true },
    { id: 'abyssal-biolume', name: 'Abyssal Biolume', sub: 'Deep sea jellyfish', color: '#24d8ff', rgb: '36, 216, 255', live: true },
    { id: 'velvet-synthwave', name: 'Velvet Synthwave', sub: 'Retro sunset grid & horizon glow', color: '#ff4fd8', rgb: '255, 79, 216', live: true },
    { id: 'emerald-matrix', name: 'Emerald Matrix', sub: 'Digital rain & cyber pulses', color: '#00f59b', rgb: '0, 245, 155', live: true },
    { id: 'crimson-eclipse', name: 'Crimson Eclipse', sub: 'Solar corona & orbiting embers', color: '#ff2e4c', rgb: '255, 46, 76', live: true },
    { id: 'glacial-prism', name: 'Glacial Prism', sub: 'Refracting ice shards & frost', color: '#6ee7ff', rgb: '110, 231, 255', live: true },
    { id: 'golden-mirage', name: 'Golden Mirage', sub: 'Desert dunes & shimmering heat', color: '#f5b942', rgb: '245, 185, 66', live: true },
    { id: 'pulse-coral', name: 'Pulse Coral', color: '#ff3d68', rgb: '255, 61, 104', live: false },
    { id: 'acid-lime', name: 'Acid Lime', color: '#c6ff2e', rgb: '198, 255, 46', live: false },
    { id: 'hot-magenta', name: 'Hot Magenta', color: '#ff2e93', rgb: '255, 46, 147', live: false },
    { id: 'obsidian-emerald', name: 'Spotify Dark', color: '#1ed760', rgb: '30, 215, 96', live: false },
    { id: 'midnight-neon', name: 'Midnight Mint', color: '#22f0c4', rgb: '34, 240, 196', live: false },
    { id: 'catppuccin-mocha', name: 'Catppuccin Rose', color: '#f38ba8', rgb: '243, 139, 168', live: false },
];

const ONBOARDING_GENRES = [
    'Arab Hits',
    'Hip-Hop & Rap',
    'Late Night R&B',
    'Pop Anthems',
    'Egyptian Trap',
    'Electronic / Club',
    'Chill / Lo-Fi',
    'Levantine Pop',
    'Indie & Rock',
    'Workout Energy',
];

const state = {
    view: 'home', // home | liked | playlist | search | artist | album | station | import | themes
    homeFilter: 'all', // all | arab | global | mixes | radio | artists
    expandedShelves: new Set(),
    activePlaylistId: null,
    activeArtist: null,
    activeArtistLoading: false,
    activeAlbum: null,
    activeAlbumLoading: false,
    activeStation: null,
    activeStationLoading: false,

    settings: {
        spotifyClientId: '',
        localMusicDir: '',
        theme: 'pulse-coral',
        customCss: '',
        volume: 0.85,
        onboardingComplete: false,
        favoriteGenres: [],
        favoriteArtists: [],
        eqEnabled: false,
        eqPreset: 'flat',
        eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        crossfadeSec: 0,
        discordRpcEnabled: true,
        discordClientId: '',
        autoplayEnabled: true,
        sponsorblockEnabled: true,
        loudnessNormEnabled: false,
    },
    autoplayLoading: false,
    skipSegments: [],
    skippedSegmentIds: new Set(),
    undoneSegmentIds: new Set(),
    miniPlayerMode: false,
    audioPopoverOpen: false,
    sleepTimerMode: 'off',
    sleepTimerEndsAt: 0,
    crossfadeActive: false,
    crossfadeFadeInNext: false,
    lanSync: { active: false, url: '', baseUrl: '', code: '', expiresAtMs: 0, qrSvg: '' },
    backupImportMode: 'merge',
    obStep: 0,
    obSelectedGenres: new Set(),
    obSelectedArtists: new Set(),
    library: { profile: null, likedTracks: [], playlists: [], albums: [], lastSyncedAt: null },
    discover: {
        topMixes: [],
        stations: [],
        favoriteArtists: [],
        arabTrending: [],
        recommendedToday: [],
        madeForYou: [],
        globalTracks: [],
        globalAlbums: [],
        tracks: [],
        artists: [],
        albums: [],
        loaded: false,
    },
    connected: false,
    appVersion: '1.2.3',
    updateStatus: null,
    updateModalOpen: false,
    redirectUri: 'http://127.0.0.1:43821/callback',
    ytDlp: { available: false, version: '', bundled: false },
    localTrackCount: 0,
    offlineIds: new Set(),
    offlineTracks: [],
    offlineBytes: 0,
    offlineBusyIds: new Set(),
    offlineActiveJobs: 0,
    statsRange: 'week',
    statsSummary: null,
    statsLoading: false,
    statsError: '',

    searchQuery: '',
    searchSource: '',
    searchTopResult: null,
    searchTracks: [],
    searchArtists: [],
    searchAlbums: [],
    searchLoading: false,
    searchError: '',

    rightPanelOpen: true,
    rightTab: 'nowplaying',
    npArtistInfo: null,
    npArtistKey: '',
    lyricsKey: '',
    lyricsReqId: 0,
    lyricsLoading: false,
    lyricsError: '',
    lyricsData: null,
    lyricsActiveIndex: -1,
    pvLyricsOpen: false,

    queue: [],
    queueIndex: -1,
    playSeq: 0,
    shuffle: false,
    repeat: false,
    isResolving: false,
    isMuted: false,
    isSeeking: false,
};

const primaryAudioEl = document.getElementById('audio-el');
const secondaryAudioEl = document.getElementById('audio-el-next');
let audioEl = primaryAudioEl;
let standbyAudioEl = secondaryAudioEl;
const workspaceEl = document.getElementById('sp-workspace');
const rightPanelEl = document.getElementById('right-panel');
const rpNowPlayingBody = document.getElementById('rp-nowplaying-body');
const rpLyricsBody = document.getElementById('rp-lyrics-body');
const rpQueueBody = document.getElementById('rp-queue-body');
const pvLyricsPanel = document.getElementById('pv-lyrics-panel');
const pulseStageEl = document.getElementById('pulse-stage');
const viewRoot = document.getElementById('view-root');
const libScrollEl = document.querySelector('.lib-scroll');
const sidebarPlaylists = document.getElementById('sidebar-playlists');
const sidebarSuggestions = document.getElementById('sidebar-suggestions');
const likedSubEl = document.getElementById('liked-sub');
const downloadsSubEl = document.getElementById('downloads-sub');
const statsSubEl = document.getElementById('stats-sub');
const queueCountEl = document.getElementById('queue-count');
const searchInput = document.getElementById('search-input');
const waveCanvas = document.getElementById('wave-canvas');
const waveScrubber = document.getElementById('wave-scrubber');
const pulseOverlay = document.getElementById('pulse-overlay');
const pvVisualizer = document.getElementById('pv-visualizer');
const volumeBar = document.getElementById('volume-bar');
const timeCurEl = document.getElementById('time-cur');
const timeDurEl = document.getElementById('time-dur');
const iconPlay = document.getElementById('icon-play');
const iconPause = document.getElementById('icon-pause');
const iconSpinner = document.getElementById('icon-spinner');
const pvIconPlay = document.getElementById('pv-icon-play');
const pvIconPause = document.getElementById('pv-icon-pause');
const pvIconSpinner = document.getElementById('pv-icon-spinner');
const toastStack = document.getElementById('toast-stack');
const audioPopoverEl = document.getElementById('audio-popover');
const btnAudioControls = document.getElementById('btn-audio-controls');
const sleepTimerBadge = document.getElementById('sleep-timer-badge');

const EQ_FREQ_LABELS = ['32', '64', '125', '250', '500', '1K', '2K', '4K', '8K', '16K'];
const EQ_PRESET_LIST = [
    { id: 'flat', label: 'Flat' },
    { id: 'bass-boost', label: 'Bass Boost' },
    { id: 'vocal', label: 'Vocal' },
    { id: 'electronic', label: 'Electronic' },
    { id: 'acoustic', label: 'Acoustic' },
    { id: 'late-night', label: 'Late Night' },
];
const SLEEP_OPTIONS = [
    { id: 'off', label: 'Off', minutes: 0 },
    { id: '15', label: '15m', minutes: 15 },
    { id: '30', label: '30m', minutes: 30 },
    { id: '45', label: '45m', minutes: 45 },
    { id: '60', label: '60m', minutes: 60 },
    { id: 'end-of-track', label: 'End of Track', minutes: 0 },
];

let eqSaveTimer = null;
let crossfadeTimer = null;
let sleepTimerInterval = null;
let sleepFadeStarted = false;
let lanSyncInterval = null;

function syncLanTimerLoop() {
    if (lanSyncInterval) {
        clearInterval(lanSyncInterval);
        lanSyncInterval = null;
    }
    if (!state.lanSync.active || !state.lanSync.expiresAtMs) return;
    lanSyncInterval = setInterval(() => {
        const rem = state.lanSync.expiresAtMs - Date.now();
        if (rem <= 0) {
            clearInterval(lanSyncInterval);
            lanSyncInterval = null;
            state.lanSync = { active: false, url: '', baseUrl: '', code: '', expiresAtMs: 0, qrSvg: '' };
            if (state.view === 'themes') renderView();
            toast('LAN sync session expired.');
            return;
        }
        const ttlEl = document.getElementById('lan-sync-ttl');
        if (ttlEl) ttlEl.textContent = `${formatCountdown(rem)} remaining`;
    }, 1000);
}

async function exportDesktopBackup() {
    try {
        const bundle = await api('/api/backup/export');
        const blob = new Blob([JSON.stringify(bundle, null, 2)], { type: 'application/json' });
        const url = URL.createObjectURL(blob);
        const day = new Date().toISOString().slice(0, 10);
        const a = document.createElement('a');
        a.href = url;
        a.download = `pulseplay-backup-${day}.json`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
        toast(`Exported backup (${bundle.library?.playlists?.length || 0} playlists, ${bundle.library?.likedTracks?.length || 0} liked songs).`);
    } catch (err) {
        toast(err.message || 'Could not export backup.', true);
    }
}

async function importDesktopBackupFile(file) {
    if (!file) return;
    const mode = state.backupImportMode === 'replace' ? 'replace' : 'merge';
    if (mode === 'replace') {
        const ok = window.confirm('Replace your entire desktop library, playlists, and listening history with this backup?');
        if (!ok) return;
    }
    try {
        const raw = await file.text();
        const parsed = JSON.parse(raw);
        const res = await api('/api/backup/import', {
            method: 'POST',
            body: JSON.stringify({ mode, backup: parsed }),
        });
        if (res.library) state.library = res.library;
        if (res.settings) {
            state.settings = { ...state.settings, ...res.settings };
            applyThemeToDocument(state.settings.theme, state.settings.customCss);
            applyEqToEngine();
        }
        renderSidebar();
        renderView();
        toast(`Backup imported (${res.summary.playlists} playlists, ${res.summary.likedTracks} liked songs).`);
    } catch (err) {
        toast(err.message || 'Invalid backup file.', true);
    }
}

function formatDbLabel(val) {
    const num = Number(val) || 0;
    const rounded = Math.round(num * 10) / 10;
    if (rounded > 0) return `+${rounded.toFixed(1)}`;
    return rounded.toFixed(1);
}

function formatCountdown(ms) {
    const totalSec = Math.max(0, Math.ceil(ms / 1000));
    const mins = Math.floor(totalSec / 60);
    const secs = totalSec % 60;
    return `${mins}:${String(secs).padStart(2, '0')}`;
}

function normalizedEqBands(bands) {
    const out = [];
    for (let i = 0; i < EQ_FREQUENCIES.length; i++) {
        const v = Number(Array.isArray(bands) ? bands[i] : 0);
        out.push(Number.isFinite(v) ? Math.max(-12, Math.min(12, Math.round(v * 10) / 10)) : 0);
    }
    return out;
}

function updateAudioControlsIndicator() {
    const active =
        Boolean(state.settings.eqEnabled) ||
        Number(state.settings.crossfadeSec || 0) > 0 ||
        state.sleepTimerMode !== 'off';
    btnAudioControls?.classList.toggle('active', active);
    btnAudioControls?.setAttribute('aria-expanded', String(state.audioPopoverOpen));
}

function updateSleepTimerUi() {
    if (!sleepTimerBadge) return;
    let badgeText = '';
    let detailText = 'Off';
    if (state.sleepTimerMode === 'end-of-track') {
        badgeText = 'End';
        detailText = 'Stops after current song';
    } else if (state.sleepTimerMode === 'timed' && state.sleepTimerEndsAt > Date.now()) {
        const rem = state.sleepTimerEndsAt - Date.now();
        badgeText = formatCountdown(rem);
        detailText = `${badgeText} remaining`;
    }
    sleepTimerBadge.textContent = badgeText;
    sleepTimerBadge.classList.toggle('hidden', !badgeText);
    const popCountdown = document.getElementById('audio-pop-sleep-val');
    if (popCountdown) {
        popCountdown.textContent = detailText;
        popCountdown.classList.toggle('active', state.sleepTimerMode !== 'off');
    }
    const viewCountdown = document.getElementById('view-sleep-val');
    if (viewCountdown) {
        viewCountdown.textContent = detailText;
        viewCountdown.classList.toggle('active', state.sleepTimerMode !== 'off');
    }
    updateAudioControlsIndicator();
}

function setSleepTimer(optionId, minutes = 0, silent = false) {
    if (sleepTimerInterval) {
        clearInterval(sleepTimerInterval);
        sleepTimerInterval = null;
    }
    if (sleepFadeStarted) {
        sleepFadeStarted = false;
        if (!state.crossfadeActive) pulseEngine.resetGain(1);
    }
    if (optionId === 'off') {
        state.sleepTimerMode = 'off';
        state.sleepTimerEndsAt = 0;
        updateSleepTimerUi();
        if (state.audioPopoverOpen) renderAudioPopover();
        if (!silent) toast('Sleep timer turned off.');
        return;
    }
    if (optionId === 'end-of-track') {
        state.sleepTimerMode = 'end-of-track';
        state.sleepTimerEndsAt = 0;
        updateSleepTimerUi();
        if (state.audioPopoverOpen) renderAudioPopover();
        if (!silent) toast('Sleep timer set for end of track.');
        return;
    }
    const mins = Math.max(1, Number(minutes) || 0);
    state.sleepTimerMode = 'timed';
    state.sleepTimerEndsAt = Date.now() + mins * 60 * 1000;
    sleepTimerInterval = setInterval(() => {
        const remMs = state.sleepTimerEndsAt - Date.now();
        if (remMs <= 0) {
            clearInterval(sleepTimerInterval);
            sleepTimerInterval = null;
            sleepFadeStarted = false;
            state.sleepTimerMode = 'off';
            state.sleepTimerEndsAt = 0;
            audioEl.pause();
            pulseEngine.resetGain(1);
            updateSleepTimerUi();
            if (state.audioPopoverOpen) renderAudioPopover();
            if (state.view === 'themes') renderView();
            toast('Sleep timer finished — playback paused.');
            return;
        }
        if (remMs <= 6000 && !sleepFadeStarted && !audioEl.paused) {
            sleepFadeStarted = true;
            pulseEngine.ensureAudioGraph();
            pulseEngine.rampGain(0.02, remMs / 1000);
        }
        updateSleepTimerUi();
    }, 1000);
    updateSleepTimerUi();
    if (state.audioPopoverOpen) renderAudioPopover();
    if (!silent) toast(`Sleep timer set for ${mins} minutes.`);
}

function cancelCrossfade(restoreGain = true) {
    if (crossfadeTimer) {
        clearTimeout(crossfadeTimer);
        crossfadeTimer = null;
    }
    state.crossfadeActive = false;
    if (restoreGain) {
        pulseEngine.resetGain(1);
        audioEl.volume = state.isMuted ? 0 : state.settings.volume;
    }
}

function hasNextTrackForCrossfade() {
    if (state.queue.length === 0) return false;
    if (state.repeat) return true;
    if (state.shuffle && state.queue.length > 1) return true;
    return state.queueIndex + 1 < state.queue.length;
}

function applyEqToEngine() {
    state.settings.eqBands = normalizedEqBands(state.settings.eqBands);
    pulseEngine.setEq(state.settings.eqEnabled, state.settings.eqBands);
    pulseEngine.setLoudnessNormalization(Boolean(state.settings.loudnessNormEnabled));
    updateAudioControlsIndicator();
}

function persistAudioSettings(immediate = false) {
    const payload = {
        eqEnabled: Boolean(state.settings.eqEnabled),
        eqPreset: state.settings.eqPreset || 'flat',
        eqBands: normalizedEqBands(state.settings.eqBands),
        crossfadeSec: Math.max(0, Math.min(12, Number(state.settings.crossfadeSec) || 0)),
        loudnessNormEnabled: Boolean(state.settings.loudnessNormEnabled),
        sponsorblockEnabled: state.settings.sponsorblockEnabled !== false,
    };
    clearTimeout(eqSaveTimer);
    const send = () => {
        api('/api/settings', { method: 'POST', body: JSON.stringify(payload) })
            .then((res) => {
                if (res?.settings) state.settings = { ...state.settings, ...res.settings };
            })
            .catch(() => {});
    };
    if (immediate) send();
    else eqSaveTimer = setTimeout(send, 220);
}

function showSkipUndoToast(seg, fromSec) {
    const item = el(
        'div',
        { className: 'toast skip-toast', role: 'status' },
        el('span', { text: `Skipped ${seg.label}` }),
        el('button', {
            className: 'btn ghost sm',
            type: 'button',
            text: 'Undo',
            onclick: () => {
                state.undoneSegmentIds.add(seg.uuid);
                audioEl.currentTime = Math.max(0, fromSec - 0.2);
                item.remove();
            },
        })
    );
    toastStack.appendChild(item);
    setTimeout(() => item.remove(), 5500);
}

async function loadSponsorBlockForTrack(track, seq) {
    state.skipSegments = [];
    state.skippedSegmentIds = new Set();
    state.undoneSegmentIds = new Set();
    pulseEngine.setSkipSegments([], Number.isFinite(audioEl.duration) ? audioEl.duration : (track?.durationMs || 0) / 1000);
    if (!track || state.settings.sponsorblockEnabled === false) return;
    try {
        const qs = new URLSearchParams();
        if (track.youtubeId) qs.set('videoId', track.youtubeId);
        if (track.id) qs.set('trackId', track.id);
        const res = await api(`/api/sponsorblock?${qs.toString()}`);
        if (seq !== state.playSeq) return;
        const segs = Array.isArray(res.segments) ? res.segments : [];
        state.skipSegments = segs;
        const dur = Number.isFinite(audioEl.duration) && audioEl.duration > 0 ? audioEl.duration : (track.durationMs || 0) / 1000;
        pulseEngine.setSkipSegments(segs, dur);
    } catch {}
}

function checkDesktopSponsorSkip(cur, dur) {
    if (state.settings.sponsorblockEnabled === false || state.skipSegments.length === 0) return;
    for (const seg of state.skipSegments) {
        if (state.skippedSegmentIds.has(seg.uuid) || state.undoneSegmentIds.has(seg.uuid)) continue;
        if (cur >= seg.startSec && cur < seg.endSec - 0.35) {
            state.skippedSegmentIds.add(seg.uuid);
            if (dur > 0 && seg.endSec >= dur - 1.2) {
                playNext();
            } else {
                audioEl.currentTime = dur > 0 ? Math.min(dur - 0.25, seg.endSec) : seg.endSec;
            }
            showSkipUndoToast(seg, cur);
            break;
        }
    }
}

function selectEqPreset(presetId) {
    const presetBands = EQ_PRESETS[presetId] || EQ_PRESETS.flat;
    state.settings.eqPreset = presetId;
    state.settings.eqBands = presetBands.slice();
    if (presetId !== 'flat') state.settings.eqEnabled = true;
    applyEqToEngine();
    persistAudioSettings(true);
    if (state.audioPopoverOpen) renderAudioPopover();
    if (state.view === 'themes') renderView();
}

function activeSleepOptionId() {
    if (state.sleepTimerMode === 'off') return 'off';
    if (state.sleepTimerMode === 'end-of-track') return 'end-of-track';
    const remMin = Math.ceil((state.sleepTimerEndsAt - Date.now()) / 60000);
    if (remMin <= 15) return '15';
    if (remMin <= 30) return '30';
    if (remMin <= 45) return '45';
    return '60';
}

function renderAudioPopover() {
    if (!audioPopoverEl) return;
    audioPopoverEl.textContent = '';

    const sleepChips = el('div', { className: 'chip-row' });
    const activeSleep = activeSleepOptionId();
    for (const opt of SLEEP_OPTIONS) {
        const isActive =
            opt.id === 'off'
                ? state.sleepTimerMode === 'off'
                : opt.id === 'end-of-track'
                  ? state.sleepTimerMode === 'end-of-track'
                  : state.sleepTimerMode === 'timed' && activeSleep === opt.id;
        sleepChips.appendChild(
            el('button', {
                className: `audio-chip${isActive ? ' active' : ''}`,
                type: 'button',
                text: opt.label,
                onclick: () => {
                    setSleepTimer(opt.id, opt.minutes);
                    if (state.view === 'themes') renderView();
                },
            })
        );
    }

    const cfVal = el('span', {
        className: `audio-pop-val${state.settings.crossfadeSec > 0 ? ' active' : ''}`,
        text: state.settings.crossfadeSec > 0 ? `${state.settings.crossfadeSec}s` : 'Off',
    });
    const cfSlider = el('input', {
        className: 'audio-range-full',
        type: 'range',
        min: '0',
        max: '12',
        step: '1',
        value: String(state.settings.crossfadeSec || 0),
        'aria-label': 'Crossfade duration in seconds',
    });
    cfSlider.addEventListener('input', () => {
        const sec = Math.max(0, Math.min(12, Number(cfSlider.value) || 0));
        state.settings.crossfadeSec = sec;
        cfVal.textContent = sec > 0 ? `${sec}s` : 'Off';
        cfVal.classList.toggle('active', sec > 0);
        updateAudioControlsIndicator();
        persistAudioSettings(false);
    });
    cfSlider.addEventListener('change', () => {
        persistAudioSettings(true);
        if (state.view === 'themes') renderView();
    });

    const eqSwitch = el('button', {
        className: `eq-switch${state.settings.eqEnabled ? ' on' : ''}`,
        type: 'button',
        role: 'switch',
        'aria-checked': String(Boolean(state.settings.eqEnabled)),
        'aria-label': 'Toggle 10-band equalizer',
        onclick: () => {
            state.settings.eqEnabled = !state.settings.eqEnabled;
            applyEqToEngine();
            persistAudioSettings(true);
            renderAudioPopover();
            if (state.view === 'themes') renderView();
        },
    });

    const presetRow = el('div', { className: 'chip-row' });
    for (const p of EQ_PRESET_LIST) {
        presetRow.appendChild(
            el('button', {
                className: `audio-chip${state.settings.eqPreset === p.id && state.settings.eqEnabled ? ' active' : ''}`,
                type: 'button',
                text: p.label,
                onclick: () => selectEqPreset(p.id),
            })
        );
    }
    if (state.settings.eqPreset === 'custom') {
        presetRow.appendChild(
            el('span', {
                className: `audio-chip${state.settings.eqEnabled ? ' active' : ''}`,
                text: 'Custom',
            })
        );
    }

    audioPopoverEl.append(
        el(
            'div',
            { className: 'audio-pop-head' },
            el('span', { className: 'audio-pop-title', text: 'Audio Controls' }),
            el('button', {
                className: 'audio-chip',
                type: 'button',
                text: '10-Band EQ →',
                onclick: () => {
                    setAudioPopoverOpen(false);
                    navigate('themes');
                },
            })
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Sleep Timer' }),
                el('span', { className: 'audio-pop-val', id: 'audio-pop-sleep-val', text: 'Off' })
            ),
            sleepChips
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Crossfade' }),
                cfVal
            ),
            cfSlider
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Equalizer' }),
                eqSwitch
            ),
            presetRow
        )
    );
    updateSleepTimerUi();
}

function setAudioPopoverOpen(open) {
    state.audioPopoverOpen = Boolean(open);
    audioPopoverEl?.classList.toggle('hidden', !state.audioPopoverOpen);
    if (state.audioPopoverOpen) renderAudioPopover();
    updateAudioControlsIndicator();
}

function el(tag, attrs = {}, ...children) {
    const node = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) {
        if (k === 'className') node.className = v;
        else if (k === 'text') node.textContent = v;
        else if (k.startsWith('on') && typeof v === 'function') node.addEventListener(k.slice(2).toLowerCase(), v);
        else if (v !== undefined && v !== null) node.setAttribute(k, String(v));
    }
    for (const ch of children.flat()) {
        if (ch === null || ch === undefined || ch === false) continue;
        node.appendChild(typeof ch === 'string' ? document.createTextNode(ch) : ch);
    }
    return node;
}

const svgTemplateCache = new Map();

function cloneCachedSvg(key, buildFn) {
    let tpl = svgTemplateCache.get(key);
    if (!tpl) {
        tpl = buildFn();
        svgTemplateCache.set(key, tpl);
    }
    return tpl.cloneNode(true);
}

function svgPlay(size = 18) {
    return cloneCachedSvg(`play:${size}`, () => {
        const ns = 'http://www.w3.org/2000/svg';
        const s = document.createElementNS(ns, 'svg');
        s.setAttribute('viewBox', '0 0 20 20');
        s.setAttribute('width', String(size));
        s.setAttribute('height', String(size));
        s.setAttribute('fill', 'currentColor');
        const p = document.createElementNS(ns, 'polygon');
        p.setAttribute('points', '6,4 16.5,10 6,16');
        s.appendChild(p);
        return s;
    });
}

function svgHeart(size = 15, filled = false) {
    return cloneCachedSvg(`heart:${size}:${filled ? 1 : 0}`, () => {
        const ns = 'http://www.w3.org/2000/svg';
        const s = document.createElementNS(ns, 'svg');
        s.setAttribute('viewBox', '0 0 20 20');
        s.setAttribute('width', String(size));
        s.setAttribute('height', String(size));
        s.setAttribute('fill', filled ? 'currentColor' : 'none');
        s.setAttribute('stroke', 'currentColor');
        s.setAttribute('stroke-width', '1.8');
        const p = document.createElementNS(ns, 'path');
        p.setAttribute('d', 'M10 16.5L4.2 11C2.6 9.4 2.6 6.8 4.3 5.2C5.9 3.7 8.4 4 10 5.8C11.6 4 14.1 3.7 15.7 5.2C17.4 6.8 17.4 9.4 15.8 11L10 16.5Z');
        s.appendChild(p);
        return s;
    });
}

function formatMs(ms) {
    const totalSec = Math.max(0, Math.floor((Number(ms) || 0) / 1000));
    const m = Math.floor(totalSec / 60);
    const s = totalSec % 60;
    return `${m}:${String(s).padStart(2, '0')}`;
}

function formatTotalDuration(tracks) {
    const ms = (tracks || []).reduce((acc, t) => acc + (Number(t.durationMs) || 0), 0);
    const mins = Math.round(ms / 60000);
    if (mins < 60) return `${mins} min`;
    const h = Math.floor(mins / 60);
    const rem = mins % 60;
    return `${h} hr ${rem} min`;
}

function formatFans(n) {
    const num = Number(n) || 0;
    if (num <= 0) return '';
    return `${num.toLocaleString()} fans`;
}

function greetingText() {
    const h = new Date().getHours();
    if (h < 12) return 'Good morning';
    if (h < 18) return 'Good afternoon';
    return 'Good evening';
}

function toast(message, isError = false) {
    const item = el('div', { className: `toast${isError ? ' error' : ''}`, text: message });
    toastStack.appendChild(item);
    setTimeout(() => item.remove(), isError ? 5200 : 3000);
}

const UPDATE_DISMISSED_STORAGE_KEY = 'pulseplay_dismissed_update_ver';
const UPDATE_BACKGROUND_POLL_MS = 15 * 60 * 1000;
let updatePollTimer = null;
let updateBgPollTimer = null;

function formatUpdateMb(bytes) {
    if (!Number.isFinite(bytes) || bytes <= 0) return '0 MB';
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function getDismissedUpdateVersion() {
    try {
        return localStorage.getItem(UPDATE_DISMISSED_STORAGE_KEY) || '';
    } catch {
        return '';
    }
}

function setDismissedUpdateVersion(ver) {
    try {
        if (ver) localStorage.setItem(UPDATE_DISMISSED_STORAGE_KEY, ver);
        else localStorage.removeItem(UPDATE_DISMISSED_STORAGE_KEY);
    } catch {}
}

function parseReleaseHighlights(notes) {
    const raw = String(notes || '').replace(/\r\n/g, '\n');
    const lines = raw.split('\n');
    const highlights = [];
    for (const line of lines) {
        const trimmed = line.trim();
        if (!trimmed) continue;
        if (trimmed.startsWith('#') || trimmed.startsWith('```') || trimmed.startsWith('|')) continue;
        if (/^[0-9a-f]{40,}\s+/i.test(trimmed)) continue;
        const cleaned = trimmed
            .replace(/^[-*•+]\s+/, '')
            .replace(/\*\*([^*]+)\*\*/g, '$1')
            .replace(/`([^`]+)`/g, '$1')
            .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
            .trim();
        if (cleaned.length < 4) continue;
        highlights.push(cleaned);
        if (highlights.length >= 8) break;
    }
    if (highlights.length === 0) {
        highlights.push('Includes reliability fixes, audio improvements, and polish.');
    }
    return highlights;
}

function hasActiveUpdateState(st) {
    if (!st || !st.latestVersion) return false;
    return st.state === 'available' || st.state === 'downloading' || st.state === 'ready' || Boolean(st.stagedReady);
}

function stopUpdatePoll() {
    if (updatePollTimer) {
        clearInterval(updatePollTimer);
        updatePollTimer = null;
    }
}

function syncTopbarUpdatePill() {
    const btn = document.getElementById('btn-topbar-update');
    const label = document.getElementById('topbar-update-label');
    if (!btn || !label) return;
    const st = state.updateStatus;
    if (!hasActiveUpdateState(st)) {
        btn.classList.add('hidden');
        return;
    }
    const ver = st.latestVersion || '';
    const isReady = st.state === 'ready' || Boolean(st.stagedReady);
    const isDownloading = st.state === 'downloading';
    const pct =
        st.totalBytes > 0
            ? Math.min(100, Math.round((st.downloadedBytes / st.totalBytes) * 100))
            : 0;
    if (isDownloading) {
        label.textContent = `Updating ${pct}%`;
        btn.title = `Downloading PulsePlay v${ver} (${pct}%)`;
    } else if (isReady) {
        label.textContent = `Restart v${ver}`;
        btn.title = `PulsePlay v${ver} verified and ready to install`;
    } else {
        label.textContent = `Update v${ver}`;
        btn.title = `PulsePlay v${ver} is available — click to see What's New`;
    }
    btn.classList.remove('hidden');
}

function closeUpdateModal(persistDismiss = true) {
    const ver = state.updateStatus?.latestVersion || '';
    if (persistDismiss && ver) {
        setDismissedUpdateVersion(ver);
    }
    state.updateModalOpen = false;
    const existing = document.getElementById('pulseplay-update-modal');
    if (existing) existing.remove();
}

function openUpdateModal() {
    if (!hasActiveUpdateState(state.updateStatus)) return;
    state.updateModalOpen = true;
    renderUpdateModal();
}

function renderUpdateModal() {
    const existing = document.getElementById('pulseplay-update-modal');
    const st = state.updateStatus;
    if (!state.updateModalOpen || !hasActiveUpdateState(st)) {
        if (existing) existing.remove();
        return;
    }
    const ver = st.latestVersion || '';
    const curVer = st.currentVersion || state.appVersion;
    const isDownloading = st.state === 'downloading';
    const isReady = st.state === 'ready' || Boolean(st.stagedReady);
    const pct =
        st.totalBytes > 0
            ? Math.min(100, Math.round((st.downloadedBytes / st.totalBytes) * 100))
            : 0;
    const highlights = parseReleaseHighlights(st.releaseNotes);

    const notesList = el(
        'ul',
        { className: 'update-modal-notes' },
        ...highlights.map((item) =>
            el(
                'li',
                { className: 'update-modal-note-item' },
                el('span', { className: 'update-modal-bullet', 'aria-hidden': 'true' }),
                el('span', { text: item })
            )
        )
    );

    const overlay = el(
        'div',
        {
            className: 'update-modal',
            id: 'pulseplay-update-modal',
            role: 'dialog',
            'aria-modal': 'true',
            'aria-labelledby': 'update-modal-title',
            onclick: (ev) => {
                if (ev.target === overlay) closeUpdateModal(true);
            },
        },
        el(
            'div',
            { className: 'update-modal-card' },
            el(
                'div',
                { className: 'update-modal-head' },
                el(
                    'div',
                    {},
                    el('div', { className: 'update-modal-kicker', text: 'PULSE PLAY UPDATE' }),
                    el('h2', {
                        className: 'update-modal-title',
                        id: 'update-modal-title',
                        text: isReady ? `v${ver} is ready to install` : `What's New in v${ver}`,
                    }),
                    el(
                        'div',
                        { className: 'update-modal-meta' },
                        el('span', { className: 'update-ver-pill', text: `v${curVer} → v${ver}` }),
                        st.assetSize > 0
                            ? el('span', { className: 'update-status-pill', text: formatUpdateMb(st.assetSize) })
                            : null,
                        isReady
                            ? el('span', { className: 'update-status-pill accent', text: 'SHA-256 VERIFIED' })
                            : null
                    )
                ),
                el('button', {
                    className: 'icon-btn sm',
                    type: 'button',
                    title: 'Close (Esc)',
                    'aria-label': 'Close update dialog',
                    text: '×',
                    onclick: () => closeUpdateModal(true),
                })
            ),
            el(
                'div',
                { className: 'update-modal-body' },
                el('div', { className: 'update-modal-section-label', text: 'Release Highlights' }),
                notesList,
                isDownloading
                    ? el(
                          'div',
                          { className: 'update-modal-progress' },
                          el(
                              'div',
                              { className: 'update-modal-progress-label' },
                              el('span', { text: 'Downloading verified update...' }),
                              el('span', {
                                  text: `${pct}% • ${formatUpdateMb(st.downloadedBytes)} / ${formatUpdateMb(st.totalBytes)}`,
                              })
                          ),
                          el(
                              'div',
                              {
                                  className: 'update-progress-track',
                                  role: 'progressbar',
                                  'aria-valuenow': String(pct),
                                  'aria-valuemin': '0',
                                  'aria-valuemax': '100',
                              },
                              el('div', { className: 'update-progress-fill', style: `width:${pct}%` })
                          )
                      )
                    : null,
                isReady && st.sha256
                    ? el('div', {
                          className: 'update-sha-row',
                          text: `SHA-256: ${st.sha256.slice(0, 16)}...${st.sha256.slice(-12)}`,
                      })
                    : null,
                st.error
                    ? el('p', { className: 'sync-desc error-text', text: st.error })
                    : null
            ),
            el(
                'div',
                { className: 'update-modal-foot' },
                el('button', {
                    className: 'btn ghost',
                    type: 'button',
                    text: 'Later',
                    onclick: () => closeUpdateModal(true),
                }),
                isReady
                    ? el('button', {
                          className: 'btn primary',
                          type: 'button',
                          text: 'Update & Restart',
                          onclick: applyStagedUpdate,
                      })
                    : el('button', {
                          className: 'btn primary',
                          type: 'button',
                          disabled: isDownloading,
                          text: isDownloading ? `Downloading (${pct}%)...` : 'Download & Install',
                          onclick: startUpdateDownload,
                      })
            )
        )
    );

    if (existing) existing.replaceWith(overlay);
    else document.body.appendChild(overlay);
}

function syncUpdateUi(allowAutoOpen = false) {
    const staleToast = document.getElementById('pulseplay-update-toast');
    if (staleToast) staleToast.remove();
    syncTopbarUpdatePill();
    const st = state.updateStatus;
    if (!hasActiveUpdateState(st)) {
        if (state.updateModalOpen) closeUpdateModal(false);
        return;
    }
    const ver = st.latestVersion || '';
    const isPromptable = st.state === 'available' || st.state === 'ready' || Boolean(st.stagedReady);
    const onboardingOpen = !document.getElementById('onboarding-modal')?.classList.contains('hidden');
    if (
        allowAutoOpen &&
        isPromptable &&
        !state.updateModalOpen &&
        !state.miniPlayerMode &&
        !onboardingOpen &&
        getDismissedUpdateVersion() !== ver
    ) {
        state.updateModalOpen = true;
    }
    if (state.updateModalOpen) {
        renderUpdateModal();
    }
}

async function fetchUpdateStatus(allowAutoOpen = false) {
    try {
        const res = await api('/api/update/status');
        state.updateStatus = res.status || null;
        if (state.updateStatus?.currentVersion) {
            state.appVersion = state.updateStatus.currentVersion;
        }
        if (state.updateStatus?.state === 'downloading') {
            ensureUpdatePoll();
        } else {
            stopUpdatePoll();
        }
        syncUpdateUi(allowAutoOpen);
        if (state.view === 'themes') renderView();
    } catch {
        stopUpdatePoll();
    }
}

function ensureUpdatePoll() {
    if (updatePollTimer) return;
    updatePollTimer = setInterval(() => {
        fetchUpdateStatus(true);
    }, 450);
}

function startUpdateBackgroundPoll() {
    if (updateBgPollTimer) return;
    updateBgPollTimer = setInterval(() => {
        fetchUpdateStatus(true);
    }, UPDATE_BACKGROUND_POLL_MS);
}

async function checkForUpdatesManual() {
    state.updateStatus = {
        ...(state.updateStatus || { currentVersion: state.appVersion }),
        state: 'checking',
        error: null,
    };
    if (state.view === 'themes') renderView();
    try {
        const res = await api('/api/update/check', { method: 'POST' });
        state.updateStatus = res.status || null;
        const st = state.updateStatus;
        if (hasActiveUpdateState(st)) {
            state.updateModalOpen = true;
        }
        syncUpdateUi(true);
        if (state.view === 'themes') renderView();
        if (st?.state === 'up_to_date') {
            toast(`PulsePlay v${st.currentVersion} is up to date.`);
        } else if (st?.error) {
            toast(st.error, true);
        }
    } catch (e) {
        toast(e.message || 'Update check failed.', true);
        if (state.view === 'themes') renderView();
    }
}

async function startUpdateDownload() {
    try {
        const res = await api('/api/update/download', { method: 'POST' });
        state.updateStatus = res.status || null;
        ensureUpdatePoll();
        syncUpdateUi(false);
        if (state.view === 'themes') renderView();
        toast('Downloading verified update in background...');
    } catch (e) {
        toast(e.message || 'Could not start update download.', true);
    }
}

async function applyStagedUpdate() {
    try {
        toast('Installing update and restarting PulsePlay...');
        await api('/api/update/apply', { method: 'POST' });
    } catch (e) {
        toast(e.message || 'Could not install update.', true);
    }
}

async function api(path, options = {}) {
    const res = await fetch(path, {
        headers: options.body ? { 'Content-Type': 'application/json' } : undefined,
        ...options,
    });
    const data = await res.json().catch(() => ({}));
    if (!res.ok || data.ok === false) {
        throw new Error(data.error || `Request failed (${res.status})`);
    }
    return data;
}

let likedIdSet = new Set();
let likedTracksCacheRef = null;
let likedTracksCacheLen = -1;

function getLikedIdSet() {
    const list = state.library?.likedTracks;
    if (!Array.isArray(list)) {
        if (likedIdSet.size > 0) likedIdSet = new Set();
        likedTracksCacheRef = null;
        likedTracksCacheLen = 0;
        return likedIdSet;
    }
    if (list !== likedTracksCacheRef || list.length !== likedTracksCacheLen) {
        likedIdSet = new Set();
        for (let i = 0; i < list.length; i++) {
            const id = list[i]?.id;
            if (id) likedIdSet.add(id);
        }
        likedTracksCacheRef = list;
        likedTracksCacheLen = list.length;
    }
    return likedIdSet;
}

function isTrackLiked(trackId) {
    if (!trackId) return false;
    return getLikedIdSet().has(trackId);
}

async function toggleLikeTrack(track) {
    if (!track || !track.id) return;
    try {
        const res = await api('/api/liked/toggle', {
            method: 'POST',
            body: JSON.stringify({ track }),
        });
        state.library = res.library;
        renderSidebar();
        updateNowPlayingLikeBtn();
        renderRightNowPlaying();
        if (state.view === 'liked') {
            renderView();
        } else {
            document.querySelectorAll(`.heart-btn[data-track-id="${CSS.escape(track.id)}"]`).forEach((btn) => {
                btn.classList.toggle('liked', res.liked);
                btn.textContent = '';
                btn.appendChild(svgHeart(15, res.liked));
            });
        }
        toast(res.liked ? `Saved "${track.title}" to Liked Songs` : `Removed "${track.title}" from Liked Songs`);
    } catch (e) {
        toast(e.message, true);
    }
}

function applyThemeToDocument(themeId, customCss) {
    const chosen = THEMES.find((t) => t.id === themeId) || THEMES.find((t) => t.id === 'pulse-coral') || THEMES[0];
    document.documentElement.setAttribute('data-theme', chosen.id);
    if (chosen.live) {
        document.documentElement.setAttribute('data-live-theme', 'true');
    } else {
        document.documentElement.removeAttribute('data-live-theme');
    }
    if (!currentTrack()) {
        document.documentElement.style.setProperty('--dynamic-rgb', chosen.rgb);
    }
    if (typeof themeBackdrop !== 'undefined' && themeBackdrop) {
        themeBackdrop.setTheme(chosen.id);
    }
    const styleEl = document.getElementById('user-custom-css');
    if (styleEl) styleEl.textContent = customCss || '';
    pulseEngine?.refreshThemeColors(true);
}

function createPulseLoader(label = 'Tuning the beat...') {
    return el(
        'div',
        { className: 'pulse-loader' },
        el('div', { className: 'pulse-loader-bars', 'aria-hidden': 'true' }, el('span'), el('span'), el('span'), el('span')),
        el('span', { text: label })
    );
}

function updatePulseOverlayUi(track) {
    const artEl = document.getElementById('pv-art');
    const titleEl = document.getElementById('pv-title');
    const artistEl = document.getElementById('pv-artist');
    if (!track) {
        titleEl.textContent = 'Nothing playing';
        artistEl.textContent = 'Pick a track to feel the pulse';
        artEl.textContent = '';
        return;
    }
    titleEl.textContent = track.title;
    artistEl.textContent = track.artist;
    artEl.textContent = '';
    if (track.image) artEl.appendChild(el('img', { src: track.image, alt: track.title }));
}

async function adaptAccentToAlbumArt(imageUrl) {
    const rgb = await extractAlbumAccentRgb(imageUrl);
    if (rgb) {
        document.documentElement.style.setProperty('--dynamic-rgb', rgb);
    } else {
        const chosen = THEMES.find((t) => t.id === state.settings.theme) || THEMES[0];
        document.documentElement.style.setProperty('--dynamic-rgb', chosen.rgb);
    }
    pulseEngine?.refreshThemeColors(true);
}

function syncEqualizerState() {
    document.querySelectorAll('.eq-bars').forEach((eq) => {
        eq.classList.toggle('paused', audioEl.paused);
    });
}

function currentTrack() {
    return state.queueIndex >= 0 && state.queueIndex < state.queue.length
        ? state.queue[state.queueIndex]
        : null;
}

function updatePlayButtonUi() {
    const resolving = Boolean(state.isResolving);
    const paused = audioEl.paused;

    const pairs = [
        [iconPlay, iconPause, iconSpinner],
        [pvIconPlay, pvIconPause, pvIconSpinner],
    ];
    for (const [playEl, pauseEl, spinEl] of pairs) {
        if (!playEl || !pauseEl || !spinEl) continue;
        playEl.classList.toggle('hidden', resolving || !paused);
        pauseEl.classList.toggle('hidden', resolving || paused);
        spinEl.classList.toggle('hidden', !resolving);
    }
}

function updateNowPlayingLikeBtn() {
    const t = currentTrack();
    const btn = document.getElementById('btn-np-like');
    const liked = t ? isTrackLiked(t.id) : false;
    btn.classList.toggle('liked', liked);
    btn.textContent = '';
    btn.appendChild(svgHeart(16, liked));
}

async function fetchNowPlayingArtist(track) {
    if (!track) {
        state.npArtistInfo = null;
        state.npArtistKey = '';
        renderRightNowPlaying();
        return;
    }
    const primaryArtist = String(track.artist || '').split(',')[0].trim();
    const key = track.artistId ? `id:${track.artistId}` : `name:${primaryArtist.toLowerCase()}`;
    if (!primaryArtist || key === state.npArtistKey) {
        renderRightNowPlaying();
        return;
    }
    state.npArtistKey = key;
    state.npArtistInfo = {
        id: track.artistId || '',
        name: primaryArtist,
        image: track.artistImage || '',
        fans: 0,
        loading: true,
    };
    renderRightNowPlaying();

    try {
        const qs = track.artistId
            ? `id=${encodeURIComponent(track.artistId)}`
            : `name=${encodeURIComponent(primaryArtist)}`;
        const res = await api(`/api/artist?${qs}`);
        if (state.npArtistKey !== key) return;
        state.npArtistInfo = { ...res.artist, loading: false };
        renderRightNowPlaying();
    } catch {
        if (state.npArtistKey === key && state.npArtistInfo) {
            state.npArtistInfo.loading = false;
            renderRightNowPlaying();
        }
    }
}

function formatBytes(bytes) {
    const n = Number(bytes) || 0;
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    return `${(n / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function svgRadio(size = 15) {
    return cloneCachedSvg(`radio:${size}`, () => {
        const ns = 'http://www.w3.org/2000/svg';
        const svg = document.createElementNS(ns, 'svg');
        svg.setAttribute('viewBox', '0 0 20 20');
        svg.setAttribute('width', String(size));
        svg.setAttribute('height', String(size));
        svg.setAttribute('fill', 'none');
        svg.setAttribute('stroke', 'currentColor');
        svg.setAttribute('stroke-width', '1.7');
        svg.setAttribute('stroke-linecap', 'round');
        const c = document.createElementNS(ns, 'circle');
        c.setAttribute('cx', '10');
        c.setAttribute('cy', '10');
        c.setAttribute('r', '2');
        c.setAttribute('fill', 'currentColor');
        c.setAttribute('stroke', 'none');
        const p1 = document.createElementNS(ns, 'path');
        p1.setAttribute('d', 'M6.8 6.8a4.6 4.6 0 0 0 0 6.4M13.2 6.8a4.6 4.6 0 0 1 0 6.4');
        const p2 = document.createElementNS(ns, 'path');
        p2.setAttribute('d', 'M4.2 4.2a8.2 8.2 0 0 0 0 11.6M15.8 4.2a8.2 8.2 0 0 1 0 11.6');
        svg.append(c, p1, p2);
        return svg;
    });
}

function svgDownload(size = 15, pinned = false) {
    return cloneCachedSvg(`download:${size}:${pinned ? 1 : 0}`, () => {
        const ns = 'http://www.w3.org/2000/svg';
        const s = document.createElementNS(ns, 'svg');
        s.setAttribute('viewBox', '0 0 20 20');
        s.setAttribute('width', String(size));
        s.setAttribute('height', String(size));
        s.setAttribute('fill', 'none');
        s.setAttribute('stroke', 'currentColor');
        s.setAttribute('stroke-width', '1.9');
        s.setAttribute('stroke-linecap', 'round');
        s.setAttribute('stroke-linejoin', 'round');
        const p = document.createElementNS(ns, 'path');
        p.setAttribute('d', pinned ? 'M4.5 10.5L8.2 14.2L15.5 6.5' : 'M10 3.5V12.5M6.5 9.5L10 13L13.5 9.5M4 15.5H16');
        s.appendChild(p);
        return s;
    });
}

function isTrackOffline(trackId) {
    return Boolean(trackId && state.offlineIds.has(trackId));
}

function updateNowPlayingDownloadBtn() {
    const btn = document.getElementById('btn-np-download');
    if (!btn) return;
    const t = currentTrack();
    const pinned = Boolean(t && isTrackOffline(t.id));
    const busy = Boolean(t && state.offlineBusyIds.has(t.id));
    btn.classList.toggle('pinned', pinned);
    btn.classList.toggle('busy', busy);
    btn.title = pinned ? 'Remove Offline Copy' : 'Download for Offline Playback';
    btn.textContent = '';
    btn.appendChild(svgDownload(15, pinned));
}

function refreshOfflineButtons(trackId) {
    const pinned = isTrackOffline(trackId);
    const busy = state.offlineBusyIds.has(trackId);
    if (trackId) {
        document.querySelectorAll(`.dl-btn[data-track-id="${CSS.escape(trackId)}"]`).forEach((btn) => {
            btn.classList.toggle('pinned', pinned);
            btn.classList.toggle('busy', busy);
            btn.title = pinned ? 'Remove Offline Copy' : 'Download for Offline Playback';
            btn.textContent = '';
            btn.appendChild(svgDownload(14, pinned));
        });
    }
    updateNowPlayingDownloadBtn();
    renderSidebar();
}

let offlinePollTimer = null;
async function refreshDownloadsState() {
    try {
        const res = await api('/api/downloads');
        state.offlineIds = new Set(res.offlineIds || []);
        state.offlineTracks = res.tracks || [];
        state.offlineBytes = res.totalBytes || 0;
        state.offlineActiveJobs = res.activeJobs || 0;
        updateNowPlayingDownloadBtn();
        renderSidebar();
        if (state.view === 'downloads') renderView();
        else {
            document.querySelectorAll('.dl-btn[data-track-id]').forEach((btn) => {
                const tid = btn.getAttribute('data-track-id');
                const pinned = isTrackOffline(tid);
                btn.classList.toggle('pinned', pinned);
                btn.title = pinned ? 'Remove Offline Copy' : 'Download for Offline Playback';
                btn.textContent = '';
                btn.appendChild(svgDownload(14, pinned));
            });
        }
        if (state.offlineActiveJobs > 0 && !offlinePollTimer) {
            offlinePollTimer = setInterval(refreshDownloadsState, 2200);
        } else if (state.offlineActiveJobs === 0 && offlinePollTimer) {
            clearInterval(offlinePollTimer);
            offlinePollTimer = null;
        }
    } catch {}
}

async function toggleOfflineTrack(track) {
    if (!track || !track.id) return;
    if (state.offlineBusyIds.has(track.id)) return;
    state.offlineBusyIds.add(track.id);
    refreshOfflineButtons(track.id);
    try {
        if (isTrackOffline(track.id)) {
            const res = await api('/api/downloads/remove', {
                method: 'POST',
                body: JSON.stringify({ trackId: track.id }),
            });
            state.offlineIds = new Set(res.offlineIds || []);
            state.offlineBytes = res.totalBytes || 0;
            state.offlineTracks = state.offlineTracks.filter((r) => r.id !== track.id);
            toast(`Removed "${track.title}" from Downloads`);
            if (state.view === 'downloads') renderView();
        } else {
            toast(`Downloading "${track.title}" for offline playback...`);
            const res = await api('/api/downloads/pin', {
                method: 'POST',
                body: JSON.stringify({ track }),
            });
            state.offlineIds = new Set(res.offlineIds || []);
            state.offlineBytes = res.totalBytes || 0;
            if (res.entry) {
                state.offlineTracks = [res.entry, ...state.offlineTracks.filter((r) => r.id !== res.entry.id)];
            }
            toast(`Saved "${track.title}" offline`);
            if (state.view === 'downloads') renderView();
        }
    } catch (e) {
        toast(e.message || 'Offline download failed', true);
    } finally {
        state.offlineBusyIds.delete(track.id);
        refreshOfflineButtons(track.id);
    }
}

async function downloadPlaylistOffline(tracks, label = 'playlist') {
    if (!tracks || tracks.length === 0) return;
    try {
        const res = await api('/api/downloads/pin-playlist', {
            method: 'POST',
            body: JSON.stringify({ tracks }),
        });
        state.offlineIds = new Set(res.offlineIds || []);
        state.offlineBytes = res.totalBytes || 0;
        state.offlineActiveJobs = res.activeJobs || 0;
        if (res.queued === 0) {
            toast(`All ${res.alreadyDownloaded} songs in ${label} are already saved offline`);
        } else {
            toast(`Downloading ${res.queued} songs from ${label} in background...`);
            if (!offlinePollTimer) {
                offlinePollTimer = setInterval(refreshDownloadsState, 2200);
            }
        }
        renderSidebar();
    } catch (e) {
        toast(e.message || 'Could not queue offline download', true);
    }
}

function updateNowPlayingBar(track, sourceLabel = '') {
    const coverBox = document.getElementById('np-cover');
    const titleEl = document.getElementById('np-title');
    const artistEl = document.getElementById('np-artist');
    const srcEl = document.getElementById('np-source');

    if (!track) {
        titleEl.textContent = 'Nothing playing';
        artistEl.textContent = 'Search or pick a song';
        srcEl.classList.add('hidden');
        updateNowPlayingLikeBtn();
        renderRightNowPlaying();
        return;
    }

    titleEl.textContent = track.title;
    artistEl.textContent = track.artist;
    coverBox.textContent = '';
    if (track.image) {
        coverBox.appendChild(el('img', { src: track.image, alt: '' }));
    } else {
        coverBox.appendChild(el('span', { text: track.title.slice(0, 1).toUpperCase() }));
    }

    if (sourceLabel) {
        srcEl.textContent = sourceLabel;
        srcEl.classList.remove('hidden');
    } else {
        srcEl.classList.add('hidden');
    }

    updateNowPlayingLikeBtn();
    updateNowPlayingDownloadBtn();
    updatePulseOverlayUi(track);
    adaptAccentToAlbumArt(track.image);
    fetchNowPlayingArtist(track);

    if ('mediaSession' in navigator) {
        navigator.mediaSession.metadata = new MediaMetadata({
            title: track.title,
            artist: track.artist,
            album: track.album || 'PulsePlay',
            artwork: track.image ? [{ src: track.image, sizes: '300x300', type: 'image/jpeg' }] : [],
        });
    }
}

function renderRightNowPlaying() {
    rpNowPlayingBody.textContent = '';
    const track = currentTrack();
    if (!track) {
        rpNowPlayingBody.appendChild(
            el(
                'div',
                { className: 'empty-box' },
                el('h3', { text: 'Nothing playing' }),
                el('p', { text: 'Play any song to see album artwork and the artist portrait card here.' })
            )
        );
        return;
    }

    const cover = el('div', { className: 'rp-cover' });
    if (track.image) cover.appendChild(el('img', { src: track.image, alt: '' }));
    else cover.textContent = track.title.slice(0, 2).toUpperCase();

    const liked = isTrackLiked(track.id);
    const heartBtn = el(
        'button',
        {
            className: `icon-btn heart-btn${liked ? ' liked' : ''}`,
            type: 'button',
            title: liked ? 'Remove from Liked Songs' : 'Save to Liked Songs',
            onclick: () => toggleLikeTrack(track),
        },
        svgHeart(18, liked)
    );

    const headRow = el(
        'div',
        { style: 'display:flex;align-items:flex-start;justify-content:space-between;gap:8px;' },
        el(
            'div',
            { style: 'min-width:0;' },
            el('div', { className: 'rp-track-title', text: track.title }),
            el('button', {
                className: 'artist-inline-btn rp-track-artist',
                type: 'button',
                text: track.artist,
                onclick: () => openArtistPage({ id: track.artistId, name: track.artist }),
            })
        ),
        el(
            'div',
            { style: 'display:flex;align-items:center;gap:4px;' },
            el(
                'button',
                {
                    className: 'icon-btn sm',
                    type: 'button',
                    title: 'Start Radio from this song',
                    onclick: () => startTrackRadio(track),
                },
                svgRadio(16)
            ),
            heartBtn
        )
    );

    rpNowPlayingBody.append(cover, headRow);

    // About the Artist card with real portrait photo
    const art = state.npArtistInfo;
    if (art && art.name) {
        const photoBox = el('div', { className: 'artist-about-photo' });
        if (art.image) {
            photoBox.appendChild(el('img', { src: art.image, alt: art.name }));
        } else {
            photoBox.appendChild(
                el('div', {
                    style: 'height:100%;display:flex;align-items:center;justify-content:center;font-size:38px;font-weight:800;color:var(--text-muted);',
                    text: art.name.slice(0, 2).toUpperCase(),
                })
            );
        }
        photoBox.appendChild(el('span', { className: 'artist-about-label', text: 'About the artist' }));

        const aboutCard = el(
            'div',
            { className: 'artist-about-card' },
            photoBox,
            el(
                'div',
                { className: 'artist-about-body' },
                el('div', { className: 'artist-about-name', text: art.name }),
                art.fans > 0 ? el('div', { className: 'artist-about-fans', text: formatFans(art.fans) }) : null,
                el(
                    'div',
                    { style: 'margin-top:6px;' },
                    el('button', {
                        className: 'btn ghost',
                        type: 'button',
                        text: 'View Artist Page',
                        onclick: () => openArtistPage({ id: art.id, name: art.name }),
                    })
                )
            )
        );
        rpNowPlayingBody.appendChild(aboutCard);
    }
}

function normalizeTrackDedupeKey(track) {
    if (!track) return '';
    const artist = String(track.artist || '').split(/[,&]|feat\.|ft\.|\sx\s/i)[0].trim().toLowerCase();
    const title = String(track.title || '').split('(')[0].split('[')[0].trim().toLowerCase();
    return `${artist}::${title}`.replace(/\s+/g, ' ').trim();
}

function collectAutoplayExclusions() {
    const idSet = new Set();
    const keySet = new Set();
    for (const t of state.queue || []) {
        if (t?.id) idSet.add(t.id);
        const k = normalizeTrackDedupeKey(t);
        if (k) keySet.add(k);
    }
    return {
        excludeIds: Array.from(idSet).slice(0, 220),
        excludeKeys: Array.from(keySet).slice(0, 220),
    };
}

async function setAutoplayEnabled(next) {
    const value = Boolean(next);
    state.settings.autoplayEnabled = value;
    renderQueue();
    if (state.view === 'themes') renderView();
    try {
        const res = await api('/api/settings', {
            method: 'POST',
            body: JSON.stringify({ autoplayEnabled: value }),
        });
        state.settings = { ...state.settings, ...(res.settings || {}) };
        toast(value ? 'Endless Radio enabled.' : 'Endless Radio paused.');
    } catch (e) {
        toast(e.message || 'Could not save Autoplay setting.', true);
    }
}

async function extendQueueWithAutoplay(seedTrack, playAppended = false) {
    if (!seedTrack || state.autoplayLoading) return false;
    state.autoplayLoading = true;
    renderQueue();
    try {
        const { excludeIds, excludeKeys } = collectAutoplayExclusions();
        const res = await api('/api/autoplay', {
            method: 'POST',
            body: JSON.stringify({
                trackId: seedTrack.id || '',
                artistId: seedTrack.artistId || '',
                artist: seedTrack.artist || '',
                title: seedTrack.title || '',
                excludeIds,
                excludeKeys,
                limit: 12,
            }),
        });
        const incoming = (res.tracks || []).map((t) => ({ ...t, autoQueued: true }));
        if (incoming.length === 0) {
            return false;
        }
        const firstNewIdx = state.queue.length;
        state.queue.push(...incoming);
        renderQueue();
        if (playAppended) {
            playQueueIndex(firstNewIdx);
            toast(`Endless Radio queued ${incoming.length} similar songs`);
        } else {
            preResolveNext();
        }
        return true;
    } catch {
        return false;
    } finally {
        state.autoplayLoading = false;
        renderQueue();
    }
}

async function startTrackRadio(track) {
    if (!track) return;
    if (state.autoplayLoading) return;
    state.autoplayLoading = true;
    renderQueue();
    toast(`Starting radio from "${track.title}"...`);
    try {
        const res = await api('/api/autoplay', {
            method: 'POST',
            body: JSON.stringify({
                trackId: track.id || '',
                artistId: track.artistId || '',
                artist: track.artist || '',
                title: track.title || '',
                excludeIds: track.id ? [track.id] : [],
                excludeKeys: [normalizeTrackDedupeKey(track)],
                limit: 15,
            }),
        });
        const related = (res.tracks || []).map((t) => ({ ...t, autoQueued: true }));
        const playingSame = currentTrack()?.id && currentTrack().id === track.id && !audioEl.paused;
        if (playingSame) {
            const head = state.queue.slice(0, state.queueIndex + 1);
            state.queue = [...head, ...related];
            resetPrebufferedNext();
            preResolveNext();
            renderQueue();
            toast(`Queued ${related.length} radio tracks after "${track.title}"`);
        } else {
            playTrackList([track, ...related], 0);
            toast(`Started "${track.title}" Radio (${related.length + 1} tracks)`);
        }
    } catch (e) {
        toast(e.message || 'Could not start track radio.', true);
    } finally {
        state.autoplayLoading = false;
        renderQueue();
    }
}

const QUEUE_WINDOW_BEFORE = 12;
const QUEUE_CHUNK_SIZE = 80;
let queueRenderDirty = false;
let queueChunkObserver = null;
let queueDelegatedBound = false;

function resetQueueObserver() {
    if (queueChunkObserver) {
        queueChunkObserver.disconnect();
        queueChunkObserver = null;
    }
}

function buildQueueRow(t, i) {
    const thumb = el('div', { className: 'q-thumb' });
    if (t.image) thumb.appendChild(el('img', { src: t.image, alt: '', loading: 'lazy', decoding: 'async' }));
    return el(
        'div',
        {
            className: `q-item${i === state.queueIndex ? ' active' : ''}`,
            'data-q-idx': String(i),
        },
        thumb,
        el(
            'div',
            { className: 'q-text' },
            el(
                'div',
                { className: 'q-title-row' },
                el('span', { className: 'q-title', text: t.title }),
                t.autoQueued ? el('span', { className: 'q-radio-chip', text: 'Radio' }) : null
            ),
            el('div', { className: 'q-artist', text: t.artist })
        )
    );
}

function renderQueue(force = false) {
    queueCountEl.textContent = String(state.queue.length);
    if (!force && (!state.rightPanelOpen || state.rightTab !== 'queue')) {
        queueRenderDirty = true;
        resetQueueObserver();
        return;
    }
    queueRenderDirty = false;
    resetQueueObserver();
    if (!queueDelegatedBound && rpQueueBody) {
        queueDelegatedBound = true;
        rpQueueBody.addEventListener('click', (ev) => {
            const item = ev.target.closest('.q-item[data-q-idx]');
            if (!item || !rpQueueBody.contains(item)) return;
            const idx = Number(item.dataset.qIdx);
            if (Number.isInteger(idx) && state.queue[idx]) {
                playQueueIndex(idx);
            }
        });
    }
    rpQueueBody.textContent = '';

    const autoplayOn = state.settings.autoplayEnabled !== false;
    const autoHeader = el(
        'div',
        { className: 'q-autoplay-bar' },
        el(
            'div',
            { className: 'q-autoplay-meta' },
            el('div', { className: 'q-autoplay-title', text: 'Endless Radio' }),
            el('div', {
                className: 'q-autoplay-sub',
                text: state.autoplayLoading
                    ? 'Finding similar tracks...'
                    : autoplayOn
                      ? 'Auto-queues similar songs at end'
                      : 'Stops when queue finishes',
            })
        ),
        el('button', {
            className: `eq-switch${autoplayOn ? ' on' : ''}`,
            type: 'button',
            role: 'switch',
            'aria-checked': String(autoplayOn),
            'aria-label': 'Toggle Endless Radio autoplay',
            onclick: () => setAutoplayEnabled(!autoplayOn),
        })
    );
    rpQueueBody.appendChild(autoHeader);

    const total = state.queue.length;
    if (total === 0) {
        rpQueueBody.appendChild(el('div', { className: 'empty-box' }, el('p', { text: 'Your queue is empty.' })));
        return;
    }

    let windowStart =
        total > QUEUE_CHUNK_SIZE && state.queueIndex > QUEUE_WINDOW_BEFORE * 2
            ? Math.max(0, state.queueIndex - QUEUE_WINDOW_BEFORE)
            : 0;
    let windowEnd = Math.min(total, windowStart + QUEUE_CHUNK_SIZE);

    const listHost = el('div', { className: 'q-list' });
    let earlierBar = null;
    if (windowStart > 0) {
        const earlierBtn = el('button', {
            className: 'q-more-btn',
            type: 'button',
            text: `Show earlier tracks (${windowStart} above)`,
            onclick: () => {
                const nextStart = Math.max(0, windowStart - QUEUE_CHUNK_SIZE);
                const prevHeight = rpQueueBody.scrollHeight;
                const frag = document.createDocumentFragment();
                for (let i = nextStart; i < windowStart; i++) {
                    frag.appendChild(buildQueueRow(state.queue[i], i));
                }
                listHost.insertBefore(frag, listHost.firstChild);
                windowStart = nextStart;
                rpQueueBody.scrollTop += rpQueueBody.scrollHeight - prevHeight;
                if (windowStart === 0) {
                    earlierBar?.remove();
                    earlierBar = null;
                } else {
                    earlierBtn.textContent = `Show earlier tracks (${windowStart} above)`;
                }
            },
        });
        earlierBar = el('div', { className: 'q-more-bar' }, earlierBtn);
        rpQueueBody.appendChild(earlierBar);
    }

    const initialFrag = document.createDocumentFragment();
    for (let i = windowStart; i < windowEnd; i++) {
        initialFrag.appendChild(buildQueueRow(state.queue[i], i));
    }
    listHost.appendChild(initialFrag);
    rpQueueBody.appendChild(listHost);

    if (windowEnd < total) {
        const moreStatus = el('span', { className: 'q-more-status' });
        const moreBtn = el('button', {
            className: 'q-more-btn',
            type: 'button',
            text: 'Load more',
        });
        const moreBar = el('div', { className: 'q-more-bar' }, moreStatus, moreBtn);
        const updateMoreLabel = () => {
            moreStatus.textContent = `Showing ${windowEnd - windowStart} of ${total}`;
        };
        const appendQueueChunk = () => {
            if (windowEnd >= state.queue.length) {
                resetQueueObserver();
                moreBar.remove();
                return;
            }
            const nextEnd = Math.min(state.queue.length, windowEnd + QUEUE_CHUNK_SIZE);
            const frag = document.createDocumentFragment();
            for (let i = windowEnd; i < nextEnd; i++) {
                frag.appendChild(buildQueueRow(state.queue[i], i));
            }
            listHost.appendChild(frag);
            windowEnd = nextEnd;
            if (windowEnd >= state.queue.length) {
                resetQueueObserver();
                moreBar.remove();
            } else {
                updateMoreLabel();
            }
        };
        moreBtn.addEventListener('click', appendQueueChunk);
        updateMoreLabel();
        rpQueueBody.appendChild(moreBar);

        if (typeof IntersectionObserver === 'function') {
            queueChunkObserver = new IntersectionObserver(
                (entries) => {
                    if (entries.some((entry) => entry.isIntersecting)) {
                        appendQueueChunk();
                    }
                },
                { root: rpQueueBody, rootMargin: '300px 0px' }
            );
            queueChunkObserver.observe(moreBar);
        }
    }
}

function makeLyricsTrackKey(track) {
    if (!track) return '';
    return `${(track.artist || '').toLowerCase()}::${(track.title || '').toLowerCase()}`;
}

function findActiveLyricIndex(lines, currentMs) {
    if (!Array.isArray(lines) || lines.length === 0) return -1;
    let lo = 0;
    let hi = lines.length - 1;
    let ans = -1;
    while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        if (lines[mid].timeMs <= currentMs + 180) {
            ans = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    return ans;
}

function renderLyricsInto(container, track) {
    if (!container) return;
    container.textContent = '';
    if (!track) {
        container.appendChild(
            el(
                'div',
                { className: 'lyrics-empty' },
                el('strong', { text: 'No track playing' }),
                el('span', { text: 'Play a song to view time-synced lyrics.' })
            )
        );
        return;
    }
    if (state.lyricsLoading) {
        container.appendChild(createPulseLoader('Fetching synced lyrics...'));
        return;
    }
    if (state.lyricsError) {
        container.appendChild(
            el(
                'div',
                { className: 'lyrics-empty' },
                el('strong', { text: 'Could not load lyrics' }),
                el('span', { text: state.lyricsError }),
                el('button', {
                    className: 'btn ghost',
                    type: 'button',
                    text: 'Retry',
                    onclick: () => loadLyricsForTrack(track, true),
                })
            )
        );
        return;
    }
    const data = state.lyricsData;
    if (!data || !data.found) {
        container.appendChild(
            el(
                'div',
                { className: 'lyrics-empty' },
                el('strong', { text: 'No lyrics found' }),
                el('span', { text: `No lyrics matched "${track.title}" on LRCLIB.` }),
                el('button', {
                    className: 'btn ghost',
                    type: 'button',
                    text: 'Retry',
                    onclick: () => loadLyricsForTrack(track, true),
                })
            )
        );
        return;
    }
    if (data.instrumental) {
        container.appendChild(
            el(
                'div',
                { className: 'lyrics-empty' },
                el('strong', { text: 'Instrumental track' }),
                el('span', { text: 'Enjoy the beat — no vocals on this track.' })
            )
        );
        return;
    }
    container.appendChild(
        el(
            'div',
            { className: 'lyrics-header' },
            el('span', { className: 'lyrics-track-label', text: `${track.title} — ${track.artist}` }),
            el('span', {
                className: `lyrics-badge${data.synced ? '' : ' plain'}`,
                text: data.synced ? 'Synced' : 'Plain',
            })
        )
    );
    if (data.synced && Array.isArray(data.lines) && data.lines.length > 0) {
        const list = el('div', { className: 'lyrics-list' });
        data.lines.forEach((line, idx) => {
            const btn = el('button', {
                className: 'lyrics-line',
                type: 'button',
                dir: 'auto',
                'data-lyric-idx': String(idx),
                text: line.text || '♪',
                onclick: () => {
                    if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
                        cancelCrossfade(true);
                        audioEl.currentTime = Math.min(audioEl.duration, line.timeMs / 1000);
                    }
                },
            });
            list.appendChild(btn);
        });
        container.appendChild(list);
        syncLyricsActiveLine((audioEl.currentTime || 0) * 1000, true);
    } else if (data.plainLyrics) {
        container.appendChild(
            el('div', { className: 'lyrics-plain', dir: 'auto', text: data.plainLyrics })
        );
    }
}

function renderLyricsPanels() {
    const track = currentTrack();
    renderLyricsInto(rpLyricsBody, track);
    if (state.pvLyricsOpen) {
        renderLyricsInto(pvLyricsPanel, track);
    }
}

function syncLyricsActiveLine(currentMs, force = false) {
    const data = state.lyricsData;
    if (!data || !data.synced || !Array.isArray(data.lines) || data.lines.length === 0) return;
    const nextIdx = findActiveLyricIndex(data.lines, currentMs);
    if (!force && nextIdx === state.lyricsActiveIndex) return;
    state.lyricsActiveIndex = nextIdx;
    const containers = [];
    if (state.rightPanelOpen && state.rightTab === 'lyrics' && rpLyricsBody) {
        containers.push(rpLyricsBody);
    }
    if (!pulseOverlay.classList.contains('hidden') && state.pvLyricsOpen && pvLyricsPanel) {
        containers.push(pvLyricsPanel);
    }
    for (const box of containers) {
        const nodes = box.querySelectorAll('.lyrics-line');
        nodes.forEach((node, idx) => {
            node.classList.toggle('active', idx === nextIdx);
            node.classList.toggle('past', nextIdx >= 0 && idx < nextIdx);
        });
        if (nextIdx >= 0 && nodes[nextIdx]) {
            nodes[nextIdx].scrollIntoView({ behavior: 'smooth', block: 'center' });
        }
    }
}

async function loadLyricsForTrack(track, force = false) {
    const key = makeLyricsTrackKey(track);
    if (!track || !key) {
        state.lyricsKey = '';
        state.lyricsData = null;
        state.lyricsLoading = false;
        state.lyricsError = '';
        state.lyricsActiveIndex = -1;
        renderLyricsPanels();
        return;
    }
    if (!force && key === state.lyricsKey && (state.lyricsLoading || state.lyricsData)) {
        return;
    }
    const reqId = ++state.lyricsReqId;
    state.lyricsKey = key;
    state.lyricsLoading = true;
    state.lyricsError = '';
    state.lyricsData = null;
    state.lyricsActiveIndex = -1;
    renderLyricsPanels();
    try {
        const params = new URLSearchParams({
            title: track.title || '',
            artist: track.artist || '',
        });
        if (track.album) params.set('album', track.album);
        if (track.durationMs) params.set('durationMs', String(track.durationMs));
        const res = await api(`/api/lyrics?${params.toString()}`);
        if (reqId !== state.lyricsReqId) return;
        state.lyricsLoading = false;
        state.lyricsData = res;
        renderLyricsPanels();
    } catch (err) {
        if (reqId !== state.lyricsReqId) return;
        state.lyricsLoading = false;
        state.lyricsError = err?.message || 'Lyrics service unavailable';
        renderLyricsPanels();
    }
}

function setRightPanel(open, tab = state.rightTab) {
    state.rightPanelOpen = open;
    state.rightTab = tab;
    workspaceEl.classList.toggle('no-right', !open);
    rightPanelEl.classList.toggle('hidden', !open);
    document.getElementById('tab-nowplaying').classList.toggle('active', tab === 'nowplaying');
    document.getElementById('tab-lyrics')?.classList.toggle('active', tab === 'lyrics');
    document.getElementById('tab-queue').classList.toggle('active', tab === 'queue');
    rpNowPlayingBody.classList.toggle('hidden', tab !== 'nowplaying');
    rpLyricsBody?.classList.toggle('hidden', tab !== 'lyrics');
    rpQueueBody.classList.toggle('hidden', tab !== 'queue');
    document.getElementById('btn-toggle-np').classList.toggle('active', open && tab === 'nowplaying');
    document.getElementById('btn-toggle-lyrics')?.classList.toggle('active', open && tab === 'lyrics');
    document.getElementById('btn-toggle-queue').classList.toggle('active', open && tab === 'queue');
    if (open && tab === 'lyrics') {
        loadLyricsForTrack(currentTrack());
        syncLyricsActiveLine((audioEl.currentTime || 0) * 1000, true);
    } else if (open && tab === 'queue' && queueRenderDirty) {
        renderQueue(true);
    }
}

const MAX_PLAYLIST_PRELOAD_AHEAD = 3;
const MAX_SEARCH_PREFETCH_COUNT = 5;
const MAX_VISIBLE_ROW_PREFETCH_COUNT = 3;
const SEARCH_PREFETCH_SETTLE_MS = 300;
const VISIBLE_PREFETCH_DEBOUNCE_MS = 280;
const PREBUFFER_START_DELAY_MS = 350;
const SERIAL_PREFETCH_GAP_MS = 120;

const prefetchedKeys = new Set();
const hoverPrefetchTimers = new Map();
let visiblePrefetchTimer = null;
let searchPrefetchSettleTimer = null;
let prebufferStartTimer = null;
let prebufferAbortController = null;
let serialPrefetchSeq = 0;
let serialPrefetchAbort = null;
let serialPrefetchRunning = false;
const serialPrefetchQueue = [];
let visibleRowObserver = null;
const visibleRowTrackMap = new WeakMap();
const activeViewObservers = [];
const pendingVisibleTracks = [];

const prebufferedNext = {
    trackKey: '',
    streamUrl: '',
    sourceType: '',
    durationMs: 0,
    youtubeId: '',
    ready: false,
    errored: false,
    seq: 0,
};

function trackPrefetchKey(t) {
    return t?.id || `${t?.artist || ''}::${t?.title || ''}`;
}

function delayMs(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
}

function resetPrebufferedNext() {
    if (prebufferStartTimer) {
        clearTimeout(prebufferStartTimer);
        prebufferStartTimer = null;
    }
    if (prebufferAbortController) {
        prebufferAbortController.abort();
        prebufferAbortController = null;
    }
    prebufferedNext.seq += 1;
    prebufferedNext.trackKey = '';
    prebufferedNext.streamUrl = '';
    prebufferedNext.sourceType = '';
    prebufferedNext.durationMs = 0;
    prebufferedNext.youtubeId = '';
    prebufferedNext.ready = false;
    prebufferedNext.errored = false;
    if (standbyAudioEl) {
        standbyAudioEl.pause();
        standbyAudioEl.removeAttribute('src');
        standbyAudioEl.load();
    }
}

function canPromotePrebufferedNext(track) {
    if (!track || !standbyAudioEl) return false;
    const key = trackPrefetchKey(track);
    if (!key || prebufferedNext.trackKey !== key) return false;
    if (prebufferedNext.errored || !prebufferedNext.streamUrl) return false;
    if (!standbyAudioEl.src || standbyAudioEl.error || standbyAudioEl.networkState === 3) return false;
    return true;
}

function promotePrebufferedNextToActive() {
    const snapshot = {
        streamUrl: prebufferedNext.streamUrl,
        sourceType: prebufferedNext.sourceType,
        durationMs: prebufferedNext.durationMs,
        youtubeId: prebufferedNext.youtubeId,
    };
    if (prebufferStartTimer) {
        clearTimeout(prebufferStartTimer);
        prebufferStartTimer = null;
    }
    if (prebufferAbortController) {
        prebufferAbortController.abort();
        prebufferAbortController = null;
    }
    prebufferedNext.seq += 1;
    prebufferedNext.trackKey = '';
    prebufferedNext.streamUrl = '';
    prebufferedNext.sourceType = '';
    prebufferedNext.durationMs = 0;
    prebufferedNext.youtubeId = '';
    prebufferedNext.ready = false;
    prebufferedNext.errored = false;

    const oldActive = audioEl;
    const nextActive = standbyAudioEl;
    if (oldActive) {
        oldActive.pause();
        oldActive.removeAttribute('src');
        oldActive.load();
    }
    audioEl = nextActive;
    standbyAudioEl = oldActive;
    pulseEngine.setActiveAudioEl(audioEl);
    return snapshot;
}

function cancelLowPriorityPrefetch() {
    serialPrefetchSeq += 1;
    if (searchPrefetchSettleTimer) {
        clearTimeout(searchPrefetchSettleTimer);
        searchPrefetchSettleTimer = null;
    }
    if (visiblePrefetchTimer) {
        clearTimeout(visiblePrefetchTimer);
        visiblePrefetchTimer = null;
    }
    for (const timer of hoverPrefetchTimers.values()) {
        clearTimeout(timer);
    }
    hoverPrefetchTimers.clear();
    serialPrefetchQueue.length = 0;
    pendingVisibleTracks.length = 0;
    if (serialPrefetchAbort) {
        serialPrefetchAbort.abort();
        serialPrefetchAbort = null;
    }
}

function enqueueSerialPrefetch(tracks, { front = false, limit = MAX_SEARCH_PREFETCH_COUNT } = {}) {
    if (!Array.isArray(tracks) || tracks.length === 0) return;
    if (state.isResolving) return;
    const queuedKeys = new Set(serialPrefetchQueue.map((item) => trackPrefetchKey(item)));
    const additions = [];
    for (const t of tracks) {
        if (!t || (!t.id && !t.title)) continue;
        const k = trackPrefetchKey(t);
        if (!k || prefetchedKeys.has(k) || queuedKeys.has(k)) continue;
        queuedKeys.add(k);
        additions.push({ id: t.id || '', title: t.title || '', artist: t.artist || '', youtubeId: t.youtubeId || '' });
        if (additions.length >= limit) break;
    }
    if (additions.length === 0) return;
    if (front) {
        serialPrefetchQueue.unshift(...additions);
    } else {
        serialPrefetchQueue.push(...additions);
    }
    if (!serialPrefetchRunning) {
        drainSerialPrefetch(serialPrefetchSeq);
    }
}

async function drainSerialPrefetch(seq) {
    if (serialPrefetchRunning) return;
    serialPrefetchRunning = true;
    try {
        while (seq === serialPrefetchSeq && serialPrefetchQueue.length > 0) {
            if (state.isResolving) {
                serialPrefetchQueue.length = 0;
                break;
            }
            const t = serialPrefetchQueue.shift();
            if (!t) continue;
            const k = trackPrefetchKey(t);
            if (!k || prefetchedKeys.has(k)) continue;
            const controller = new AbortController();
            serialPrefetchAbort = controller;
            try {
                await api('/api/prefetch', {
                    method: 'POST',
                    body: JSON.stringify({ tracks: [t], wait: true }),
                    signal: controller.signal,
                });
                if (seq !== serialPrefetchSeq) break;
                prefetchedKeys.add(k);
                if (prefetchedKeys.size > 500) prefetchedKeys.clear();
            } catch (err) {
                if (err?.name === 'AbortError' || seq !== serialPrefetchSeq) break;
            } finally {
                if (serialPrefetchAbort === controller) {
                    serialPrefetchAbort = null;
                }
            }
            if (seq !== serialPrefetchSeq || serialPrefetchQueue.length === 0) break;
            await delayMs(SERIAL_PREFETCH_GAP_MS);
        }
    } finally {
        serialPrefetchRunning = false;
        if (serialPrefetchQueue.length > 0 && !state.isResolving) {
            drainSerialPrefetch(serialPrefetchSeq);
        }
    }
}

function scheduleSearchResultsPrefetch(tracks, expectedSearchSeq) {
    cancelLowPriorityPrefetch();
    if (!Array.isArray(tracks) || tracks.length === 0) return;
    const topTracks = tracks.slice(0, MAX_SEARCH_PREFETCH_COUNT);
    searchPrefetchSettleTimer = setTimeout(() => {
        searchPrefetchSettleTimer = null;
        if (expectedSearchSeq !== searchSeq || state.view !== 'search' || state.isResolving) return;
        enqueueSerialPrefetch(topTracks, { limit: MAX_SEARCH_PREFETCH_COUNT });
    }, SEARCH_PREFETCH_SETTLE_MS);
}

function resetVisibleTrackObserver() {
    if (visibleRowObserver) {
        visibleRowObserver.disconnect();
        visibleRowObserver = null;
    }
    while (activeViewObservers.length > 0) {
        const obs = activeViewObservers.pop();
        obs?.disconnect();
    }
    if (visiblePrefetchTimer) {
        clearTimeout(visiblePrefetchTimer);
        visiblePrefetchTimer = null;
    }
    pendingVisibleTracks.length = 0;
}

function flushVisibleTrackPrefetch() {
    visiblePrefetchTimer = null;
    if (state.isResolving || pendingVisibleTracks.length === 0) {
        pendingVisibleTracks.length = 0;
        return;
    }
    const batch = pendingVisibleTracks.splice(0, pendingVisibleTracks.length);
    enqueueSerialPrefetch(batch, { limit: MAX_VISIBLE_ROW_PREFETCH_COUNT });
}

function observeVisibleTrackRow(rowEl, track) {
    if (!rowEl || !track || typeof IntersectionObserver !== 'function') return;
    if (!visibleRowObserver) {
        visibleRowObserver = new IntersectionObserver(
            (entries) => {
                let added = false;
                for (const entry of entries) {
                    if (!entry.isIntersecting) continue;
                    const t = visibleRowTrackMap.get(entry.target);
                    if (!t) continue;
                    visibleRowObserver?.unobserve(entry.target);
                    const k = trackPrefetchKey(t);
                    if (!k || prefetchedKeys.has(k)) continue;
                    pendingVisibleTracks.push(t);
                    added = true;
                }
                if (added) {
                    if (visiblePrefetchTimer) clearTimeout(visiblePrefetchTimer);
                    visiblePrefetchTimer = setTimeout(flushVisibleTrackPrefetch, VISIBLE_PREFETCH_DEBOUNCE_MS);
                }
            },
            { root: viewRoot, threshold: 0.25 }
        );
    }
    visibleRowTrackMap.set(rowEl, track);
    visibleRowObserver.observe(rowEl);
}

function scheduleHoverPrefetch(track, delayMs = 140) {
    if (!track || (!track.id && !track.title)) return;
    const k = trackPrefetchKey(track);
    if (!k || prefetchedKeys.has(k) || hoverPrefetchTimers.has(k)) return;
    const timer = setTimeout(() => {
        hoverPrefetchTimers.delete(k);
        enqueueSerialPrefetch([track], { front: true, limit: 1 });
    }, delayMs);
    hoverPrefetchTimers.set(k, timer);
}

function cancelHoverPrefetch(track) {
    if (!track) return;
    const k = trackPrefetchKey(track);
    const timer = hoverPrefetchTimers.get(k);
    if (timer) {
        clearTimeout(timer);
        hoverPrefetchTimers.delete(k);
    }
}

function isPlayablePreviewUrl(url) {
    return typeof url === 'string' && /^https?:\/\//i.test(url.trim());
}

function getUpcomingQueueTracks(maxCount = MAX_PLAYLIST_PRELOAD_AHEAD) {
    if (state.repeat || state.shuffle) return [];
    const upcoming = [];
    for (let offset = 1; offset <= maxCount; offset++) {
        const idx = state.queueIndex + offset;
        if (idx >= 0 && idx < state.queue.length && state.queue[idx]) {
            upcoming.push(state.queue[idx]);
        }
    }
    return upcoming;
}

async function prebufferNextTrack(track, expectedPlaySeq) {
    if (!track || !standbyAudioEl) return;
    const key = trackPrefetchKey(track);
    if (!key) return;
    if (prebufferedNext.trackKey === key && !prebufferedNext.errored && standbyAudioEl.src) {
        return;
    }
    resetPrebufferedNext();
    const myPrebufSeq = ++prebufferedNext.seq;
    const controller = new AbortController();
    prebufferAbortController = controller;
    try {
        const res = await api('/api/resolve', {
            method: 'POST',
            body: JSON.stringify({
                id: track.id || '',
                title: track.title || '',
                artist: track.artist || '',
                youtubeId: track.youtubeId || '',
                forceRefresh: false,
            }),
            signal: controller.signal,
        });
        if (expectedPlaySeq !== state.playSeq || myPrebufSeq !== prebufferedNext.seq) return;
        if (!res?.streamUrl) return;
        prefetchedKeys.add(key);
        if (prefetchedKeys.size > 500) prefetchedKeys.clear();
        prebufferedNext.trackKey = key;
        prebufferedNext.streamUrl = res.streamUrl;
        prebufferedNext.sourceType = res.sourceType || 'remote';
        prebufferedNext.durationMs = Number(res.durationMs) || 0;
        prebufferedNext.youtubeId = res.youtubeId || '';
        prebufferedNext.ready = false;
        prebufferedNext.errored = false;
        standbyAudioEl.pause();
        standbyAudioEl.muted = true;
        standbyAudioEl.preload = 'auto';
        standbyAudioEl.src = res.streamUrl;
        standbyAudioEl.load();
    } catch {
    } finally {
        if (prebufferAbortController === controller) {
            prebufferAbortController = null;
        }
    }
}

function preResolveNext() {
    if (prebufferStartTimer) {
        clearTimeout(prebufferStartTimer);
        prebufferStartTimer = null;
    }
    const upcoming = getUpcomingQueueTracks(MAX_PLAYLIST_PRELOAD_AHEAD);
    if (upcoming.length === 0) {
        resetPrebufferedNext();
        return;
    }
    const myPlaySeq = state.playSeq;
    const nextOne = upcoming[0];
    const laterTracks = upcoming.slice(1);
    prebufferStartTimer = setTimeout(async () => {
        prebufferStartTimer = null;
        if (myPlaySeq !== state.playSeq || state.isResolving) return;
        await prebufferNextTrack(nextOne, myPlaySeq);
        if (myPlaySeq !== state.playSeq || state.isResolving) return;
        if (laterTracks.length > 0) {
            enqueueSerialPrefetch(laterTracks, { limit: laterTracks.length });
        }
    }, PREBUFFER_START_DELAY_MS);
}

async function playQueueIndex(index) {
    if (index < 0 || index >= state.queue.length) return;
    cancelLowPriorityPrefetch();
    const shouldFadeIn = state.crossfadeFadeInNext && state.settings.crossfadeSec > 0;
    state.crossfadeFadeInNext = false;
    cancelCrossfade(!shouldFadeIn);
    const mySeq = ++state.playSeq;
    state.queueIndex = index;
    const track = state.queue[index];
    const promoted = canPromotePrebufferedNext(track) ? promotePrebufferedNextToActive() : null;
    if (!promoted) {
        resetPrebufferedNext();
        audioEl.pause();
    }
    pulseEngine.ensureAudioGraph();
    pulseEngine.setProgress(0);
    pulseEngine.setSkipSegments([], 0);
    pulseEngine.setTrackSeed(track.id || track.title);
    timeCurEl.textContent = '0:00';
    timeDurEl.textContent = track.durationMs > 0 ? formatMs(track.durationMs) : '0:00';
    waveScrubber.setAttribute('aria-valuenow', '0');
    state.isResolving = !promoted;
    updatePlayButtonUi();
    updateNowPlayingBar(track, promoted ? 'Stream' : 'Loading');
    renderQueue();
    highlightPlayingRows();
    if ((state.rightPanelOpen && state.rightTab === 'lyrics') || (!pulseOverlay.classList.contains('hidden') && state.pvLyricsOpen)) {
        loadLyricsForTrack(track);
    } else {
        state.lyricsKey = '';
        state.lyricsData = null;
        state.lyricsActiveIndex = -1;
    }

    const attemptPlay = async (url) => {
        audioEl.muted = false;
        audioEl.src = url;
        audioEl.load();
        audioEl.volume = state.isMuted ? 0 : state.settings.volume;
        if (shouldFadeIn) {
            pulseEngine.resetGain(0.04);
        } else {
            pulseEngine.resetGain(1);
        }
        await audioEl.play();
    };

    const resolveTrackStream = async (forceRefresh) => {
        const res = await api('/api/resolve', {
            method: 'POST',
            body: JSON.stringify({
                id: track.id || '',
                title: track.title || '',
                artist: track.artist || '',
                youtubeId: track.youtubeId || '',
                forceRefresh,
            }),
        });
        if (!res?.streamUrl) {
            throw new Error(`Could not stream "${track.title}". Try again in a moment.`);
        }
        if (res.durationMs > 0 && !(track.durationMs > 0)) {
            track.durationMs = res.durationMs;
            timeDurEl.textContent = formatMs(res.durationMs);
        }
        if (res.youtubeId && !track.youtubeId) {
            track.youtubeId = res.youtubeId;
        }
        return res;
    };

    const sourceBadgeFor = (sourceType) => {
        if (sourceType === 'offline' || isTrackOffline(track.id)) return 'Offline';
        if (sourceType === 'local') return 'Local';
        return 'Stream';
    };

    const appendCacheBust = (streamUrl) => {
        const sep = streamUrl.includes('?') ? '&' : '?';
        return `${streamUrl}${sep}_r=${Date.now()}`;
    };

    try {
        let activeBadge = isTrackOffline(track.id) ? 'Offline' : 'Stream';
        try {
            if (promoted) {
                if (promoted.durationMs > 0 && !(track.durationMs > 0)) {
                    track.durationMs = promoted.durationMs;
                    timeDurEl.textContent = formatMs(promoted.durationMs);
                }
                if (promoted.youtubeId && !track.youtubeId) {
                    track.youtubeId = promoted.youtubeId;
                }
                activeBadge = sourceBadgeFor(promoted.sourceType);
                try {
                    audioEl.muted = false;
                    audioEl.volume = state.isMuted ? 0 : state.settings.volume;
                    if (audioEl.currentTime > 0.05) {
                        audioEl.currentTime = 0;
                    }
                    if (shouldFadeIn) {
                        pulseEngine.resetGain(0.04);
                    } else {
                        pulseEngine.resetGain(1);
                    }
                    await audioEl.play();
                } catch (promotedErr) {
                    if (mySeq !== state.playSeq) return;
                    if (promotedErr?.name === 'AbortError' || promotedErr?.name === 'NotAllowedError') {
                        throw promotedErr;
                    }
                    state.isResolving = true;
                    updateNowPlayingBar(track, 'Retrying');
                    const refreshed = await resolveTrackStream(true);
                    if (mySeq !== state.playSeq) return;
                    activeBadge = sourceBadgeFor(refreshed.sourceType);
                    await attemptPlay(appendCacheBust(refreshed.streamUrl));
                }
            } else {
                const resolved = await resolveTrackStream(false);
                if (mySeq !== state.playSeq) return;
                activeBadge = sourceBadgeFor(resolved.sourceType);
                try {
                    await attemptPlay(resolved.streamUrl);
                } catch (playErr) {
                    if (mySeq !== state.playSeq) return;
                    if (playErr?.name === 'AbortError' || playErr?.name === 'NotAllowedError') {
                        throw playErr;
                    }
                    updateNowPlayingBar(track, 'Retrying');
                    const refreshed = await resolveTrackStream(true);
                    if (mySeq !== state.playSeq) return;
                    activeBadge = sourceBadgeFor(refreshed.sourceType);
                    await attemptPlay(appendCacheBust(refreshed.streamUrl));
                }
            }
        } catch (streamErr) {
            if (mySeq !== state.playSeq) return;
            if (streamErr?.name === 'AbortError' || streamErr?.name === 'NotAllowedError') {
                throw streamErr;
            }
            if (isPlayablePreviewUrl(track.previewUrl)) {
                activeBadge = 'Preview';
                await attemptPlay(track.previewUrl.trim());
                toast('Full stream unavailable right now — playing 30s preview.');
            } else {
                throw streamErr;
            }
        }
        if (mySeq !== state.playSeq) return;
        if (shouldFadeIn) {
            const inSec = Math.min(3.5, Math.max(0.6, state.settings.crossfadeSec * 0.65));
            pulseEngine.rampGain(1, inSec);
        }
        state.isResolving = false;
        updatePlayButtonUi();
        updateNowPlayingBar(track, activeBadge);
        beginListeningSession(track);
        loadSponsorBlockForTrack(track, mySeq);
        preResolveNext();
        api('/api/history/record', { method: 'POST', body: JSON.stringify({ track }) }).catch(() => {});
    } catch (err) {
        if (mySeq !== state.playSeq) return;
        pulseEngine.resetGain(1);
        state.isResolving = false;
        updatePlayButtonUi();
        if (err?.name === 'AbortError') return;
        updateNowPlayingBar(track, 'Error');
        const msg =
            err?.name === 'NotSupportedError'
                ? `Could not stream "${track.title}". Try again in a moment.`
                : err?.message || `Could not stream "${track.title}".`;
        toast(msg, true);
    }
}

function playTrackList(tracks, startIndex = 0) {
    if (!tracks || tracks.length === 0) return;
    resetPrebufferedNext();
    state.queue = tracks.slice();
    playQueueIndex(startIndex);
}

function enqueueTrack(track) {
    const wasAtEnd = state.queueIndex >= 0 && state.queueIndex === state.queue.length - 1;
    state.queue.push(track);
    renderQueue();
    if (wasAtEnd && !state.isResolving) {
        preResolveNext();
    }
    toast(`Added "${track.title}" to queue`);
}

const plModal = document.getElementById('playlist-modal');
const plModalTitle = document.getElementById('pl-modal-title');
const plModalBody = document.getElementById('pl-modal-body');

function closePlaylistModal() {
    plModal?.classList.add('hidden');
}

function refreshAfterPlaylistChange() {
    renderSidebar();
    if (state.view === 'playlist' || state.view === 'home') {
        renderView();
    }
}

function openCreatePlaylistModal() {
    if (!plModal || !plModalBody) return;
    plModalTitle.textContent = 'Create Playlist';
    plModalBody.textContent = '';

    const nameInput = el('input', {
        className: 'text-input',
        type: 'text',
        placeholder: 'Playlist name (e.g. Late Night Drive)',
        maxlength: '80',
    });
    const descInput = el('input', {
        className: 'text-input',
        type: 'text',
        placeholder: 'Description (optional)',
        maxlength: '160',
    });
    const submitBtn = el('button', {
        className: 'btn primary',
        type: 'submit',
        text: 'Create Playlist',
    });
    const cancelBtn = el('button', {
        className: 'btn ghost',
        type: 'button',
        text: 'Cancel',
        onclick: closePlaylistModal,
    });

    const form = el(
        'form',
        {
            style: 'display:flex;flex-direction:column;gap:10px;',
            onsubmit: async (ev) => {
                ev.preventDefault();
                const name = nameInput.value.trim();
                if (!name) {
                    toast('Enter a playlist name.', true);
                    nameInput.focus();
                    return;
                }
                submitBtn.disabled = true;
                try {
                    const res = await api('/api/playlist/create', {
                        method: 'POST',
                        body: JSON.stringify({ name, description: descInput.value.trim() }),
                    });
                    state.library = res.library;
                    closePlaylistModal();
                    renderSidebar();
                    if (res.playlist?.id) navigate('playlist', res.playlist.id);
                    toast(`Created "${name}"`);
                } catch (err) {
                    toast(err.message || 'Could not create playlist.', true);
                    submitBtn.disabled = false;
                }
            },
        },
        nameInput,
        descInput,
        el('div', { className: 'row-btns', style: 'justify-content:flex-end;margin-top:4px;' }, cancelBtn, submitBtn)
    );

    plModalBody.appendChild(form);
    plModal.classList.remove('hidden');
    requestAnimationFrame(() => nameInput.focus());
}

function openAddToPlaylistModal(track) {
    if (!track || !plModal || !plModalBody) return;
    plModalTitle.textContent = 'Add to Playlist';
    plModalBody.textContent = '';

    const thumb = track.image
        ? el('img', { src: track.image, alt: '' })
        : el('div', { className: 'pl-track-ph', text: (track.title || '?').slice(0, 2).toUpperCase() });

    const queueActionBtn = el('button', {
        className: 'btn ghost',
        type: 'button',
        style: 'padding:6px 11px;font-size:12px;flex-shrink:0;',
        text: 'Add to Queue',
        onclick: () => {
            enqueueTrack(track);
            closePlaylistModal();
        },
    });

    plModalBody.appendChild(
        el(
            'div',
            { className: 'pl-track-preview' },
            thumb,
            el('div', { className: 'pl-track-meta' }, el('strong', { text: track.title || 'Untitled' }), el('span', { text: track.artist || 'Unknown Artist' })),
            queueActionBtn
        )
    );

    const playlists = state.library.playlists || [];
    if (playlists.length > 0) {
        plModalBody.appendChild(el('div', { className: 'pl-section-label', text: 'Your Playlists' }));
        const listEl = el('div', { className: 'pl-list' });
        for (const pl of playlists) {
            const alreadyIn = (pl.tracks || []).some((x) => x.id === track.id);
            const cover = pl.image
                ? el('img', { src: pl.image, alt: '', style: 'width:34px;height:34px;border-radius:6px;object-fit:cover;flex-shrink:0;' })
                : el('div', { className: 'pl-track-ph', style: 'width:34px;height:34px;font-size:11px;', text: (pl.name || 'PL').slice(0, 2).toUpperCase() });

            listEl.appendChild(
                el(
                    'button',
                    {
                        className: `pl-pick-row${alreadyIn ? ' added' : ''}`,
                        type: 'button',
                        onclick: async () => {
                            try {
                                const res = await api('/api/playlist/add-track', {
                                    method: 'POST',
                                    body: JSON.stringify({ playlistId: pl.id, track }),
                                });
                                state.library = res.library;
                                closePlaylistModal();
                                refreshAfterPlaylistChange();
                                toast(res.added ? `Added "${track.title}" to "${pl.name}"` : `"${track.title}" is already in "${pl.name}"`);
                            } catch (err) {
                                toast(err.message || 'Could not add song to playlist.', true);
                            }
                        },
                    },
                    cover,
                    el(
                        'div',
                        { className: 'pl-track-meta' },
                        el('strong', { text: pl.name }),
                        el('span', { text: `${(pl.tracks || []).length} songs` })
                    ),
                    el('span', { className: 'pl-pick-status', text: alreadyIn ? 'Added' : '+ Add' })
                )
            );
        }
        plModalBody.appendChild(listEl);
    }

    plModalBody.appendChild(el('div', { className: 'pl-section-label', text: 'Or Create New Playlist' }));
    const newInput = el('input', {
        className: 'text-input',
        type: 'text',
        placeholder: 'New playlist name...',
        maxlength: '80',
    });
    const createBtn = el('button', {
        className: 'btn primary',
        type: 'submit',
        style: 'white-space:nowrap;',
        text: 'Create & Add',
    });
    const createForm = el(
        'form',
        {
            className: 'pl-create-row',
            onsubmit: async (ev) => {
                ev.preventDefault();
                const name = newInput.value.trim();
                if (!name) {
                    toast('Enter a playlist name.', true);
                    newInput.focus();
                    return;
                }
                createBtn.disabled = true;
                try {
                    const res = await api('/api/playlist/create', {
                        method: 'POST',
                        body: JSON.stringify({ name, track }),
                    });
                    state.library = res.library;
                    closePlaylistModal();
                    refreshAfterPlaylistChange();
                    toast(res.added ? `Added "${track.title}" to "${res.playlist?.name || name}"` : `"${track.title}" is already in "${res.playlist?.name || name}"`);
                } catch (err) {
                    toast(err.message || 'Could not create playlist.', true);
                    createBtn.disabled = false;
                }
            },
        },
        newInput,
        createBtn
    );
    plModalBody.appendChild(createForm);
    plModal.classList.remove('hidden');
    if (playlists.length === 0) requestAnimationFrame(() => newInput.focus());
}

function playNext() {
    if (state.queue.length === 0) return;
    if (state.repeat) {
        playQueueIndex(state.queueIndex);
        return;
    }
    if (state.shuffle && state.queue.length > 1) {
        let next = state.queueIndex;
        while (next === state.queueIndex) next = Math.floor(Math.random() * state.queue.length);
        playQueueIndex(next);
        return;
    }
    if (state.queueIndex + 1 < state.queue.length) {
        playQueueIndex(state.queueIndex + 1);
        if (
            state.settings.autoplayEnabled !== false &&
            state.queueIndex >= state.queue.length - 1
        ) {
            extendQueueWithAutoplay(currentTrack(), false);
        }
        return;
    }
    if (state.settings.autoplayEnabled !== false) {
        extendQueueWithAutoplay(currentTrack(), true);
    }
}

function playPrev() {
    if (state.queue.length === 0) return;
    if (audioEl.currentTime > 3) {
        audioEl.currentTime = 0;
        return;
    }
    if (state.queueIndex > 0) playQueueIndex(state.queueIndex - 1);
    else audioEl.currentTime = 0;
}

function togglePlayPause() {
    if (state.isResolving) return;
    if (!audioEl.src || audioEl.error || audioEl.networkState === 3) {
        if (state.queue.length > 0) playQueueIndex(Math.max(0, state.queueIndex));
        else if (state.library.likedTracks.length > 0) playTrackList(state.library.likedTracks, 0);
        else if (state.discover.tracks.length > 0) playTrackList(state.discover.tracks, 0);
        return;
    }
    if (audioEl.paused) {
        audioEl.play().catch((e) => {
            if (e?.name === 'NotSupportedError' && state.queue.length > 0) {
                playQueueIndex(Math.max(0, state.queueIndex));
                return;
            }
            toast(e?.message || 'Playback failed.', true);
        });
    } else {
        audioEl.pause();
    }
}

function setTrackRowPlayingState(row, isPlaying) {
    row.classList.toggle('playing', isPlaying);
    const idxCell = row.querySelector('td.idx');
    if (!idxCell) return;
    const existingEq = idxCell.querySelector('.eq-bars');
    const numSpan = idxCell.querySelector('.idx-num');
    if (isPlaying) {
        if (!existingEq) {
            if (numSpan) numSpan.classList.add('hidden');
            const eq = el('span', { className: `eq-bars${audioEl.paused ? ' paused' : ''}`, 'aria-hidden': 'true' }, el('span'), el('span'), el('span'), el('span'));
            idxCell.insertBefore(eq, idxCell.firstChild);
        } else {
            existingEq.classList.toggle('paused', audioEl.paused);
        }
    } else if (existingEq) {
        existingEq.remove();
        if (numSpan) numSpan.classList.remove('hidden');
    }
}

function highlightPlayingRows() {
    const activeId = currentTrack()?.id || '';
    document.querySelectorAll('.track-row.playing').forEach((row) => {
        if (row.dataset.trackId !== activeId) {
            setTrackRowPlayingState(row, false);
        }
    });
    if (activeId) {
        document.querySelectorAll(`.track-row[data-track-id="${CSS.escape(activeId)}"]`).forEach((row) => {
            setTrackRowPlayingState(row, true);
        });
    }
}

let lastSidebarPlaylistsKey = '';

function renderSidebar() {
    const likedCount = state.library.likedTracks?.length || 0;
    likedSubEl.textContent = `Playlist • ${likedCount} ${likedCount === 1 ? 'song' : 'songs'}`;
    document.getElementById('btn-nav-liked').classList.toggle('active', state.view === 'liked');
    if (downloadsSubEl) {
        const dlCount = state.offlineIds.size;
        const sizeTxt = state.offlineBytes > 0 ? ` • ${formatBytes(state.offlineBytes)}` : '';
        const jobTxt = state.offlineActiveJobs > 0 ? ` (${state.offlineActiveJobs} saving...)` : '';
        downloadsSubEl.textContent = `Offline • ${dlCount} ${dlCount === 1 ? 'song' : 'songs'}${sizeTxt}${jobTxt}`;
    }
    document.getElementById('btn-nav-downloads')?.classList.toggle('active', state.view === 'downloads');
    if (statsSubEl) {
        const s = state.statsSummary;
        if (s && s.totalPlays > 0) {
            const label = s.timeframe === 'week' ? 'Week' : s.timeframe === 'month' ? 'Month' : 'All';
            statsSubEl.textContent = `${label} • ${formatListeningTime(s.totalSeconds)}`;
        } else {
            statsSubEl.textContent = 'Local listening stats';
        }
    }
    document.getElementById('btn-nav-stats')?.classList.toggle('active', state.view === 'stats');
    document.getElementById('btn-home-round').classList.toggle('active', state.view === 'home');

    const playlists = state.library.playlists || [];
    let playlistsKey = String(playlists.length);
    for (let i = 0; i < playlists.length; i++) {
        const pl = playlists[i];
        playlistsKey += `|${pl.id}:${pl.name}:${pl.image || ''}:${pl.tracks?.length || 0}`;
    }
    if (playlistsKey !== lastSidebarPlaylistsKey) {
        lastSidebarPlaylistsKey = playlistsKey;
        sidebarPlaylists.textContent = '';
        const frag = document.createDocumentFragment();
        for (const pl of playlists) {
            const thumb = el('span', { className: 'lib-thumb' });
            if (pl.image) thumb.appendChild(el('img', { src: pl.image, alt: '', loading: 'lazy', decoding: 'async' }));
            else thumb.textContent = pl.name.slice(0, 2).toUpperCase();

            frag.appendChild(
                el(
                    'button',
                    {
                        className: `lib-row${state.view === 'playlist' && state.activePlaylistId === pl.id ? ' active' : ''}`,
                        'data-playlist-id': pl.id,
                        type: 'button',
                        title: pl.name,
                        onclick: () => navigate('playlist', pl.id),
                    },
                    thumb,
                    el(
                        'span',
                        { className: 'lib-row-text' },
                        el('span', { className: 'lib-row-name', text: pl.name }),
                        el('span', { className: 'lib-row-sub', text: `Playlist • ${pl.tracks?.length || 0} songs` })
                    )
                )
            );
        }
        sidebarPlaylists.appendChild(frag);
    } else {
        const activeId = state.view === 'playlist' ? state.activePlaylistId : '';
        sidebarPlaylists.querySelectorAll('.lib-row[data-playlist-id]').forEach((btn) => {
            btn.classList.toggle('active', btn.dataset.playlistId === activeId);
        });
    }

    const accName = document.getElementById('account-name');
    const accSub = document.getElementById('account-sub');
    accName.textContent = state.library.profile?.displayName || 'PulsePlay Ad-Free';
    accSub.textContent = state.ytDlp.available
        ? `Stream ready • ${state.ytDlp.bundled ? 'built-in ' : ''}yt-dlp ${state.ytDlp.version}`
        : `${state.localTrackCount} local tracks`;

    requestAnimationFrame(renderSidebarSuggestions);
}

let lastSuggKey = '';

function buildSidebarSuggestionPool() {
    const ownedNames = new Set((state.library.playlists || []).map((p) => (p.name || '').trim().toLowerCase()));
    const seenArtists = new Set();
    const mixes = (state.discover.topMixes || []).filter((m) => m && m.artistName);
    const stations = (state.discover.stations || []).filter((s) => s && s.artistName);
    const artists = (state.discover.favoriteArtists || []).filter((a) => a && a.name);

    const pool = [];
    const pushUnique = (item) => {
        const artistKey = (item.artistKey || '').toLowerCase();
        const titleKey = (item.title || '').toLowerCase();
        if (!titleKey || ownedNames.has(titleKey)) return;
        if (artistKey && seenArtists.has(artistKey)) return;
        if (artistKey) seenArtists.add(artistKey);
        pool.push(item);
    };

    const maxLen = Math.max(mixes.length, stations.length, artists.length);
    for (let i = 0; i < maxLen && pool.length < 10; i++) {
        if (mixes[i]) {
            const m = mixes[i];
            pushUnique({
                kind: 'mix',
                id: m.id,
                artistId: m.artistId,
                artistName: m.artistName,
                artistKey: m.artistId || m.artistName,
                title: m.title,
                subtitle: 'Mix • For you',
                image: m.image,
                circle: false,
            });
        }
        if (artists[i]) {
            const a = artists[i];
            pushUnique({
                kind: 'artist',
                id: a.id,
                artistId: a.id,
                artistName: a.name,
                artistKey: a.id || a.name,
                title: a.name,
                subtitle: 'Artist • Recommended',
                image: a.image,
                circle: true,
            });
        }
        if (stations[i]) {
            const s = stations[i];
            pushUnique({
                kind: 'radio',
                id: s.id,
                artistId: s.artistId,
                artistName: s.artistName,
                artistKey: s.artistId || s.artistName,
                title: `${s.artistName} Radio`,
                subtitle: 'Radio • Non-stop',
                image: s.centerImage,
                circle: true,
            });
        }
    }
    return pool;
}

function renderSidebarSuggestions() {
    if (!sidebarSuggestions || !libScrollEl) return;

    const likedBtn = document.getElementById('btn-nav-liked');
    const availableH = libScrollEl.clientHeight;
    const usedH = (likedBtn ? likedBtn.offsetHeight : 60) + sidebarPlaylists.offsetHeight + 16;
    const freeH = availableH - usedH;

    // Never interrupt or add scroll when playlists already fill (or nearly fill) the library area.
    const HEADER_H = 52;
    const ROW_H = 54;
    const maxSlots = Math.min(6, Math.floor((freeH - HEADER_H) / ROW_H));

    if (maxSlots < 1 || !state.discover.loaded) {
        if (!sidebarSuggestions.classList.contains('hidden')) {
            sidebarSuggestions.classList.add('hidden');
            sidebarSuggestions.textContent = '';
            lastSuggKey = '';
        }
        return;
    }

    const items = buildSidebarSuggestionPool().slice(0, maxSlots);
    if (items.length === 0) {
        sidebarSuggestions.classList.add('hidden');
        sidebarSuggestions.textContent = '';
        lastSuggKey = '';
        return;
    }

    const renderKey = `${items.map((x) => `${x.kind}:${x.id}`).join('|')}@${maxSlots}`;
    if (renderKey === lastSuggKey && !sidebarSuggestions.classList.contains('hidden')) {
        return;
    }
    lastSuggKey = renderKey;

    sidebarSuggestions.textContent = '';
    sidebarSuggestions.classList.remove('hidden');

    sidebarSuggestions.appendChild(
        el(
            'div',
            { className: 'lib-sugg-head' },
            el('span', { className: 'lib-sugg-label', text: 'Made for you' }),
            el('button', {
                className: 'lib-sugg-tune',
                type: 'button',
                title: 'Tune recommendations',
                text: 'Tune',
                onclick: () => openOnboarding(),
            })
        )
    );

    for (const item of items) {
        const thumb = el('span', { className: `lib-sugg-thumb${item.circle ? ' circle' : ''}` });
        if (item.image) {
            thumb.appendChild(el('img', { src: item.image, alt: '', loading: 'lazy' }));
        } else {
            thumb.textContent = item.title.slice(0, 2).toUpperCase();
        }

        const openItem = () => {
            if (item.kind === 'artist') {
                openArtistPage({ id: item.artistId, name: item.artistName });
            } else {
                openStationPage({ artistId: item.artistId, name: item.artistName, kind: item.kind });
            }
        };

        const quickPlay = async (ev) => {
            ev.stopPropagation();
            if (item.kind === 'artist') {
                try {
                    const res = await api(`/api/artist?id=${encodeURIComponent(item.artistId)}&name=${encodeURIComponent(item.artistName)}`);
                    if (res.artist?.topTracks?.length > 0) {
                        playTrackList(res.artist.topTracks, 0);
                        return;
                    }
                } catch {}
                openItem();
            } else {
                openStationPage({ artistId: item.artistId, name: item.artistName, kind: item.kind, autoPlay: true });
            }
        };

        sidebarSuggestions.appendChild(
            el(
                'div',
                { className: 'lib-sugg-row' },
                el(
                    'button',
                    {
                        className: 'lib-sugg-main',
                        type: 'button',
                        title: item.title,
                        onclick: openItem,
                    },
                    thumb,
                    el(
                        'span',
                        { className: 'lib-row-text' },
                        el('span', { className: 'lib-row-name', text: item.title }),
                        el('span', { className: 'lib-row-sub', text: item.subtitle })
                    )
                ),
                el(
                    'button',
                    {
                        className: 'lib-sugg-play',
                        type: 'button',
                        title: `Play ${item.title}`,
                        'aria-label': `Play ${item.title}`,
                        onclick: quickPlay,
                    },
                    svgPlay(13)
                )
            )
        );
    }
}

if (typeof ResizeObserver !== 'undefined' && libScrollEl) {
    new ResizeObserver(() => renderSidebarSuggestions()).observe(libScrollEl);
}

function buildArtistCard(artist) {
    const art = el('div', { className: 'sp-card-art circle' });
    if (artist.image) art.appendChild(el('img', { src: artist.image, alt: artist.name, loading: 'lazy' }));
    else art.textContent = artist.name.slice(0, 2).toUpperCase();

    const fab = el(
        'button',
        {
            className: 'hover-play-fab',
            type: 'button',
            title: `Play ${artist.name}`,
            onclick: async (ev) => {
                ev.stopPropagation();
                try {
                    const res = await api(`/api/artist?id=${encodeURIComponent(artist.id)}&name=${encodeURIComponent(artist.name)}`);
                    if (res.artist?.topTracks?.length > 0) {
                        playTrackList(res.artist.topTracks, 0);
                    } else {
                        openArtistPage(artist);
                    }
                } catch {
                    openArtistPage(artist);
                }
            },
        },
        svgPlay(18)
    );

    return el(
        'div',
        {
            className: 'sp-card',
            role: 'button',
            tabindex: '0',
            onclick: () => openArtistPage(artist),
            onkeydown: (ev) => {
                if (ev.key === 'Enter') openArtistPage(artist);
            },
        },
        el('div', { className: 'sp-card-art-wrap' }, art, fab),
        el('div', { className: 'sp-card-title', title: artist.name, text: artist.name }),
        el('div', { className: 'sp-card-sub', text: artist.fans > 0 ? `Artist • ${formatFans(artist.fans)}` : 'Artist' })
    );
}

function buildAlbumCard(album) {
    const art = el('div', { className: 'sp-card-art' });
    if (album.image) art.appendChild(el('img', { src: album.image, alt: album.title, loading: 'lazy' }));
    else art.textContent = album.title.slice(0, 2).toUpperCase();

    const fab = el(
        'button',
        {
            className: 'hover-play-fab',
            type: 'button',
            title: `Play ${album.title}`,
            onclick: async (ev) => {
                ev.stopPropagation();
                try {
                    const res = await api(`/api/album?id=${encodeURIComponent(album.id)}`);
                    if (res.album?.tracks?.length > 0) playTrackList(res.album.tracks, 0);
                } catch (e) {
                    toast(e.message, true);
                }
            },
        },
        svgPlay(18)
    );

    return el(
        'div',
        {
            className: 'sp-card',
            role: 'button',
            tabindex: '0',
            onclick: () => openAlbumPage(album.id),
            onkeydown: (ev) => {
                if (ev.key === 'Enter') openAlbumPage(album.id);
            },
        },
        el('div', { className: 'sp-card-art-wrap' }, art, fab),
        el('div', { className: 'sp-card-title', title: album.title, text: album.title }),
        el('div', { className: 'sp-card-sub', title: album.artist, text: album.artist })
    );
}

const TRACK_TABLE_INITIAL_BATCH = 60;
const TRACK_TABLE_CHUNK_SIZE = 60;

function buildTrackTable(tracks, compact = false, opts = {}) {
    const list = Array.isArray(tracks) ? tracks : [];
    const removePlaylistId = opts.playlistId || '';
    const table = el('table', { className: compact ? 'track-table compact' : 'track-table' });
    if (!compact) {
        table.appendChild(
            el(
                'thead',
                {},
                el(
                    'tr',
                    {},
                    el('th', { className: 'idx', text: '#' }),
                    el('th', { text: 'Title' }),
                    el('th', { className: 'tr-col-album', text: 'Album' }),
                    el('th', { className: 'tr-actions', text: '' }),
                    el('th', { className: 'num', text: 'Time' })
                )
            )
        );
    }
    const tbody = el('tbody');

    let hoveredRow = null;
    tbody.addEventListener('pointerover', (ev) => {
        const row = ev.target.closest('.track-row');
        if (!row || row === hoveredRow || !tbody.contains(row)) return;
        if (hoveredRow) {
            const prevTrack = list[Number(hoveredRow.dataset.rowIdx)];
            if (prevTrack) cancelHoverPrefetch(prevTrack);
        }
        hoveredRow = row;
        const track = list[Number(row.dataset.rowIdx)];
        if (track) scheduleHoverPrefetch(track);
    });
    tbody.addEventListener('pointerout', (ev) => {
        if (!hoveredRow) return;
        if (ev.relatedTarget && hoveredRow.contains(ev.relatedTarget)) return;
        const track = list[Number(hoveredRow.dataset.rowIdx)];
        if (track) cancelHoverPrefetch(track);
        hoveredRow = null;
    });
    tbody.addEventListener('focusin', (ev) => {
        const row = ev.target;
        if (!row?.classList?.contains('track-row')) return;
        const track = list[Number(row.dataset.rowIdx)];
        if (track) scheduleHoverPrefetch(track, 120);
    });
    tbody.addEventListener('keydown', (ev) => {
        if (ev.key !== 'Enter') return;
        const row = ev.target;
        if (!row?.classList?.contains('track-row')) return;
        const idx = Number(row.dataset.rowIdx);
        if (Number.isInteger(idx) && list[idx]) playTrackList(list, idx);
    });
    tbody.addEventListener('click', async (ev) => {
        const actionEl = ev.target.closest('[data-action]');
        const row = ev.target.closest('.track-row');
        if (!row || !tbody.contains(row)) return;
        const idx = Number(row.dataset.rowIdx);
        const t = list[idx];
        if (!t) return;
        if (actionEl && tbody.contains(actionEl)) {
            ev.stopPropagation();
            const action = actionEl.dataset.action;
            if (action === 'like') {
                toggleLikeTrack(t);
            } else if (action === 'radio') {
                startTrackRadio(t);
            } else if (action === 'download') {
                toggleOfflineTrack(t);
            } else if (action === 'add-playlist') {
                openAddToPlaylistModal(t);
            } else if (action === 'artist') {
                openArtistPage({ id: t.artistId, name: t.artist });
            } else if (action === 'remove-playlist' && removePlaylistId) {
                try {
                    const res = await api('/api/playlist/remove-track', {
                        method: 'POST',
                        body: JSON.stringify({ playlistId: removePlaylistId, trackId: t.id }),
                    });
                    state.library = res.library;
                    refreshAfterPlaylistChange();
                    toast(`Removed "${t.title}" from playlist`);
                } catch (err) {
                    toast(err.message || 'Could not remove track.', true);
                }
            }
            return;
        }
        playTrackList(list, idx);
    });

    const buildRow = (t, idx, currentActiveId, currentLikedSet) => {
        const thumb = el('div', { className: 'tr-thumb' });
        if (t.image) thumb.appendChild(el('img', { src: t.image, alt: '', loading: 'lazy', decoding: 'async' }));
        else thumb.textContent = String(idx + 1);

        const liked = Boolean(t.id && currentLikedSet.has(t.id));
        const heartBtn = el(
            'button',
            {
                className: `icon-btn sm heart-btn${liked ? ' liked' : ''}`,
                'data-track-id': t.id,
                'data-action': 'like',
                type: 'button',
                title: liked ? 'Remove from Liked Songs' : 'Save to Liked Songs',
            },
            svgHeart(15, liked)
        );

        const radioBtn = el(
            'button',
            {
                className: 'icon-btn sm',
                'data-action': 'radio',
                type: 'button',
                title: 'Start Radio from this song',
            },
            svgRadio(14)
        );

        const addPlBtn = el(
            'button',
            {
                className: 'icon-btn sm',
                'data-action': 'add-playlist',
                type: 'button',
                title: 'Add to Playlist',
            },
            '+'
        );

        const pinnedOffline = isTrackOffline(t.id);
        const busyOffline = state.offlineBusyIds.has(t.id);
        const dlBtn = el(
            'button',
            {
                className: `icon-btn sm dl-btn${pinnedOffline ? ' pinned' : ''}${busyOffline ? ' busy' : ''}`,
                type: 'button',
                'data-track-id': t.id,
                'data-action': 'download',
                title: pinnedOffline ? 'Remove Offline Copy' : 'Download for Offline Playback',
            },
            svgDownload(14, pinnedOffline)
        );

        const removeBtn = removePlaylistId
            ? el(
                  'button',
                  {
                      className: 'icon-btn sm',
                      'data-action': 'remove-playlist',
                      type: 'button',
                      title: 'Remove from Playlist',
                  },
                  '×'
              )
            : null;

        const artistBtn = el('button', {
            className: 'artist-inline-btn',
            'data-action': 'artist',
            type: 'button',
            title: `Open artist ${t.artist}`,
            text: t.artist,
        });

        const isPlaying = t.id === currentActiveId;
        return el(
            'tr',
            {
                className: `track-row${isPlaying ? ' playing' : ''}`,
                'data-track-id': t.id,
                'data-row-idx': String(idx),
                tabindex: '0',
            },
            !compact
                ? el(
                      'td',
                      { className: 'idx' },
                      isPlaying
                          ? el('span', { className: `eq-bars${audioEl.paused ? ' paused' : ''}`, 'aria-hidden': 'true' }, el('span'), el('span'), el('span'), el('span'))
                          : null,
                      el('span', { className: `idx-num${isPlaying ? ' hidden' : ''}`, text: String(idx + 1) }),
                      el('span', { className: 'idx-play' }, svgPlay(13))
                  )
                : null,
            el(
                'td',
                {},
                el(
                    'div',
                    { className: 'tr-main' },
                    thumb,
                    el('div', { className: 'tr-text' }, el('div', { className: 'tr-title', title: t.title, text: t.title }), artistBtn)
                )
            ),
            !compact ? el('td', { className: 'tr-album', title: t.album || '', text: t.album || '—' }) : null,
            el('td', { className: 'tr-actions' }, heartBtn, radioBtn, dlBtn, addPlBtn, removeBtn),
            el('td', { className: 'num', text: t.durationMs ? formatMs(t.durationMs) : '—' })
        );
    };

    let renderedCount = 0;
    const appendBatch = (count) => {
        if (renderedCount >= list.length) return;
        const end = Math.min(list.length, renderedCount + count);
        const currentActiveId = currentTrack()?.id || '';
        const currentLikedSet = getLikedIdSet();
        const frag = document.createDocumentFragment();
        for (let idx = renderedCount; idx < end; idx++) {
            const t = list[idx];
            const row = buildRow(t, idx, currentActiveId, currentLikedSet);
            frag.appendChild(row);
            observeVisibleTrackRow(row, t);
        }
        tbody.appendChild(frag);
        renderedCount = end;
    };

    appendBatch(TRACK_TABLE_INITIAL_BATCH);
    table.appendChild(tbody);

    if (renderedCount >= list.length) {
        return table;
    }

    const wrap = el('div', { className: 'track-table-wrap' }, table);
    const statusText = el('span', { className: 'track-table-more-status' });
    const loadMoreBtn = el('button', {
        className: 'btn ghost track-table-more-btn',
        type: 'button',
        text: 'Load more',
    });
    const moreBar = el('div', { className: 'track-table-more' }, statusText, loadMoreBtn);
    let chunkObserver = null;

    const updateMoreBar = () => {
        if (renderedCount >= list.length) {
            if (chunkObserver) {
                chunkObserver.disconnect();
                chunkObserver = null;
            }
            moreBar.remove();
            return;
        }
        statusText.textContent = `Showing ${renderedCount} of ${list.length} songs`;
    };

    const loadNextChunk = () => {
        appendBatch(TRACK_TABLE_CHUNK_SIZE);
        updateMoreBar();
    };

    loadMoreBtn.addEventListener('click', loadNextChunk);
    updateMoreBar();
    wrap.appendChild(moreBar);

    if (typeof IntersectionObserver === 'function') {
        chunkObserver = new IntersectionObserver(
            (entries) => {
                if (entries.some((entry) => entry.isIntersecting)) {
                    loadNextChunk();
                }
            },
            { root: viewRoot, rootMargin: '600px 0px' }
        );
        chunkObserver.observe(moreBar);
        activeViewObservers.push(chunkObserver);
    }

    return wrap;
}

async function openArtistPage({ id = '', name = '' }) {
    state.view = 'artist';
    state.activeArtistLoading = true;
    state.activeArtist = { id, name: String(name || '').split(',')[0].trim(), image: '', fans: 0, topTracks: [], albums: [] };
    renderSidebar();
    renderView();
    try {
        const qs = id ? `id=${encodeURIComponent(id)}` : `name=${encodeURIComponent(state.activeArtist.name)}`;
        const res = await api(`/api/artist?${qs}`);
        state.activeArtist = res.artist;
    } catch (e) {
        toast(e.message, true);
    } finally {
        state.activeArtistLoading = false;
        if (state.view === 'artist') renderView();
    }
}

async function openAlbumPage(albumId) {
    state.view = 'album';
    state.activeAlbumLoading = true;
    state.activeAlbum = null;
    renderSidebar();
    renderView();
    try {
        const res = await api(`/api/album?id=${encodeURIComponent(albumId)}`);
        state.activeAlbum = res.album;
    } catch (e) {
        toast(e.message, true);
    } finally {
        state.activeAlbumLoading = false;
        if (state.view === 'album') renderView();
    }
}

async function openStationPage({ artistId, name = '', kind = 'radio', autoPlay = false }) {
    if (!autoPlay) {
        state.view = 'station';
        state.activeStationLoading = true;
        state.activeStation = { title: kind === 'mix' ? `${name} Mix` : `${name} Radio`, subtitle: 'Loading tracks...', tracks: [] };
        renderSidebar();
        renderView();
    }
    try {
        const qs = `artistId=${encodeURIComponent(artistId || '')}&name=${encodeURIComponent(name || '')}&kind=${encodeURIComponent(kind)}`;
        const res = await api(`/api/radio?${qs}`);
        state.activeStation = res.station;
        if (autoPlay && res.station?.tracks?.length > 0) {
            playTrackList(res.station.tracks, 0);
            return;
        }
    } catch (e) {
        toast(e.message, true);
    } finally {
        state.activeStationLoading = false;
        if (!autoPlay && state.view === 'station') renderView();
    }
}

function buildHorizontalShelf({ id, kicker = '', title, cards }) {
    if (!cards || cards.length === 0) return null;
    const expanded = state.expandedShelves.has(id);

    const shelf = el('div', { className: `h-shelf${expanded ? ' expanded' : ''}` }, ...cards);

    const headRow = el(
        'div',
        { className: 'shelf-head-row' },
        el(
            'div',
            {},
            kicker ? el('div', { className: 'shelf-kicker', text: kicker }) : null,
            el('h2', { className: 'shelf-title', text: title })
        ),
        cards.length > 4
            ? el('button', {
                  className: 'show-all-btn',
                  type: 'button',
                  text: expanded ? 'Show less' : 'Show all',
                  onclick: () => {
                      if (state.expandedShelves.has(id)) state.expandedShelves.delete(id);
                      else state.expandedShelves.add(id);
                      renderView();
                  },
              })
            : null
    );

    const wrap = el('div', { className: 'h-shelf-wrap' }, shelf);
    if (!expanded) {
        wrap.appendChild(
            el('button', {
                className: 'shelf-scroll-btn left',
                type: 'button',
                title: 'Scroll left',
                text: '‹',
                onclick: () => shelf.scrollBy({ left: -560, behavior: 'smooth' }),
            })
        );
        wrap.appendChild(
            el('button', {
                className: 'shelf-scroll-btn right',
                type: 'button',
                title: 'Scroll right',
                text: '›',
                onclick: () => shelf.scrollBy({ left: 560, behavior: 'smooth' }),
            })
        );
    }

    return el('section', { className: 'shelf-section' }, headRow, wrap);
}

function buildMixCard(mix) {
    const cover = el(
        'div',
        { className: 'mix-cover', style: `--mix-color:${mix.accentColor || '#4ade80'}` },
        mix.image ? el('img', { src: mix.image, alt: mix.title, loading: 'lazy' }) : null,
        el('span', { className: 'mix-stripe' }),
        el('div', { className: 'mix-ribbon', text: mix.title })
    );

    const fab = el(
        'button',
        {
            className: 'hover-play-fab',
            type: 'button',
            title: `Play ${mix.title}`,
            onclick: (ev) => {
                ev.stopPropagation();
                openStationPage({ artistId: mix.artistId, name: mix.artistName, kind: 'mix', autoPlay: true });
            },
        },
        svgPlay(18)
    );

    return el(
        'div',
        {
            className: 'sp-card',
            role: 'button',
            tabindex: '0',
            onclick: () => openStationPage({ artistId: mix.artistId, name: mix.artistName, kind: 'mix' }),
            onkeydown: (ev) => {
                if (ev.key === 'Enter') openStationPage({ artistId: mix.artistId, name: mix.artistName, kind: 'mix' });
            },
        },
        el('div', { className: 'sp-card-art-wrap' }, cover, fab),
        el('div', { className: 'sp-card-sub-2', title: mix.subtitle, text: mix.subtitle })
    );
}

function buildRadioStationCard(st) {
    const trio = el(
        'div',
        { className: 'radio-trio' },
        st.leftImage ? el('img', { className: 'radio-circle side left', src: st.leftImage, alt: '', loading: 'lazy' }) : null,
        st.rightImage ? el('img', { className: 'radio-circle side right', src: st.rightImage, alt: '', loading: 'lazy' }) : null,
        st.centerImage ? el('img', { className: 'radio-circle main', src: st.centerImage, alt: st.title, loading: 'lazy' }) : null
    );

    const cover = el(
        'div',
        { className: 'radio-cover', style: `--radio-bg:${st.bgColor || '#b8b8ff'}` },
        el('div', { className: 'radio-top' }, el('span', { className: 'radio-dot' }), el('span', { className: 'radio-tag', text: 'RADIO' })),
        trio,
        el('div', { className: 'radio-name', title: st.title, text: st.title })
    );

    const fab = el(
        'button',
        {
            className: 'hover-play-fab',
            type: 'button',
            title: `Play ${st.title} Radio`,
            onclick: (ev) => {
                ev.stopPropagation();
                openStationPage({ artistId: st.artistId, name: st.artistName, kind: 'radio', autoPlay: true });
            },
        },
        svgPlay(18)
    );

    return el(
        'div',
        {
            className: 'sp-card',
            role: 'button',
            tabindex: '0',
            onclick: () => openStationPage({ artistId: st.artistId, name: st.artistName, kind: 'radio' }),
            onkeydown: (ev) => {
                if (ev.key === 'Enter') openStationPage({ artistId: st.artistId, name: st.artistName, kind: 'radio' });
            },
        },
        el('div', { className: 'sp-card-art-wrap' }, cover, fab),
        el('div', { className: 'sp-card-sub-2', title: st.subtitle, text: st.subtitle })
    );
}

function buildTrackSquareCard(track, list, index) {
    const art = el('div', { className: 'sp-card-art' });
    if (track.image) art.appendChild(el('img', { src: track.image, alt: track.title, loading: 'lazy' }));
    else art.textContent = track.title.slice(0, 2).toUpperCase();

    const fab = el(
        'button',
        {
            className: 'hover-play-fab',
            type: 'button',
            title: `Play ${track.title}`,
            onclick: (ev) => {
                ev.stopPropagation();
                playTrackList(list, index);
            },
        },
        svgPlay(18)
    );

    return el(
        'div',
        {
            className: 'sp-card',
            role: 'button',
            tabindex: '0',
            onpointerenter: () => scheduleHoverPrefetch(track),
            onpointerleave: () => cancelHoverPrefetch(track),
            onfocus: () => scheduleHoverPrefetch(track, 120),
            onclick: () => playTrackList(list, index),
            onkeydown: (ev) => {
                if (ev.key === 'Enter') playTrackList(list, index);
            },
        },
        el('div', { className: 'sp-card-art-wrap' }, art, fab),
        el('div', { className: 'sp-card-title', title: track.title, text: track.title }),
        el('button', {
            className: 'artist-inline-btn',
            type: 'button',
            title: track.artist,
            text: track.artist,
            onclick: (ev) => {
                ev.stopPropagation();
                openArtistPage({ id: track.artistId, name: track.artist });
            },
        })
    );
}

function buildShowcaseCard(item) {
    return el(
        'div',
        {
            className: 'showcase-card',
            role: 'button',
            tabindex: '0',
            onclick: () => openStationPage({ artistId: item.artistId, name: item.title, kind: item.kind }),
        },
        item.image ? el('img', { className: 'showcase-bg', src: item.image, alt: '', loading: 'lazy' }) : null,
        el('div', { className: 'showcase-scrim' }),
        el(
            'div',
            { className: 'showcase-top' },
            item.image ? el('img', { className: 'showcase-mini', src: item.image, alt: '' }) : null,
            el(
                'div',
                {},
                el('div', { className: 'showcase-kicker', text: item.kicker }),
                el('div', { className: 'showcase-title', text: item.title })
            )
        ),
        el(
            'div',
            { className: 'showcase-bottom' },
            el('div', { className: 'showcase-sub', text: item.subtitle }),
            el(
                'button',
                {
                    className: 'showcase-play',
                    type: 'button',
                    title: `Play ${item.title}`,
                    onclick: (ev) => {
                        ev.stopPropagation();
                        openStationPage({ artistId: item.artistId, name: item.title, kind: item.kind, autoPlay: true });
                    },
                },
                svgPlay(20)
            )
        )
    );
}

function renderStationView() {
    const st = state.activeStation;
    if (!st) {
        navigate('home');
        return;
    }
    const tracks = st.tracks || [];
    const art = el('div', { className: 'hero-art' });
    if (st.image) art.appendChild(el('img', { src: st.image, alt: st.title }));

    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            art,
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker', text: st.kind === 'mix' ? 'Personalized Mix' : 'Artist Radio' }),
                el('h1', { className: 'hero-title', text: st.title }),
                el('div', { className: 'hero-sub', text: state.activeStationLoading ? 'Building station...' : `${st.subtitle} • ${tracks.length} songs` })
            )
        )
    );

    viewRoot.appendChild(
        el(
            'div',
            { className: 'action-bar' },
            el(
                'button',
                {
                    className: 'big-play-btn',
                    type: 'button',
                    disabled: tracks.length === 0 ? 'true' : null,
                    onclick: () => playTrackList(tracks, 0),
                },
                svgPlay(24)
            ),
            el('button', {
                className: 'btn ghost',
                type: 'button',
                text: 'Shuffle',
                disabled: tracks.length === 0 ? 'true' : null,
                onclick: () => {
                    state.shuffle = true;
                    document.getElementById('btn-shuffle').classList.add('active');
                    playTrackList(tracks, Math.floor(Math.random() * tracks.length));
                },
            }),
            st.artistId
                ? el('button', {
                      className: 'btn ghost',
                      type: 'button',
                      text: `Open ${st.artistName || 'Artist'}`,
                      onclick: () => openArtistPage({ id: st.artistId, name: st.artistName }),
                  })
                : null
        )
    );

    if (tracks.length > 0) {
        viewRoot.appendChild(buildTrackTable(tracks));
    }
}

function renderHome() {
    const wash = el('div', { className: 'home-header-wash' });

    // Top Spotify filter pills
    const filters = [
        { id: 'all', label: 'All' },
        { id: 'arab', label: 'Arab Trending' },
        { id: 'global', label: 'Global' },
        { id: 'mixes', label: 'Top Mixes' },
        { id: 'radio', label: 'Radio Stations' },
        { id: 'artists', label: 'Artists' },
    ];
    const chips = el('div', { className: 'filter-chips' });
    for (const f of filters) {
        chips.appendChild(
            el('button', {
                className: `chip-btn${state.homeFilter === f.id ? ' active' : ''}`,
                type: 'button',
                text: f.label,
                onclick: () => {
                    state.homeFilter = f.id;
                    renderView();
                },
            })
        );
    }
    wash.appendChild(chips);
    wash.appendChild(el('h1', { className: 'greeting-h1', text: greetingText() }));

    // Spotify 2x3 quick-access horizontal grid
    const quickGrid = el('div', { className: 'quick-grid' });
    const quickItems = [
        {
            title: 'Liked Songs',
            isLiked: true,
            tracks: state.library.likedTracks || [],
            onOpen: () => navigate('liked'),
        },
    ];
    for (const pl of (state.library.playlists || []).slice(0, 3)) {
        quickItems.push({ title: pl.name, image: pl.image, tracks: pl.tracks || [], onOpen: () => navigate('playlist', pl.id) });
    }
    for (const mix of (state.discover.topMixes || [])) {
        if (quickItems.length >= 6) break;
        quickItems.push({
            title: mix.title,
            image: mix.image,
            onOpen: () => openStationPage({ artistId: mix.artistId, name: mix.artistName, kind: 'mix' }),
            onPlay: () => openStationPage({ artistId: mix.artistId, name: mix.artistName, kind: 'mix', autoPlay: true }),
        });
    }

    for (const item of quickItems.slice(0, 6)) {
        const art = el('div', { className: `quick-tile-art${item.isLiked ? ' liked-grad' : ''}` });
        if (item.isLiked) art.appendChild(svgHeart(20, true));
        else if (item.image) art.appendChild(el('img', { src: item.image, alt: '' }));
        else art.textContent = item.title.slice(0, 2).toUpperCase();

        const fab = el(
            'button',
            {
                className: 'hover-play-fab',
                type: 'button',
                title: `Play ${item.title}`,
                onclick: (ev) => {
                    ev.stopPropagation();
                    if (item.onPlay) item.onPlay();
                    else if (item.tracks?.length) playTrackList(item.tracks, 0);
                    else item.onOpen();
                },
            },
            svgPlay(16)
        );
        quickGrid.appendChild(
            el('div', { className: 'quick-tile', role: 'button', tabindex: '0', onclick: item.onOpen }, art, el('span', { className: 'quick-tile-title', text: item.title }), fab)
        );
    }
    wash.appendChild(quickGrid);
    viewRoot.appendChild(wash);

    if (!state.discover.loaded) {
        viewRoot.appendChild(createPulseLoader('Tuning your mixes, Arab trending, and live stations...'));
        return;
    }

    const flt = state.homeFilter;
    const matchRegion = (region) => flt === 'all' || flt === region;

    // 1. Your top mixes
    if (flt === 'all' || flt === 'mixes' || flt === 'arab' || flt === 'global') {
        const mixes = (state.discover.topMixes || []).filter((m) => flt === 'mixes' || matchRegion(m.region));
        const sec = buildHorizontalShelf({
            id: 'top-mixes',
            title: 'Your top mixes',
            cards: mixes.map(buildMixCard),
        });
        if (sec) viewRoot.appendChild(sec);
    }

    // 2. Recommended Stations (3-portrait pastel RADIO cards!)
    if (flt === 'all' || flt === 'radio' || flt === 'arab' || flt === 'global') {
        const stations = (state.discover.stations || []).filter((s) => flt === 'radio' || matchRegion(s.region));
        const sec = buildHorizontalShelf({
            id: 'stations',
            kicker: 'Non-stop music based on your favorite songs and artists.',
            title: 'Recommended Stations',
            cards: stations.map(buildRadioStationCard),
        });
        if (sec) viewRoot.appendChild(sec);
    }

    // 3. Arab Trending
    if (flt === 'all' || flt === 'arab') {
        const arab = state.discover.arabTrending || [];
        const sec = buildHorizontalShelf({
            id: 'arab-trending',
            kicker: 'Top hits from AL SHAMI, Amr Diab, Siilawy, Marwan Pablo & more',
            title: 'Arab Trending',
            cards: arab.map((t, i) => buildTrackSquareCard(t, arab, i)),
        });
        if (sec) viewRoot.appendChild(sec);
    }

    // 4. Your favorite artists (circular portraits)
    if (flt === 'all' || flt === 'artists' || flt === 'arab' || flt === 'global') {
        const arts = state.discover.favoriteArtists || [];
        const sec = buildHorizontalShelf({
            id: 'fav-artists',
            title: 'Your favorite artists',
            cards: arts.map(buildArtistCard),
        });
        if (sec) viewRoot.appendChild(sec);
    }

    // 5. Recommended for today
    if (flt === 'all' || flt === 'arab' || flt === 'global') {
        const rec = state.discover.recommendedToday || [];
        const sec = buildHorizontalShelf({
            id: 'rec-today',
            kicker: 'Inspired by your recent activity',
            title: 'Recommended for today',
            cards: rec.map((t, i) => buildTrackSquareCard(t, rec, i)),
        });
        if (sec) viewRoot.appendChild(sec);
    }

    // 6. Made for you (tall showcase cards)
    if ((flt === 'all' || flt === 'mixes' || flt === 'arab' || flt === 'global') && state.discover.madeForYou?.length > 0) {
        const items = state.discover.madeForYou.filter((m) => flt === 'mixes' || matchRegion(m.region));
        if (items.length > 0) {
            viewRoot.appendChild(el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Made for you' })));
            viewRoot.appendChild(el('div', { className: 'showcase-grid' }, ...items.map(buildShowcaseCard)));
        }
    }

    // 7. Global Charts & New Songs
    if (flt === 'all' || flt === 'global') {
        const glob = state.discover.globalTracks || [];
        const sec = buildHorizontalShelf({
            id: 'global-trending',
            kicker: 'World top charts & new releases',
            title: 'Global Trending',
            cards: glob.map((t, i) => buildTrackSquareCard(t, glob, i)),
        });
        if (sec) viewRoot.appendChild(sec);
    }

    // 8. User's own imported playlists
    if (flt === 'all' && state.library.playlists?.length > 0) {
        const pls = state.library.playlists;
        const sec = buildHorizontalShelf({
            id: 'user-playlists',
            title: 'Your imported playlists',
            cards: pls.map((pl) => {
                const art = el('div', { className: 'sp-card-art' });
                if (pl.image) art.appendChild(el('img', { src: pl.image, alt: '', loading: 'lazy' }));
                else art.textContent = pl.name.slice(0, 2).toUpperCase();
                const fab = el(
                    'button',
                    {
                        className: 'hover-play-fab',
                        type: 'button',
                        onclick: (ev) => {
                            ev.stopPropagation();
                            if (pl.tracks?.length) playTrackList(pl.tracks, 0);
                        },
                    },
                    svgPlay(18)
                );
                return el(
                    'div',
                    { className: 'sp-card', role: 'button', tabindex: '0', onclick: () => navigate('playlist', pl.id) },
                    el('div', { className: 'sp-card-art-wrap' }, art, fab),
                    el('div', { className: 'sp-card-title', text: pl.name }),
                    el('div', { className: 'sp-card-sub', text: `${pl.tracks?.length || 0} songs` })
                );
            }),
        });
        if (sec) viewRoot.appendChild(sec);
    }
}

function renderPlaylistView(playlist) {
    if (!playlist) {
        navigate('home');
        return;
    }
    const tracks = playlist.tracks || [];
    const isLiked = playlist.id === '__liked__';

    const art = el('div', { className: `hero-art${isLiked ? ' liked-grad' : ''}` });
    if (isLiked) art.appendChild(svgHeart(64, true));
    else if (playlist.image) art.appendChild(el('img', { src: playlist.image, alt: '' }));
    else art.textContent = playlist.name.slice(0, 2).toUpperCase();

    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            art,
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker', text: 'Playlist' }),
                el('h1', { className: 'hero-title', text: playlist.name }),
                el('div', { className: 'hero-sub', text: `${playlist.owner || 'PulsePlay'} • ${tracks.length} songs, ${formatTotalDuration(tracks)}` })
            )
        )
    );

    viewRoot.appendChild(
        el(
            'div',
            { className: 'action-bar' },
            el(
                'button',
                {
                    className: 'big-play-btn',
                    type: 'button',
                    title: 'Play all',
                    disabled: tracks.length === 0 ? 'true' : null,
                    onclick: () => playTrackList(tracks, 0),
                },
                svgPlay(24)
            ),
            el('button', {
                className: 'btn ghost',
                type: 'button',
                text: 'Shuffle',
                disabled: tracks.length === 0 ? 'true' : null,
                onclick: () => {
                    state.shuffle = true;
                    document.getElementById('btn-shuffle').classList.add('active');
                    playTrackList(tracks, Math.floor(Math.random() * tracks.length));
                },
            }),
            el('button', {
                className: 'btn ghost',
                type: 'button',
                text: 'Download Offline',
                disabled: tracks.length === 0 ? 'true' : null,
                onclick: () => downloadPlaylistOffline(tracks, playlist.name),
            }),
            !isLiked
                ? el('button', {
                      className: 'btn danger',
                      type: 'button',
                      text: 'Delete Playlist',
                      onclick: async () => {
                          const res = await api('/api/playlist/delete', {
                              method: 'POST',
                              body: JSON.stringify({ id: playlist.id }),
                          });
                          state.library = res.library;
                          renderSidebar();
                          navigate('home');
                          toast(`Removed "${playlist.name}"`);
                      },
                  })
                : el('button', {
                      className: 'btn ghost',
                      type: 'button',
                      text: 'Import Liked Songs',
                      onclick: () => navigate('import'),
                  })
        )
    );

    if (tracks.length === 0) {
        viewRoot.appendChild(
            el(
                'div',
                { className: 'empty-box' },
                el('h3', { text: isLiked ? 'No Liked Songs yet' : 'This playlist is empty' }),
                el('p', { text: isLiked ? 'Heart any song while searching, or open Import and paste your Spotify Liked Songs.' : 'Click + on any song to add it to this playlist, or import from Spotify.' })
            )
        );
        return;
    }
    viewRoot.appendChild(buildTrackTable(tracks, false, { playlistId: isLiked ? '' : playlist.id }));
}

function renderArtistView() {
    const a = state.activeArtist;
    if (!a) {
        navigate('home');
        return;
    }

    const art = el('div', { className: 'hero-art circle' });
    if (a.image) art.appendChild(el('img', { src: a.image, alt: a.name }));
    else art.textContent = (a.name || '?').slice(0, 2).toUpperCase();

    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            art,
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker' }, el('span', { className: 'verified-dot', text: '✓' }), 'Verified Artist'),
                el('h1', { className: 'hero-title', text: a.name || 'Artist' }),
                el('div', { className: 'hero-sub', text: state.activeArtistLoading ? 'Loading artist profile...' : (formatFans(a.fans) || 'Artist catalog') })
            )
        )
    );

    const tracks = a.topTracks || [];
    viewRoot.appendChild(
        el(
            'div',
            { className: 'action-bar' },
            el(
                'button',
                {
                    className: 'big-play-btn',
                    type: 'button',
                    title: `Play ${a.name}`,
                    disabled: tracks.length === 0 ? 'true' : null,
                    onclick: () => playTrackList(tracks, 0),
                },
                svgPlay(24)
            ),
            el('button', {
                className: 'btn ghost',
                type: 'button',
                text: 'Shuffle',
                disabled: tracks.length === 0 ? 'true' : null,
                onclick: () => {
                    state.shuffle = true;
                    document.getElementById('btn-shuffle').classList.add('active');
                    playTrackList(tracks, Math.floor(Math.random() * tracks.length));
                },
            }),
            a.id
                ? el('button', {
                      className: 'btn ghost',
                      type: 'button',
                      text: 'Start Artist Radio',
                      onclick: () => openStationPage({ artistId: a.id, name: a.name, kind: 'radio' }),
                  })
                : null
        )
    );

    if (tracks.length > 0) {
        viewRoot.appendChild(el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Popular' })));
        viewRoot.appendChild(buildTrackTable(tracks));
    } else if (!state.activeArtistLoading) {
        viewRoot.appendChild(el('div', { className: 'empty-box' }, el('p', { text: 'No catalog tracks returned for this artist. Try searching by song title above.' })));
    }

    if (a.albums?.length > 0) {
        viewRoot.appendChild(el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Discography' })));
        const shelf = el('div', { className: 'card-shelf' });
        for (const alb of a.albums) shelf.appendChild(buildAlbumCard(alb));
        viewRoot.appendChild(shelf);
    }

    if (a.relatedArtists?.length > 0) {
        const relSec = buildHorizontalShelf({
            id: `fans-like-${a.id}`,
            title: 'Fans also like',
            cards: a.relatedArtists.map(buildArtistCard),
        });
        if (relSec) viewRoot.appendChild(relSec);
    }
}

function renderAlbumView() {
    if (state.activeAlbumLoading) {
        viewRoot.appendChild(el('div', { className: 'empty-box' }, el('p', { text: 'Loading album...' })));
        return;
    }
    const alb = state.activeAlbum;
    if (!alb) {
        navigate('home');
        return;
    }
    const tracks = alb.tracks || [];
    const art = el('div', { className: 'hero-art' });
    if (alb.image) art.appendChild(el('img', { src: alb.image, alt: alb.title }));

    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            art,
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker', text: 'Album' }),
                el('h1', { className: 'hero-title', text: alb.title }),
                el(
                    'div',
                    { className: 'hero-sub' },
                    el('button', {
                        className: 'artist-inline-btn',
                        style: 'font-weight:700;color:var(--text-primary);font-size:13px;',
                        type: 'button',
                        text: alb.artist,
                        onclick: () => openArtistPage({ id: alb.artistId, name: alb.artist }),
                    }),
                    ` • ${alb.releaseDate ? alb.releaseDate.slice(0, 4) + ' • ' : ''}${tracks.length} songs`
                )
            )
        )
    );

    viewRoot.appendChild(
        el(
            'div',
            { className: 'action-bar' },
            el('button', { className: 'big-play-btn', type: 'button', onclick: () => playTrackList(tracks, 0) }, svgPlay(24))
        )
    );
    viewRoot.appendChild(buildTrackTable(tracks));
}

function renderSearchView() {
    if (state.searchLoading) {
        viewRoot.appendChild(el('div', { className: 'empty-box' }, el('h3', { text: `Searching "${state.searchQuery}"...` }), el('p', { text: 'Fetching artists, songs, and albums.' })));
        return;
    }
    if (state.searchError) {
        viewRoot.appendChild(el('div', { className: 'empty-box' }, el('p', { style: 'color:var(--danger)', text: state.searchError })));
        return;
    }
    if (!state.searchQuery) {
        viewRoot.appendChild(el('div', { className: 'empty-box' }, el('h3', { text: 'Search for new songs & artists' }), el('p', { text: 'Type any song, artist, or album in the pill search bar above.' })));
        return;
    }
    if (state.searchTracks.length === 0 && state.searchArtists.length === 0) {
        viewRoot.appendChild(el('div', { className: 'empty-box' }, el('h3', { text: `No results for "${state.searchQuery}"` }), el('p', { text: 'Check spelling or try another track or artist name.' })));
        return;
    }

    // Spotify's signature Top Result (left) + Songs (right) split
    if (state.searchTopResult || state.searchTracks.length > 0) {
        const split = el('div', { className: 'search-split' });

        if (state.searchTopResult) {
            const tr = state.searchTopResult;
            const isArtist = tr.kind === 'artist';
            const item = tr.item;
            const art = el('div', { className: `tr-hero-art${isArtist ? ' circle' : ''}` });
            if (item.image) art.appendChild(el('img', { src: item.image, alt: '' }));

            const fab = el(
                'button',
                {
                    className: 'hover-play-fab',
                    type: 'button',
                    title: 'Play',
                    onclick: async (ev) => {
                        ev.stopPropagation();
                        if (isArtist) {
                            const res = await api(`/api/artist?id=${encodeURIComponent(item.id)}`);
                            if (res.artist?.topTracks?.length) playTrackList(res.artist.topTracks, 0);
                        } else {
                            playTrackList(state.searchTracks, 0);
                        }
                    },
                },
                svgPlay(18)
            );

            const leftCol = el(
                'div',
                {},
                el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Top result' })),
                el(
                    'div',
                    {
                        className: 'top-result-card',
                        onclick: () => (isArtist ? openArtistPage(item) : playTrackList(state.searchTracks, 0)),
                    },
                    art,
                    el('div', { className: 'tr-hero-name', text: isArtist ? item.name : item.title }),
                    el(
                        'div',
                        { className: 'tr-hero-badge' },
                        el('span', { className: 'pill-tag', text: isArtist ? 'Artist' : 'Song' }),
                        el('span', { text: isArtist ? formatFans(item.fans) : item.artist })
                    ),
                    fab
                )
            );
            split.appendChild(leftCol);
        }

        if (state.searchTracks.length > 0) {
            const rightCol = el(
                'div',
                {},
                el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Songs' })),
                buildTrackTable(state.searchTracks.slice(0, 4), true)
            );
            split.appendChild(rightCol);
        }
        viewRoot.appendChild(split);
    }

    if (state.searchArtists.length > 0) {
        viewRoot.appendChild(el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Artists' })));
        const shelf = el('div', { className: 'card-shelf' });
        for (const a of state.searchArtists) shelf.appendChild(buildArtistCard(a));
        viewRoot.appendChild(shelf);
    }

    if (state.searchAlbums.length > 0) {
        viewRoot.appendChild(el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'Albums' })));
        const shelf = el('div', { className: 'card-shelf' });
        for (const alb of state.searchAlbums) shelf.appendChild(buildAlbumCard(alb));
        viewRoot.appendChild(shelf);
    }

    if (state.searchTracks.length > 4) {
        viewRoot.appendChild(el('div', { className: 'shelf-head' }, el('h2', { className: 'shelf-title', text: 'All songs' })));
        viewRoot.appendChild(buildTrackTable(state.searchTracks));
    }
}

function renderImportView() {
    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker', text: 'Library Sync' }),
                el('h1', { className: 'hero-title', text: 'Import Spotify' }),
                el('div', { className: 'hero-sub', text: 'Import your Liked Songs and playlists with zero Premium subscription or API key.' })
            )
        )
    );

    const grid = el('div', { className: 'panel-grid' });

    const urlInput = el('textarea', {
        className: 'code-area',
        style: 'min-height: 92px;',
        placeholder: 'Paste playlist/album URLs OR press Ctrl+A then Ctrl+C in Spotify Liked Songs and paste all track links here...',
    });
    const urlBtn = el('button', {
        className: 'btn primary',
        type: 'button',
        text: 'Import Link(s)',
        onclick: async () => {
            const urls = urlInput.value.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
            if (urls.length === 0) return;
            const trackUrls = urls.filter((u) => /open\.spotify\.com\/track\/|^spotify:track:/i.test(u));
            const otherUrls = urls.filter((u) => !/open\.spotify\.com\/track\/|^spotify:track:/i.test(u));
            urlBtn.disabled = true;
            urlBtn.textContent = trackUrls.length > 0 ? `Importing ${trackUrls.length} track(s)...` : 'Importing...';
            let lastPl = null;
            let importedPlaylists = 0;
            let importedTracks = 0;
            try {
                if (trackUrls.length > 0) {
                    const res = await api('/api/import/tracks', {
                        method: 'POST',
                        body: JSON.stringify({ urls: trackUrls }),
                    });
                    state.library = res.library;
                    importedTracks = res.importedCount || 0;
                }
                for (const u of otherUrls) {
                    const res = await api('/api/import/url', {
                        method: 'POST',
                        body: JSON.stringify({ url: u }),
                    });
                    state.library = res.library;
                    lastPl = res.playlist;
                    importedPlaylists++;
                }
                renderSidebar();
                if (importedTracks > 0 && importedPlaylists === 0) {
                    toast(`Imported ${importedTracks} track(s) into Liked Songs!`);
                    navigate('liked');
                } else {
                    toast(`Imported ${importedPlaylists} playlist(s)${importedTracks > 0 ? ` and ${importedTracks} Liked Songs` : ''}.`);
                    if (lastPl) navigate('playlist', lastPl.id);
                    else navigate('liked');
                }
            } catch (e) {
                toast(e.message, true);
            } finally {
                urlBtn.disabled = false;
                urlBtn.textContent = 'Import Link(s)';
            }
        },
    });
    const pUrl = el(
        'div',
        { className: 'panel' },
        el('h3', { text: '1. Paste Playlist Links or Copied Liked Songs (Free)' }),
        el('p', { text: 'For Liked Songs: open Liked Songs in Spotify Desktop, press Ctrl+A then Ctrl+C, and paste here. For playlists: Share -> Copy link.' }),
        el('div', { className: 'field' }, el('label', { text: 'Spotify Link(s) or Copied Track URLs' }), urlInput),
        el('div', { className: 'row-btns' }, urlBtn)
    );

    const fileInput = el('input', { className: 'text-input', type: 'file', accept: '.csv,.json', multiple: 'true' });
    const pFile = el(
        'div',
        { className: 'panel' },
        el('h3', { text: '2. Exportify CSV or Spotify JSON (Free)' }),
        el('p', { text: 'Select one or more .csv files from exportify.net or Spotify Privacy exports (Playlist1.json, YourLibrary.json).' }),
        el('div', { className: 'field' }, el('label', { text: 'Choose .csv or .json file(s)' }), fileInput),
        el(
            'div',
            { className: 'row-btns' },
            el('button', {
                className: 'btn primary',
                type: 'button',
                text: 'Import File(s)',
                onclick: async () => {
                    const files = Array.from(fileInput.files || []);
                    if (files.length === 0) {
                        toast('Select one or more .csv or .json files first.', true);
                        return;
                    }
                    let totalPl = 0, totalTr = 0, firstPl = null;
                    try {
                        for (const file of files) {
                            const content = await file.text();
                            const res = await api('/api/import/file', {
                                method: 'POST',
                                body: JSON.stringify({ filename: file.name, content }),
                            });
                            state.library = res.library;
                            totalPl += res.playlists.length;
                            totalTr += res.playlists.reduce((a, p) => a + p.tracks.length, 0);
                            if (!firstPl && res.playlists[0]) firstPl = res.playlists[0];
                        }
                        renderSidebar();
                        toast(`Imported ${totalPl} playlist(s) (${totalTr} tracks)`);
                        if (firstPl) navigate('playlist', firstPl.id);
                    } catch (e) {
                        toast(e.message, true);
                    }
                },
            })
        )
    );

    const clientIdInput = el('input', {
        className: 'text-input',
        type: 'text',
        placeholder: 'Spotify App Client ID (Premium app owner only)',
        value: state.settings.spotifyClientId || '',
    });
    const pOAuth = el(
        'div',
        { className: 'panel' },
        el('h3', { text: '3. Spotify OAuth PKCE (Premium App Owner)' }),
        el('p', { text: 'Spotify requires an active Premium subscription on the Developer App owner; Free accounts should use Box 1 or Box 2.' }),
        el('p', {}, 'Redirect URI: ', el('span', { className: 'inline-code', text: state.redirectUri })),
        el('div', { className: 'field' }, el('label', { text: 'Spotify Client ID' }), clientIdInput),
        el(
            'div',
            { className: 'row-btns' },
            el('button', {
                className: 'btn',
                type: 'button',
                text: state.connected ? 'Reconnect Spotify' : 'Connect Spotify',
                onclick: async () => {
                    try {
                        const data = await api('/api/spotify/auth-url', {
                            method: 'POST',
                            body: JSON.stringify({ clientId: clientIdInput.value }),
                        });
                        window.location.href = data.authUrl;
                    } catch (e) {
                        toast(e.message, true);
                    }
                },
            }),
            state.connected ? el('button', { className: 'btn', type: 'button', text: 'Sync Now', onclick: syncSpotifyAccount }) : null
        )
    );

    grid.append(pUrl, pFile, pOAuth);
    viewRoot.appendChild(grid);
}

function renderThemesView() {
    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker', text: 'Customization' }),
                el('h1', { className: 'hero-title', text: 'Themes & Audio' }),
                el('div', { className: 'hero-sub', text: 'Switch themes live with zero restarts or link a local music folder.' })
            )
        )
    );

    const grid = el('div', { className: 'panel-grid' });
    const buildThemeBtn = (th) =>
        el(
            'button',
            {
                className: `theme-card${state.settings.theme === th.id ? ' active' : ''}`,
                type: 'button',
                onclick: async () => {
                    state.settings.theme = th.id;
                    applyThemeToDocument(th.id, state.settings.customCss);
                    await api('/api/settings', { method: 'POST', body: JSON.stringify({ theme: th.id }) });
                    renderView();
                    toast(`Theme: ${th.name}`);
                },
            },
            el('span', { className: 'swatch-dot', style: `background:${th.color}` }),
            el(
                'span',
                { className: 'theme-card-meta' },
                el('span', { className: 'theme-card-name', text: th.name }),
                th.sub ? el('span', { className: 'theme-card-sub', text: th.sub }) : null
            ),
            th.live ? el('span', { className: 'live-badge', text: 'LIVE' }) : null
        );

    const liveSwatches = el('div', { className: 'theme-swatches' }, ...THEMES.filter((t) => t.live).map(buildThemeBtn));
    const staticSwatches = el('div', { className: 'theme-swatches' }, ...THEMES.filter((t) => !t.live).map(buildThemeBtn));

    const cssArea = el('textarea', { className: 'code-area', placeholder: ':root { --accent: #ff9900; }' });
    cssArea.value = state.settings.customCss || '';
    const pTheme = el(
        'div',
        { className: 'panel' },
        el('h3', { text: 'Live Theme Preset & Custom CSS' }),
        el('div', { className: 'theme-group-label', text: 'Animated Live Themes' }),
        liveSwatches,
        el('div', { className: 'theme-group-label', text: 'Static Themes' }),
        staticSwatches,
        el('div', { className: 'field' }, el('label', { text: 'Custom CSS' }), cssArea),
        el(
            'div',
            { className: 'row-btns' },
            el('button', {
                className: 'btn primary',
                type: 'button',
                text: 'Save Custom CSS',
                onclick: async () => {
                    state.settings.customCss = cssArea.value;
                    applyThemeToDocument(state.settings.theme, state.settings.customCss);
                    await api('/api/settings', { method: 'POST', body: JSON.stringify({ customCss: cssArea.value }) });
                    toast('Saved custom CSS.');
                },
            })
        )
    );

    const dirInput = el('input', {
        className: 'text-input',
        type: 'text',
        placeholder: 'C:\\Users\\you\\Music',
        value: state.settings.localMusicDir || '',
    });
    const discordSwitch = el('button', {
        className: `eq-switch${state.settings.discordRpcEnabled !== false ? ' on' : ''}`,
        type: 'button',
        role: 'switch',
        'aria-checked': String(state.settings.discordRpcEnabled !== false),
        'aria-label': 'Enable Discord Rich Presence',
        onclick: async () => {
            const next = state.settings.discordRpcEnabled === false;
            try {
                const res = await api('/api/settings', {
                    method: 'POST',
                    body: JSON.stringify({ discordRpcEnabled: next }),
                });
                state.settings = res.settings;
                schedulePresenceSync(true);
                renderView();
                toast(next ? 'Discord Rich Presence enabled.' : 'Discord Rich Presence paused.');
            } catch (e) {
                toast(e.message || 'Could not update Discord Rich Presence.', true);
            }
        },
    });
    const discordIdError = el('div', { className: 'field-error-text', text: '' });
    const discordIdInput = el('input', {
        className: 'text-input',
        type: 'text',
        inputmode: 'numeric',
        maxlength: '22',
        placeholder: 'Default Pulse Play App ID (optional)',
        value: state.settings.discordClientId || '',
    });
    discordIdInput.addEventListener('input', () => {
        discordIdError.textContent = '';
    });
    const discordSection = el(
        'div',
        { className: 'discord-section' },
        el(
            'div',
            { className: 'audio-pop-row' },
            el('span', { className: 'sync-col-title', text: 'Discord Rich Presence' }),
            discordSwitch
        ),
        el('p', {
            className: 'discord-hint',
            text: 'Broadcasts your current song, artist, album art, and live progress bar to Discord Desktop automatically.',
        }),
        el(
            'div',
            { className: 'field' },
            el('label', { text: 'Discord App Client ID (optional)' }),
            discordIdInput,
            discordIdError
        ),
        el(
            'div',
            { className: 'row-btns' },
            el('button', {
                className: 'btn ghost',
                type: 'button',
                text: 'Save Discord ID',
                onclick: async () => {
                    const val = discordIdInput.value.trim();
                    try {
                        const res = await api('/api/settings', {
                            method: 'POST',
                            body: JSON.stringify({ discordClientId: val }),
                        });
                        state.settings = res.settings;
                        schedulePresenceSync(true);
                        toast(val ? 'Saved custom Discord App ID.' : 'Reset Discord App ID to default.');
                    } catch (e) {
                        discordIdError.textContent = e.message || 'Invalid Discord App ID.';
                    }
                },
            }),
            window.__PULSEPLAY_NATIVE__
                ? el('button', {
                      className: 'btn ghost',
                      type: 'button',
                      text: 'Mini Player (Ctrl+Shift+M)',
                      onclick: () => postNativeIpc('window-mini-player'),
                  })
                : null
        )
    );
    const pAudio = el(
        'div',
        { className: 'panel' },
        el('h3', { text: 'Ad-Free Audio Engine' }),
        el('p', {
            text: state.ytDlp.available
                ? `${state.ytDlp.bundled ? 'Built-in ' : ''}yt-dlp ${state.ytDlp.version} active for ad-free full-track streaming.`
                : 'yt-dlp unavailable; configure a local folder below.',
        }),
        el('p', { text: `Local indexed files: ${state.localTrackCount}` }),
        el('div', { className: 'field' }, el('label', { text: 'Local Music Folder' }), dirInput),
        el(
            'div',
            { className: 'row-btns' },
            el('button', {
                className: 'btn primary',
                type: 'button',
                text: 'Save & Scan Folder',
                onclick: async () => {
                    const res = await api('/api/settings', {
                        method: 'POST',
                        body: JSON.stringify({ localMusicDir: dirInput.value.trim() }),
                    });
                    state.settings = res.settings;
                    state.localTrackCount = res.localTrackCount;
                    renderView();
                    toast(`Indexed ${res.localTrackCount} local audio files.`);
                },
            })
        ),
        discordSection
    );

    const eqBands = normalizedEqBands(state.settings.eqBands);
    const eqSwitch = el('button', {
        className: `eq-switch${state.settings.eqEnabled ? ' on' : ''}`,
        type: 'button',
        role: 'switch',
        'aria-checked': String(Boolean(state.settings.eqEnabled)),
        'aria-label': 'Enable 10-band equalizer',
        onclick: () => {
            state.settings.eqEnabled = !state.settings.eqEnabled;
            applyEqToEngine();
            persistAudioSettings(true);
            renderView();
        },
    });
    const presetRow = el('div', { className: 'chip-row' });
    for (const p of EQ_PRESET_LIST) {
        presetRow.appendChild(
            el('button', {
                className: `audio-chip${state.settings.eqPreset === p.id && state.settings.eqEnabled ? ' active' : ''}`,
                type: 'button',
                text: p.label,
                onclick: () => selectEqPreset(p.id),
            })
        );
    }
    if (state.settings.eqPreset === 'custom') {
        presetRow.appendChild(
            el('span', {
                className: `audio-chip${state.settings.eqEnabled ? ' active' : ''}`,
                text: 'Custom',
            })
        );
    }
    const eqGrid = el('div', { className: `eq-bands-grid${state.settings.eqEnabled ? '' : ' disabled'}` });
    EQ_FREQUENCIES.forEach((freq, idx) => {
        const dbVal = eqBands[idx];
        const dbLabel = el('span', {
            className: `eq-band-db${dbVal !== 0 ? ' changed' : ''}`,
            text: formatDbLabel(dbVal),
        });
        const slider = el('input', {
            className: 'eq-band-slider',
            type: 'range',
            min: '-12',
            max: '12',
            step: '0.5',
            value: String(dbVal),
            'aria-label': `${EQ_FREQ_LABELS[idx]} Hz gain in dB`,
        });
        slider.addEventListener('input', () => {
            const v = Math.max(-12, Math.min(12, Number(slider.value) || 0));
            state.settings.eqBands[idx] = v;
            state.settings.eqPreset = 'custom';
            if (!state.settings.eqEnabled) {
                state.settings.eqEnabled = true;
                eqGrid.classList.remove('disabled');
                eqSwitch.classList.add('on');
                eqSwitch.setAttribute('aria-checked', 'true');
            }
            dbLabel.textContent = formatDbLabel(v);
            dbLabel.classList.toggle('changed', v !== 0);
            applyEqToEngine();
            persistAudioSettings(false);
        });
        slider.addEventListener('change', () => {
            persistAudioSettings(true);
            renderView();
        });
        eqGrid.appendChild(
            el(
                'div',
                { className: 'eq-band-col' },
                dbLabel,
                el('div', { className: 'eq-slider-wrap' }, slider),
                el('span', { className: 'eq-band-freq', text: EQ_FREQ_LABELS[idx] })
            )
        );
    });

    const cfViewVal = el('span', {
        className: `audio-pop-val${state.settings.crossfadeSec > 0 ? ' active' : ''}`,
        text: state.settings.crossfadeSec > 0 ? `${state.settings.crossfadeSec}s` : 'Off',
    });
    const cfViewSlider = el('input', {
        className: 'audio-range-full',
        type: 'range',
        min: '0',
        max: '12',
        step: '1',
        value: String(state.settings.crossfadeSec || 0),
        'aria-label': 'Crossfade duration',
    });
    cfViewSlider.addEventListener('input', () => {
        const sec = Math.max(0, Math.min(12, Number(cfViewSlider.value) || 0));
        state.settings.crossfadeSec = sec;
        cfViewVal.textContent = sec > 0 ? `${sec}s` : 'Off';
        cfViewVal.classList.toggle('active', sec > 0);
        updateAudioControlsIndicator();
        persistAudioSettings(false);
    });
    cfViewSlider.addEventListener('change', () => persistAudioSettings(true));

    const sleepViewChips = el('div', { className: 'chip-row' });
    const activeSleep = activeSleepOptionId();
    for (const opt of SLEEP_OPTIONS) {
        const isActive =
            opt.id === 'off'
                ? state.sleepTimerMode === 'off'
                : opt.id === 'end-of-track'
                  ? state.sleepTimerMode === 'end-of-track'
                  : state.sleepTimerMode === 'timed' && activeSleep === opt.id;
        sleepViewChips.appendChild(
            el('button', {
                className: `audio-chip${isActive ? ' active' : ''}`,
                type: 'button',
                text: opt.label,
                onclick: () => {
                    setSleepTimer(opt.id, opt.minutes);
                    renderView();
                },
            })
        );
    }

    const pEq = el(
        'div',
        { className: 'panel eq-panel' },
        el(
            'div',
            { className: 'audio-pop-row' },
            el('h3', { style: 'margin:0;', text: '10-Band Equalizer & Playback' }),
            el(
                'div',
                { className: 'row-btns', style: 'align-items:center;' },
                el('button', {
                    className: 'btn ghost',
                    type: 'button',
                    text: 'Reset Flat',
                    onclick: () => {
                        state.settings.eqPreset = 'flat';
                        state.settings.eqBands = EQ_PRESETS.flat.slice();
                        applyEqToEngine();
                        persistAudioSettings(true);
                        renderView();
                        toast('Equalizer reset to Flat.');
                    },
                }),
                eqSwitch
            )
        ),
        presetRow,
        eqGrid,
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Track Crossfade (0–12 seconds)' }),
                cfViewVal
            ),
            cfViewSlider
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Sleep Timer' }),
                el('span', { className: 'audio-pop-val', id: 'view-sleep-val', text: 'Off' })
            ),
            sleepViewChips
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Endless Radio / Smart Autoplay' }),
                el('button', {
                    className: `eq-switch${state.settings.autoplayEnabled !== false ? ' on' : ''}`,
                    type: 'button',
                    role: 'switch',
                    'aria-checked': String(state.settings.autoplayEnabled !== false),
                    'aria-label': 'Enable Endless Radio autoplay',
                    onclick: () => setAutoplayEnabled(state.settings.autoplayEnabled === false),
                })
            ),
            el('p', {
                className: 'discord-hint',
                text: 'Automatically queues deduped related tracks when your queue ends and repeat is off.',
            })
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'Volume Normalization' }),
                el('button', {
                    className: `eq-switch${state.settings.loudnessNormEnabled ? ' on' : ''}`,
                    type: 'button',
                    role: 'switch',
                    'aria-checked': String(Boolean(state.settings.loudnessNormEnabled)),
                    'aria-label': 'Enable Web Audio volume normalization',
                    onclick: () => {
                        state.settings.loudnessNormEnabled = !state.settings.loudnessNormEnabled;
                        pulseEngine.ensureAudioGraph();
                        applyEqToEngine();
                        persistAudioSettings(true);
                        if (state.audioPopoverOpen) renderAudioPopover();
                        renderView();
                        toast(state.settings.loudnessNormEnabled ? 'Volume normalization enabled.' : 'Volume normalization off.');
                    },
                })
            ),
            el('p', {
                className: 'discord-hint',
                text: 'Levels quiet and loud tracks smoothly alongside the 10-band EQ and crossfade.',
            })
        ),
        el(
            'div',
            { className: 'audio-pop-section' },
            el(
                'div',
                { className: 'audio-pop-row' },
                el('span', { className: 'audio-pop-label', text: 'SponsorBlock Auto-Skip' }),
                el('button', {
                    className: `eq-switch${state.settings.sponsorblockEnabled !== false ? ' on' : ''}`,
                    type: 'button',
                    role: 'switch',
                    'aria-checked': String(state.settings.sponsorblockEnabled !== false),
                    'aria-label': 'Enable SponsorBlock auto-skip',
                    onclick: () => {
                        state.settings.sponsorblockEnabled = state.settings.sponsorblockEnabled === false;
                        persistAudioSettings(true);
                        if (!state.settings.sponsorblockEnabled) {
                            state.skipSegments = [];
                            pulseEngine.setSkipSegments([], 0);
                        } else if (currentTrack()) {
                            loadSponsorBlockForTrack(currentTrack(), state.playSeq);
                        }
                        renderView();
                        toast(state.settings.sponsorblockEnabled ? 'SponsorBlock auto-skip enabled.' : 'SponsorBlock auto-skip paused.');
                    },
                })
            ),
            el('p', {
                className: 'discord-hint',
                text: 'Skips non-music intros, outros, and sponsor segments on YouTube streams with instant Undo.',
            })
        )
    );

    const backupFileInput = el('input', {
        type: 'file',
        accept: '.json,application/json',
        className: 'hidden',
    });
    backupFileInput.addEventListener('change', () => {
        const f = backupFileInput.files?.[0];
        backupFileInput.value = '';
        if (f) importDesktopBackupFile(f);
    });

    const modeChips = el(
        'div',
        { className: 'chip-row' },
        el('button', {
            className: `audio-chip${state.backupImportMode === 'merge' ? ' active' : ''}`,
            type: 'button',
            text: 'Merge (Keep existing)',
            onclick: () => {
                state.backupImportMode = 'merge';
                renderView();
            },
        }),
        el('button', {
            className: `audio-chip${state.backupImportMode === 'replace' ? ' active' : ''}`,
            type: 'button',
            text: 'Replace Library',
            onclick: () => {
                state.backupImportMode = 'replace';
                renderView();
            },
        })
    );

    const lanCol = el('div', { className: 'sync-col' });
    lanCol.append(
        el('div', { className: 'sync-col-title', text: 'LAN Wi-Fi QR Sync (Opt-In)' }),
        el('p', {
            className: 'sync-desc',
            text: 'Transfer your library to iPhone Safari PWA or another device on the same Wi-Fi. Off by default; sessions auto-expire after 10 minutes and never share Spotify tokens.',
        })
    );

    if (state.lanSync.active && state.lanSync.expiresAtMs > Date.now()) {
        const qrSrc = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(state.lanSync.qrSvg || '')}`;
        const formattedCode = `${state.lanSync.code.slice(0, 3)} ${state.lanSync.code.slice(3)}`;
        lanCol.append(
            el(
                'div',
                { className: 'lan-active-box' },
                el('img', { className: 'lan-qr-img', src: qrSrc, alt: 'LAN Wi-Fi Sync QR code' }),
                el(
                    'div',
                    { className: 'lan-meta' },
                    el('div', { className: 'lan-code-pill', text: formattedCode }),
                    el('div', { className: 'lan-url-text', text: state.lanSync.baseUrl }),
                    el('div', {
                        className: 'lan-ttl-text',
                        id: 'lan-sync-ttl',
                        text: `${formatCountdown(state.lanSync.expiresAtMs - Date.now())} remaining`,
                    }),
                    el(
                        'div',
                        { className: 'row-btns' },
                        el('button', {
                            className: 'btn ghost',
                            type: 'button',
                            text: 'Copy URL',
                            onclick: () => {
                                navigator.clipboard?.writeText(state.lanSync.baseUrl).catch(() => {});
                                toast('Copied LAN sync URL.');
                            },
                        }),
                        el('button', {
                            className: 'btn danger',
                            type: 'button',
                            text: 'Stop LAN Sync',
                            onclick: async () => {
                                try {
                                    await api('/api/lan-sync/stop', { method: 'POST' });
                                    state.lanSync = { active: false, url: '', baseUrl: '', code: '', expiresAtMs: 0, qrSvg: '' };
                                    syncLanTimerLoop();
                                    renderView();
                                    toast('Stopped LAN sync.');
                                } catch (e) {
                                    toast(e.message || 'Could not stop LAN sync.', true);
                                }
                            },
                        })
                    )
                )
            )
        );
    } else {
        lanCol.append(
            el(
                'div',
                { className: 'row-btns' },
                el('button', {
                    className: 'btn primary',
                    type: 'button',
                    text: 'Start LAN Sync',
                    onclick: async () => {
                        try {
                            const res = await api('/api/lan-sync/start', { method: 'POST' });
                            state.lanSync = res.lanSync || state.lanSync;
                            syncLanTimerLoop();
                            renderView();
                            toast('LAN Wi-Fi Sync started (expires in 10 min).');
                        } catch (e) {
                            toast(e.message || 'Could not start LAN sync.', true);
                        }
                    },
                })
            )
        );
    }

    const pSync = el(
        'div',
        { className: 'panel sync-panel' },
        el('h3', { style: 'margin:0;', text: 'Backup & Cross-Device Sync' }),
        el(
            'div',
            { className: 'sync-grid' },
            el(
                'div',
                { className: 'sync-col' },
                el('div', { className: 'sync-col-title', text: 'Library Backup File (.json)' }),
                el('p', {
                    className: 'sync-desc',
                    text: 'Export or import liked songs, playlists, EQ, and theme settings as a portable JSON file.',
                }),
                modeChips,
                backupFileInput,
                el(
                    'div',
                    { className: 'row-btns' },
                    el('button', {
                        className: 'btn primary',
                        type: 'button',
                        text: 'Export Backup (.json)',
                        onclick: exportDesktopBackup,
                    }),
                    el('button', {
                        className: state.backupImportMode === 'replace' ? 'btn danger' : 'btn ghost',
                        type: 'button',
                        text: state.backupImportMode === 'replace' ? 'Import & Replace...' : 'Import & Merge...',
                        onclick: () => backupFileInput.click(),
                    })
                )
            ),
            lanCol
        )
    );

    const upd = state.updateStatus || {
        currentVersion: state.appVersion,
        state: 'idle',
        latestVersion: null,
        releaseNotes: '',
        assetSize: 0,
        downloadedBytes: 0,
        totalBytes: 0,
        sha256: null,
        stagedReady: false,
        error: null,
    };
    const isChecking = upd.state === 'checking';
    const isDownloading = upd.state === 'downloading';
    const isReady = upd.state === 'ready' || upd.stagedReady;
    const isAvailable = upd.state === 'available';
    const pct =
        upd.totalBytes > 0
            ? Math.min(100, Math.round((upd.downloadedBytes / upd.totalBytes) * 100))
            : 0;
    const statusText = isChecking
        ? 'Checking GitHub Releases...'
        : isDownloading
          ? `Downloading v${upd.latestVersion || ''} (${pct}% • ${formatUpdateMb(upd.downloadedBytes)} / ${formatUpdateMb(upd.totalBytes)})`
          : isReady
            ? `v${upd.latestVersion || ''} verified with SHA-256 and staged.`
            : isAvailable
              ? `PulsePlay v${upd.latestVersion || ''} (${formatUpdateMb(upd.assetSize)}) is available.`
              : upd.state === 'up_to_date'
                ? 'You are running the latest release.'
                : upd.state === 'error'
                  ? upd.error || 'Could not check for updates.'
                  : 'Automatic startup checks run quietly via GitHub Releases.';
    const statusPillText = isReady
        ? 'READY'
        : isDownloading
          ? `${pct}%`
          : isAvailable
            ? `v${upd.latestVersion}`
            : upd.state === 'up_to_date'
              ? 'UP TO DATE'
              : `v${upd.currentVersion || state.appVersion}`;
    const pUpdate = el(
        'div',
        { className: 'panel update-panel' },
        el(
            'div',
            { className: 'audio-pop-row' },
            el('h3', { style: 'margin:0;', text: 'App Updates' }),
            el('span', {
                className: `update-status-pill${isReady || isAvailable ? ' accent' : ''}`,
                text: statusPillText,
            })
        ),
        el('p', {
            className: `sync-desc${upd.state === 'error' ? ' error-text' : ''}`,
            text: `Installed v${upd.currentVersion || state.appVersion} • ${statusText}`,
        }),
        isDownloading
            ? el(
                  'div',
                  { className: 'update-progress-track', role: 'progressbar', 'aria-valuenow': String(pct), 'aria-valuemin': '0', 'aria-valuemax': '100' },
                  el('div', { className: 'update-progress-fill', style: `width:${pct}%` })
              )
            : null,
        (isAvailable || isReady) && upd.sha256
            ? el('div', {
                  className: 'update-sha-row',
                  text: `SHA-256: ${upd.sha256.slice(0, 16)}...${upd.sha256.slice(-12)}`,
              })
            : null,
        (isAvailable || isReady) && upd.releaseNotes
            ? el('div', {
                  className: 'update-notes-box',
                  text: upd.releaseNotes.slice(0, 420),
              })
            : null,
        el(
            'div',
            { className: 'row-btns' },
            isReady
                ? el('button', {
                      className: 'btn primary',
                      type: 'button',
                      text: `Update & Restart (v${upd.latestVersion || ''})`,
                      onclick: applyStagedUpdate,
                  })
                : isAvailable
                  ? el('button', {
                        className: 'btn primary',
                        type: 'button',
                        text: `Download v${upd.latestVersion || ''}`,
                        onclick: startUpdateDownload,
                    })
                  : null,
            isAvailable || isReady
                ? el('button', {
                      className: 'btn ghost',
                      type: 'button',
                      text: "What's New",
                      onclick: openUpdateModal,
                  })
                : null,
            el('button', {
                className: isReady || isAvailable ? 'btn ghost' : 'btn primary',
                type: 'button',
                disabled: isChecking || isDownloading,
                text: isChecking ? 'Checking...' : 'Check for Updates',
                onclick: checkForUpdatesManual,
            })
        )
    );

    if (isAvailable || isDownloading || isReady) {
        grid.append(pUpdate, pEq, pSync, pTheme, pAudio);
    } else {
        grid.append(pEq, pSync, pUpdate, pTheme, pAudio);
    }
    viewRoot.appendChild(grid);
    updateSleepTimerUi();
}

function renderDownloadsView() {
    const records = state.offlineTracks || [];
    const tracks = records.map((r) => r.track);
    const art = el('div', { className: 'hero-art downloads-grad' }, svgDownload(64, false));

    viewRoot.appendChild(
        el(
            'div',
            { className: 'hero-banner' },
            art,
            el(
                'div',
                { className: 'hero-meta' },
                el('div', { className: 'hero-kicker', text: 'Offline Library' }),
                el('h1', { className: 'hero-title', text: 'Downloads' }),
                el('div', {
                    className: 'hero-sub',
                    text: `${tracks.length} ${tracks.length === 1 ? 'song' : 'songs'} • ${formatBytes(state.offlineBytes)} on disk • Instant zero-latency playback`,
                })
            )
        )
    );

    viewRoot.appendChild(
        el(
            'div',
            { className: 'action-bar' },
            el(
                'button',
                {
                    className: 'big-play-btn',
                    type: 'button',
                    title: 'Play all offline tracks',
                    disabled: tracks.length === 0 ? 'true' : null,
                    onclick: () => playTrackList(tracks, 0),
                },
                svgPlay(24)
            ),
            el('button', {
                className: 'btn ghost',
                type: 'button',
                text: 'Shuffle',
                disabled: tracks.length === 0 ? 'true' : null,
                onclick: () => {
                    state.shuffle = true;
                    document.getElementById('btn-shuffle').classList.add('active');
                    playTrackList(tracks, Math.floor(Math.random() * tracks.length));
                },
            }),
            el('span', { className: 'offline-size-pill', text: formatBytes(state.offlineBytes) }),
            tracks.length > 0
                ? el('button', {
                      className: 'btn danger',
                      type: 'button',
                      text: 'Clear Downloads',
                      onclick: async () => {
                          if (!window.confirm(`Delete all ${tracks.length} downloaded songs (${formatBytes(state.offlineBytes)}) from disk?`)) return;
                          try {
                              await api('/api/downloads/clear', { method: 'POST' });
                              state.offlineIds = new Set();
                              state.offlineTracks = [];
                              state.offlineBytes = 0;
                              renderSidebar();
                              renderView();
                              updateNowPlayingDownloadBtn();
                              toast('Cleared all offline downloads');
                          } catch (e) {
                              toast(e.message || 'Could not clear downloads', true);
                          }
                      },
                  })
                : null
        )
    );

    if (tracks.length === 0) {
        viewRoot.appendChild(
            el(
                'div',
                { className: 'empty-card' },
                el('h3', { text: 'No offline songs yet' }),
                el('p', { text: 'Click the download icon on any track or "Download Offline" on a playlist to play instantly without internet.' }),
                el('button', {
                    className: 'btn primary',
                    type: 'button',
                    text: 'Browse Home',
                    onclick: () => navigate('home'),
                })
            )
        );
        return;
    }

    viewRoot.appendChild(buildTrackTable(tracks));
}

let activeListeningSession = null;

function formatListeningTime(totalSeconds) {
    const sec = Math.max(0, Math.floor(Number(totalSeconds) || 0));
    if (sec < 60) return `${sec}s`;
    const mins = Math.floor(sec / 60);
    if (mins < 60) return `${mins}m`;
    const hours = Math.floor(mins / 60);
    const remMins = mins % 60;
    return remMins > 0 ? `${hours}h ${remMins}m` : `${hours}h`;
}

function formatPeakHour(hour) {
    if (hour === null || hour === undefined || Number.isNaN(Number(hour))) return '—';
    const h = ((Number(hour) % 24) + 24) % 24;
    const suffix = h >= 12 ? 'PM' : 'AM';
    const hr12 = h % 12 === 0 ? 12 : h % 12;
    return `${hr12} ${suffix}`;
}

function flushListeningSession(minSec = 10, useKeepalive = false) {
    const sess = activeListeningSession;
    if (!sess || !sess.track || !sess.track.title || !sess.track.artist) return;
    const rounded = Math.floor(sess.listenedSec);
    if (rounded < minSec || rounded <= sess.lastFlushedSec) return;
    sess.lastFlushedSec = rounded;
    const payload = JSON.stringify({
        track: sess.track,
        listenedSec: rounded,
        sessionId: sess.sessionId,
        playedAtMs: sess.startedAtMs,
    });
    if (useKeepalive) {
        fetch('/api/stats/record', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: payload,
            keepalive: true,
        }).catch(() => {});
        return;
    }
    api('/api/stats/record', { method: 'POST', body: payload })
        .then(() => {
            if (state.view === 'stats') refreshStatsSummary(state.statsRange, true);
        })
        .catch(() => {});
}

function beginListeningSession(track) {
    flushListeningSession(5);
    if (!track || !track.title || !track.artist) {
        activeListeningSession = null;
        return;
    }
    activeListeningSession = {
        sessionId: `dsk_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`,
        track: { ...track },
        startedAtMs: Date.now(),
        listenedSec: 0,
        lastFlushedSec: 0,
        lastAudioTime: null,
    };
}

function tickListeningSession(curSec) {
    const sess = activeListeningSession;
    if (!sess || audioEl.paused || state.isResolving) return;
    if (!Number.isFinite(curSec) || curSec < 0) return;
    if (sess.lastAudioTime !== null) {
        const delta = curSec - sess.lastAudioTime;
        if (delta > 0 && delta <= 2.5) {
            sess.listenedSec += delta;
        }
    }
    sess.lastAudioTime = curSec;
    if (sess.listenedSec >= 10 && (sess.lastFlushedSec === 0 || sess.listenedSec - sess.lastFlushedSec >= 20)) {
        flushListeningSession(10);
    }
}

let statsReqSeq = 0;
async function refreshStatsSummary(range = state.statsRange, silent = false) {
    const targetRange = range === 'month' || range === 'all' ? range : 'week';
    state.statsRange = targetRange;
    const seq = ++statsReqSeq;
    if (!silent) {
        state.statsLoading = true;
        state.statsError = '';
        if (state.view === 'stats') renderView();
    }
    try {
        const tzOffset = new Date().getTimezoneOffset();
        const res = await api(`/api/stats?range=${encodeURIComponent(targetRange)}&tzOffset=${encodeURIComponent(String(tzOffset))}`);
        if (seq !== statsReqSeq) return;
        state.statsSummary = res.stats || null;
        state.statsLoading = false;
        state.statsError = '';
        renderSidebar();
        if (state.view === 'stats') renderView();
    } catch (e) {
        if (seq !== statsReqSeq) return;
        state.statsLoading = false;
        state.statsError = e?.message || 'Could not load listening stats.';
        if (state.view === 'stats') renderView();
    }
}

function drawRoundedRectPath(ctx, x, y, w, h, r) {
    const radius = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    ctx.moveTo(x + radius, y);
    ctx.arcTo(x + w, y, x + w, y + h, radius);
    ctx.arcTo(x + w, y + h, x, y + h, radius);
    ctx.arcTo(x, y + h, x, y, radius);
    ctx.arcTo(x, y, x + w, y, radius);
    ctx.closePath();
}

function fitCanvasText(ctx, text, maxWidth) {
    const raw = String(text || '');
    if (ctx.measureText(raw).width <= maxWidth) return raw;
    let out = raw;
    while (out.length > 1 && ctx.measureText(`${out}…`).width > maxWidth) {
        out = out.slice(0, -1);
    }
    return `${out}…`;
}

function renderWrappedCanvasCard(canvas, summary) {
    const w = 1080;
    const h = 1350;
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return false;

    const cs = getComputedStyle(document.documentElement);
    const tok = (name, fallback) => cs.getPropertyValue(name).trim() || fallback;
    const bgOuter = tok('--bg-outer', '#090a0f');
    const bgCard = tok('--bg-card', '#141722');
    const bgElevated = tok('--bg-elevated', '#1c2130');
    const stroke = tok('--stroke-strong', '#32394f');
    const textPrimary = tok('--text-primary', '#f6f7fb');
    const textSecondary = tok('--text-secondary', '#a2a8bc');
    const textMuted = tok('--text-muted', '#6f768c');
    const accent = tok('--accent', '#ff3d68');
    const secondary = tok('--secondary', '#22f0c4');
    const accentFg = tok('--accent-fg', '#ffffff');

    const bgGrad = ctx.createLinearGradient(0, 0, w, h);
    bgGrad.addColorStop(0, bgOuter);
    bgGrad.addColorStop(1, bgCard);
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, w, h);

    const glowA = ctx.createRadialGradient(160, 140, 20, 160, 140, 560);
    glowA.addColorStop(0, accent);
    glowA.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.save();
    ctx.globalAlpha = 0.22;
    ctx.fillStyle = glowA;
    ctx.fillRect(0, 0, w, h);
    const glowB = ctx.createRadialGradient(w - 140, h - 180, 20, w - 140, h - 180, 520);
    glowB.addColorStop(0, secondary);
    glowB.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = glowB;
    ctx.fillRect(0, 0, w, h);
    ctx.restore();

    const pad = 72;
    ctx.strokeStyle = accent;
    ctx.lineWidth = 4.5;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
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
    ctx.fillText('PulsePlay', pad + 94, 106);

    const rangeLabel = summary.timeframe === 'week' ? 'THIS WEEK' : summary.timeframe === 'month' ? 'THIS MONTH' : 'ALL TIME';
    ctx.font = '700 20px "Plus Jakarta Sans", sans-serif';
    const badgeW = ctx.measureText(rangeLabel).width + 40;
    drawRoundedRectPath(ctx, w - pad - badgeW, 72, badgeW, 44, 22);
    ctx.fillStyle = accent;
    ctx.fill();
    ctx.fillStyle = accentFg;
    ctx.textAlign = 'center';
    ctx.fillText(rangeLabel, w - pad - badgeW / 2, 101);
    ctx.textAlign = 'left';

    ctx.fillStyle = textSecondary;
    ctx.font = '700 22px "Plus Jakarta Sans", sans-serif';
    ctx.fillText('PULSE WRAPPED', pad, 178);

    ctx.fillStyle = textPrimary;
    ctx.font = '800 84px "Syne", "Plus Jakarta Sans", sans-serif';
    ctx.fillText(formatListeningTime(summary.totalSeconds), pad, 268);

    ctx.fillStyle = textSecondary;
    ctx.font = '500 26px "Plus Jakarta Sans", sans-serif';
    ctx.fillText('total listening time on this device', pad, 310);

    const kpis = [
        { label: 'TRACKS PLAYED', value: String(summary.totalPlays) },
        { label: 'STREAK', value: `${summary.currentStreakDays}d` },
        { label: 'ARTISTS', value: String(summary.uniqueArtists) },
        { label: 'PEAK HOUR', value: formatPeakHour(summary.peakHour) },
    ];
    const kpiGap = 20;
    const kpiW = (w - pad * 2 - kpiGap * 3) / 4;
    kpis.forEach((item, idx) => {
        const kx = pad + idx * (kpiW + kpiGap);
        const ky = 352;
        drawRoundedRectPath(ctx, kx, ky, kpiW, 118, 20);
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
    drawRoundedRectPath(ctx, pad, chartY, w - pad * 2, chartH, 22);
    ctx.fillStyle = bgCard;
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.fillStyle = textPrimary;
    ctx.font = '700 22px "Plus Jakarta Sans", sans-serif';
    ctx.fillText('Listening Rhythm', pad + 26, chartY + 38);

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
        drawRoundedRectPath(ctx, bx, by, barW, bh, 6);
        ctx.fillStyle = sec === maxSec && sec > 0 ? accent : sec > 0 ? secondary : bgElevated;
        ctx.fill();
    });

    const colTop = 704;
    const colGap = 24;
    const colW = (w - pad * 2 - colGap) / 2;
    const colH = 516;

    const drawTopCard = (x, title, rows, isArtist) => {
        drawRoundedRectPath(ctx, x, colTop, colW, colH, 22);
        ctx.fillStyle = bgCard;
        ctx.fill();
        ctx.strokeStyle = stroke;
        ctx.lineWidth = 1.5;
        ctx.stroke();

        ctx.fillStyle = textPrimary;
        ctx.font = '700 24px "Plus Jakarta Sans", sans-serif';
        ctx.fillText(title, x + 28, colTop + 44);

        const slice = rows.slice(0, 5);
        slice.forEach((row, idx) => {
            const ry = colTop + 90 + idx * 82;
            ctx.fillStyle = idx === 0 ? accent : textMuted;
            ctx.font = '800 24px "Syne", "Plus Jakarta Sans", sans-serif';
            ctx.fillText(String(idx + 1), x + 28, ry + 26);

            ctx.fillStyle = textPrimary;
            ctx.font = '700 22px "Plus Jakarta Sans", sans-serif';
            const primaryText = isArtist ? row.artist : row.title;
            ctx.fillText(fitCanvasText(ctx, primaryText, colW - 110), x + 68, ry + 22);

            ctx.fillStyle = textSecondary;
            ctx.font = '500 18px "Plus Jakarta Sans", sans-serif';
            const subText = isArtist
                ? `${row.plays} ${row.plays === 1 ? 'play' : 'plays'} • ${formatListeningTime(row.seconds)}`
                : `${row.artist} • ${row.plays} ${row.plays === 1 ? 'play' : 'plays'}`;
            ctx.fillText(fitCanvasText(ctx, subText, colW - 110), x + 68, ry + 48);

            if (isArtist) {
                const trackW = colW - 96;
                drawRoundedRectPath(ctx, x + 68, ry + 58, trackW, 6, 3);
                ctx.fillStyle = bgElevated;
                ctx.fill();
                drawRoundedRectPath(ctx, x + 68, ry + 58, Math.max(10, (trackW * (row.sharePct || 0)) / 100), 6, 3);
                ctx.fillStyle = idx === 0 ? accent : secondary;
                ctx.fill();
            }
        });
    };

    drawTopCard(pad, 'Top Artists', summary.topArtists || [], true);
    drawTopCard(pad + colW + colGap, 'Top Tracks', summary.topTracks || [], false);

    ctx.fillStyle = textMuted;
    ctx.font = '600 20px "Plus Jakarta Sans", sans-serif';
    ctx.fillText('100% Local • Private on your device', pad, h - 54);
    ctx.textAlign = 'right';
    ctx.fillStyle = textSecondary;
    ctx.fillText(`PulsePlay v${state.appVersion || '1.2.3'}`, w - pad, h - 54);
    ctx.textAlign = 'left';
    return true;
}

function exportWrappedShareCardPng(summary) {
    if (!summary || summary.totalPlays === 0) {
        toast('Listen to a song first to generate your Pulse Wrapped card.', true);
        return;
    }
    const canvas = document.createElement('canvas');
    if (!renderWrappedCanvasCard(canvas, summary)) {
        toast('Canvas export is not available in this window.', true);
        return;
    }
    const url = canvas.toDataURL('image/png');
    const a = document.createElement('a');
    a.href = url;
    a.download = `pulseplay-wrapped-${summary.timeframe || 'week'}.png`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    toast(`Saved Pulse Wrapped (${summary.timeframe}) PNG share card.`);
}

function renderStatsView() {
    const summary = state.statsSummary;
    const range = state.statsRange || 'week';
    const shell = el('div', { className: 'wrapped-shell' });

    const rangeDefs = [
        { id: 'week', label: 'This Week' },
        { id: 'month', label: 'This Month' },
        { id: 'all', label: 'All Time' },
    ];
    const rangeGroup = el(
        'div',
        { className: 'wrapped-range-group', role: 'tablist', 'aria-label': 'Listening stats timeframe' },
        ...rangeDefs.map((item) =>
            el('button', {
                className: `wrapped-range-btn${range === item.id ? ' active' : ''}`,
                type: 'button',
                role: 'tab',
                'aria-selected': range === item.id ? 'true' : 'false',
                text: item.label,
                onclick: () => {
                    if (state.statsRange !== item.id) {
                        refreshStatsSummary(item.id, false);
                    }
                },
            })
        )
    );

    const exportBtn = el('button', {
        className: 'btn primary',
        type: 'button',
        text: 'Export Share Card',
        disabled: !summary || summary.totalPlays === 0 ? 'true' : null,
        onclick: () => exportWrappedShareCardPng(summary),
    });

    shell.appendChild(
        el(
            'div',
            { className: 'wrapped-header' },
            el(
                'div',
                { className: 'wrapped-heading-group' },
                el('div', { className: 'wrapped-kicker', text: 'Local Listening Stats' }),
                el('h1', { className: 'wrapped-title', text: 'Pulse Wrapped' }),
                el('div', { className: 'wrapped-sub', text: '100% private • Tracked and stored strictly on this PC' })
            ),
            el('div', { className: 'wrapped-controls' }, rangeGroup, exportBtn)
        )
    );

    if (state.statsLoading && !summary) {
        shell.appendChild(
            el(
                'div',
                { className: 'empty-card' },
                el('h3', { text: 'Loading your listening stats...' }),
                el('p', { text: 'Crunching plays, listening minutes, and daily streaks locally.' })
            )
        );
        viewRoot.appendChild(shell);
        return;
    }

    if (state.statsError) {
        shell.appendChild(
            el(
                'div',
                { className: 'empty-card' },
                el('h3', { text: 'Could not load Pulse Wrapped' }),
                el('p', { text: state.statsError }),
                el('button', {
                    className: 'btn primary',
                    type: 'button',
                    text: 'Retry',
                    onclick: () => refreshStatsSummary(range, false),
                })
            )
        );
        viewRoot.appendChild(shell);
        return;
    }

    if (!summary || summary.totalPlays === 0) {
        const hasOtherEvents = summary && summary.totalEvents > 0 && range !== 'all';
        shell.appendChild(
            el(
                'div',
                { className: 'empty-card' },
                el('h3', {
                    text: hasOtherEvents
                        ? 'No plays recorded in this timeframe'
                        : 'Your Pulse Wrapped starts with your next song',
                }),
                el('p', {
                    text: hasOtherEvents
                        ? 'Switch to All Time to see your earlier listening history, or queue a track now.'
                        : 'Play any track for at least 10 seconds to record plays, listening minutes, streaks, and top artists locally.',
                }),
                el('button', {
                    className: 'btn primary',
                    type: 'button',
                    text: hasOtherEvents ? 'View All Time' : 'Browse Home',
                    onclick: () => {
                        if (hasOtherEvents) refreshStatsSummary('all', false);
                        else navigate('home');
                    },
                })
            )
        );
        viewRoot.appendChild(shell);
        return;
    }

    const avgSec = summary.totalPlays > 0 ? Math.round(summary.totalSeconds / summary.totalPlays) : 0;
    shell.appendChild(
        el(
            'div',
            { className: 'wrapped-kpi-grid' },
            el(
                'div',
                { className: 'wrapped-kpi accent' },
                el('span', { className: 'wrapped-kpi-label', text: 'Listening Time' }),
                el('span', { className: 'wrapped-kpi-value', text: formatListeningTime(summary.totalSeconds) }),
                el('span', { className: 'wrapped-kpi-foot', text: `Avg ${formatListeningTime(avgSec)} per play` })
            ),
            el(
                'div',
                { className: 'wrapped-kpi' },
                el('span', { className: 'wrapped-kpi-label', text: 'Tracks Played' }),
                el('span', { className: 'wrapped-kpi-value', text: String(summary.totalPlays) }),
                el('span', {
                    className: 'wrapped-kpi-foot',
                    text: `${summary.uniqueTracks} unique ${summary.uniqueTracks === 1 ? 'track' : 'tracks'}`,
                })
            ),
            el(
                'div',
                { className: 'wrapped-kpi' },
                el('span', { className: 'wrapped-kpi-label', text: 'Listening Streak' }),
                el('span', {
                    className: 'wrapped-kpi-value',
                    text: `${summary.currentStreakDays} ${summary.currentStreakDays === 1 ? 'day' : 'days'}`,
                }),
                el('span', {
                    className: 'wrapped-kpi-foot',
                    text: `Best streak: ${summary.longestStreakDays} ${summary.longestStreakDays === 1 ? 'day' : 'days'}`,
                })
            ),
            el(
                'div',
                { className: 'wrapped-kpi' },
                el('span', { className: 'wrapped-kpi-label', text: 'Unique Artists' }),
                el('span', { className: 'wrapped-kpi-value', text: String(summary.uniqueArtists) }),
                el('span', { className: 'wrapped-kpi-foot', text: `Peak hour: ${formatPeakHour(summary.peakHour)}` })
            )
        )
    );

    const daily = summary.dailyActivity || [];
    const maxDaySec = Math.max(1, ...daily.map((d) => Number(d.seconds) || 0));
    const barsEl = el('div', { className: 'wrapped-bars' });
    daily.forEach((d, idx) => {
        const sec = Number(d.seconds) || 0;
        const pct = sec > 0 ? Math.max(7, Math.round((sec / maxDaySec) * 100)) : 0;
        const isPeak = sec > 0 && sec === maxDaySec;
        const showLabel = daily.length <= 7 || idx % 2 === 0 || idx === daily.length - 1;
        barsEl.appendChild(
            el(
                'div',
                {
                    className: `wrapped-bar-col${isPeak ? ' peak' : ''}${sec === 0 ? ' empty' : ''}`,
                    title: `${d.dayKey}: ${formatListeningTime(sec)} (${d.plays} ${d.plays === 1 ? 'play' : 'plays'})`,
                },
                el(
                    'div',
                    { className: 'wrapped-bar-track' },
                    el('div', { className: 'wrapped-bar-fill', style: `height:${pct}%` })
                ),
                el('span', { className: 'wrapped-bar-label', text: showLabel ? d.label : '' })
            )
        );
    });

    shell.appendChild(
        el(
            'div',
            { className: 'wrapped-chart-card' },
            el(
                'div',
                { className: 'wrapped-card-head' },
                el('h2', { className: 'wrapped-card-title', text: 'Listening Rhythm' }),
                el('span', {
                    className: 'wrapped-card-meta',
                    text: `Last ${daily.length} days • Peak hour ${formatPeakHour(summary.peakHour)}`,
                })
            ),
            barsEl
        )
    );

    const artistRows = (summary.topArtists || []).map((a, idx) => {
        const art = el('span', { className: 'wrapped-rank-art round' });
        if (a.image) art.appendChild(el('img', { src: a.image, alt: '', loading: 'lazy' }));
        else art.textContent = (a.artist || '?').slice(0, 2).toUpperCase();
        return el(
            'button',
            {
                className: 'wrapped-rank-row',
                type: 'button',
                title: `Open ${a.artist}`,
                onclick: () => openArtistPage({ id: a.artistId || '', name: a.artist }),
            },
            el('span', { className: 'wrapped-rank-num', text: String(idx + 1) }),
            art,
            el(
                'span',
                { className: 'wrapped-rank-info' },
                el('span', { className: 'wrapped-rank-name', text: a.artist }),
                el(
                    'span',
                    { className: 'wrapped-share-track' },
                    el('span', { className: 'wrapped-share-fill', style: `width:${Math.max(4, a.sharePct || 0)}%` })
                )
            ),
            el(
                'span',
                { className: 'wrapped-rank-metric' },
                el('span', { className: 'wrapped-rank-primary', text: formatListeningTime(a.seconds) }),
                el('span', {
                    className: 'wrapped-rank-secondary',
                    text: `${a.plays} ${a.plays === 1 ? 'play' : 'plays'} • ${a.sharePct}%`,
                })
            )
        );
    });

    const playableTopTracks = (summary.topTracks || []).map((t) => ({
        id: t.trackId,
        title: t.title,
        artist: t.artist,
        artistId: t.artistId || '',
        album: t.album || '',
        image: t.image || '',
    }));

    const trackRows = (summary.topTracks || []).map((t, idx) => {
        const art = el('span', { className: 'wrapped-rank-art' });
        if (t.image) art.appendChild(el('img', { src: t.image, alt: '', loading: 'lazy' }));
        else art.textContent = (t.title || '?').slice(0, 2).toUpperCase();
        return el(
            'button',
            {
                className: 'wrapped-rank-row',
                type: 'button',
                title: `Play ${t.title}`,
                onclick: () => playTrackList(playableTopTracks, idx),
            },
            el('span', { className: 'wrapped-rank-num', text: String(idx + 1) }),
            art,
            el(
                'span',
                { className: 'wrapped-rank-info' },
                el('span', { className: 'wrapped-rank-name', text: t.title }),
                el('span', { className: 'wrapped-rank-sub', text: t.artist })
            ),
            el(
                'span',
                { className: 'wrapped-rank-metric' },
                el('span', {
                    className: 'wrapped-rank-primary',
                    text: `${t.plays} ${t.plays === 1 ? 'play' : 'plays'}`,
                }),
                el('span', { className: 'wrapped-rank-secondary', text: formatListeningTime(t.seconds) })
            )
        );
    });

    shell.appendChild(
        el(
            'div',
            { className: 'wrapped-columns' },
            el(
                'section',
                { className: 'wrapped-list-section' },
                el(
                    'div',
                    { className: 'wrapped-card-head' },
                    el('h2', { className: 'wrapped-card-title', text: 'Top Artists' }),
                    el('span', { className: 'wrapped-card-meta', text: `${artistRows.length} ranked` })
                ),
                el('div', { className: 'wrapped-rank-list' }, ...artistRows)
            ),
            el(
                'section',
                { className: 'wrapped-list-section' },
                el(
                    'div',
                    { className: 'wrapped-card-head' },
                    el('h2', { className: 'wrapped-card-title', text: 'Top Tracks' }),
                    el('span', { className: 'wrapped-card-meta', text: 'Click any track to play' })
                ),
                el('div', { className: 'wrapped-rank-list' }, ...trackRows)
            )
        )
    );

    shell.appendChild(
        el(
            'div',
            { className: 'wrapped-footer-row' },
            el('span', {
                className: 'wrapped-privacy-note',
                text: `${summary.totalEvents} local play events stored in data/listening-stats.json`,
            }),
            el('button', {
                className: 'btn danger',
                type: 'button',
                text: 'Reset Stats',
                onclick: async () => {
                    if (!window.confirm('Clear all local listening stats and streaks? This cannot be undone.')) return;
                    try {
                        await api('/api/stats/clear', { method: 'POST' });
                        activeListeningSession = null;
                        await refreshStatsSummary(range, false);
                        toast('Cleared local listening stats.');
                    } catch (e) {
                        toast(e?.message || 'Could not clear listening stats.', true);
                    }
                },
            })
        )
    );

    viewRoot.appendChild(shell);
}

function renderView() {
    resetVisibleTrackObserver();
    viewRoot.textContent = '';
    viewRoot.classList.remove('view-enter');
    void viewRoot.offsetWidth;
    viewRoot.classList.add('view-enter');
    viewRoot.scrollTop = 0;
    if (state.view === 'home') renderHome();
    else if (state.view === 'liked') {
        renderPlaylistView({
            id: '__liked__',
            name: 'Liked Songs',
            owner: state.library.profile?.displayName || 'You',
            tracks: state.library.likedTracks || [],
        });
    } else if (state.view === 'downloads') {
        renderDownloadsView();
    } else if (state.view === 'stats') {
        renderStatsView();
    } else if (state.view === 'playlist') {
        renderPlaylistView((state.library.playlists || []).find((p) => p.id === state.activePlaylistId));
    } else if (state.view === 'artist') renderArtistView();
    else if (state.view === 'album') renderAlbumView();
    else if (state.view === 'station') renderStationView();
    else if (state.view === 'search') renderSearchView();
    else if (state.view === 'import') renderImportView();
    else if (state.view === 'themes') renderThemesView();
}

function navigate(view, playlistId = null) {
    cancelLowPriorityPrefetch();
    state.view = view;
    state.activePlaylistId = playlistId;
    renderSidebar();
    renderView();
}

async function syncSpotifyAccount() {
    if (!state.connected) {
        navigate('import');
        return;
    }
    toast('Syncing Spotify library...');
    try {
        const res = await api('/api/spotify/sync', { method: 'POST' });
        state.library = res.library;
        renderSidebar();
        renderView();
        toast(`Synced ${res.library.playlists.length} playlists.`);
    } catch (e) {
        toast(e.message, true);
    }
}

let searchSeq = 0;
async function runSearch(rawQuery) {
    const q = String(rawQuery || '').trim();
    if (!q) return;

    if (/open\.spotify\.com\/(playlist|album|track)\/|spotify:(playlist|album|track):/i.test(q)) {
        toast('Importing Spotify link...');
        try {
            const isTrack = /open\.spotify\.com\/track\/|^spotify:track:/i.test(q);
            const res = await api(isTrack ? '/api/import/tracks' : '/api/import/url', {
                method: 'POST',
                body: JSON.stringify(isTrack ? { urls: [q] } : { url: q }),
            });
            state.library = res.library;
            renderSidebar();
            if (isTrack) {
                toast('Added track to Liked Songs!');
                navigate('liked');
            } else {
                toast(`Imported "${res.playlist.name}" (${res.playlist.tracks.length} tracks)`);
                navigate('playlist', res.playlist.id);
            }
        } catch (e) {
            toast(e.message, true);
        }
        return;
    }

    cancelLowPriorityPrefetch();
    const seq = ++searchSeq;
    state.searchQuery = q;
    state.searchLoading = true;
    state.searchError = '';
    state.searchTopResult = null;
    state.searchTracks = [];
    state.searchArtists = [];
    state.searchAlbums = [];
    navigate('search');

    try {
        const res = await api(`/api/search?q=${encodeURIComponent(q)}`);
        if (seq !== searchSeq) return;
        state.searchSource = res.source;
        state.searchTopResult = res.topResult || null;
        state.searchTracks = res.tracks || [];
        state.searchArtists = res.artists || [];
        state.searchAlbums = res.albums || [];
    } catch (e) {
        if (seq !== searchSeq) return;
        state.searchError = e.message;
    } finally {
        if (seq === searchSeq) {
            state.searchLoading = false;
            if (state.view === 'search') {
                renderView();
                if (state.searchTracks.length > 0) {
                    scheduleSearchResultsPrefetch(state.searchTracks, seq);
                }
            }
        }
    }
}

// Bindings
document.getElementById('btn-brand-home').addEventListener('click', () => navigate('home'));
document.getElementById('btn-home-round').addEventListener('click', () => navigate('home'));
document.getElementById('btn-nav-liked').addEventListener('click', () => navigate('liked'));
document.getElementById('btn-nav-downloads')?.addEventListener('click', () => {
    navigate('downloads');
    refreshDownloadsState();
});
document.getElementById('btn-nav-stats')?.addEventListener('click', () => {
    flushListeningSession(5);
    navigate('stats');
    refreshStatsSummary(state.statsRange, false);
});
document.getElementById('btn-topbar-import').addEventListener('click', () => navigate('import'));
document.getElementById('btn-topbar-update')?.addEventListener('click', openUpdateModal);
document.getElementById('btn-lib-create').addEventListener('click', openCreatePlaylistModal);
document.getElementById('btn-topbar-themes').addEventListener('click', () => navigate('themes'));
document.getElementById('btn-sync-quick').addEventListener('click', syncSpotifyAccount);
document.getElementById('btn-pl-modal-close')?.addEventListener('click', closePlaylistModal);
plModal?.addEventListener('click', (ev) => {
    if (ev.target === plModal) closePlaylistModal();
});
document.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape' && state.updateModalOpen) {
        closeUpdateModal(true);
        return;
    }
    if (ev.key === 'Escape' && plModal && !plModal.classList.contains('hidden')) {
        closePlaylistModal();
    }
});

document.getElementById('tab-nowplaying').addEventListener('click', () => setRightPanel(true, 'nowplaying'));
document.getElementById('tab-lyrics')?.addEventListener('click', () => setRightPanel(true, 'lyrics'));
document.getElementById('tab-queue').addEventListener('click', () => setRightPanel(true, 'queue'));
document.getElementById('btn-close-right').addEventListener('click', () => setRightPanel(false));
document.getElementById('btn-toggle-np').addEventListener('click', () => {
    if (state.rightPanelOpen && state.rightTab === 'nowplaying') setRightPanel(false);
    else setRightPanel(true, 'nowplaying');
});
document.getElementById('btn-toggle-lyrics')?.addEventListener('click', () => {
    if (state.rightPanelOpen && state.rightTab === 'lyrics') setRightPanel(false);
    else setRightPanel(true, 'lyrics');
});
document.getElementById('btn-toggle-queue').addEventListener('click', () => {
    if (state.rightPanelOpen && state.rightTab === 'queue') setRightPanel(false);
    else setRightPanel(true, 'queue');
});

document.getElementById('np-artist').addEventListener('click', () => {
    const t = currentTrack();
    if (t) openArtistPage({ id: t.artistId, name: t.artist });
});
document.getElementById('btn-np-like').addEventListener('click', () => {
    const t = currentTrack();
    if (t) toggleLikeTrack(t);
});
document.getElementById('btn-np-add-pl')?.addEventListener('click', () => {
    const t = currentTrack();
    if (t) openAddToPlaylistModal(t);
});
document.getElementById('btn-np-download')?.addEventListener('click', () => {
    const t = currentTrack();
    if (t) toggleOfflineTrack(t);
});

let searchDebounce = null;
document.getElementById('topbar-search-form').addEventListener('submit', (ev) => {
    ev.preventDefault();
    clearTimeout(searchDebounce);
    runSearch(searchInput.value);
});
searchInput.addEventListener('input', () => {
    clearTimeout(searchDebounce);
    cancelLowPriorityPrefetch();
    const val = searchInput.value.trim();
    if (val.length < 2) return;
    if (/open\.spotify\.com\//i.test(val)) return;
    searchDebounce = setTimeout(() => runSearch(val), 360);
});

document.getElementById('btn-play').addEventListener('click', togglePlayPause);
document.getElementById('btn-next').addEventListener('click', playNext);
document.getElementById('btn-prev').addEventListener('click', playPrev);
document.getElementById('btn-shuffle').addEventListener('click', (ev) => {
    state.shuffle = !state.shuffle;
    ev.currentTarget.classList.toggle('active', state.shuffle);
    resetPrebufferedNext();
    if (state.queueIndex >= 0 && !state.isResolving) preResolveNext();
});
document.getElementById('btn-repeat').addEventListener('click', (ev) => {
    state.repeat = !state.repeat;
    ev.currentTarget.classList.toggle('active', state.repeat);
    resetPrebufferedNext();
    if (state.queueIndex >= 0 && !state.isResolving) preResolveNext();
});

document.getElementById('btn-mute').addEventListener('click', () => {
    state.isMuted = !state.isMuted;
    audioEl.volume = state.isMuted ? 0 : state.settings.volume;
    volumeBar.value = String(Math.round((state.isMuted ? 0 : state.settings.volume) * 100));
});
volumeBar.addEventListener('input', () => {
    const v = Math.max(0, Math.min(1, Number(volumeBar.value) / 100));
    state.isMuted = v === 0;
    state.settings.volume = v;
    audioEl.volume = v;
});
volumeBar.addEventListener('change', () => {
    api('/api/settings', { method: 'POST', body: JSON.stringify({ volume: state.settings.volume }) }).catch(() => {});
});

// --- Onboarding Flow ("Tune Your Pulse") ---
function openOnboarding() {
    state.obStep = 0;
    state.obSelectedGenres = new Set(state.settings.favoriteGenres || []);
    state.obSelectedArtists = new Set(state.settings.favoriteArtists || []);
    document.getElementById('onboarding-modal').classList.remove('hidden');
    renderOnboardingStep();
}

function closeOnboarding(markDone = false) {
    document.getElementById('onboarding-modal').classList.add('hidden');
    if (markDone && !state.settings.onboardingComplete) {
        state.settings.onboardingComplete = true;
        api('/api/settings', { method: 'POST', body: JSON.stringify({ onboardingComplete: true }) }).catch(() => {});
    }
}

function renderOnboardingStep() {
    const titleEl = document.getElementById('ob-title');
    const subEl = document.getElementById('ob-sub');
    const bodyEl = document.getElementById('ob-body');
    const countEl = document.getElementById('ob-count');
    const backBtn = document.getElementById('btn-ob-back');
    const nextBtn = document.getElementById('btn-ob-next');

    bodyEl.textContent = '';
    if (state.obStep === 0) {
        titleEl.textContent = 'Pick your genres & vibes';
        subEl.textContent = 'Tap what moves you — Pulse Play tunes your Home mixes and trending shelves around your taste.';
        backBtn.classList.add('hidden');
        nextBtn.textContent = 'Next: Pick Artists';
        countEl.textContent = `${state.obSelectedGenres.size} genre${state.obSelectedGenres.size === 1 ? '' : 's'} selected`;

        const grid = el('div', { className: 'ob-genre-grid' });
        for (const g of ONBOARDING_GENRES) {
            const selected = state.obSelectedGenres.has(g);
            grid.appendChild(
                el('button', {
                    className: `ob-genre-pill${selected ? ' selected' : ''}`,
                    type: 'button',
                    text: g,
                    onclick: () => {
                        if (state.obSelectedGenres.has(g)) state.obSelectedGenres.delete(g);
                        else state.obSelectedGenres.add(g);
                        renderOnboardingStep();
                    },
                })
            );
        }
        bodyEl.appendChild(grid);
    } else {
        titleEl.textContent = 'Pick your favorite artists';
        subEl.textContent = 'We build personalized Mixes and 3-portrait Radio Stations from the artists you choose.';
        backBtn.classList.remove('hidden');
        nextBtn.textContent = 'Start Listening';
        countEl.textContent = `${state.obSelectedArtists.size} artist${state.obSelectedArtists.size === 1 ? '' : 's'} selected`;

        const artists = state.discover.favoriteArtists || [];
        if (artists.length === 0) {
            bodyEl.appendChild(createPulseLoader('Loading artists...'));
            return;
        }
        const grid = el('div', { className: 'ob-artist-grid' });
        for (const a of artists) {
            const selected = state.obSelectedArtists.has(a.name);
            const pic = el('div', { className: 'ob-artist-pic' });
            if (a.image) pic.appendChild(el('img', { src: a.image, alt: a.name, loading: 'lazy' }));
            grid.appendChild(
                el(
                    'button',
                    {
                        className: `ob-artist-item${selected ? ' selected' : ''}`,
                        type: 'button',
                        onclick: () => {
                            if (state.obSelectedArtists.has(a.name)) state.obSelectedArtists.delete(a.name);
                            else state.obSelectedArtists.add(a.name);
                            renderOnboardingStep();
                        },
                    },
                    pic,
                    el('span', { className: 'ob-artist-name', text: a.name })
                )
            );
        }
        bodyEl.appendChild(grid);
    }
}

document.getElementById('btn-open-onboarding').addEventListener('click', openOnboarding);
document.getElementById('btn-ob-skip').addEventListener('click', () => closeOnboarding(true));
document.getElementById('btn-ob-back').addEventListener('click', () => {
    state.obStep = 0;
    renderOnboardingStep();
});
document.getElementById('btn-ob-next').addEventListener('click', async () => {
    if (state.obStep === 0) {
        state.obStep = 1;
        renderOnboardingStep();
        return;
    }
    const favoriteGenres = [...state.obSelectedGenres];
    const favoriteArtists = [...state.obSelectedArtists];
    try {
        const res = await api('/api/settings', {
            method: 'POST',
            body: JSON.stringify({ onboardingComplete: true, favoriteGenres, favoriteArtists }),
        });
        state.settings = res.settings;
        closeOnboarding(true);
        toast('Your Pulse Play feed has been tuned!');
        state.discover.loaded = false;
        if (state.view === 'home') renderView();
        await loadDiscover();
    } catch (e) {
        toast(e.message, true);
    }
});

// Full-Screen Pulse View bindings
function setPulseViewLyrics(open) {
    state.pvLyricsOpen = open;
    pvLyricsPanel?.classList.toggle('hidden', !open);
    pulseStageEl?.classList.toggle('with-lyrics', open);
    document.getElementById('pv-toggle-lyrics')?.classList.toggle('active', open);
    if (open) {
        loadLyricsForTrack(currentTrack());
        renderLyricsInto(pvLyricsPanel, currentTrack());
        syncLyricsActiveLine((audioEl.currentTime || 0) * 1000, true);
    }
}

function togglePulseOverlay(open) {
    pulseOverlay.classList.toggle('hidden', !open);
    if (open) {
        updatePulseOverlayUi(currentTrack());
        if (state.pvLyricsOpen) {
            loadLyricsForTrack(currentTrack());
            renderLyricsInto(pvLyricsPanel, currentTrack());
            syncLyricsActiveLine((audioEl.currentTime || 0) * 1000, true);
        }
    }
}
document.getElementById('pv-toggle-lyrics')?.addEventListener('click', () => setPulseViewLyrics(!state.pvLyricsOpen));
document.getElementById('np-cover').addEventListener('click', () => {
    if (state.miniPlayerMode) {
        postNativeIpc('window-exit-mini-player');
        return;
    }
    togglePulseOverlay(true);
});
document.getElementById('btn-expand-pulse').addEventListener('click', () => togglePulseOverlay(pulseOverlay.classList.contains('hidden')));
document.getElementById('btn-close-pulse').addEventListener('click', () => togglePulseOverlay(false));
document.getElementById('pv-play').addEventListener('click', togglePlayPause);
document.getElementById('pv-next').addEventListener('click', playNext);
document.getElementById('pv-prev').addEventListener('click', playPrev);
document.getElementById('pv-artist').addEventListener('click', () => {
    const t = currentTrack();
    if (t) {
        togglePulseOverlay(false);
        openArtistPage({ id: t.artistId, name: t.artist });
    }
});

// Initialize Beat Engine + Heartbeat Waveform Scrubber + Tap Ripples
attachTapRipple(document);
const pulseEngine = new PulseEngine({
    audioEl,
    audioEls: [primaryAudioEl, secondaryAudioEl],
    waveCanvas,
    waveScrubber,
    visualizerCanvas: pvVisualizer,
    playAnchors: [
        document.getElementById('play-ring-anchor'),
        document.getElementById('pv-play-anchor'),
    ],
    onSeekRatio: (ratio) => {
        if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
            cancelCrossfade(true);
            audioEl.currentTime = ratio * audioEl.duration;
        }
    },
});
const themeBackdrop = new ThemeBackdrop(
    document.getElementById('cosmic-canvas'),
    () => pulseEngine.energy
);

btnAudioControls?.addEventListener('click', (ev) => {
    ev.stopPropagation();
    setAudioPopoverOpen(!state.audioPopoverOpen);
});
document.addEventListener('click', (ev) => {
    if (!state.audioPopoverOpen) return;
    if (audioPopoverEl?.contains(ev.target) || btnAudioControls?.contains(ev.target)) return;
    setAudioPopoverOpen(false);
});

function postNativeIpc(cmd) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(cmd);
        return true;
    }
    return false;
}

window.__PULSEPLAY_SET_MINI__ = (enabled) => {
    const next = Boolean(enabled);
    state.miniPlayerMode = next;
    document.body.classList.toggle('mini-player-mode', next);
    document.getElementById('btn-mini-player')?.classList.toggle('mini-active', next);
    if (next) {
        togglePulseOverlay(false);
        setAudioPopoverOpen(false);
        closePlaylistModal();
    }
    requestAnimationFrame(() => {
        window.dispatchEvent(new Event('resize'));
    });
};

function setupNativeWindowChrome() {
    if (window.__PULSEPLAY_NATIVE__) {
        document.documentElement.classList.add('native-window');
    }
    document.getElementById('btn-mini-player')?.addEventListener('click', () => postNativeIpc('window-mini-player'));
    document.getElementById('btn-win-min')?.addEventListener('click', () => postNativeIpc('window-minimize'));
    document.getElementById('btn-win-max')?.addEventListener('click', () => postNativeIpc('window-toggle-maximize'));
    document.getElementById('btn-win-close')?.addEventListener('click', () => postNativeIpc('window-close'));
    document.getElementById('btn-mini-expand')?.addEventListener('click', () => postNativeIpc('window-exit-mini-player'));
    document.getElementById('btn-mini-min')?.addEventListener('click', () => postNativeIpc('window-minimize'));
    document.getElementById('btn-mini-close')?.addEventListener('click', () => postNativeIpc('window-close'));

    const topbarEl = document.querySelector('.sp-topbar');
    topbarEl?.addEventListener('mousedown', (ev) => {
        if (!window.__PULSEPLAY_NATIVE__ || ev.button !== 0) return;
        if (ev.target.closest('button, input, form, a, select, textarea, [data-no-drag]')) return;
        ev.preventDefault();
        if (ev.detail === 2) postNativeIpc('window-toggle-maximize');
        else postNativeIpc('window-drag');
    });

    const miniHeadEl = document.getElementById('mini-bar-head');
    miniHeadEl?.addEventListener('mousedown', (ev) => {
        if (!window.__PULSEPLAY_NATIVE__ || ev.button !== 0) return;
        if (ev.target.closest('button, input, a')) return;
        ev.preventDefault();
        if (ev.detail === 2) postNativeIpc('window-exit-mini-player');
        else postNativeIpc('window-drag');
    });

    const playerBarEl = document.querySelector('.sp-player');
    playerBarEl?.addEventListener('mousedown', (ev) => {
        if (!window.__PULSEPLAY_NATIVE__ || !state.miniPlayerMode || ev.button !== 0) return;
        if (ev.target.closest('button, input, a, canvas, .wave-scrubber')) return;
        ev.preventDefault();
        postNativeIpc('window-drag');
    });
}

let presenceTimer = null;
let lastPresenceSig = '';
function schedulePresenceSync(force = false) {
    if (presenceTimer) {
        clearTimeout(presenceTimer);
        presenceTimer = null;
    }
    const run = () => {
        presenceTimer = null;
        const track = currentTrack();
        const playing = Boolean(track && !audioEl.paused && !audioEl.ended && state.settings.discordRpcEnabled !== false);
        const durMs =
            Number.isFinite(audioEl.duration) && audioEl.duration > 0
                ? Math.round(audioEl.duration * 1000)
                : Math.max(0, Number(track?.durationMs) || 0);
        const posMs = Math.max(0, Math.round((audioEl.currentTime || 0) * 1000));
        const payload = playing
            ? {
                  title: String(track.title || ''),
                  artist: String(track.artist || ''),
                  album: String(track.album || ''),
                  image: String(track.image || ''),
                  durationMs: durMs,
                  positionMs: posMs,
                  playing: true,
              }
            : {
                  title: '',
                  artist: '',
                  album: '',
                  image: '',
                  durationMs: 0,
                  positionMs: 0,
                  playing: false,
              };
        const sig = `${payload.playing}|${payload.title}|${payload.artist}|${Math.floor(payload.positionMs / 2000)}|${payload.durationMs}`;
        if (!force && sig === lastPresenceSig) return;
        lastPresenceSig = sig;
        api('/api/presence', {
            method: 'POST',
            body: JSON.stringify(payload),
        }).catch(() => {});
    };
    if (force) run();
    else presenceTimer = setTimeout(run, 250);
}

setupNativeWindowChrome();

function bindAudioElementEvents(el) {
    if (!el) return;
    el.addEventListener('play', (ev) => {
        if (ev.currentTarget !== audioEl) return;
        pulseEngine.ensureAudioGraph();
        applyEqToEngine();
        updatePlayButtonUi();
        syncEqualizerState();
        schedulePresenceSync(false);
    });
    el.addEventListener('pause', (ev) => {
        if (ev.currentTarget !== audioEl) return;
        cancelCrossfade(true);
        flushListeningSession(10);
        if (activeListeningSession) activeListeningSession.lastAudioTime = null;
        updatePlayButtonUi();
        syncEqualizerState();
        schedulePresenceSync(true);
    });
    el.addEventListener('seeked', (ev) => {
        if (ev.currentTarget !== audioEl) return;
        if (activeListeningSession) activeListeningSession.lastAudioTime = audioEl.currentTime || 0;
        schedulePresenceSync(false);
    });
    el.addEventListener('loadedmetadata', (ev) => {
        if (ev.currentTarget !== audioEl) return;
        if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
            pulseEngine.setSkipSegments(state.skipSegments, audioEl.duration);
        }
        if (!audioEl.paused) schedulePresenceSync(false);
    });
    el.addEventListener('canplay', (ev) => {
        if (ev.currentTarget === standbyAudioEl && prebufferedNext.trackKey) {
            prebufferedNext.ready = true;
            prebufferedNext.errored = false;
        }
    });
    el.addEventListener('loadeddata', (ev) => {
        if (ev.currentTarget === standbyAudioEl && prebufferedNext.trackKey) {
            prebufferedNext.ready = true;
            prebufferedNext.errored = false;
        }
    });
    el.addEventListener('ended', (ev) => {
        if (ev.currentTarget !== audioEl) return;
        cancelCrossfade(true);
        flushListeningSession(5);
        activeListeningSession = null;
        if (state.sleepTimerMode === 'end-of-track') {
            setSleepTimer('off', 0, true);
            audioEl.pause();
            schedulePresenceSync(true);
            toast('Sleep timer finished after current track.');
            return;
        }
        if (state.queueIndex + 1 >= state.queue.length && !state.repeat && !state.shuffle) {
            schedulePresenceSync(true);
        }
        playNext();
    });
    el.addEventListener('error', (ev) => {
        if (ev.currentTarget === standbyAudioEl) {
            if (prebufferedNext.trackKey) {
                prebufferedNext.ready = false;
                prebufferedNext.errored = true;
            }
            return;
        }
        if (ev.currentTarget !== audioEl) return;
        cancelCrossfade(true);
        if (!audioEl.src || state.isResolving) return;
        const t = currentTrack();
        if (!t) return;
        updatePlayButtonUi();
        updateNowPlayingBar(t, 'Error');
        toast(`Playback interrupted for "${t.title}". Try clicking Play again.`, true);
    });
    el.addEventListener('timeupdate', (ev) => {
        if (ev.currentTarget !== audioEl) return;
        const cur = audioEl.currentTime || 0;
        const dur = Number.isFinite(audioEl.duration) ? audioEl.duration : 0;
        const activeTrack = currentTrack();
        tickListeningSession(cur);
        timeCurEl.textContent = formatMs(cur * 1000);
        timeDurEl.textContent =
            dur > 0
                ? formatMs(dur * 1000)
                : activeTrack?.durationMs > 0
                  ? formatMs(activeTrack.durationMs)
                  : '0:00';
        if (dur > 0) {
            checkDesktopSponsorSkip(cur, dur);
            const ratio = cur / dur;
            pulseEngine.setProgress(ratio);
            waveScrubber.setAttribute('aria-valuenow', String(Math.round(ratio * 100)));
            const cfSec = Number(state.settings.crossfadeSec) || 0;
            const remaining = dur - cur;
            if (
                cfSec > 0 &&
                !state.crossfadeActive &&
                !audioEl.paused &&
                !state.isResolving &&
                state.sleepTimerMode !== 'end-of-track' &&
                dur > cfSec + 3 &&
                remaining > 0.35 &&
                remaining <= cfSec &&
                hasNextTrackForCrossfade()
            ) {
                state.crossfadeActive = true;
                const fadeSec = Math.max(0.3, Math.min(remaining - 0.15, cfSec));
                pulseEngine.ensureAudioGraph();
                pulseEngine.rampGain(0.02, fadeSec);
                crossfadeTimer = setTimeout(() => {
                    crossfadeTimer = null;
                    state.crossfadeFadeInNext = true;
                    playNext();
                }, Math.round(fadeSec * 1000));
            }
        } else {
            pulseEngine.setProgress(0);
            pulseEngine.drawWaveform();
            waveScrubber.setAttribute('aria-valuenow', '0');
        }
        syncLyricsActiveLine(cur * 1000);
    });
}

bindAudioElementEvents(primaryAudioEl);
bindAudioElementEvents(secondaryAudioEl);

if ('mediaSession' in navigator) {
    navigator.mediaSession.setActionHandler('play', () => audioEl.play().catch(() => {}));
    navigator.mediaSession.setActionHandler('pause', () => audioEl.pause());
    navigator.mediaSession.setActionHandler('nexttrack', playNext);
    navigator.mediaSession.setActionHandler('previoustrack', playPrev);
}

window.addEventListener('keydown', (ev) => {
    const tag = document.activeElement?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA') {
        if (ev.key === 'Escape') document.activeElement.blur();
        return;
    }
    if (ev.ctrlKey || ev.altKey || ev.metaKey) return;
    if (ev.key === ' ') { ev.preventDefault(); togglePlayPause(); }
    else if (ev.key === '/') { ev.preventDefault(); searchInput.focus(); }
    else if (ev.key === 'n' || ev.key === 'N') playNext();
    else if (ev.key === 'p' || ev.key === 'P') playPrev();
    else if (ev.key === 'm' || ev.key === 'M') document.getElementById('btn-mute').click();
    else if (ev.key === 'q' || ev.key === 'Q') document.getElementById('btn-toggle-queue').click();
    else if (ev.key === 'l' || ev.key === 'L') {
        if (!pulseOverlay.classList.contains('hidden')) setPulseViewLyrics(!state.pvLyricsOpen);
        else document.getElementById('btn-toggle-lyrics')?.click();
    }
    else if (ev.key === 'e' || ev.key === 'E') setAudioPopoverOpen(!state.audioPopoverOpen);
    else if (ev.key === 'f' || ev.key === 'F') {
        if (state.miniPlayerMode) postNativeIpc('window-exit-mini-player');
        else togglePulseOverlay(pulseOverlay.classList.contains('hidden'));
    }
    else if (ev.key === 'Escape' && state.audioPopoverOpen) setAudioPopoverOpen(false);
    else if (ev.key === 'Escape' && !pulseOverlay.classList.contains('hidden')) togglePulseOverlay(false);
    else if (ev.key === 'Escape' && state.miniPlayerMode) postNativeIpc('window-exit-mini-player');
});

async function loadDiscover() {
    try {
        const res = await api('/api/home-feed');
        state.discover = {
            topMixes: res.topMixes || [],
            stations: res.stations || [],
            favoriteArtists: res.favoriteArtists || [],
            arabTrending: res.arabTrending || [],
            recommendedToday: res.recommendedToday || [],
            madeForYou: res.madeForYou || [],
            globalTracks: res.globalTracks || [],
            globalAlbums: res.globalAlbums || [],
            tracks: res.tracks || [],
            artists: res.artists || [],
            albums: res.albums || [],
            loaded: true,
        };
        if (state.view === 'home') renderView();
        renderSidebarSuggestions();
        if (!document.getElementById('onboarding-modal').classList.contains('hidden')) {
            renderOnboardingStep();
        }
    } catch {
        state.discover.loaded = true;
        if (state.view === 'home') renderView();
    }
}

async function bootstrap() {
    try {
        const data = await api('/api/state');
        state.settings = { ...state.settings, ...(data.settings || {}) };
        state.library = { ...state.library, ...(data.library || {}) };
        state.connected = Boolean(data.connected);
        if (data.appVersion) state.appVersion = data.appVersion;
        state.redirectUri = data.redirectUri || state.redirectUri;
        state.ytDlp = data.ytDlp || state.ytDlp;
        state.localTrackCount = data.localTrackCount || 0;
        state.offlineIds = new Set(data.offlineIds || []);
        state.offlineBytes = data.offlineBytes || 0;

        applyThemeToDocument(state.settings.theme, state.settings.customCss);
        audioEl.volume = state.settings.volume;
        volumeBar.value = String(Math.round(state.settings.volume * 100));
        applyEqToEngine();
        updateSleepTimerUi();

        setRightPanel(window.innerWidth >= 1080, 'nowplaying');
        renderSidebar();
        renderQueue();
        renderRightNowPlaying();
        renderView();
        loadDiscover();
        refreshStatsSummary(state.statsRange, true);
        fetchUpdateStatus(true);
        setTimeout(() => fetchUpdateStatus(true), 6500);
        startUpdateBackgroundPoll();
        if (!state.settings.onboardingComplete && (state.library.playlists?.length || 0) === 0 && (state.library.likedTracks?.length || 0) === 0) {
            openOnboarding();
        }
    } catch (e) {
        toast(`Failed to load PulsePlay: ${e.message}`, true);
    }
}

window.addEventListener('pagehide', () => {
    flushListeningSession(5, true);
});

bootstrap();
