use crate::audio::{ResolveInput, YtDlpStatus};
use crate::library_ops::{self, QueueRemoveOutcome};
use crate::models::{
    AlbumDetails, ArtistProfile, History, HomeFeed, Library, SearchResponse, Settings,
    StationDetails, Track,
};
use crate::native_audio::{resolve_and_load_track, AudioEngine, AudioSnapshot, PlaybackState};
use crate::server::AppState;
use crate::spotify::parse_spotify_url;
use crate::tray::{self, MediaCommand};
use crate::ui::covers::CoverCache;
use crate::ui::pulse_canvas::{
    render_live_backdrop, render_pulse_ambient_glow, render_pulse_visualizer,
};
use crate::ui::slider::{
    generate_heartbeat_profile, horizontal_slider, waveform_slider, WAVEFORM_BAR_COUNT,
};
use crate::ui::text_input::{bind_text_input_keys, TextInput, TextInputEvent};
use crate::ui::theme::{theme_by_id, ThemePalette};
use crate::ui::views::{format_duration, format_fans, render_cover, render_main_view};
use gpui::{
    actions, div, img, prelude::*, px, rgba, size, App, Application, Bounds, ClipboardItem,
    Context, Entity, FocusHandle, Focusable, FontWeight, KeyBinding, MouseButton, ObjectFit,
    Pixels, Render, RenderImage, Subscription, TitlebarOptions, Window, WindowBounds,
    WindowOptions,
};
use rand::Rng;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;

actions!(
    pulseplay_shell,
    [
        TogglePlayPause,
        NextTrack,
        PrevTrack,
        SeekForward,
        SeekBackward,
        VolumeUp,
        VolumeDown,
        ToggleMute,
        ToggleShuffle,
        CycleRepeat,
        ToggleQueuePanel,
        ToggleLikeCurrent,
        TogglePulseView,
        FocusSearch,
        CloseModal,
        QuitApp,
    ]
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewRoute {
    Home,
    Search,
    Liked,
    History,
    Playlist(String),
    Artist,
    Album,
    Station,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeFilter {
    All,
    Arab,
    Global,
    Mixes,
    Stations,
    Artists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightPanelTab {
    NowPlaying,
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Themes,
    SpotifyImport,
    AudioAndDesktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Off => "↻",
            Self::All => "↻",
            Self::One => "↻1",
        }
    }
}

#[derive(Debug, Clone)]
pub enum ModalState {
    CreatePlaylist {
        error: Option<String>,
    },
    EditPlaylist {
        id: String,
        error: Option<String>,
    },
    AddToPlaylist {
        track: Track,
        error: Option<String>,
    },
    ConfirmDeletePlaylist {
        id: String,
        name: String,
        track_count: usize,
    },
    Onboarding {
        step: u8,
        selected_genres: Vec<String>,
        selected_artists: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub struct NowPlayingArtistInfo {
    pub key: String,
    pub id: String,
    pub name: String,
    pub image: String,
    pub fans: u64,
    pub album_count: u64,
    pub loading: bool,
}

pub fn primary_artist_name(raw: &str) -> String {
    raw.split(',').next().unwrap_or("").trim().to_string()
}

pub fn artist_cache_key(artist_id: &str, artist_name: &str) -> Option<(String, String)> {
    let primary = primary_artist_name(artist_name);
    let trimmed_id = artist_id.trim();
    if primary.is_empty() && trimmed_id.is_empty() {
        return None;
    }
    let key = if !trimmed_id.is_empty() {
        format!("id:{trimmed_id}")
    } else {
        format!("name:{}", primary.to_lowercase())
    };
    Some((key, primary))
}

struct ToastMessage {
    text: String,
    is_error: bool,
    expires_at: Instant,
}

enum AppEvent {
    YtDlpChecked(YtDlpStatus),
    HomeFeedLoaded(Result<HomeFeed, String>),
    SearchLoaded {
        seq: u64,
        query: String,
        result: Result<SearchResponse, String>,
    },
    ArtistLoaded {
        seq: u64,
        result: Result<ArtistProfile, String>,
    },
    AlbumLoaded {
        seq: u64,
        result: Result<AlbumDetails, String>,
    },
    StationLoaded {
        seq: u64,
        auto_play: bool,
        result: Result<StationDetails, String>,
    },
    NowPlayingArtistLoaded {
        key: String,
        result: Result<ArtistProfile, String>,
    },
    ArtistTopTracksLoaded {
        artist_id: String,
        artist_name: String,
        result: Result<ArtistProfile, String>,
    },
    SpotifyFilePicked(Option<String>),
    LocalMusicDirPicked(Option<String>),
    LibraryUpdated {
        library: Library,
        toast: Option<String>,
        open_playlist: Option<String>,
        close_modal: bool,
    },
    SettingsUpdated {
        settings: Settings,
        local_count: Option<usize>,
        toast: Option<String>,
    },
    SpotifyImportDone {
        library: Library,
        message: String,
        open_playlist: Option<String>,
        connected: Option<bool>,
    },
    SpotifyAuthOpened {
        settings: Settings,
        message: String,
    },
    SpotifyDisconnected,
    SpotifyError(String),
    HistoryUpdated(History),
    TasteSaved(Settings),
    ErrorToast(String),
}

pub struct PulsePlayApp {
    pub state: Arc<AppState>,
    pub rt: Arc<Runtime>,
    pub engine: AudioEngine,
    pub covers: CoverCache,
    pub theme: ThemePalette,
    pub settings: Settings,
    pub library: Library,
    pub history: History,
    pub route: ViewRoute,
    pub home_filter: HomeFilter,
    pub home_feed: Option<HomeFeed>,
    pub home_loading: bool,
    pub home_error: Option<String>,
    pub search_query: String,
    pub search_result: Option<SearchResponse>,
    pub search_loading: bool,
    pub search_error: Option<String>,
    pub active_artist: Option<ArtistProfile>,
    pub active_album: Option<AlbumDetails>,
    pub active_station: Option<StationDetails>,
    pub detail_loading: bool,
    pub detail_error: Option<String>,
    pub yt_dlp_status: YtDlpStatus,
    pub local_track_count: usize,
    pub queue: Vec<Track>,
    pub queue_index: Option<usize>,
    pub shuffle_enabled: bool,
    pub repeat_mode: RepeatMode,
    pub audio_snap: AudioSnapshot,
    pub right_panel_open: bool,
    pub right_tab: RightPanelTab,
    pub settings_tab: SettingsTab,
    pub spotify_connected: bool,
    pub spotify_busy: Option<String>,
    pub spotify_status: Option<(String, bool)>,
    pub playlist_filter_query: String,
    pub pulse_view_open: bool,
    pub np_artist: Option<NowPlayingArtistInfo>,
    pub dialog_open: bool,
    pub modal: Option<ModalState>,
    toast: Option<ToastMessage>,
    pub search_input: Entity<TextInput>,
    pub playlist_filter_input: Entity<TextInput>,
    pub playlist_name_input: Entity<TextInput>,
    pub playlist_desc_input: Entity<TextInput>,
    pub inline_playlist_input: Entity<TextInput>,
    pub local_dir_input: Entity<TextInput>,
    pub spotify_url_input: Entity<TextInput>,
    pub spotify_bulk_input: Entity<TextInput>,
    pub spotify_file_input: Entity<TextInput>,
    pub spotify_client_id_input: Entity<TextInput>,
    focus_handle: FocusHandle,
    event_tx: Sender<AppEvent>,
    event_rx: Receiver<AppEvent>,
    media_rx: Receiver<MediaCommand>,
    np_artist_cache: HashMap<String, NowPlayingArtistInfo>,
    search_seq: u64,
    detail_seq: u64,
    pending_search: Option<(String, Instant)>,
    last_cover_revision: u64,
    last_library_revision: u64,
    handled_ended_request: u64,
    handled_error_request: u64,
    seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    volume_bounds: Rc<Cell<Bounds<Pixels>>>,
    seek_dragging: Rc<Cell<bool>>,
    volume_dragging: Rc<Cell<bool>>,
    pulse_seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    pulse_seek_dragging: Rc<Cell<bool>>,
    waveform_profile: Rc<Vec<f32>>,
    started_at: Instant,
    _subscriptions: Vec<Subscription>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSuggestionKind {
    Mix,
    Artist,
    Radio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarSuggestion {
    pub kind: SidebarSuggestionKind,
    pub artist_id: String,
    pub artist_name: String,
    pub title: String,
    pub subtitle: &'static str,
    pub image: String,
    pub circle: bool,
}

pub fn sidebar_suggestion_limit(playlist_count: usize) -> usize {
    6usize.saturating_sub(playlist_count).min(5)
}

pub fn build_sidebar_suggestion_pool(
    library: &Library,
    home: &HomeFeed,
    max_items: usize,
) -> Vec<SidebarSuggestion> {
    if max_items == 0 {
        return Vec::new();
    }
    let owned_names: HashSet<String> = library
        .playlists
        .iter()
        .map(|p| p.name.trim().to_lowercase())
        .filter(|n| !n.is_empty())
        .collect();
    let mut seen_artists: HashSet<String> = HashSet::new();
    let mut pool: Vec<SidebarSuggestion> = Vec::with_capacity(max_items);

    let mut push_unique = |artist_key: &str, item: SidebarSuggestion| -> bool {
        if pool.len() >= max_items {
            return true;
        }
        let title_key = item.title.trim().to_lowercase();
        if title_key.is_empty() || owned_names.contains(&title_key) {
            return false;
        }
        let norm_artist = artist_key.trim().to_lowercase();
        if !norm_artist.is_empty() && !seen_artists.insert(norm_artist) {
            return false;
        }
        pool.push(item);
        pool.len() >= max_items
    };

    let max_len = home
        .top_mixes
        .len()
        .max(home.favorite_artists.len())
        .max(home.stations.len());

    for i in 0..max_len {
        let mut full = false;
        if let Some(m) = home.top_mixes.get(i) {
            if !m.artist_name.trim().is_empty() {
                let key = if m.artist_id.trim().is_empty() {
                    m.artist_name.as_str()
                } else {
                    m.artist_id.as_str()
                };
                full = push_unique(
                    key,
                    SidebarSuggestion {
                        kind: SidebarSuggestionKind::Mix,
                        artist_id: m.artist_id.clone(),
                        artist_name: m.artist_name.clone(),
                        title: m.title.clone(),
                        subtitle: "Mix · For you",
                        image: m.image.clone(),
                        circle: false,
                    },
                );
            }
        }
        if full {
            break;
        }
        if let Some(a) = home.favorite_artists.get(i) {
            if !a.name.trim().is_empty() {
                let key = if a.id.trim().is_empty() {
                    a.name.as_str()
                } else {
                    a.id.as_str()
                };
                full = push_unique(
                    key,
                    SidebarSuggestion {
                        kind: SidebarSuggestionKind::Artist,
                        artist_id: a.id.clone(),
                        artist_name: a.name.clone(),
                        title: a.name.clone(),
                        subtitle: "Artist · Recommended",
                        image: a.image.clone(),
                        circle: true,
                    },
                );
            }
        }
        if full {
            break;
        }
        if let Some(s) = home.stations.get(i) {
            if !s.artist_name.trim().is_empty() {
                let key = if s.artist_id.trim().is_empty() {
                    s.artist_name.as_str()
                } else {
                    s.artist_id.as_str()
                };
                full = push_unique(
                    key,
                    SidebarSuggestion {
                        kind: SidebarSuggestionKind::Radio,
                        artist_id: s.artist_id.clone(),
                        artist_name: s.artist_name.clone(),
                        title: format!("{} Radio", s.artist_name),
                        subtitle: "Radio · Non-stop",
                        image: s.center_image.clone(),
                        circle: true,
                    },
                );
            }
        }
        if full {
            break;
        }
    }

    pool
}

impl PulsePlayApp {
    pub fn new(
        state: Arc<AppState>,
        rt: Arc<Runtime>,
        media_rx: Receiver<MediaCommand>,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = library_ops::load_settings(&state);
        let library = library_ops::load_library(&state);
        let history = library_ops::load_history(&state);
        let spotify_connected = library_ops::is_spotify_connected(&state);
        let last_library_revision = state.library_revision.load(Ordering::Relaxed);
        let theme = theme_by_id(&settings.theme);
        let engine = AudioEngine::new(settings.volume as f32);
        let audio_snap = engine.snapshot();
        let local_track_count = state.audio.local_track_count();
        let (event_tx, event_rx) = mpsc::channel();

        let search_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                "Search songs, artists, or paste a Spotify link...",
                260,
                true,
            );
            input.set_theme(theme, cx);
            input
        });
        let playlist_filter_input = cx.new(|cx| {
            let mut input =
                TextInput::new(cx, "Filter by title, artist, or album...", 120, true);
            input.set_theme(theme, cx);
            input
        });
        let playlist_name_input = cx.new(|cx| {
            let mut input = TextInput::new(cx, "Playlist name", 80, false);
            input.set_theme(theme, cx);
            input
        });
        let playlist_desc_input = cx.new(|cx| {
            let mut input = TextInput::new(cx, "Optional description", 160, false);
            input.set_theme(theme, cx);
            input
        });
        let inline_playlist_input = cx.new(|cx| {
            let mut input = TextInput::new(cx, "New playlist name...", 80, false);
            input.set_theme(theme, cx);
            input
        });
        let local_dir_initial = settings.local_music_dir.clone();
        let local_dir_input = cx.new(|cx| {
            let mut input = TextInput::new(cx, r"C:\Users\you\Music", 260, false);
            input.set_theme(theme, cx);
            if !local_dir_initial.is_empty() {
                input.set_text(local_dir_initial, cx);
            }
            input
        });
        let spotify_url_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                "https://open.spotify.com/playlist/... (or album / track link)",
                512,
                false,
            );
            input.set_theme(theme, cx);
            input
        });
        let spotify_bulk_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                "Paste track links from Spotify Desktop (Ctrl+A, Ctrl+C)",
                0,
                false,
            );
            input.set_theme(theme, cx);
            input
        });
        let spotify_file_input = cx.new(|cx| {
            let mut input = TextInput::new(
                cx,
                r"C:\Users\you\Downloads\playlist.csv or YourLibrary.json",
                520,
                false,
            );
            input.set_theme(theme, cx);
            input
        });
        let spotify_cid_initial = settings.spotify_client_id.clone();
        let spotify_client_id_input = cx.new(|cx| {
            let mut input = TextInput::new(cx, "Spotify Developer Client ID", 128, false);
            input.set_theme(theme, cx);
            if !spotify_cid_initial.is_empty() {
                input.set_text(spotify_cid_initial, cx);
            }
            input
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe(
            &search_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed(text) => {
                    let trimmed = text.trim().to_string();
                    this.search_query = trimmed.clone();
                    if trimmed.chars().count() >= 2 {
                        this.pending_search =
                            Some((trimmed, Instant::now() + Duration::from_millis(350)));
                    } else {
                        this.pending_search = None;
                    }
                    cx.notify();
                }
                TextInputEvent::Submitted(text) => {
                    this.pending_search = None;
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        this.execute_search(trimmed, cx);
                    }
                }
                TextInputEvent::Cancelled => {
                    this.pending_search = None;
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe(
            &playlist_name_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.submit_playlist_form(cx),
                TextInputEvent::Cancelled => {
                    this.modal = None;
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &playlist_desc_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.submit_playlist_form(cx),
                TextInputEvent::Cancelled => {
                    this.modal = None;
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &inline_playlist_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.submit_inline_create_and_add(cx),
                TextInputEvent::Cancelled => {
                    this.modal = None;
                    cx.notify();
                }
                TextInputEvent::Changed(_) => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &local_dir_input,
            |this, _, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Submitted(_)) {
                    this.save_local_music_folder(cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe(
            &playlist_filter_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed(text) => {
                    this.playlist_filter_query = text.trim().to_string();
                    cx.notify();
                }
                TextInputEvent::Cancelled => {
                    this.clear_playlist_filter(cx);
                }
                TextInputEvent::Submitted(_) => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &spotify_url_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.submit_spotify_url_import(cx),
                TextInputEvent::Changed(_) => {
                    if matches!(this.spotify_status, Some((_, true))) {
                        this.spotify_status = None;
                        cx.notify();
                    }
                }
                TextInputEvent::Cancelled => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &spotify_bulk_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.submit_spotify_bulk_import(cx),
                TextInputEvent::Changed(_) => {
                    if matches!(this.spotify_status, Some((_, true))) {
                        this.spotify_status = None;
                    }
                    cx.notify();
                }
                TextInputEvent::Cancelled => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &spotify_file_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.submit_spotify_file_import(cx),
                TextInputEvent::Changed(_) => {
                    if matches!(this.spotify_status, Some((_, true))) {
                        this.spotify_status = None;
                        cx.notify();
                    }
                }
                TextInputEvent::Cancelled => {}
            },
        ));
        subscriptions.push(cx.subscribe(
            &spotify_client_id_input,
            |this, _, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submitted(_) => this.save_spotify_client_id(cx),
                TextInputEvent::Changed(_) => {
                    if matches!(this.spotify_status, Some((_, true))) {
                        this.spotify_status = None;
                        cx.notify();
                    }
                }
                TextInputEvent::Cancelled => {}
            },
        ));

        let initial_modal = if !settings.onboarding_complete
            && library.playlists.is_empty()
            && library.liked_tracks.is_empty()
        {
            Some(ModalState::Onboarding {
                step: 0,
                selected_genres: settings.favorite_genres.clone(),
                selected_artists: settings.favorite_artists.clone(),
            })
        } else {
            None
        };

        let mut app = Self {
            state,
            rt,
            engine,
            covers: CoverCache::new(),
            theme,
            settings,
            library,
            history,
            route: ViewRoute::Home,
            home_filter: HomeFilter::All,
            home_feed: None,
            home_loading: true,
            home_error: None,
            search_query: String::new(),
            search_result: None,
            search_loading: false,
            search_error: None,
            active_artist: None,
            active_album: None,
            active_station: None,
            detail_loading: false,
            detail_error: None,
            yt_dlp_status: YtDlpStatus {
                available: false,
                version: String::new(),
                bundled: false,
            },
            local_track_count,
            queue: Vec::new(),
            queue_index: None,
            shuffle_enabled: false,
            repeat_mode: RepeatMode::Off,
            audio_snap,
            right_panel_open: true,
            right_tab: RightPanelTab::NowPlaying,
            settings_tab: SettingsTab::Themes,
            spotify_connected,
            spotify_busy: None,
            spotify_status: None,
            playlist_filter_query: String::new(),
            pulse_view_open: false,
            np_artist: None,
            dialog_open: false,
            modal: initial_modal,
            toast: None,
            search_input,
            playlist_filter_input,
            playlist_name_input,
            playlist_desc_input,
            inline_playlist_input,
            local_dir_input,
            spotify_url_input,
            spotify_bulk_input,
            spotify_file_input,
            spotify_client_id_input,
            focus_handle: cx.focus_handle(),
            event_tx,
            event_rx,
            media_rx,
            np_artist_cache: HashMap::new(),
            search_seq: 0,
            detail_seq: 0,
            pending_search: None,
            last_cover_revision: 0,
            last_library_revision,
            handled_ended_request: 0,
            handled_error_request: 0,
            seek_bounds: Rc::new(Cell::new(Bounds::default())),
            volume_bounds: Rc::new(Cell::new(Bounds::default())),
            seek_dragging: Rc::new(Cell::new(false)),
            volume_dragging: Rc::new(Cell::new(false)),
            pulse_seek_bounds: Rc::new(Cell::new(Bounds::default())),
            pulse_seek_dragging: Rc::new(Cell::new(false)),
            waveform_profile: Rc::new(generate_heartbeat_profile("pulseplay", WAVEFORM_BAR_COUNT)),
            started_at: Instant::now(),
            _subscriptions: subscriptions,
        };

        app.check_yt_dlp();
        app.load_home_feed(cx);
        app.start_ticker(cx);
        app
    }

    fn start_ticker(&self, cx: &mut Context<Self>) {
        let mut async_cx = cx.to_async();
        let weak = cx.entity().downgrade();
        cx.foreground_executor()
            .spawn(async move {
                let mut interval = Duration::from_millis(33);
                loop {
                    gpui::Timer::after(interval).await;
                    let next = weak.update(&mut async_cx, |view, cx| view.on_tick(cx));
                    match next {
                        Ok(ms) => interval = Duration::from_millis(ms),
                        Err(_) => break,
                    }
                }
            })
            .detach();
    }

    fn on_tick(&mut self, cx: &mut Context<Self>) -> u64 {
        let mut dirty = false;

        while let Ok(ev) = self.event_rx.try_recv() {
            dirty = true;
            match ev {
                AppEvent::YtDlpChecked(status) => {
                    self.yt_dlp_status = status;
                }
                AppEvent::HomeFeedLoaded(res) => {
                    self.home_loading = false;
                    match res {
                        Ok(feed) => {
                            self.home_feed = Some(feed);
                            self.home_error = None;
                        }
                        Err(e) => {
                            self.home_error = Some(e);
                        }
                    }
                }
                AppEvent::SearchLoaded { seq, query, result } => {
                    if seq == self.search_seq {
                        self.search_loading = false;
                        self.search_query = query;
                        match result {
                            Ok(res) => {
                                self.search_result = Some(res);
                                self.search_error = None;
                            }
                            Err(e) => {
                                self.search_error = Some(e);
                            }
                        }
                    }
                }
                AppEvent::ArtistLoaded { seq, result } => {
                    if seq == self.detail_seq {
                        self.detail_loading = false;
                        match result {
                            Ok(artist) => {
                                self.active_artist = Some(artist);
                                self.detail_error = None;
                            }
                            Err(e) => self.detail_error = Some(e),
                        }
                    }
                }
                AppEvent::AlbumLoaded { seq, result } => {
                    if seq == self.detail_seq {
                        self.detail_loading = false;
                        match result {
                            Ok(album) => {
                                self.active_album = Some(album);
                                self.detail_error = None;
                            }
                            Err(e) => self.detail_error = Some(e),
                        }
                    }
                }
                AppEvent::StationLoaded {
                    seq,
                    auto_play,
                    result,
                } => {
                    if seq == self.detail_seq {
                        self.detail_loading = false;
                        match result {
                            Ok(station) => {
                                let tracks_to_play = if auto_play && !station.tracks.is_empty() {
                                    Some(station.tracks.clone())
                                } else {
                                    None
                                };
                                self.active_station = Some(station);
                                self.detail_error = None;
                                if let Some(tracks) = tracks_to_play {
                                    self.play_from_list(tracks, 0, cx);
                                }
                            }
                            Err(e) => self.detail_error = Some(e),
                        }
                    }
                }
                AppEvent::NowPlayingArtistLoaded { key, result } => match result {
                    Ok(profile) => {
                        let fallback_img = self
                            .np_artist
                            .as_ref()
                            .filter(|a| a.key == key)
                            .map(|a| a.image.clone())
                            .unwrap_or_default();
                        let info = NowPlayingArtistInfo {
                            key: key.clone(),
                            id: profile.id,
                            name: profile.name,
                            image: if profile.image.is_empty() {
                                fallback_img
                            } else {
                                profile.image
                            },
                            fans: profile.fans,
                            album_count: profile.album_count,
                            loading: false,
                        };
                        if self.np_artist_cache.len() >= 64 {
                            self.np_artist_cache.clear();
                        }
                        self.np_artist_cache.insert(key.clone(), info.clone());
                        if self.np_artist.as_ref().map(|a| a.key.as_str()) == Some(key.as_str()) {
                            self.np_artist = Some(info);
                        }
                    }
                    Err(_) => {
                        if let Some(cur) = self.np_artist.as_mut() {
                            if cur.key == key {
                                cur.loading = false;
                            }
                        }
                    }
                },
                AppEvent::ArtistTopTracksLoaded {
                    artist_id,
                    artist_name,
                    result,
                } => match result {
                    Ok(profile) if !profile.top_tracks.is_empty() => {
                        self.play_from_list(profile.top_tracks, 0, cx);
                    }
                    Ok(_) => {
                        self.open_artist(artist_id, artist_name, cx);
                    }
                    Err(e) => {
                        self.show_toast(e, true);
                    }
                },
                AppEvent::SpotifyFilePicked(picked) => {
                    self.dialog_open = false;
                    if let Some(path) = picked {
                        self.spotify_file_input
                            .update(cx, |i, cx| i.set_text(path, cx));
                        self.spotify_status = None;
                        self.show_toast(
                            "Selected Spotify export file. Click Import File to import."
                                .to_string(),
                            false,
                        );
                    }
                }
                AppEvent::LocalMusicDirPicked(picked) => {
                    self.dialog_open = false;
                    if let Some(dir) = picked {
                        self.local_dir_input
                            .update(cx, |i, cx| i.set_text(dir, cx));
                        self.save_local_music_folder(cx);
                    }
                }
                AppEvent::LibraryUpdated {
                    library,
                    toast,
                    open_playlist,
                    close_modal,
                } => {
                    self.library = library;
                    if close_modal {
                        self.modal = None;
                    }
                    if let Some(pid) = open_playlist {
                        self.open_playlist(pid, cx);
                    }
                    if let Some(msg) = toast {
                        self.show_toast(msg, false);
                    }
                }
                AppEvent::SettingsUpdated {
                    settings,
                    local_count,
                    toast,
                } => {
                    self.settings = settings;
                    if let Some(cnt) = local_count {
                        self.local_track_count = cnt;
                    }
                    if let Some(msg) = toast {
                        self.show_toast(msg, false);
                    }
                }
                AppEvent::SpotifyImportDone {
                    library,
                    message,
                    open_playlist,
                    connected,
                } => {
                    self.library = library;
                    self.spotify_busy = None;
                    if let Some(is_conn) = connected {
                        self.spotify_connected = is_conn;
                    }
                    self.spotify_status = Some((message.clone(), false));
                    self.show_toast(message, false);
                    if let Some(pid) = open_playlist {
                        self.open_playlist(pid, cx);
                    }
                }
                AppEvent::SpotifyAuthOpened { settings, message } => {
                    self.settings = settings;
                    self.spotify_busy = None;
                    self.spotify_status = Some((message.clone(), false));
                    self.show_toast(message, false);
                }
                AppEvent::SpotifyDisconnected => {
                    self.spotify_connected = false;
                    self.spotify_busy = None;
                    let msg = "Disconnected Spotify account. Imported playlists remain in your library."
                        .to_string();
                    self.spotify_status = Some((msg.clone(), false));
                    self.show_toast(msg, false);
                }
                AppEvent::SpotifyError(msg) => {
                    self.spotify_busy = None;
                    self.spotify_status = Some((msg.clone(), true));
                    self.show_toast(msg, true);
                }
                AppEvent::HistoryUpdated(history) => {
                    self.history = history;
                }
                AppEvent::TasteSaved(settings) => {
                    self.settings = settings;
                    self.modal = None;
                    self.show_toast("Home feed tuned to your taste!".to_string(), false);
                    self.load_home_feed(cx);
                }
                AppEvent::ErrorToast(msg) => {
                    self.show_toast(msg, true);
                }
            }
        }

        while let Ok(cmd) = self.media_rx.try_recv() {
            dirty = true;
            match cmd {
                MediaCommand::PlayPause => self.toggle_play_pause(cx),
                MediaCommand::Next => self.play_next(true, cx),
                MediaCommand::Prev => self.play_prev(cx),
                MediaCommand::Stop => self.stop_playback(cx),
            }
        }

        let lib_rev = self.state.library_revision.load(Ordering::Relaxed);
        if lib_rev != self.last_library_revision {
            self.last_library_revision = lib_rev;
            self.library = library_ops::load_library(&self.state);
            self.spotify_connected = library_ops::is_spotify_connected(&self.state);
            self.spotify_busy = None;
            let msg = format!(
                "Spotify connected & synced ({} playlists, {} liked songs).",
                self.library.playlists.len(),
                self.library.liked_tracks.len()
            );
            self.spotify_status = Some((msg.clone(), false));
            self.show_toast(msg, false);
            dirty = true;
        }

        let tray_enabled = self.state.minimize_to_tray.load(Ordering::Relaxed);
        if tray_enabled != self.settings.minimize_to_tray {
            self.settings.minimize_to_tray = tray_enabled;
            let state = Arc::clone(&self.state);
            self.rt.spawn(async move {
                let _ = library_ops::save_minimize_to_tray(&state, tray_enabled).await;
            });
            dirty = true;
        }

        if let Some((q, due)) = self.pending_search.clone() {
            if Instant::now() >= due {
                self.pending_search = None;
                self.execute_search(q, cx);
                dirty = true;
            }
        }

        let snap = self.engine.snapshot();
        let snap_changed = snap.state != self.audio_snap.state
            || snap.position_ms / 200 != self.audio_snap.position_ms / 200
            || snap.duration_ms != self.audio_snap.duration_ms
            || (snap.volume - self.audio_snap.volume).abs() > 0.005
            || snap.muted != self.audio_snap.muted
            || snap.source_label != self.audio_snap.source_label
            || snap.error != self.audio_snap.error
            || (snap.energy - self.audio_snap.energy).abs() > 0.015
            || (snap.bass - self.audio_snap.bass).abs() > 0.015;

        if snap_changed {
            self.audio_snap = snap.clone();
            dirty = true;
        }

        if snap.state == PlaybackState::Ended
            && snap.request_id != 0
            && snap.request_id != self.handled_ended_request
        {
            self.handled_ended_request = snap.request_id;
            self.handle_track_ended(cx);
            dirty = true;
        }

        if snap.state == PlaybackState::Error
            && snap.request_id != 0
            && snap.request_id != self.handled_error_request
        {
            self.handled_error_request = snap.request_id;
            if let Some(err) = snap.error.clone() {
                self.show_toast(err, true);
                dirty = true;
            }
        }

        let rev = self.covers.revision();
        if rev != self.last_cover_revision {
            self.last_cover_revision = rev;
            dirty = true;
        }

        if let Some(toast) = &self.toast {
            if Instant::now() >= toast.expires_at {
                self.toast = None;
                dirty = true;
            }
        }

        let animate_fast = self.theme.live
            || self.pulse_view_open
            || self.audio_snap.state == PlaybackState::Playing;
        if self.theme.live
            || (self.pulse_view_open && self.audio_snap.state == PlaybackState::Playing)
        {
            dirty = true;
        }

        if dirty {
            cx.notify();
        }

        if animate_fast {
            33
        } else {
            120
        }
    }

    pub fn cover_image(&self, url: &str) -> Option<Arc<RenderImage>> {
        self.covers
            .get_or_fetch(url, &self.state, self.rt.handle())
    }

    pub fn current_track(&self) -> Option<&Track> {
        let idx = self.queue_index?;
        self.queue.get(idx)
    }

    pub fn is_liked(&self, track_id: &str) -> bool {
        self.library.liked_tracks.iter().any(|t| t.id == track_id)
    }

    fn show_toast(&mut self, text: String, is_error: bool) {
        let ttl = if is_error {
            Duration::from_secs(5)
        } else {
            Duration::from_millis(3200)
        };
        self.toast = Some(ToastMessage {
            text,
            is_error,
            expires_at: Instant::now() + ttl,
        });
    }

    fn check_yt_dlp(&self) {
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let status = state.audio.check_yt_dlp().await;
            let _ = tx.send(AppEvent::YtDlpChecked(status));
        });
    }

    pub fn load_home_feed(&mut self, cx: &mut Context<Self>) {
        self.home_loading = true;
        self.home_error = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let library = self.library.clone();
        let settings = self.settings.clone();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let history = library_ops::load_history(&state);
            let res = state
                .catalog
                .get_home_feed(&library, &history, &settings)
                .await;
            let _ = tx.send(AppEvent::HomeFeedLoaded(res));
        });
    }

    pub fn execute_search(&mut self, query: String, cx: &mut Context<Self>) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if parse_spotify_url(&trimmed).is_some() {
            self.search_input.update(cx, |i, cx| i.clear(cx));
            self.search_query.clear();
            self.pending_search = None;
            if self.spotify_busy.is_some() {
                return;
            }
            self.spotify_busy = Some("Importing Spotify link...".to_string());
            self.show_toast("Importing Spotify link...".to_string(), false);
            cx.notify();
            let state = Arc::clone(&self.state);
            let tx = self.event_tx.clone();
            self.rt.spawn(async move {
                match library_ops::import_spotify_url(&state, &trimmed).await {
                    Ok((playlist, library)) => {
                        let count = playlist.tracks.len();
                        let msg = format!(
                            "Imported \"{}\" ({count} {}).",
                            playlist.name,
                            if count == 1 { "track" } else { "tracks" }
                        );
                        let _ = tx.send(AppEvent::SpotifyImportDone {
                            library,
                            message: msg,
                            open_playlist: Some(playlist.id),
                            connected: None,
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(AppEvent::SpotifyError(e));
                    }
                }
            });
            return;
        }
        self.search_seq += 1;
        let seq = self.search_seq;
        self.search_query = trimmed.clone();
        self.search_loading = true;
        self.search_error = None;
        self.route = ViewRoute::Search;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let result = library_ops::search_all(&state, &trimmed).await;
            let _ = tx.send(AppEvent::SearchLoaded {
                seq,
                query: trimmed,
                result,
            });
        });
    }

    pub fn open_artist(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        if id.trim().is_empty() && name.trim().is_empty() {
            return;
        }
        self.detail_seq += 1;
        let seq = self.detail_seq;
        self.detail_loading = true;
        self.detail_error = None;
        self.active_artist = None;
        self.route = ViewRoute::Artist;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let result = state.catalog.get_artist_profile(&id, &name).await;
            let _ = tx.send(AppEvent::ArtistLoaded { seq, result });
        });
    }

    pub fn open_album(&mut self, album_id: String, cx: &mut Context<Self>) {
        if album_id.trim().is_empty() {
            return;
        }
        self.detail_seq += 1;
        let seq = self.detail_seq;
        self.detail_loading = true;
        self.detail_error = None;
        self.active_album = None;
        self.route = ViewRoute::Album;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let result = state.catalog.get_album_details(&album_id).await;
            let _ = tx.send(AppEvent::AlbumLoaded { seq, result });
        });
    }

    pub fn open_station(
        &mut self,
        artist_id: String,
        artist_name: String,
        kind: &'static str,
        auto_play: bool,
        cx: &mut Context<Self>,
    ) {
        self.detail_seq += 1;
        let seq = self.detail_seq;
        self.detail_loading = true;
        self.detail_error = None;
        self.active_station = None;
        self.route = ViewRoute::Station;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let result = state
                .catalog
                .get_artist_radio(&artist_id, &artist_name, kind)
                .await;
            let _ = tx.send(AppEvent::StationLoaded {
                seq,
                auto_play,
                result,
            });
        });
    }

    pub fn play_artist_top_tracks(
        &mut self,
        artist_id: String,
        artist_name: String,
        cx: &mut Context<Self>,
    ) {
        if artist_id.trim().is_empty() && artist_name.trim().is_empty() {
            return;
        }
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let id = artist_id.clone();
        let name = artist_name.clone();
        self.rt.spawn(async move {
            let result = state.catalog.get_artist_profile(&id, &name).await;
            let _ = tx.send(AppEvent::ArtistTopTracksLoaded {
                artist_id: id,
                artist_name: name,
                result,
            });
        });
        cx.notify();
    }

    pub fn toggle_pulse_view(&mut self, open: Option<bool>, cx: &mut Context<Self>) {
        self.pulse_view_open = open.unwrap_or(!self.pulse_view_open);
        cx.notify();
    }

    pub fn browse_spotify_export_file(&mut self, cx: &mut Context<Self>) {
        if self.dialog_open || self.spotify_busy.is_some() {
            return;
        }
        self.dialog_open = true;
        let initial = self.spotify_file_input.read(cx).text();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let picked = tray::pick_spotify_export_file(if initial.trim().is_empty() {
                None
            } else {
                Some(initial.as_str())
            });
            let _ = tx.send(AppEvent::SpotifyFilePicked(picked));
        });
        cx.notify();
    }

    pub fn browse_local_music_folder(&mut self, cx: &mut Context<Self>) {
        if self.dialog_open {
            return;
        }
        self.dialog_open = true;
        let initial = self.local_dir_input.read(cx).text();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let picked = tray::pick_local_music_folder(if initial.trim().is_empty() {
                None
            } else {
                Some(initial.as_str())
            });
            let _ = tx.send(AppEvent::LocalMusicDirPicked(picked));
        });
        cx.notify();
    }

    fn refresh_now_playing_artist(&mut self, track: &Track) {
        let Some((key, primary_name)) = artist_cache_key(&track.artist_id, &track.artist) else {
            self.np_artist = None;
            return;
        };
        if self.np_artist.as_ref().map(|a| a.key.as_str()) == Some(key.as_str()) {
            return;
        }
        if let Some(cached) = self.np_artist_cache.get(&key) {
            self.np_artist = Some(cached.clone());
            return;
        }

        self.np_artist = Some(NowPlayingArtistInfo {
            key: key.clone(),
            id: track.artist_id.clone(),
            name: primary_name.clone(),
            image: track.artist_image.clone(),
            fans: 0,
            album_count: 0,
            loading: true,
        });

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let artist_id = track.artist_id.clone();
        self.rt.spawn(async move {
            let result = state
                .catalog
                .get_artist_profile(&artist_id, &primary_name)
                .await;
            let _ = tx.send(AppEvent::NowPlayingArtistLoaded { key, result });
        });
    }

    pub fn play_from_list(&mut self, tracks: Vec<Track>, start_index: usize, cx: &mut Context<Self>) {
        if tracks.is_empty() {
            return;
        }
        let idx = start_index.min(tracks.len() - 1);
        self.queue = tracks;
        self.queue_index = Some(idx);
        self.start_current_track(cx);
    }

    pub fn jump_to_queue_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.queue.len() {
            self.queue_index = Some(idx);
            self.start_current_track(cx);
        }
    }

    pub fn add_to_queue(&mut self, track: Track, cx: &mut Context<Self>) {
        let title = track.title.clone();
        self.queue.push(track);
        if self.queue_index.is_none() {
            self.queue_index = Some(0);
            self.start_current_track(cx);
        } else {
            self.show_toast(format!("Queued \"{title}\""), false);
            cx.notify();
        }
    }

    pub fn move_queue_track_up(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx > 0
            && library_ops::move_queue_item(&mut self.queue, &mut self.queue_index, idx, idx - 1)
        {
            cx.notify();
        }
    }

    pub fn move_queue_track_down(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx + 1 < self.queue.len()
            && library_ops::move_queue_item(&mut self.queue, &mut self.queue_index, idx, idx + 1)
        {
            cx.notify();
        }
    }

    pub fn remove_queue_track(&mut self, idx: usize, cx: &mut Context<Self>) {
        match library_ops::remove_queue_item(&mut self.queue, &mut self.queue_index, idx) {
            QueueRemoveOutcome::NoOp => {}
            QueueRemoveOutcome::KeepPlaying => {
                cx.notify();
            }
            QueueRemoveOutcome::PlayCurrent => {
                self.start_current_track(cx);
            }
            QueueRemoveOutcome::StopPlayback => {
                self.engine.stop();
                self.audio_snap = self.engine.snapshot();
                cx.notify();
            }
        }
    }

    pub fn clear_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue.is_empty() {
            return;
        }
        self.queue.clear();
        self.queue_index = None;
        self.np_artist = None;
        self.engine.stop();
        self.audio_snap = self.engine.snapshot();
        self.show_toast("Cleared queue.".to_string(), false);
        cx.notify();
    }

    pub fn open_playlist(&mut self, id: String, cx: &mut Context<Self>) {
        if self.route != ViewRoute::Playlist(id.clone()) {
            self.playlist_filter_query.clear();
            self.playlist_filter_input.update(cx, |i, cx| i.clear(cx));
            self.route = ViewRoute::Playlist(id);
        }
        cx.notify();
    }

    pub fn clear_playlist_filter(&mut self, cx: &mut Context<Self>) {
        self.playlist_filter_query.clear();
        self.playlist_filter_input.update(cx, |i, cx| i.clear(cx));
        cx.notify();
    }

    pub fn open_spotify_import(&mut self, cx: &mut Context<Self>) {
        self.settings_tab = SettingsTab::SpotifyImport;
        self.route = ViewRoute::Settings;
        cx.notify();
    }

    pub fn submit_spotify_url_import(&mut self, cx: &mut Context<Self>) {
        if self.spotify_busy.is_some() {
            return;
        }
        let url = self.spotify_url_input.read(cx).text();
        if url.trim().is_empty() {
            let msg = "Paste a public Spotify playlist, album, or track URL first.".to_string();
            self.spotify_status = Some((msg.clone(), true));
            self.show_toast(msg, true);
            cx.notify();
            return;
        }
        self.spotify_busy = Some("Importing public Spotify URL...".to_string());
        self.spotify_status = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::import_spotify_url(&state, &url).await {
                Ok((playlist, library)) => {
                    let count = playlist.tracks.len();
                    let msg = format!(
                        "Imported \"{}\" ({count} {}).",
                        playlist.name,
                        if count == 1 { "track" } else { "tracks" }
                    );
                    let _ = tx.send(AppEvent::SpotifyImportDone {
                        library,
                        message: msg,
                        open_playlist: Some(playlist.id),
                        connected: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn submit_spotify_bulk_import(&mut self, cx: &mut Context<Self>) {
        if self.spotify_busy.is_some() {
            return;
        }
        let raw = self.spotify_bulk_input.read(cx).text();
        let detected = library_ops::extract_spotify_track_urls(&raw).len();
        if detected == 0 {
            let msg = "No valid Spotify track links found. Copy songs in Spotify Desktop (Ctrl+A, Ctrl+C) and paste them here."
                .to_string();
            self.spotify_status = Some((msg.clone(), true));
            self.show_toast(msg, true);
            cx.notify();
            return;
        }
        self.spotify_busy = Some(format!(
            "Importing {detected} Spotify {} into Liked Songs...",
            if detected == 1 { "track" } else { "tracks" }
        ));
        self.spotify_status = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::import_spotify_bulk_tracks(&state, &raw).await {
                Ok((imported, added, library)) => {
                    let msg = format!(
                        "Imported {imported} Spotify tracks ({added} new added to Liked Songs)."
                    );
                    let _ = tx.send(AppEvent::SpotifyImportDone {
                        library,
                        message: msg,
                        open_playlist: None,
                        connected: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn submit_spotify_file_import(&mut self, cx: &mut Context<Self>) {
        if self.spotify_busy.is_some() {
            return;
        }
        let raw_path = self.spotify_file_input.read(cx).text();
        if raw_path.trim().is_empty() {
            let msg = "Enter the path to an Exportify .csv or Spotify GDPR .json file.".to_string();
            self.spotify_status = Some((msg.clone(), true));
            self.show_toast(msg, true);
            cx.notify();
            return;
        }
        self.spotify_busy = Some("Parsing Spotify export file...".to_string());
        self.spotify_status = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::import_spotify_file_path(&state, &raw_path).await {
                Ok((playlists, library)) => {
                    let pl_count = playlists.len();
                    let tr_count: usize = playlists.iter().map(|p| p.tracks.len()).sum();
                    let open_id = playlists.first().map(|p| p.id.clone());
                    let msg = format!(
                        "Imported {pl_count} {} ({tr_count} tracks) from file.",
                        if pl_count == 1 { "playlist" } else { "playlists" }
                    );
                    let _ = tx.send(AppEvent::SpotifyImportDone {
                        library,
                        message: msg,
                        open_playlist: open_id,
                        connected: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn save_spotify_client_id(&mut self, cx: &mut Context<Self>) {
        let cid = self.spotify_client_id_input.read(cx).text();
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::save_spotify_client_id(&state, &cid).await {
                Ok(settings) => {
                    let msg = if settings.spotify_client_id.is_empty() {
                        "Cleared Spotify Client ID.".to_string()
                    } else {
                        "Saved Spotify Client ID.".to_string()
                    };
                    let _ = tx.send(AppEvent::SettingsUpdated {
                        settings,
                        local_count: None,
                        toast: Some(msg),
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn connect_spotify_oauth(&mut self, cx: &mut Context<Self>) {
        if self.spotify_busy.is_some() {
            return;
        }
        let cid = self.spotify_client_id_input.read(cx).text();
        self.spotify_busy = Some("Preparing Spotify PKCE sign-in...".to_string());
        self.spotify_status = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::start_spotify_oauth(&state, &cid).await {
                Ok((settings, auth_url)) => match tray::open_external_url(&auth_url) {
                    Ok(()) => {
                        let _ = tx.send(AppEvent::SpotifyAuthOpened {
                            settings,
                            message: "Opened Spotify sign-in in your browser. Library will sync automatically after approval.".to_string(),
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(AppEvent::SpotifyError(e));
                    }
                },
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn sync_spotify_library(&mut self, cx: &mut Context<Self>) {
        if self.spotify_busy.is_some() {
            return;
        }
        self.spotify_busy = Some("Syncing Spotify Liked Songs & playlists...".to_string());
        self.spotify_status = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::sync_spotify_account(&state).await {
                Ok(library) => {
                    let msg = format!(
                        "Synced Spotify library ({} playlists, {} liked songs).",
                        library.playlists.len(),
                        library.liked_tracks.len()
                    );
                    let _ = tx.send(AppEvent::SpotifyImportDone {
                        library,
                        message: msg,
                        open_playlist: None,
                        connected: Some(true),
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn disconnect_spotify(&mut self, _cx: &mut Context<Self>) {
        if self.spotify_busy.is_some() {
            return;
        }
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::disconnect_spotify(&state).await {
                Ok(()) => {
                    let _ = tx.send(AppEvent::SpotifyDisconnected);
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::SpotifyError(e));
                }
            }
        });
    }

    pub fn copy_redirect_uri(&mut self, cx: &mut Context<Self>) {
        let uri = self.state.redirect_uri.clone();
        cx.write_to_clipboard(ClipboardItem::new_string(uri.clone()));
        self.show_toast(format!("Copied redirect URI: {uri}"), false);
        cx.notify();
    }

    pub fn toggle_minimize_to_tray(&mut self, cx: &mut Context<Self>) {
        let next = !self.settings.minimize_to_tray;
        self.settings.minimize_to_tray = next;
        self.state.minimize_to_tray.store(next, Ordering::Relaxed);
        let msg = if next {
            "Minimize to System Tray enabled.".to_string()
        } else {
            "Minimize to System Tray disabled.".to_string()
        };
        self.show_toast(msg, false);
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::save_minimize_to_tray(&state, next).await {
                Ok(settings) => {
                    let _ = tx.send(AppEvent::SettingsUpdated {
                        settings,
                        local_count: None,
                        toast: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    fn dynamic_theme(&self) -> ThemePalette {
        if let Some(track) = self.current_track() {
            if let Some(accent) = self.covers.accent_for(&track.image) {
                return self.theme.with_dynamic_accent(accent);
            }
        }
        self.theme
    }

    fn start_current_track(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track().cloned() else {
            self.np_artist = None;
            return;
        };
        let seed = if track.id.trim().is_empty() {
            format!("{}|{}", track.title, track.artist)
        } else {
            track.id.clone()
        };
        self.waveform_profile = Rc::new(generate_heartbeat_profile(&seed, WAVEFORM_BAR_COUNT));
        self.refresh_now_playing_artist(&track);
        let request_id = self.engine.begin_loading(track.duration_ms, "Resolving");
        self.audio_snap = self.engine.snapshot();
        cx.notify();

        let state = Arc::clone(&self.state);
        let engine = self.engine.clone();
        let track_for_history = track.clone();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            resolve_and_load_track(Arc::clone(&state), engine, request_id, track).await;
            if let Ok(history) = library_ops::record_history(&state, track_for_history).await {
                let _ = tx.send(AppEvent::HistoryUpdated(history));
            }
        });

        self.prefetch_upcoming();
    }

    fn prefetch_upcoming(&self) {
        let Some(idx) = self.queue_index else {
            return;
        };
        let upcoming: Vec<ResolveInput> = self
            .queue
            .iter()
            .skip(idx + 1)
            .take(2)
            .map(|t| ResolveInput {
                id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                youtube_id: t.youtube_id.clone(),
            })
            .collect();
        if upcoming.is_empty() {
            return;
        }
        let state = Arc::clone(&self.state);
        self.rt.spawn(async move {
            let _ = state.audio.prefetch_tracks(upcoming).await;
        });
    }

    fn handle_track_ended(&mut self, cx: &mut Context<Self>) {
        if self.repeat_mode == RepeatMode::One {
            self.start_current_track(cx);
            return;
        }
        self.play_next(false, cx);
    }

    pub fn play_next(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.queue.is_empty() {
            return;
        }
        let len = self.queue.len();
        let current = self.queue_index.unwrap_or(0);
        let next_idx = if self.shuffle_enabled && len > 1 {
            let mut rng = rand::thread_rng();
            let mut candidate = rng.gen_range(0..len);
            if candidate == current {
                candidate = (candidate + 1) % len;
            }
            Some(candidate)
        } else if current + 1 < len {
            Some(current + 1)
        } else if self.repeat_mode == RepeatMode::All || manual {
            Some(0)
        } else {
            None
        };

        if let Some(idx) = next_idx {
            self.queue_index = Some(idx);
            self.start_current_track(cx);
        }
    }

    pub fn play_prev(&mut self, cx: &mut Context<Self>) {
        if self.queue.is_empty() {
            return;
        }
        if self.audio_snap.position_ms > 3000 {
            self.engine.seek_ms(0);
            cx.notify();
            return;
        }
        let len = self.queue.len();
        let current = self.queue_index.unwrap_or(0);
        let prev_idx = if current > 0 { current - 1 } else { len - 1 };
        self.queue_index = Some(prev_idx);
        self.start_current_track(cx);
    }

    pub fn toggle_play_pause(&mut self, cx: &mut Context<Self>) {
        match self.audio_snap.state {
            PlaybackState::Playing | PlaybackState::Paused => {
                self.engine.toggle_pause();
            }
            PlaybackState::Ended | PlaybackState::Error | PlaybackState::Idle => {
                if self.current_track().is_some() {
                    self.start_current_track(cx);
                } else if let Some(feed) = &self.home_feed {
                    if !feed.arab_trending.is_empty() {
                        self.play_from_list(feed.arab_trending.clone(), 0, cx);
                    } else if !feed.global_tracks.is_empty() {
                        self.play_from_list(feed.global_tracks.clone(), 0, cx);
                    }
                }
            }
            PlaybackState::Loading => {}
        }
        cx.notify();
    }

    pub fn seek_to_ratio(&mut self, ratio: f32, cx: &mut Context<Self>) {
        let dur = self.audio_snap.duration_ms;
        if dur == 0 {
            return;
        }
        let target_ms = ((dur as f64) * (ratio.clamp(0.0, 1.0) as f64)).round() as u64;
        self.engine.seek_ms(target_ms);
        self.audio_snap.position_ms = target_ms;
        cx.notify();
    }

    pub fn set_volume_ratio(&mut self, ratio: f32, cx: &mut Context<Self>) {
        let vol = ratio.clamp(0.0, 1.0);
        self.engine.set_volume(vol);
        self.audio_snap.volume = vol;
        self.audio_snap.muted = false;
        self.settings.volume = vol as f64;
        cx.notify();

        let state = Arc::clone(&self.state);
        self.rt.spawn(async move {
            let _ = library_ops::save_volume(&state, vol as f64).await;
        });
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.engine.toggle_mute();
        self.audio_snap.muted = !self.audio_snap.muted;
        cx.notify();
    }

    pub fn stop_playback(&mut self, cx: &mut Context<Self>) {
        self.engine.stop();
        self.audio_snap = self.engine.snapshot();
        cx.notify();
    }

    pub fn seek_relative_ms(&mut self, delta_ms: i64, cx: &mut Context<Self>) {
        let dur = self.audio_snap.duration_ms;
        if dur == 0 {
            return;
        }
        let next = (self.audio_snap.position_ms as i64 + delta_ms).clamp(0, dur as i64) as u64;
        self.engine.seek_ms(next);
        self.audio_snap.position_ms = next;
        cx.notify();
    }

    pub fn adjust_volume_delta(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = (self.audio_snap.volume + delta).clamp(0.0, 1.0);
        self.set_volume_ratio(next, cx);
    }

    pub fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.shuffle_enabled = !self.shuffle_enabled;
        let msg = if self.shuffle_enabled {
            "Shuffle enabled"
        } else {
            "Shuffle disabled"
        };
        self.show_toast(msg.to_string(), false);
        cx.notify();
    }

    pub fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.repeat_mode = self.repeat_mode.next();
        let msg = match self.repeat_mode {
            RepeatMode::Off => "Repeat off",
            RepeatMode::All => "Repeat all",
            RepeatMode::One => "Repeat one",
        };
        self.show_toast(msg.to_string(), false);
        cx.notify();
    }

    pub fn clear_listening_history(&mut self, cx: &mut Context<Self>) {
        if self.history.recent_tracks.is_empty() {
            return;
        }
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::clear_history(&state).await {
                Ok(history) => {
                    let _ = tx.send(AppEvent::HistoryUpdated(history));
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
        self.show_toast("Cleared listening history.".to_string(), false);
        cx.notify();
    }

    pub fn toggle_like(&mut self, track: Track, cx: &mut Context<Self>) {
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let title = track.title.clone();
        self.rt.spawn(async move {
            match library_ops::toggle_liked_track(&state, track).await {
                Ok((liked, library)) => {
                    let msg = if liked {
                        format!("Saved \"{title}\" to Liked Songs")
                    } else {
                        format!("Removed \"{title}\" from Liked Songs")
                    };
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(msg),
                        open_playlist: None,
                        close_modal: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
        cx.notify();
    }

    pub fn select_theme(&mut self, theme_id: &str, cx: &mut Context<Self>) {
        let palette = theme_by_id(theme_id);
        self.theme = palette;
        self.settings.theme = palette.id.to_string();
        self.sync_input_themes(cx);
        self.show_toast(format!("Theme switched to {}", palette.name), false);
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        let id = palette.id.to_string();
        self.rt.spawn(async move {
            match library_ops::save_theme(&state, &id).await {
                Ok(settings) => {
                    let _ = tx.send(AppEvent::SettingsUpdated {
                        settings,
                        local_count: None,
                        toast: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    fn sync_input_themes(&self, cx: &mut Context<Self>) {
        let theme = self.theme;
        self.search_input.update(cx, |i, cx| i.set_theme(theme, cx));
        self.playlist_filter_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.playlist_name_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.playlist_desc_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.inline_playlist_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.local_dir_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.spotify_url_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.spotify_bulk_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.spotify_file_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
        self.spotify_client_id_input
            .update(cx, |i, cx| i.set_theme(theme, cx));
    }

    pub fn save_local_music_folder(&mut self, cx: &mut Context<Self>) {
        let dir = self.local_dir_input.read(cx).text();
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::save_local_music_dir(&state, &dir).await {
                Ok((settings, count)) => {
                    let msg = if settings.local_music_dir.is_empty() {
                        "Cleared local music folder.".to_string()
                    } else {
                        format!("Indexed {count} local audio tracks.")
                    };
                    let _ = tx.send(AppEvent::SettingsUpdated {
                        settings,
                        local_count: Some(count),
                        toast: Some(msg),
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    pub fn open_create_playlist_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.playlist_name_input.update(cx, |i, cx| i.clear(cx));
        self.playlist_desc_input.update(cx, |i, cx| i.clear(cx));
        self.modal = Some(ModalState::CreatePlaylist { error: None });
        window.focus(&self.playlist_name_input.focus_handle(cx));
        cx.notify();
    }

    pub fn open_edit_playlist_modal(
        &mut self,
        id: String,
        name: String,
        description: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.playlist_name_input
            .update(cx, |i, cx| i.set_text(name, cx));
        self.playlist_desc_input
            .update(cx, |i, cx| i.set_text(description, cx));
        self.modal = Some(ModalState::EditPlaylist { id, error: None });
        window.focus(&self.playlist_name_input.focus_handle(cx));
        cx.notify();
    }

    pub fn open_onboarding_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = Some(ModalState::Onboarding {
            step: 0,
            selected_genres: self.settings.favorite_genres.clone(),
            selected_artists: self.settings.favorite_artists.clone(),
        });
        cx.notify();
    }

    pub fn close_onboarding(&mut self, mark_done: bool, cx: &mut Context<Self>) {
        self.modal = None;
        if mark_done && !self.settings.onboarding_complete {
            self.settings.onboarding_complete = true;
            let state = Arc::clone(&self.state);
            let tx = self.event_tx.clone();
            self.rt.spawn(async move {
                if let Ok(settings) = library_ops::mark_onboarding_complete(&state).await {
                    let _ = tx.send(AppEvent::SettingsUpdated {
                        settings,
                        local_count: None,
                        toast: None,
                    });
                }
            });
        }
        cx.notify();
    }

    fn toggle_onboarding_genre(&mut self, genre: String, cx: &mut Context<Self>) {
        if let Some(ModalState::Onboarding {
            selected_genres, ..
        }) = &mut self.modal
        {
            if let Some(pos) = selected_genres
                .iter()
                .position(|g| g.eq_ignore_ascii_case(&genre))
            {
                selected_genres.remove(pos);
            } else {
                selected_genres.push(genre);
            }
            cx.notify();
        }
    }

    fn toggle_onboarding_artist(&mut self, artist: String, cx: &mut Context<Self>) {
        if let Some(ModalState::Onboarding {
            selected_artists, ..
        }) = &mut self.modal
        {
            if let Some(pos) = selected_artists
                .iter()
                .position(|a| a.eq_ignore_ascii_case(&artist))
            {
                selected_artists.remove(pos);
            } else {
                selected_artists.push(artist);
            }
            cx.notify();
        }
    }

    fn set_onboarding_step(&mut self, next_step: u8, cx: &mut Context<Self>) {
        if let Some(ModalState::Onboarding { step, .. }) = &mut self.modal {
            *step = next_step;
            cx.notify();
        }
    }

    fn save_onboarding_taste(&mut self, _cx: &mut Context<Self>) {
        let (genres, artists) = match &self.modal {
            Some(ModalState::Onboarding {
                selected_genres,
                selected_artists,
                ..
            }) => (selected_genres.clone(), selected_artists.clone()),
            _ => return,
        };
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::save_taste_preferences(&state, genres, artists, true).await {
                Ok(settings) => {
                    let _ = tx.send(AppEvent::TasteSaved(settings));
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    fn submit_playlist_form(&mut self, cx: &mut Context<Self>) {
        match &self.modal {
            Some(ModalState::CreatePlaylist { .. }) => self.submit_create_playlist(cx),
            Some(ModalState::EditPlaylist { id, .. }) => {
                let id = id.clone();
                self.submit_edit_playlist(id, cx);
            }
            _ => {}
        }
    }

    fn submit_edit_playlist(&mut self, id: String, cx: &mut Context<Self>) {
        let name = self.playlist_name_input.read(cx).text();
        let desc = self.playlist_desc_input.read(cx).text();
        if name.trim().is_empty() {
            self.modal = Some(ModalState::EditPlaylist {
                id,
                error: Some("Enter a playlist name first.".to_string()),
            });
            cx.notify();
            return;
        }
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::update_playlist_details(&state, &id, &name, &desc).await {
                Ok((pl, library)) => {
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(format!("Updated playlist \"{}\"", pl.name)),
                        open_playlist: None,
                        close_modal: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    pub fn open_add_to_playlist_modal(
        &mut self,
        track: Track,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.inline_playlist_input.update(cx, |i, cx| i.clear(cx));
        self.modal = Some(ModalState::AddToPlaylist { track, error: None });
        window.focus(&self.inline_playlist_input.focus_handle(cx));
        cx.notify();
    }

    pub fn open_delete_playlist_confirm(
        &mut self,
        id: String,
        name: String,
        track_count: usize,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(ModalState::ConfirmDeletePlaylist {
            id,
            name,
            track_count,
        });
        cx.notify();
    }

    fn submit_create_playlist(&mut self, cx: &mut Context<Self>) {
        let name = self.playlist_name_input.read(cx).text();
        let desc = self.playlist_desc_input.read(cx).text();
        if name.trim().is_empty() {
            self.modal = Some(ModalState::CreatePlaylist {
                error: Some("Enter a playlist name first.".to_string()),
            });
            cx.notify();
            return;
        }
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::create_playlist(&state, &name, &desc, None).await {
                Ok((_, _, pl, library)) => {
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(format!("Created playlist \"{}\"", pl.name)),
                        open_playlist: Some(pl.id),
                        close_modal: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    fn submit_inline_create_and_add(&mut self, cx: &mut Context<Self>) {
        let track = match &self.modal {
            Some(ModalState::AddToPlaylist { track, .. }) => track.clone(),
            _ => return,
        };
        let name = self.inline_playlist_input.read(cx).text();
        if name.trim().is_empty() {
            self.modal = Some(ModalState::AddToPlaylist {
                track,
                error: Some("Enter a new playlist name.".to_string()),
            });
            cx.notify();
            return;
        }
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::create_playlist(&state, &name, "", Some(track)).await {
                Ok((created, added, pl, library)) => {
                    let msg = if created {
                        format!("Created \"{}\" and added track", pl.name)
                    } else if added {
                        format!("Added track to \"{}\"", pl.name)
                    } else {
                        format!("Track is already in \"{}\"", pl.name)
                    };
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(msg),
                        open_playlist: None,
                        close_modal: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    fn add_track_to_existing_playlist(
        &mut self,
        playlist_id: String,
        track: Track,
        cx: &mut Context<Self>,
    ) {
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::add_track_to_playlist(&state, &playlist_id, track).await {
                Ok((added, pl, library)) => {
                    let msg = if added {
                        format!("Added to \"{}\"", pl.name)
                    } else {
                        format!("Already in \"{}\"", pl.name)
                    };
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(msg),
                        open_playlist: None,
                        close_modal: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
        cx.notify();
    }

    pub fn remove_track_from_playlist(
        &mut self,
        playlist_id: String,
        track_id: String,
        cx: &mut Context<Self>,
    ) {
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::remove_track_from_playlist(&state, &playlist_id, &track_id).await {
                Ok((pl, library)) => {
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(format!("Removed track from \"{}\"", pl.name)),
                        open_playlist: None,
                        close_modal: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
        cx.notify();
    }

    fn confirm_delete_playlist(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        if self.route == ViewRoute::Playlist(id.clone()) {
            self.route = ViewRoute::Home;
        }
        self.modal = None;
        cx.notify();

        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match library_ops::delete_playlist(&state, &id).await {
                Ok(library) => {
                    let _ = tx.send(AppEvent::LibraryUpdated {
                        library,
                        toast: Some(format!("Deleted playlist \"{name}\"")),
                        open_playlist: None,
                        close_modal: true,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ErrorToast(e));
                }
            }
        });
    }

    fn on_action_toggle_play(&mut self, _: &TogglePlayPause, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_play_pause(cx);
    }

    fn on_action_next_track(&mut self, _: &NextTrack, _: &mut Window, cx: &mut Context<Self>) {
        self.play_next(true, cx);
    }

    fn on_action_prev_track(&mut self, _: &PrevTrack, _: &mut Window, cx: &mut Context<Self>) {
        self.play_prev(cx);
    }

    fn on_action_seek_forward(&mut self, _: &SeekForward, _: &mut Window, cx: &mut Context<Self>) {
        self.seek_relative_ms(5_000, cx);
    }

    fn on_action_seek_backward(&mut self, _: &SeekBackward, _: &mut Window, cx: &mut Context<Self>) {
        self.seek_relative_ms(-5_000, cx);
    }

    fn on_action_volume_up(&mut self, _: &VolumeUp, _: &mut Window, cx: &mut Context<Self>) {
        self.adjust_volume_delta(0.05, cx);
    }

    fn on_action_volume_down(&mut self, _: &VolumeDown, _: &mut Window, cx: &mut Context<Self>) {
        self.adjust_volume_delta(-0.05, cx);
    }

    fn on_action_toggle_mute(&mut self, _: &ToggleMute, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_mute(cx);
    }

    fn on_action_toggle_shuffle(&mut self, _: &ToggleShuffle, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_shuffle(cx);
    }

    fn on_action_cycle_repeat(&mut self, _: &CycleRepeat, _: &mut Window, cx: &mut Context<Self>) {
        self.cycle_repeat(cx);
    }

    fn on_action_toggle_queue_panel(
        &mut self,
        _: &ToggleQueuePanel,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right_panel_open && self.right_tab == RightPanelTab::Queue {
            self.right_panel_open = false;
        } else {
            self.right_panel_open = true;
            self.right_tab = RightPanelTab::Queue;
        }
        cx.notify();
    }

    fn on_action_toggle_like_current(
        &mut self,
        _: &ToggleLikeCurrent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(track) = self.current_track().cloned() {
            self.toggle_like(track, cx);
        }
    }

    fn on_action_toggle_pulse_view(
        &mut self,
        _: &TogglePulseView,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_pulse_view(None, cx);
    }

    fn on_action_focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search_input.focus_handle(cx));
    }

    fn on_action_close_modal(&mut self, _: &CloseModal, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.modal, Some(ModalState::Onboarding { .. })) {
            self.close_onboarding(true, cx);
        } else if self.modal.is_some() {
            self.modal = None;
            cx.notify();
        } else if self.pulse_view_open {
            self.pulse_view_open = false;
            cx.notify();
        }
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let is_home = self.route == ViewRoute::Home;
        let is_settings = self.route == ViewRoute::Settings;
        let has_query = !self.search_input.read(cx).text().is_empty();

        div()
            .h(px(58.0))
            .flex_none()
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .w(px(248.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.route = ViewRoute::Home;
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded_full()
                            .bg(theme.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.accent_fg)
                            .child("♪"),
                    )
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child("PulsePlay"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded_full()
                            .bg(theme.accent_tint)
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.accent)
                            .child("GPU"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .max_w(px(520.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(38.0))
                            .h(px(38.0))
                            .flex_none()
                            .rounded_full()
                            .bg(if is_home {
                                theme.accent_tint
                            } else {
                                theme.bg_elevated
                            })
                            .border_1()
                            .border_color(if is_home { theme.accent } else { theme.stroke })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
                            .text_color(if is_home {
                                theme.accent
                            } else {
                                theme.text_primary
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.route = ViewRoute::Home;
                                    cx.notify();
                                }),
                            )
                            .child("⌂"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .relative()
                            .flex()
                            .items_center()
                            .child(self.search_input.clone())
                            .when(has_query, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .right(px(8.0))
                                        .w(px(22.0))
                                        .h(px(22.0))
                                        .rounded_full()
                                        .bg(theme.bg_hover)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(12.0))
                                        .text_color(theme.text_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.search_input.update(cx, |i, cx| i.clear(cx));
                                                this.search_query.clear();
                                                this.pending_search = None;
                                                cx.notify();
                                            }),
                                        )
                                        .child("×"),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded_full()
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(theme.stroke)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.open_onboarding_modal(cx);
                                }),
                            )
                            .child("Tune Vibe"),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded_full()
                            .bg(if is_settings {
                                theme.accent
                            } else {
                                theme.bg_elevated
                            })
                            .border_1()
                            .border_color(if is_settings {
                                theme.accent
                            } else {
                                theme.stroke
                            })
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_settings {
                                theme.accent_fg
                            } else {
                                theme.text_primary
                            })
                            .cursor_pointer()
                            .hover(move |s| {
                                s.bg(if is_settings {
                                    theme.accent_hover
                                } else {
                                    theme.bg_hover
                                })
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.route = if this.route == ViewRoute::Settings {
                                        ViewRoute::Home
                                    } else {
                                        ViewRoute::Settings
                                    };
                                    cx.notify();
                                }),
                            )
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .px(px(11.0))
                            .py(px(7.0))
                            .rounded_full()
                            .bg(if self.right_panel_open {
                                theme.accent_tint
                            } else {
                                theme.bg_elevated
                            })
                            .border_1()
                            .border_color(if self.right_panel_open {
                                theme.accent
                            } else {
                                theme.stroke
                            })
                            .text_size(px(12.5))
                            .text_color(if self.right_panel_open {
                                theme.accent
                            } else {
                                theme.text_secondary
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.right_panel_open = !this.right_panel_open;
                                    cx.notify();
                                }),
                            )
                            .child("Queue"),
                    ),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let is_liked_route = self.route == ViewRoute::Liked;
        let is_history_route = self.route == ViewRoute::History;
        let liked_count = self.library.liked_tracks.len();
        let history_count = self.history.recent_tracks.len();

        let mut list = div()
            .id("sidebar-library-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(8.0))
            .pb(px(10.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(10.0))
                    .bg(if is_liked_route {
                        theme.accent_tint
                    } else {
                        gpui::transparent_black()
                    })
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.bg_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.route = ViewRoute::Liked;
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .h(px(44.0))
                            .flex_none()
                            .rounded(px(8.0))
                            .bg(theme.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.0))
                            .text_color(theme.accent_fg)
                            .child("♥"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_liked_route {
                                        theme.accent
                                    } else {
                                        theme.text_primary
                                    })
                                    .truncate()
                                    .child("Liked Songs"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_muted)
                                    .child(format!("Playlist · {liked_count} songs")),
                            ),
                    ),
            )
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(10.0))
                    .bg(if is_history_route {
                        theme.accent_tint
                    } else {
                        gpui::transparent_black()
                    })
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.bg_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.route = ViewRoute::History;
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .h(px(44.0))
                            .flex_none()
                            .rounded(px(8.0))
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(if is_history_route {
                                theme.accent
                            } else {
                                theme.stroke
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.0))
                            .text_color(if is_history_route {
                                theme.accent
                            } else {
                                theme.text_secondary
                            })
                            .child("◷"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_history_route {
                                        theme.accent
                                    } else {
                                        theme.text_primary
                                    })
                                    .truncate()
                                    .child("Recently Played"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_muted)
                                    .child(if history_count == 0 {
                                        "Listening history".to_string()
                                    } else {
                                        format!(
                                            "{history_count} {}",
                                            if history_count == 1 { "track" } else { "tracks" }
                                        )
                                    }),
                            ),
                    ),
            );

        if self.library.playlists.is_empty() {
            list = list.child(
                div()
                    .mt(px(10.0))
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(theme.bg_card)
                    .border_1()
                    .border_color(theme.stroke)
                    .text_size(px(12.0))
                    .text_color(theme.text_muted)
                    .child("No playlists yet. Click + New to create one."),
            );
        } else {
            for pl in &self.library.playlists {
                let active = self.route == ViewRoute::Playlist(pl.id.clone());
                let pid = pl.id.clone();
                let cover_url = if !pl.image.is_empty() {
                    pl.image.clone()
                } else {
                    pl.tracks
                        .first()
                        .map(|t| t.image.clone())
                        .unwrap_or_default()
                };
                list = list.child(
                    div()
                        .p(px(8.0))
                        .rounded(px(10.0))
                        .bg(if active {
                            theme.accent_tint
                        } else {
                            gpui::transparent_black()
                        })
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_hover))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.open_playlist(pid.clone(), cx);
                            }),
                        )
                        .child(render_cover(self, &cover_url, 44.0, 8.0, &pl.name, None))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if active {
                                            theme.accent
                                        } else {
                                            theme.text_primary
                                        })
                                        .truncate()
                                        .child(pl.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme.text_muted)
                                        .truncate()
                                        .child(format!("{} songs", pl.tracks.len())),
                                ),
                        ),
                );
            }
        }

        let max_suggestions = sidebar_suggestion_limit(self.library.playlists.len());
        if max_suggestions > 0 {
            if let Some(ref feed) = self.home_feed {
                let suggestions =
                    build_sidebar_suggestion_pool(&self.library, feed, max_suggestions);
                if !suggestions.is_empty() {
                    list = list.child(
                        div()
                            .mt(px(12.0))
                            .pt(px(10.0))
                            .px(px(6.0))
                            .pb(px(4.0))
                            .border_t_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_muted)
                                    .child("MADE FOR YOU"),
                            )
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded_full()
                                    .bg(theme.bg_elevated)
                                    .border_1()
                                    .border_color(theme.stroke)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_secondary)
                                    .cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(theme.bg_hover).text_color(theme.text_primary)
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.open_onboarding_modal(cx);
                                        }),
                                    )
                                    .child("Tune"),
                            ),
                    );

                    for item in suggestions {
                        let open_kind = item.kind;
                        let open_aid = item.artist_id.clone();
                        let open_aname = item.artist_name.clone();
                        let play_kind = item.kind;
                        let play_aid = item.artist_id.clone();
                        let play_aname = item.artist_name.clone();
                        let radius = if item.circle { 20.0 } else { 8.0 };

                        list = list.child(
                            div()
                                .p(px(7.0))
                                .rounded(px(10.0))
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.bg_hover))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| match open_kind {
                                        SidebarSuggestionKind::Artist => {
                                            this.open_artist(
                                                open_aid.clone(),
                                                open_aname.clone(),
                                                cx,
                                            );
                                        }
                                        SidebarSuggestionKind::Mix => {
                                            this.open_station(
                                                open_aid.clone(),
                                                open_aname.clone(),
                                                "mix",
                                                false,
                                                cx,
                                            );
                                        }
                                        SidebarSuggestionKind::Radio => {
                                            this.open_station(
                                                open_aid.clone(),
                                                open_aname.clone(),
                                                "radio",
                                                false,
                                                cx,
                                            );
                                        }
                                    }),
                                )
                                .child(render_cover(
                                    self,
                                    &item.image,
                                    38.0,
                                    radius,
                                    &item.title,
                                    None,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.text_primary)
                                                .truncate()
                                                .child(item.title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(theme.text_muted)
                                                .truncate()
                                                .child(item.subtitle),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(26.0))
                                        .h(px(26.0))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(theme.bg_elevated)
                                        .border_1()
                                        .border_color(theme.stroke)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.5))
                                        .text_color(theme.text_secondary)
                                        .cursor_pointer()
                                        .hover(move |s| {
                                            s.bg(theme.accent)
                                                .border_color(theme.accent)
                                                .text_color(theme.accent_fg)
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                match play_kind {
                                                    SidebarSuggestionKind::Artist => {
                                                        this.play_artist_top_tracks(
                                                            play_aid.clone(),
                                                            play_aname.clone(),
                                                            cx,
                                                        );
                                                    }
                                                    SidebarSuggestionKind::Mix => {
                                                        this.open_station(
                                                            play_aid.clone(),
                                                            play_aname.clone(),
                                                            "mix",
                                                            true,
                                                            cx,
                                                        );
                                                    }
                                                    SidebarSuggestionKind::Radio => {
                                                        this.open_station(
                                                            play_aid.clone(),
                                                            play_aname.clone(),
                                                            "radio",
                                                            true,
                                                            cx,
                                                        );
                                                    }
                                                }
                                            }),
                                        )
                                        .child("▶"),
                                ),
                        );
                    }
                }
            }
        }

        let footer_sub = if self.yt_dlp_status.available {
            format!(
                "Stream ready · {} local",
                self.local_track_count
            )
        } else {
            format!("{} local · previews ready", self.local_track_count)
        };

        div()
            .w(px(262.0))
            .flex_none()
            .h_full()
            .rounded(px(14.0))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.stroke)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .px(px(14.0))
                    .py(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child("Your Library"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .px(px(9.0))
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(theme.bg_elevated)
                                    .border_1()
                                    .border_color(theme.stroke)
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text_secondary)
                                    .cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(theme.bg_hover).text_color(theme.text_primary)
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.open_spotify_import(cx);
                                        }),
                                    )
                                    .child("Import"),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(theme.accent_tint)
                                    .border_1()
                                    .border_color(theme.accent)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.accent)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.accent).text_color(theme.accent_fg))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            this.open_create_playlist_modal(window, cx);
                                        }),
                                    )
                                    .child("+ New"),
                            ),
                    ),
            )
            .child(list)
            .child(
                div()
                    .px(px(14.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(theme.stroke)
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .child(
                        div()
                            .w(px(8.0))
                            .h(px(8.0))
                            .rounded_full()
                            .bg(if self.yt_dlp_status.available || self.local_track_count > 0 {
                                theme.secondary
                            } else {
                                theme.accent
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.text_primary)
                                    .truncate()
                                    .child(
                                        self.library
                                            .profile
                                            .as_ref()
                                            .map(|p| p.display_name.clone())
                                            .filter(|s| !s.is_empty())
                                            .unwrap_or_else(|| "PulsePlay Ad-Free".to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.text_muted)
                                    .truncate()
                                    .child(footer_sub),
                            ),
                    ),
            )
    }

    fn render_right_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let is_np = self.right_tab == RightPanelTab::NowPlaying;
        let is_q = self.right_tab == RightPanelTab::Queue;

        let body = if is_np {
            if let Some(track) = self.current_track() {
                let is_liked = self.is_liked(&track.id);
                let track_like = track.clone();
                let track_add = track.clone();
                let artist_id = track.artist_id.clone();
                let artist_name = track.artist.clone();
                let next_up = self
                    .queue_index
                    .and_then(|i| self.queue.get(i + 1))
                    .cloned();

                let mut np = div()
                    .id("rp-np-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.toggle_pulse_view(Some(true), cx);
                                }),
                            )
                            .child(render_cover(
                                self,
                                &track.image,
                                258.0,
                                12.0,
                                &track.title,
                                None,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .truncate()
                                            .child(track.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(theme.text_secondary)
                                            .truncate()
                                            .cursor_pointer()
                                            .hover(move |s| s.text_color(theme.text_primary))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.open_artist(
                                                        artist_id.clone(),
                                                        artist_name.clone(),
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child(track.artist.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .w(px(30.0))
                                            .h(px(30.0))
                                            .rounded_full()
                                            .bg(theme.bg_elevated)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(15.0))
                                            .text_color(if is_liked {
                                                theme.accent
                                            } else {
                                                theme.text_secondary
                                            })
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(theme.bg_hover))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.toggle_like(track_like.clone(), cx);
                                                }),
                                            )
                                            .child(if is_liked { "♥" } else { "♡" }),
                                    )
                                    .child(
                                        div()
                                            .w(px(30.0))
                                            .h(px(30.0))
                                            .rounded_full()
                                            .bg(theme.bg_elevated)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(16.0))
                                            .text_color(theme.text_secondary)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(theme.bg_hover))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, window, cx| {
                                                    this.open_add_to_playlist_modal(
                                                        track_add.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child("+"),
                                    ),
                            ),
                    );

                let mut eq_bars = div()
                    .w_full()
                    .h(px(36.0))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(10.0))
                    .bg(theme.bg_card)
                    .border_1()
                    .border_color(theme.stroke)
                    .flex()
                    .items_end()
                    .gap(px(5.0));

                for (idx, level) in self.audio_snap.bands.iter().enumerate() {
                    let bar_h = 3.0 + level.clamp(0.0, 1.0) * 21.0;
                    let bar_color = if idx % 2 == 0 {
                        theme.accent
                    } else {
                        theme.secondary
                    };
                    eq_bars = eq_bars.child(
                        div()
                            .flex_1()
                            .h(px(bar_h))
                            .rounded_full()
                            .bg(bar_color),
                    );
                }

                np = np.child(eq_bars);

                if !self.audio_snap.source_label.is_empty() {
                    np = np.child(
                        div()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .bg(theme.bg_card)
                            .border_1()
                            .border_color(theme.stroke)
                            .text_size(px(11.5))
                            .text_color(theme.text_secondary)
                            .child(format!(
                                "Audio Source: {}",
                                self.audio_snap.source_label
                            )),
                    );
                }

                if let Some(info) = &self.np_artist {
                    let about_id = info.id.clone();
                    let about_name = info.name.clone();
                    let meta_text = if info.loading {
                        "Loading artist details...".to_string()
                    } else if info.album_count > 0 {
                        format!(
                            "{} · {} {}",
                            format_fans(info.fans),
                            info.album_count,
                            if info.album_count == 1 {
                                "album"
                            } else {
                                "albums"
                            }
                        )
                    } else {
                        format_fans(info.fans)
                    };

                    let mut photo_banner = div()
                        .relative()
                        .w_full()
                        .h(px(136.0))
                        .bg(theme.bg_elevated)
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center();

                    if let Some(portrait) = self.cover_image(&info.image) {
                        photo_banner = photo_banner.child(
                            img(portrait)
                                .w_full()
                                .h(px(136.0))
                                .object_fit(ObjectFit::Cover),
                        );
                    } else {
                        let initial = info
                            .name
                            .trim()
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_else(|| "♪".to_string());
                        photo_banner = photo_banner.child(
                            div()
                                .text_size(px(40.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.text_muted)
                                .child(initial),
                        );
                    }

                    photo_banner = photo_banner.child(
                        div()
                            .absolute()
                            .top(px(10.0))
                            .left(px(10.0))
                            .px(px(9.0))
                            .py(px(3.0))
                            .rounded_full()
                            .bg(rgba(0x0000009e))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child("About the artist"),
                    );

                    np = np.child(
                        div()
                            .rounded(px(12.0))
                            .bg(theme.bg_card)
                            .border_1()
                            .border_color(theme.stroke)
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(photo_banner)
                            .child(
                                div()
                                    .p(px(12.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .truncate()
                                            .child(info.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme.text_secondary)
                                            .child(meta_text),
                                    )
                                    .child(
                                        div()
                                            .mt(px(4.0))
                                            .px(px(12.0))
                                            .py(px(6.0))
                                            .rounded_full()
                                            .bg(theme.bg_elevated)
                                            .border_1()
                                            .border_color(theme.stroke)
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| {
                                                s.bg(theme.bg_hover)
                                                    .border_color(theme.stroke_strong)
                                            })
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.open_artist(
                                                        about_id.clone(),
                                                        about_name.clone(),
                                                        cx,
                                                    );
                                                }),
                                            )
                                            .child("View Artist Page"),
                                    ),
                            ),
                    );
                }

                if let Some(next_track) = next_up {
                    let next_idx = self.queue_index.unwrap_or(0) + 1;
                    np = np.child(
                        div()
                            .p(px(12.0))
                            .rounded(px(12.0))
                            .bg(theme.bg_card)
                            .border_1()
                            .border_color(theme.stroke)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_muted)
                                    .child("NEXT IN QUEUE"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.jump_to_queue_index(next_idx, cx);
                                        }),
                                    )
                                    .child(render_cover(
                                        self,
                                        &next_track.image,
                                        40.0,
                                        6.0,
                                        &next_track.title,
                                        None,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.text_primary)
                                                    .truncate()
                                                    .child(next_track.title),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(theme.text_muted)
                                                    .truncate()
                                                    .child(next_track.artist),
                                            ),
                                    ),
                            ),
                    );
                }
                np.into_any_element()
            } else {
                div()
                    .flex_1()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child("Nothing playing yet"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_muted)
                            .child("Pick any track from Home, Search, or your Playlists to start listening."),
                    )
                    .into_any_element()
            }
        } else {
            let mut q_list = div()
                .id("rp-queue-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(4.0));

            if self.queue.is_empty() {
                q_list = q_list.child(
                    div()
                        .p(px(14.0))
                        .text_size(px(12.5))
                        .text_color(theme.text_muted)
                        .child("Your queue is empty. Play a track or click + to add songs."),
                );
            } else {
                let q_len = self.queue.len();
                q_list = q_list.child(
                    div()
                        .px(px(6.0))
                        .pb(px(6.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_muted)
                                .child(format!(
                                    "{q_len} {} · Reorder or remove",
                                    if q_len == 1 { "track" } else { "tracks" }
                                )),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded_full()
                                .bg(theme.bg_elevated)
                                .text_size(px(11.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.bg_hover).text_color(theme.danger))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| this.clear_queue(cx)),
                                )
                                .child("Clear"),
                        ),
                );
                for (idx, tr) in self.queue.iter().enumerate() {
                    let active = self.queue_index == Some(idx);
                    let can_up = idx > 0;
                    let can_down = idx + 1 < q_len;
                    q_list = q_list.child(
                        div()
                            .p(px(6.0))
                            .rounded(px(8.0))
                            .bg(if active {
                                theme.accent_tint
                            } else {
                                gpui::transparent_black()
                            })
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.jump_to_queue_index(idx, cx);
                                }),
                            )
                            .child(render_cover(self, &tr.image, 32.0, 6.0, &tr.title, None))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if active {
                                                theme.accent
                                            } else {
                                                theme.text_primary
                                            })
                                            .truncate()
                                            .child(tr.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(theme.text_muted)
                                            .truncate()
                                            .child(tr.artist.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .w(px(20.0))
                                            .h(px(22.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.0))
                                            .text_color(if can_up {
                                                theme.text_secondary
                                            } else {
                                                theme.stroke_strong
                                            })
                                            .when(can_up, |el| {
                                                el.hover(move |s| {
                                                    s.bg(theme.bg_elevated)
                                                        .text_color(theme.text_primary)
                                                })
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.move_queue_track_up(idx, cx);
                                                    }),
                                                )
                                            })
                                            .when(!can_up, |el| {
                                                el.on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                            })
                                            .child("↑"),
                                    )
                                    .child(
                                        div()
                                            .w(px(20.0))
                                            .h(px(22.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.0))
                                            .text_color(if can_down {
                                                theme.text_secondary
                                            } else {
                                                theme.stroke_strong
                                            })
                                            .when(can_down, |el| {
                                                el.hover(move |s| {
                                                    s.bg(theme.bg_elevated)
                                                        .text_color(theme.text_primary)
                                                })
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.move_queue_track_down(idx, cx);
                                                    }),
                                                )
                                            })
                                            .when(!can_down, |el| {
                                                el.on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                            })
                                            .child("↓"),
                                    )
                                    .child(
                                        div()
                                            .w(px(20.0))
                                            .h(px(22.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.0))
                                            .text_color(theme.text_muted)
                                            .hover(move |s| {
                                                s.bg(theme.bg_elevated).text_color(theme.danger)
                                            })
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.remove_queue_track(idx, cx);
                                                }),
                                            )
                                            .child("×"),
                                    ),
                            ),
                    );
                }
            }
            q_list.into_any_element()
        };

        div()
            .w(px(288.0))
            .flex_none()
            .h_full()
            .rounded(px(14.0))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.stroke)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(theme.stroke)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(if is_np {
                                        theme.accent_tint
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_np {
                                        theme.accent
                                    } else {
                                        theme.text_muted
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.right_tab = RightPanelTab::NowPlaying;
                                            cx.notify();
                                        }),
                                    )
                                    .child("Now Playing"),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(if is_q {
                                        theme.accent_tint
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_q {
                                        theme.accent
                                    } else {
                                        theme.text_muted
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.right_tab = RightPanelTab::Queue;
                                            cx.notify();
                                        }),
                                    )
                                    .child(format!("Queue ({})", self.queue.len())),
                            ),
                    )
                    .child(
                        div()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.0))
                            .text_color(theme.text_muted)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.right_panel_open = false;
                                    cx.notify();
                                }),
                            )
                            .child("×"),
                    ),
            )
            .child(body)
    }

    fn render_player_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let dyn_theme = self.dynamic_theme();
        let current = self.current_track().cloned();
        let is_liked = current
            .as_ref()
            .map(|t| self.is_liked(&t.id))
            .unwrap_or(false);

        let play_icon = match self.audio_snap.state {
            PlaybackState::Playing => "⏸",
            PlaybackState::Loading => "…",
            _ => "▶",
        };

        let progress_ratio = if self.audio_snap.duration_ms > 0 {
            (self.audio_snap.position_ms as f32 / self.audio_snap.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let vol_ratio = if self.audio_snap.muted {
            0.0
        } else {
            self.audio_snap.volume
        };

        let entity_seek = cx.entity().clone();
        let seek_slider = waveform_slider(
            "player-seek-slider",
            progress_ratio,
            Rc::clone(&self.waveform_profile),
            self.audio_snap.energy,
            dyn_theme.accent,
            theme.secondary,
            theme.stroke_strong,
            Rc::clone(&self.seek_bounds),
            Rc::clone(&self.seek_dragging),
            move |ratio, _window, cx| {
                entity_seek.update(cx, |this, cx| this.seek_to_ratio(ratio, cx));
            },
        );

        let entity_vol = cx.entity().clone();
        let vol_slider = horizontal_slider(
            "player-volume-slider",
            vol_ratio,
            theme.bg_elevated,
            theme.accent,
            theme.text_primary,
            Rc::clone(&self.volume_bounds),
            Rc::clone(&self.volume_dragging),
            move |ratio, _window, cx| {
                entity_vol.update(cx, |this, cx| this.set_volume_ratio(ratio, cx));
            },
        );

        let left_zone = if let Some(track) = current {
            let track_like = track.clone();
            let track_add = track.clone();
            let artist_id = track.artist_id.clone();
            let artist_name = track.artist.clone();
            div()
                .w(px(290.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.toggle_pulse_view(Some(true), cx);
                            }),
                        )
                        .child(render_cover(self, &track.image, 52.0, 8.0, &track.title, None)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(track.title),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.text_secondary)
                                .truncate()
                                .cursor_pointer()
                                .hover(move |s| s.text_color(theme.text_primary))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_artist(
                                            artist_id.clone(),
                                            artist_name.clone(),
                                            cx,
                                        );
                                    }),
                                )
                                .child(track.artist),
                        ),
                )
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(15.0))
                        .text_color(if is_liked {
                            theme.accent
                        } else {
                            theme.text_muted
                        })
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_hover).text_color(theme.accent))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.toggle_like(track_like.clone(), cx);
                            }),
                        )
                        .child(if is_liked { "♥" } else { "♡" }),
                )
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(16.0))
                        .text_color(theme.text_muted)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.open_add_to_playlist_modal(track_add.clone(), window, cx);
                            }),
                        )
                        .child("+"),
                )
        } else {
            div()
                .w(px(290.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(render_cover(self, "", 52.0, 8.0, "♪", None))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child("Ready to play"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text_muted)
                                .child("Select a track"),
                        ),
                )
        };

        let center_zone = div()
            .flex_1()
            .max_w(px(560.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.0))
                            .text_color(if self.shuffle_enabled {
                                theme.accent
                            } else {
                                theme.text_muted
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.shuffle_enabled = !this.shuffle_enabled;
                                    cx.notify();
                                }),
                            )
                            .child("⇄"),
                    )
                    .child(
                        div()
                            .w(px(32.0))
                            .h(px(32.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
                            .text_color(theme.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.play_prev(cx)),
                            )
                            .child("⏮"),
                    )
                    .child({
                        let pulse_px = 38.0 + self.audio_snap.bass.clamp(0.0, 1.0) * 4.0;
                        div()
                            .w(px(42.0))
                            .h(px(42.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(pulse_px))
                                    .h(px(pulse_px))
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .border_2()
                                    .border_color(if self.audio_snap.bass > 0.25 {
                                        theme.secondary
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .text_color(theme.accent_fg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::BOLD)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.accent_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.toggle_play_pause(cx)),
                                    )
                                    .child(play_icon),
                            )
                    })
                    .child(
                        div()
                            .w(px(32.0))
                            .h(px(32.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
                            .text_color(theme.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.play_next(true, cx)),
                            )
                            .child("⏭"),
                    )
                    .child(
                        div()
                            .w(px(32.0))
                            .h(px(30.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .text_color(if self.repeat_mode != RepeatMode::Off {
                                theme.accent
                            } else {
                                theme.text_muted
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.repeat_mode = this.repeat_mode.next();
                                    cx.notify();
                                }),
                            )
                            .child(self.repeat_mode.label()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(40.0))
                            .flex()
                            .justify_end()
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(format_duration(self.audio_snap.position_ms)),
                    )
                    .child(div().flex_1().child(seek_slider))
                    .child(
                        div()
                            .w(px(40.0))
                            .text_size(px(11.5))
                            .text_color(theme.text_muted)
                            .child(format_duration(self.audio_snap.duration_ms)),
                    ),
            );

        let right_zone = div()
            .w(px(276.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .when(!self.audio_snap.source_label.is_empty(), |el| {
                el.child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded_full()
                        .bg(theme.bg_elevated)
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary)
                        .child(self.audio_snap.source_label.clone()),
                )
            })
            .child(
                div()
                    .px(px(7.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .text_color(if self.audio_snap.muted {
                        theme.danger
                    } else {
                        theme.text_secondary
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.toggle_mute(cx)),
                    )
                    .child(if self.audio_snap.muted { "Mute" } else { "Vol" }),
            )
            .child(div().w(px(90.0)).child(vol_slider))
            .child(
                div()
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded_full()
                    .bg(if self.pulse_view_open {
                        theme.accent_tint
                    } else {
                        theme.bg_elevated
                    })
                    .border_1()
                    .border_color(if self.pulse_view_open {
                        theme.accent
                    } else {
                        theme.stroke
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(if self.pulse_view_open {
                        theme.accent
                    } else {
                        theme.text_secondary
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.toggle_pulse_view(None, cx);
                        }),
                    )
                    .child("⤢"),
            );

        div()
            .h(px(86.0))
            .flex_none()
            .mx(px(10.0))
            .mb(px(8.0))
            .px(px(18.0))
            .rounded(px(16.0))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(if self.audio_snap.state == PlaybackState::Playing {
                dyn_theme.accent_tint
            } else {
                theme.stroke
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(left_zone)
            .child(center_zone)
            .child(right_zone)
    }

    fn render_modal(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let modal = self.modal.as_ref()?;
        let theme = self.theme;

        let card = match modal {
            ModalState::CreatePlaylist { error } => {
                let mut content = div()
                    .w(px(440.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.stroke_strong)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child("Create Playlist"),
                            )
                            .child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(theme.text_muted)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.bg_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.modal = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .child("Name"),
                            )
                            .child(self.playlist_name_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .child("Description"),
                            )
                            .child(self.playlist_desc_input.clone()),
                    );

                if let Some(err) = error {
                    content = content.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(err.clone()),
                    );
                }

                content.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.0))
                        .mt(px(4.0))
                        .child(
                            div()
                                .px(px(14.0))
                                .py(px(8.0))
                                .rounded_full()
                                .bg(theme.bg_elevated)
                                .text_size(px(13.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.bg_hover))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    }),
                                )
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .px(px(18.0))
                                .py(px(8.0))
                                .rounded_full()
                                .bg(theme.accent)
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.accent_fg)
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.accent_hover))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| this.submit_create_playlist(cx)),
                                )
                                .child("Create Playlist"),
                        ),
                )
            }
            ModalState::EditPlaylist { id, error } => {
                let edit_id = id.clone();
                let mut content = div()
                    .w(px(440.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.stroke_strong)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child("Edit Playlist Details"),
                            )
                            .child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(theme.text_muted)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.bg_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.modal = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .child("Name"),
                            )
                            .child(self.playlist_name_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .child("Description"),
                            )
                            .child(self.playlist_desc_input.clone()),
                    );

                if let Some(err) = error {
                    content = content.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(err.clone()),
                    );
                }

                content.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.0))
                        .mt(px(4.0))
                        .child(
                            div()
                                .px(px(14.0))
                                .py(px(8.0))
                                .rounded_full()
                                .bg(theme.bg_elevated)
                                .text_size(px(13.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.bg_hover))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    }),
                                )
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .px(px(18.0))
                                .py(px(8.0))
                                .rounded_full()
                                .bg(theme.accent)
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.accent_fg)
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.accent_hover))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.submit_edit_playlist(edit_id.clone(), cx);
                                    }),
                                )
                                .child("Save Changes"),
                        ),
                )
            }
            ModalState::AddToPlaylist { track, error } => {
                let track_q = track.clone();
                let mut pl_list = div()
                    .id("modal-playlist-scroll")
                    .max_h(px(220.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0));

                for pl in &self.library.playlists {
                    let already = pl.tracks.iter().any(|t| t.id == track.id);
                    let pid = pl.id.clone();
                    let tr_add = track.clone();
                    pl_list = pl_list.child(
                        div()
                            .p(px(8.0))
                            .rounded(px(10.0))
                            .bg(theme.bg_card)
                            .border_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.add_track_to_existing_playlist(
                                        pid.clone(),
                                        tr_add.clone(),
                                        cx,
                                    );
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .truncate()
                                            .child(pl.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme.text_muted)
                                            .child(format!("{} songs", pl.tracks.len())),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded_full()
                                    .bg(if already {
                                        theme.accent_tint
                                    } else {
                                        theme.bg_elevated
                                    })
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if already {
                                        theme.accent
                                    } else {
                                        theme.text_primary
                                    })
                                    .child(if already { "✓ Added" } else { "+ Add" }),
                            ),
                    );
                }

                let mut content = div()
                    .w(px(468.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.stroke_strong)
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(17.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.text_primary)
                                    .child("Add to Playlist"),
                            )
                            .child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(theme.text_muted)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.bg_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.modal = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(10.0))
                            .bg(theme.bg_card)
                            .border_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .min_w_0()
                                    .child(render_cover(
                                        self,
                                        &track.image,
                                        40.0,
                                        6.0,
                                        &track.title,
                                        None,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.text_primary)
                                                    .truncate()
                                                    .child(track.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(theme.text_muted)
                                                    .truncate()
                                                    .child(track.artist.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded_full()
                                    .bg(theme.bg_elevated)
                                    .border_1()
                                    .border_color(theme.stroke)
                                    .text_size(px(11.5))
                                    .text_color(theme.text_primary)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.bg_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.add_to_queue(track_q.clone(), cx);
                                            this.modal = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("Add to Queue"),
                            ),
                    )
                    .child(pl_list)
                    .child(
                        div()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.stroke)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .child("Or create a new playlist"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().flex_1().child(self.inline_playlist_input.clone()))
                                    .child(
                                        div()
                                            .px(px(14.0))
                                            .py(px(9.0))
                                            .rounded_full()
                                            .bg(theme.accent)
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.accent_fg)
                                            .flex_none()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(theme.accent_hover))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.submit_inline_create_and_add(cx);
                                                }),
                                            )
                                            .child("Create & Add"),
                                    ),
                            ),
                    );

                if let Some(err) = error {
                    content = content.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(err.clone()),
                    );
                }
                content
            }
            ModalState::ConfirmDeletePlaylist {
                id,
                name,
                track_count,
            } => {
                let del_id = id.clone();
                let del_name = name.clone();
                div()
                    .w(px(420.0))
                    .p(px(22.0))
                    .rounded(px(16.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.stroke_strong)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(format!("Delete \"{name}\"?")),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(theme.text_secondary)
                            .child(format!(
                                "This removes the playlist and its {} {} from your local library. Your Liked Songs are not affected.",
                                track_count,
                                if *track_count == 1 { "track" } else { "tracks" }
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.accent_fg)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.accent_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.modal = None;
                                            cx.notify();
                                        }),
                                    )
                                    .child("Keep Playlist"),
                            )
                            .child(
                                div()
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded_full()
                                    .bg(theme.bg_elevated)
                                    .border_1()
                                    .border_color(theme.danger)
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.danger)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.danger).text_color(theme.accent_fg))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.confirm_delete_playlist(
                                                del_id.clone(),
                                                del_name.clone(),
                                                cx,
                                            );
                                        }),
                                    )
                                    .child("Delete Playlist"),
                            ),
                    )
            }
            ModalState::Onboarding {
                step,
                selected_genres,
                selected_artists,
            } => {
                let is_step_genres = *step == 0;
                let title = if is_step_genres {
                    "Pick your genres & vibes"
                } else {
                    "Pick your favorite artists"
                };
                let subtitle = if is_step_genres {
                    "Tap what moves you — PulsePlay tunes your Home mixes and shelves around your taste."
                } else {
                    "We build personalized Mixes and Radio Stations from the artists you choose."
                };
                let count_label = if is_step_genres {
                    let n = selected_genres.len();
                    format!("{n} {} selected", if n == 1 { "genre" } else { "genres" })
                } else {
                    let n = selected_artists.len();
                    format!("{n} {} selected", if n == 1 { "artist" } else { "artists" })
                };

                let body = if is_step_genres {
                    let mut grid = div().flex().flex_wrap().gap(px(10.0));
                    for &genre in library_ops::ONBOARDING_GENRES {
                        let active = selected_genres
                            .iter()
                            .any(|g| g.eq_ignore_ascii_case(genre));
                        let genre_owned = genre.to_string();
                        grid = grid.child(
                            div()
                                .px(px(16.0))
                                .py(px(10.0))
                                .rounded_full()
                                .bg(if active {
                                    theme.accent
                                } else {
                                    theme.bg_elevated
                                })
                                .border_1()
                                .border_color(if active { theme.accent } else { theme.stroke })
                                .text_size(px(13.0))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active {
                                    theme.accent_fg
                                } else {
                                    theme.text_primary
                                })
                                .cursor_pointer()
                                .hover(move |s| {
                                    s.bg(if active {
                                        theme.accent_hover
                                    } else {
                                        theme.bg_hover
                                    })
                                })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_onboarding_genre(genre_owned.clone(), cx);
                                    }),
                                )
                                .child(genre),
                        );
                    }
                    grid.into_any_element()
                } else {
                    let mut grid = div()
                        .id("onboarding-artists-scroll")
                        .max_h(px(300.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_wrap()
                        .gap(px(10.0));

                    let feed_artists = self
                        .home_feed
                        .as_ref()
                        .map(|f| f.favorite_artists.as_slice())
                        .unwrap_or(&[]);

                    if !feed_artists.is_empty() {
                        for artist in feed_artists.iter().take(16) {
                            let active = selected_artists
                                .iter()
                                .any(|a| a.eq_ignore_ascii_case(&artist.name));
                            let name_owned = artist.name.clone();
                            grid = grid.child(
                                div()
                                    .w(px(126.0))
                                    .p(px(10.0))
                                    .rounded(px(12.0))
                                    .bg(if active {
                                        theme.accent_tint
                                    } else {
                                        theme.bg_card
                                    })
                                    .border_1()
                                    .border_color(if active {
                                        theme.accent
                                    } else {
                                        theme.stroke
                                    })
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.bg_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.toggle_onboarding_artist(name_owned.clone(), cx);
                                        }),
                                    )
                                    .child(render_cover(
                                        self,
                                        &artist.image,
                                        64.0,
                                        32.0,
                                        &artist.name,
                                        None,
                                    ))
                                    .child(
                                        div()
                                            .w_full()
                                            .text_size(px(12.0))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                theme.accent
                                            } else {
                                                theme.text_primary
                                            })
                                            .truncate()
                                            .child(artist.name.clone()),
                                    ),
                            );
                        }
                    } else {
                        for &name in library_ops::FALLBACK_ONBOARDING_ARTISTS {
                            let active = selected_artists
                                .iter()
                                .any(|a| a.eq_ignore_ascii_case(name));
                            let name_owned = name.to_string();
                            grid = grid.child(
                                div()
                                    .px(px(14.0))
                                    .py(px(9.0))
                                    .rounded_full()
                                    .bg(if active {
                                        theme.accent
                                    } else {
                                        theme.bg_elevated
                                    })
                                    .border_1()
                                    .border_color(if active {
                                        theme.accent
                                    } else {
                                        theme.stroke
                                    })
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if active {
                                        theme.accent_fg
                                    } else {
                                        theme.text_primary
                                    })
                                    .cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(if active {
                                            theme.accent_hover
                                        } else {
                                            theme.bg_hover
                                        })
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.toggle_onboarding_artist(name_owned.clone(), cx);
                                        }),
                                    )
                                    .child(name),
                            );
                        }
                    }
                    grid.into_any_element()
                };

                let mut footer_btns = div().flex().items_center().gap(px(8.0));
                if !is_step_genres {
                    footer_btns = footer_btns.child(
                        div()
                            .px(px(14.0))
                            .py(px(8.0))
                            .rounded_full()
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(theme.stroke)
                            .text_size(px(13.0))
                            .text_color(theme.text_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.set_onboarding_step(0, cx)),
                            )
                            .child("Back"),
                    );
                }

                footer_btns = footer_btns.child(
                    div()
                        .px(px(18.0))
                        .py(px(9.0))
                        .rounded_full()
                        .bg(theme.accent)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.accent_fg)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.accent_hover))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if is_step_genres {
                                    this.set_onboarding_step(1, cx);
                                } else {
                                    this.save_onboarding_taste(cx);
                                }
                            }),
                        )
                        .child(if is_step_genres {
                            "Next: Pick Artists"
                        } else {
                            "Start Listening"
                        }),
                );

                div()
                    .w(px(580.0))
                    .p(px(24.0))
                    .rounded(px(16.0))
                    .bg(theme.bg_panel)
                    .border_1()
                    .border_color(theme.stroke_strong)
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent)
                                            .child("PULSE PLAY · TUNE YOUR VIBE"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(20.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.text_primary)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(theme.text_secondary)
                                            .child(subtitle),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded_full()
                                    .bg(theme.bg_elevated)
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(theme.bg_hover).text_color(theme.text_primary)
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.close_onboarding(true, cx);
                                        }),
                                    )
                                    .child("Skip"),
                            ),
                    )
                    .child(body)
                    .child(
                        div()
                            .pt(px(10.0))
                            .border_t_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(theme.text_muted)
                                    .child(count_label),
                            )
                            .child(footer_btns),
                    )
            }
        };

        Some(
            div()
                .absolute()
                .inset_0()
                .bg(rgba(0x0000009e))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if matches!(this.modal, Some(ModalState::Onboarding { .. })) {
                            this.close_onboarding(true, cx);
                        } else {
                            this.modal = None;
                            cx.notify();
                        }
                    }),
                )
                .child(card),
        )
    }

    fn render_pulse_overlay(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.pulse_view_open {
            return None;
        }
        let theme = self.dynamic_theme();
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let bass = self.audio_snap.bass.clamp(0.0, 1.0);
        let energy = self.audio_snap.energy.clamp(0.0, 1.0);
        let is_playing = self.audio_snap.state == PlaybackState::Playing;
        let current = self.current_track().cloned();
        let is_liked = current
            .as_ref()
            .map(|t| self.is_liked(&t.id))
            .unwrap_or(false);

        let play_icon = match self.audio_snap.state {
            PlaybackState::Playing => "⏸",
            PlaybackState::Loading => "…",
            _ => "▶",
        };

        let progress_ratio = if self.audio_snap.duration_ms > 0 {
            (self.audio_snap.position_ms as f32 / self.audio_snap.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let entity_seek = cx.entity().clone();
        let seek_slider = waveform_slider(
            "pulse-view-seek-slider",
            progress_ratio,
            Rc::clone(&self.waveform_profile),
            energy,
            theme.accent,
            theme.secondary,
            theme.stroke_strong,
            Rc::clone(&self.pulse_seek_bounds),
            Rc::clone(&self.pulse_seek_dragging),
            move |ratio, _window, cx| {
                entity_seek.update(cx, |this, cx| this.seek_to_ratio(ratio, cx));
            },
        );

        let cover_box = {
            let glow_pad = 6.0 + bass * 8.0;
            let cover_inner = if let Some(ref tr) = current {
                render_cover(self, &tr.image, 304.0, 18.0, &tr.title, None)
            } else {
                render_cover(self, "", 304.0, 18.0, "♪", Some(theme.bg_elevated))
            };
            div()
                .w(px(332.0))
                .h(px(332.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .p(px(glow_pad))
                        .rounded(px(24.0))
                        .bg(if is_playing && bass > 0.16 {
                            theme.accent_tint
                        } else {
                            theme.bg_card
                        })
                        .border_2()
                        .border_color(if is_playing && bass > 0.24 {
                            theme.accent
                        } else {
                            theme.stroke_strong
                        })
                        .child(cover_inner),
                )
        };

        let title_text = current
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Nothing playing".to_string());

        let artist_row = if let Some(ref tr) = current {
            let artist_id = tr.artist_id.clone();
            let artist_name = tr.artist.clone();
            div()
                .text_size(px(17.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_secondary)
                .truncate()
                .cursor_pointer()
                .hover(move |s| s.text_color(theme.accent))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.pulse_view_open = false;
                        this.open_artist(artist_id.clone(), artist_name.clone(), cx);
                    }),
                )
                .child(tr.artist.clone())
        } else {
            div()
                .text_size(px(15.0))
                .text_color(theme.text_muted)
                .child("Pick any track or press Play to start listening")
        };

        let meta_line = current.as_ref().and_then(|tr| {
            let mut parts = Vec::new();
            if !tr.album.trim().is_empty() {
                parts.push(tr.album.clone());
            }
            if !self.audio_snap.source_label.is_empty() {
                parts.push(self.audio_snap.source_label.clone());
            }
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" · "))
            }
        });

        let pulse_play_size = 58.0 + bass * 6.0;
        let mut controls = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .w(px(36.0))
                            .h(px(36.0))
                            .rounded_full()
                            .bg(if self.shuffle_enabled {
                                theme.accent_tint
                            } else {
                                theme.bg_elevated
                            })
                            .border_1()
                            .border_color(if self.shuffle_enabled {
                                theme.accent
                            } else {
                                theme.stroke
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
                            .text_color(if self.shuffle_enabled {
                                theme.accent
                            } else {
                                theme.text_secondary
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.toggle_shuffle(cx)),
                            )
                            .child("⇄"),
                    )
                    .child(
                        div()
                            .w(px(42.0))
                            .h(px(42.0))
                            .rounded_full()
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.0))
                            .text_color(theme.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.play_prev(cx)),
                            )
                            .child("⏮"),
                    )
                    .child(
                        div()
                            .w(px(66.0))
                            .h(px(66.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(pulse_play_size))
                                    .h(px(pulse_play_size))
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .border_2()
                                    .border_color(if bass > 0.25 {
                                        theme.secondary
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .text_color(theme.accent_fg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(22.0))
                                    .font_weight(FontWeight::BOLD)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.accent_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| this.toggle_play_pause(cx)),
                                    )
                                    .child(play_icon),
                            ),
                    )
                    .child(
                        div()
                            .w(px(42.0))
                            .h(px(42.0))
                            .rounded_full()
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.0))
                            .text_color(theme.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.play_next(true, cx)),
                            )
                            .child("⏭"),
                    )
                    .child(
                        div()
                            .w(px(36.0))
                            .h(px(36.0))
                            .rounded_full()
                            .bg(if self.repeat_mode != RepeatMode::Off {
                                theme.accent_tint
                            } else {
                                theme.bg_elevated
                            })
                            .border_1()
                            .border_color(if self.repeat_mode != RepeatMode::Off {
                                theme.accent
                            } else {
                                theme.stroke
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.0))
                            .text_color(if self.repeat_mode != RepeatMode::Off {
                                theme.accent
                            } else {
                                theme.text_secondary
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.cycle_repeat(cx)),
                            )
                            .child(self.repeat_mode.label()),
                    ),
            );

        if let Some(track) = current {
            let track_like = track.clone();
            let track_add = track;
            controls = controls.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(38.0))
                            .h(px(38.0))
                            .rounded_full()
                            .bg(if is_liked {
                                theme.accent_tint
                            } else {
                                theme.bg_elevated
                            })
                            .border_1()
                            .border_color(if is_liked {
                                theme.accent
                            } else {
                                theme.stroke
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.0))
                            .text_color(if is_liked {
                                theme.accent
                            } else {
                                theme.text_secondary
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.accent))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_like(track_like.clone(), cx);
                                }),
                            )
                            .child(if is_liked { "♥" } else { "♡" }),
                    )
                    .child(
                        div()
                            .w(px(38.0))
                            .h(px(38.0))
                            .rounded_full()
                            .bg(theme.bg_elevated)
                            .border_1()
                            .border_color(theme.stroke)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(19.0))
                            .text_color(theme.text_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.bg_hover).text_color(theme.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_add_to_playlist_modal(track_add.clone(), window, cx);
                                }),
                            )
                            .child("+"),
                    ),
            );
        }

        let mut info_col = div()
            .flex_1()
            .min_w_0()
            .max_w(px(500.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(32.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.text_primary)
                    .truncate()
                    .child(title_text),
            )
            .child(artist_row);

        if let Some(meta) = meta_line {
            info_col = info_col.child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.text_muted)
                    .truncate()
                    .child(meta),
            );
        }

        info_col = info_col
            .child(
                div()
                    .w_full()
                    .h(px(96.0))
                    .mt(px(4.0))
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(14.0))
                    .bg(theme.bg_card)
                    .border_1()
                    .border_color(theme.stroke)
                    .child(render_pulse_visualizer(
                        theme,
                        self.audio_snap.bands,
                        energy,
                        bass,
                        elapsed,
                        is_playing,
                    )),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .w(px(44.0))
                            .flex()
                            .justify_end()
                            .text_size(px(12.0))
                            .text_color(theme.text_secondary)
                            .child(format_duration(self.audio_snap.position_ms)),
                    )
                    .child(div().flex_1().child(seek_slider))
                    .child(
                        div()
                            .w(px(44.0))
                            .text_size(px(12.0))
                            .text_color(theme.text_secondary)
                            .child(format_duration(self.audio_snap.duration_ms)),
                    ),
            )
            .child(controls);

        let mut overlay = div()
            .absolute()
            .inset_0()
            .bg(theme.bg_outer)
            .flex()
            .flex_col()
            .justify_between()
            .p(px(28.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        if let Some(backdrop) = render_live_backdrop(theme, elapsed, energy, bass) {
            overlay = overlay.child(backdrop);
        }
        overlay = overlay.child(render_pulse_ambient_glow(theme, elapsed, energy, bass));

        overlay = overlay
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded_full()
                                    .bg(theme.accent_tint)
                                    .border_1()
                                    .border_color(theme.accent)
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(
                                        div()
                                            .w(px(8.0 + bass * 3.0))
                                            .h(px(8.0 + bass * 3.0))
                                            .rounded_full()
                                            .bg(theme.accent),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme.accent)
                                            .child("LIVE PULSE VIEW"),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(theme.bg_card)
                                    .border_1()
                                    .border_color(theme.stroke)
                                    .text_size(px(11.5))
                                    .text_color(theme.text_secondary)
                                    .child(theme.name),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(theme.bg_card)
                                    .border_1()
                                    .border_color(theme.stroke)
                                    .text_size(px(11.0))
                                    .text_color(theme.text_muted)
                                    .child("Esc to close"),
                            )
                            .child(
                                div()
                                    .w(px(36.0))
                                    .h(px(36.0))
                                    .rounded_full()
                                    .bg(theme.bg_elevated)
                                    .border_1()
                                    .border_color(theme.stroke_strong)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(18.0))
                                    .text_color(theme.text_primary)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.bg_hover))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.toggle_pulse_view(Some(false), cx);
                                        }),
                                    )
                                    .child("×"),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(920.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(52.0))
                            .child(cover_box)
                            .child(info_col),
                    ),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.5))
                    .text_color(theme.text_muted)
                    .child("Space: Play/Pause · N/P: Track · ←/→: Seek · L: Like · F or Esc: Close"),
            );

        Some(overlay)
    }
}

impl Drop for PulsePlayApp {
    fn drop(&mut self) {
        self.engine.stop();
    }
}

impl Focusable for PulsePlayApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PulsePlayApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let main_stage = div()
            .id("main-stage-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .rounded(px(14.0))
            .bg(theme.bg_panel)
            .border_1()
            .border_color(theme.stroke)
            .overflow_y_scroll()
            .child(render_main_view(self, cx));

        let mut workspace = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .px(px(10.0))
            .pb(px(8.0))
            .flex()
            .gap(px(10.0))
            .child(self.render_sidebar(cx))
            .child(main_stage);

        if self.right_panel_open {
            workspace = workspace.child(self.render_right_panel(cx));
        }

        let mut root = div()
            .relative()
            .size_full()
            .bg(theme.bg_outer)
            .text_color(theme.text_primary)
            .flex()
            .flex_col()
            .key_context("PulsePlayShell")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_action_toggle_play))
            .on_action(cx.listener(Self::on_action_next_track))
            .on_action(cx.listener(Self::on_action_prev_track))
            .on_action(cx.listener(Self::on_action_seek_forward))
            .on_action(cx.listener(Self::on_action_seek_backward))
            .on_action(cx.listener(Self::on_action_volume_up))
            .on_action(cx.listener(Self::on_action_volume_down))
            .on_action(cx.listener(Self::on_action_toggle_mute))
            .on_action(cx.listener(Self::on_action_toggle_shuffle))
            .on_action(cx.listener(Self::on_action_cycle_repeat))
            .on_action(cx.listener(Self::on_action_toggle_queue_panel))
            .on_action(cx.listener(Self::on_action_toggle_like_current))
            .on_action(cx.listener(Self::on_action_toggle_pulse_view))
            .on_action(cx.listener(Self::on_action_focus_search))
            .on_action(cx.listener(Self::on_action_close_modal));

        if let Some(backdrop) = render_live_backdrop(
            theme,
            self.started_at.elapsed().as_secs_f32(),
            self.audio_snap.energy,
            self.audio_snap.bass,
        ) {
            root = root.child(backdrop);
        }

        root = root
            .child(self.render_topbar(cx))
            .child(workspace)
            .child(self.render_player_bar(cx));

        if let Some(pulse_overlay) = self.render_pulse_overlay(cx) {
            root = root.child(pulse_overlay);
        }

        if let Some(modal) = self.render_modal(cx) {
            root = root.child(modal);
        }

        if let Some(toast) = &self.toast {
            root = root.child(
                div()
                    .absolute()
                    .right(px(18.0))
                    .bottom(px(98.0))
                    .max_w(px(380.0))
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .bg(theme.bg_elevated)
                    .border_1()
                    .border_color(if toast.is_error {
                        theme.danger
                    } else {
                        theme.accent
                    })
                    .text_size(px(12.5))
                    .text_color(theme.text_primary)
                    .child(toast.text.clone()),
            );
        }

        root
    }
}

pub fn launch_gpui_desktop(
    state: Arc<AppState>,
    rt: Arc<Runtime>,
    media_rx: Receiver<MediaCommand>,
) {
    let media_rx = std::cell::RefCell::new(Some(media_rx));
    Application::new().run(move |cx: &mut App| {
        bind_text_input_keys(cx);
        let shell_only = Some("PulsePlayShell && !PulseTextInput");
        cx.bind_keys([
            KeyBinding::new("space", TogglePlayPause, shell_only),
            KeyBinding::new("n", NextTrack, shell_only),
            KeyBinding::new("p", PrevTrack, shell_only),
            KeyBinding::new("right", SeekForward, shell_only),
            KeyBinding::new("left", SeekBackward, shell_only),
            KeyBinding::new("up", VolumeUp, shell_only),
            KeyBinding::new("down", VolumeDown, shell_only),
            KeyBinding::new("m", ToggleMute, shell_only),
            KeyBinding::new("s", ToggleShuffle, shell_only),
            KeyBinding::new("r", CycleRepeat, shell_only),
            KeyBinding::new("q", ToggleQueuePanel, shell_only),
            KeyBinding::new("l", ToggleLikeCurrent, shell_only),
            KeyBinding::new("f", TogglePulseView, shell_only),
            KeyBinding::new("/", FocusSearch, shell_only),
            KeyBinding::new("ctrl-k", FocusSearch, Some("PulsePlayShell")),
            KeyBinding::new("cmd-k", FocusSearch, Some("PulsePlayShell")),
            KeyBinding::new("escape", CloseModal, Some("PulsePlayShell")),
            KeyBinding::new("ctrl-q", QuitApp, None),
            KeyBinding::new("cmd-q", QuitApp, None),
        ]);
        cx.on_action(|_: &QuitApp, cx| cx.quit());
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        let state_win = Arc::clone(&state);
        let rt_win = Arc::clone(&rt);
        let rx_for_win = media_rx
            .borrow_mut()
            .take()
            .unwrap_or_else(|| mpsc::channel().1);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("PulsePlay".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| PulsePlayApp::new(state_win, rt_win, rx_for_win, cx)),
        );

        if let Ok(win) = window {
            let _ = win.update(cx, |view, window, cx| {
                window.focus(&view.focus_handle(cx));
                cx.activate(true);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_primary_artist_name_splits_collaborations() {
        assert_eq!(primary_artist_name("Amr Diab, Irene Papadopoulou"), "Amr Diab");
        assert_eq!(primary_artist_name("  Daft Punk  "), "Daft Punk");
        assert_eq!(primary_artist_name("  "), "");
    }

    #[test]
    fn test_artist_cache_key_prefers_id_else_lowercase_primary_name() {
        assert_eq!(
            artist_cache_key("27", "Daft Punk, Pharrell"),
            Some(("id:27".to_string(), "Daft Punk".to_string()))
        );
        assert_eq!(
            artist_cache_key("", "Fairuz, Rahbani"),
            Some(("name:fairuz".to_string(), "Fairuz".to_string()))
        );
        assert_eq!(artist_cache_key("", "   "), None);
    }

    #[test]
    fn test_sidebar_suggestion_limit_scales_down_as_playlists_grow() {
        assert_eq!(sidebar_suggestion_limit(0), 5);
        assert_eq!(sidebar_suggestion_limit(1), 5);
        assert_eq!(sidebar_suggestion_limit(3), 3);
        assert_eq!(sidebar_suggestion_limit(5), 1);
        assert_eq!(sidebar_suggestion_limit(6), 0);
        assert_eq!(sidebar_suggestion_limit(12), 0);
    }

    #[test]
    fn test_build_sidebar_suggestion_pool_dedups_and_skips_owned_playlists() {
        use crate::models::{Artist, MixCard, Playlist, StationCard};

        let mut library = Library::default();
        library.playlists.push(Playlist {
            id: "pl-1".to_string(),
            name: "Daft Punk Mix".to_string(),
            ..Playlist::default()
        });

        let home = HomeFeed {
            top_mixes: vec![
                MixCard {
                    id: "m1".to_string(),
                    artist_id: "27".to_string(),
                    artist_name: "Daft Punk".to_string(),
                    title: "Daft Punk Mix".to_string(),
                    subtitle: "Mix".to_string(),
                    image: String::new(),
                    accent_color: String::new(),
                    region: "global".to_string(),
                },
                MixCard {
                    id: "m2".to_string(),
                    artist_id: "42".to_string(),
                    artist_name: "Fairuz".to_string(),
                    title: "Fairuz Mix".to_string(),
                    subtitle: "Mix".to_string(),
                    image: String::new(),
                    accent_color: String::new(),
                    region: "arab".to_string(),
                },
            ],
            favorite_artists: vec![
                Artist {
                    id: "42".to_string(),
                    name: "Fairuz".to_string(),
                    image: String::new(),
                    fans: 1000,
                    album_count: 10,
                },
                Artist {
                    id: "99".to_string(),
                    name: "Amr Diab".to_string(),
                    image: String::new(),
                    fans: 2000,
                    album_count: 20,
                },
            ],
            stations: vec![StationCard {
                id: "s1".to_string(),
                artist_id: "77".to_string(),
                artist_name: "The Weeknd".to_string(),
                title: "The Weeknd Radio".to_string(),
                subtitle: "Radio".to_string(),
                center_image: String::new(),
                left_image: String::new(),
                right_image: String::new(),
                bg_color: String::new(),
                region: "global".to_string(),
            }],
            ..HomeFeed::default()
        };

        let items = build_sidebar_suggestion_pool(&library, &home, 5);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].kind, SidebarSuggestionKind::Artist);
        assert_eq!(items[0].artist_name, "Fairuz");
        assert_eq!(items[1].kind, SidebarSuggestionKind::Radio);
        assert_eq!(items[1].title, "The Weeknd Radio");
        assert_eq!(items[2].kind, SidebarSuggestionKind::Artist);
        assert_eq!(items[2].artist_name, "Amr Diab");
        assert!(build_sidebar_suggestion_pool(&library, &home, 0).is_empty());
    }
}
