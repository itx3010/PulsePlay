use crate::audio::{normalize_stream_content_type, AudioResolver, ResolveInput, StreamEntry};
use crate::audio_cache::{AudioCacheManager, DEFAULT_AUDIO_CACHE_MAX_BYTES};
use crate::backup::{apply_backup_bundle, build_backup_bundle, BackupBundle, ImportMode};
use crate::catalog::CatalogClient;
use crate::discord_rpc::{
    is_valid_discord_client_id, validate_presence_update, DiscordRpcManager, PresenceUpdate,
};
use crate::downloads::DownloadManager;
use crate::lan_sync::LanSyncManager;
use crate::lyrics::LyricsClient;
use crate::sponsorblock::SponsorBlockClient;
use crate::models::{
    is_valid_eq_preset, sanitize_eq_bands, History, Library, Playlist, RecentTrack, Session,
    Settings, TopResult, Track, EQ_BAND_COUNT, MAX_CROSSFADE_SEC,
};
use crate::spotify::{
    import_bulk_track_urls, import_public_spotify_url, import_spotify_export_file, iso_now,
    SpotifyClient,
};
use crate::stats::{
    build_listening_event, clear_stats_in_store, compute_stats_summary, now_epoch_ms,
    record_event_in_store, ListeningStatsStore, StatsRange, STATS_FILE_NAME,
};
use crate::store::JsonStore;
use crate::updater::{UpdateManager, APP_VERSION};

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::Mutex;
use tokio_util::io::ReaderStream;
use url::Url;

const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;

const ALLOWED_COVER_HOSTS: &[&str] = &[
    "cdn-images.dzcdn.net",
    "e-cdns-images.dzcdn.net",
    "i.scdn.co",
    "image-cdn-fa.spotifycdn.com",
    "image-cdn-ak.spotifycdn.com",
    "i.ytimg.com",
];

const EMBED_INDEX_HTML: &[u8] = include_bytes!("../web/index.html");
const EMBED_STYLES_CSS: &[u8] = include_bytes!("../web/styles.css");
const EMBED_APP_JS: &[u8] = include_bytes!("../web/app.js");
const EMBED_PULSE_ENGINE_JS: &[u8] = include_bytes!("../web/pulse-engine.js");
const EMBED_FAVICON_PNG: &[u8] = include_bytes!("../web/favicon.png");
const EMBED_FAVICON_ICO: &[u8] = include_bytes!("../web/favicon.ico");
const EMBED_FAVICON_SVG: &[u8] = include_bytes!("../web/favicon.svg");

pub struct AppState {
    pub http: Client,
    pub stream_http: Client,
    pub cover_http: Client,
    pub store: Arc<JsonStore>,
    pub spotify: Arc<SpotifyClient>,
    pub catalog: Arc<CatalogClient>,
    pub lyrics: Arc<LyricsClient>,
    pub sponsorblock: Arc<SponsorBlockClient>,
    pub downloads: Arc<DownloadManager>,
    pub audio_cache: Arc<AudioCacheManager>,
    pub lan_sync: Arc<LanSyncManager>,
    pub discord_rpc: Arc<DiscordRpcManager>,
    pub updater: Arc<UpdateManager>,
    pub audio: Arc<AudioResolver>,
    pub web_dir: PathBuf,
    pub canon_web_dir: Option<PathBuf>,
    pub redirect_uri: String,
    pub store_lock: Mutex<()>,
    pub library_revision: AtomicU64,
    pub minimize_to_tray: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(root_dir: &Path, port: u16) -> Result<Arc<Self>, String> {
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(12)
            .build()
            .map_err(|e| format!("Failed creating HTTP client: {e}"))?;

        // Dedicated streaming client: connect timeout only, no total body timeout so long songs never cut off.
        let stream_http = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(8)
            .build()
            .map_err(|e| format!("Failed creating stream HTTP client: {e}"))?;

        // Validate every redirect hop BEFORE reqwest connects to it (prevents SSRF redirect bypass).
        let cover_policy = reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 3 {
                attempt.stop()
            } else if is_allowed_cover_url(attempt.url().as_str()).is_some() {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        let cover_http = Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(cover_policy)
            .build()
            .map_err(|e| format!("Failed creating cover HTTP client: {e}"))?;

        let data_dir = root_dir.join("data");
        let web_dir = root_dir.join("web");
        let canon_web_dir = std::fs::canonicalize(&web_dir).ok();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");

        let store = Arc::new(JsonStore::new(data_dir.clone()));
        let spotify = Arc::new(SpotifyClient::new(
            http.clone(),
            Arc::clone(&store),
            redirect_uri.clone(),
        ));
        let catalog = Arc::new(CatalogClient::new(http.clone()));
        let lyrics = Arc::new(LyricsClient::new(http.clone(), Some(Arc::clone(&store))));
        let sponsorblock = Arc::new(SponsorBlockClient::new(Some(Arc::clone(&store))));
        let downloads = Arc::new(DownloadManager::new(&data_dir, Arc::clone(&store)));
        let audio_cache = Arc::new(AudioCacheManager::new(
            &data_dir,
            Arc::clone(&store),
            DEFAULT_AUDIO_CACHE_MAX_BYTES,
        ));
        let lan_sync = Arc::new(LanSyncManager::new());
        let updater = Arc::new(UpdateManager::new(&data_dir)?);
        let audio = Arc::new(AudioResolver::new(http.clone(), Some(Arc::clone(&store))));

        let initial_settings: Settings = store.read("settings.json");
        let discord_rpc = Arc::new(DiscordRpcManager::new(
            initial_settings.discord_rpc_enabled,
            initial_settings.discord_client_id.clone(),
        ));
        if !initial_settings.local_music_dir.trim().is_empty() {
            audio.index_local_folder(&initial_settings.local_music_dir);
        }

        Ok(Arc::new(Self {
            http,
            stream_http,
            cover_http,
            store,
            spotify,
            catalog,
            lyrics,
            sponsorblock,
            downloads,
            audio_cache,
            lan_sync,
            discord_rpc,
            updater,
            audio,
            web_dir,
            canon_web_dir,
            redirect_uri,
            store_lock: Mutex::new(()),
            library_revision: AtomicU64::new(0),
            minimize_to_tray: Arc::new(AtomicBool::new(initial_settings.minimize_to_tray)),
        }))
    }
}

fn is_localhost_origin(origin: &str) -> bool {
    let Ok(u) = Url::parse(origin) else {
        return false;
    };
    matches!(u.scheme(), "http" | "https")
        && matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

async fn csrf_guard(req: Request, next: Next) -> Response {
    if req.method() == Method::POST && req.uri().path().starts_with("/api/") {
        if let Some(origin) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
        {
            if !is_localhost_origin(origin) {
                return json_err(StatusCode::FORBIDDEN, "Cross-origin POST rejected.");
            }
        }
        if let Some(sec_site) = req
            .headers()
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
        {
            if sec_site.eq_ignore_ascii_case("cross-site") {
                return json_err(StatusCode::FORBIDDEN, "Cross-site POST rejected.");
            }
        }
    }
    next.run(req).await
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(handle_health))
        .route("/api/state", get(handle_state))
        .route("/api/settings", post(handle_settings))
        .route("/api/spotify/auth-url", post(handle_spotify_auth_url))
        .route("/callback", get(handle_callback))
        .route("/api/spotify/sync", post(handle_spotify_sync))
        .route("/api/spotify/disconnect", post(handle_spotify_disconnect))
        .route("/api/import/url", post(handle_import_url))
        .route("/api/import/tracks", post(handle_import_tracks))
        .route("/api/import/file", post(handle_import_file))
        .route("/api/playlist/create", post(handle_playlist_create))
        .route("/api/playlist/add-track", post(handle_playlist_add_track))
        .route("/api/playlist/remove-track", post(handle_playlist_remove_track))
        .route("/api/playlist/delete", post(handle_playlist_delete))
        .route("/api/discover", get(handle_home_feed))
        .route("/api/home-feed", get(handle_home_feed))
        .route("/api/cover-proxy", get(handle_cover_proxy))
        .route("/api/radio", get(handle_radio))
        .route("/api/autoplay", post(handle_autoplay))
        .route("/api/history/record", post(handle_history_record))
        .route("/api/stats", get(handle_stats_get))
        .route("/api/stats/record", post(handle_stats_record))
        .route("/api/stats/clear", post(handle_stats_clear))
        .route("/api/artist", get(handle_artist))
        .route("/api/album", get(handle_album))
        .route("/api/liked/toggle", post(handle_liked_toggle))
        .route("/api/search", get(handle_search))
        .route("/api/lyrics", get(handle_lyrics))
        .route("/api/sponsorblock", get(handle_sponsorblock))
        .route("/api/downloads", get(handle_downloads_list))
        .route("/api/downloads/pin", post(handle_downloads_pin))
        .route("/api/downloads/pin-playlist", post(handle_downloads_pin_playlist))
        .route("/api/downloads/remove", post(handle_downloads_remove))
        .route("/api/downloads/clear", post(handle_downloads_clear))
        .route("/api/backup/export", get(handle_backup_export))
        .route("/api/backup/import", post(handle_backup_import))
        .route("/api/lan-sync/status", get(handle_lan_sync_status))
        .route("/api/lan-sync/start", post(handle_lan_sync_start))
        .route("/api/lan-sync/stop", post(handle_lan_sync_stop))
        .route("/api/presence", post(handle_presence))
        .route("/api/update/status", get(handle_update_status))
        .route("/api/update/check", post(handle_update_check))
        .route("/api/update/download", post(handle_update_download))
        .route("/api/update/apply", post(handle_update_apply))
        .route("/api/resolve", post(handle_resolve))
        .route("/api/prefetch", post(handle_prefetch))
        .route("/api/stream/{id}", get(handle_stream))
        .fallback(get(handle_static))
        .layer(middleware::from_fn(csrf_guard))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}

fn json_ok(val: Value) -> Response {
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(val),
    )
        .into_response()
}

fn json_err(status: StatusCode, msg: impl Into<String>) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "ok": false, "error": msg.into() })),
    )
        .into_response()
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn merge_imported_playlists(library: &mut Library, incoming: Vec<Playlist>) {
    for pl in incoming {
        if let Some(existing) = library.playlists.iter_mut().find(|p| p.id == pl.id) {
            *existing = pl;
        } else {
            library.playlists.insert(0, pl);
        }
    }
    library.last_synced_at = Some(iso_now());
}

async fn handle_health(State(state): State<Arc<AppState>>) -> Response {
    let yt = state.audio.check_yt_dlp().await;
    let (cache_count, cache_bytes) = state.audio_cache.stats();
    json_ok(json!({
        "ok": true,
        "appVersion": APP_VERSION,
        "redirectUri": state.redirect_uri,
        "ytDlp": yt,
        "localTrackCount": state.audio.local_track_count(),
        "audioCacheCount": cache_count,
        "audioCacheBytes": cache_bytes,
    }))
}

async fn handle_state(State(state): State<Arc<AppState>>) -> Response {
    let settings: Settings = state.store.read("settings.json");
    let library: Library = state.store.read("library.json");
    let session: Session = state.store.read("session.json");
    let yt = state.audio.cached_yt_dlp_status();
    let (offline_ids, offline_bytes) = state.downloads.offline_ids_and_bytes();
    let offline_count = offline_ids.len();
    json_ok(json!({
        "appVersion": APP_VERSION,
        "settings": settings,
        "library": library,
        "connected": !session.access_token.is_empty(),
        "redirectUri": state.redirect_uri,
        "ytDlp": yt,
        "localTrackCount": state.audio.local_track_count(),
        "offlineIds": offline_ids,
        "offlineCount": offline_count,
        "offlineBytes": offline_bytes,
    }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SettingsPatch {
    spotify_client_id: Option<String>,
    local_music_dir: Option<String>,
    theme: Option<String>,
    custom_css: Option<String>,
    volume: Option<f64>,
    onboarding_complete: Option<bool>,
    favorite_genres: Option<Vec<String>>,
    favorite_artists: Option<Vec<String>>,
    minimize_to_tray: Option<bool>,
    eq_enabled: Option<bool>,
    eq_preset: Option<String>,
    eq_bands: Option<Vec<f64>>,
    crossfade_sec: Option<u8>,
    discord_rpc_enabled: Option<bool>,
    discord_client_id: Option<String>,
    autoplay_enabled: Option<bool>,
    sponsorblock_enabled: Option<bool>,
    loudness_norm_enabled: Option<bool>,
}

fn apply_settings_patch(next: &mut Settings, body: SettingsPatch) -> Result<(), String> {
    if let Some(ref preset) = body.eq_preset {
        if !is_valid_eq_preset(preset) {
            return Err("Invalid EQ preset.".to_string());
        }
    }
    if let Some(ref bands) = body.eq_bands {
        if bands.len() != EQ_BAND_COUNT || bands.iter().any(|v| !v.is_finite()) {
            return Err("EQ bands must contain 10 finite dB values.".to_string());
        }
    }
    if let Some(sec) = body.crossfade_sec {
        if sec > MAX_CROSSFADE_SEC {
            return Err("Crossfade must be between 0 and 12 seconds.".to_string());
        }
    }
    if let Some(ref cid) = body.discord_client_id {
        if !is_valid_discord_client_id(cid) {
            return Err("Discord Client ID must be empty or 17 to 22 digits.".to_string());
        }
    }

    if let Some(v) = body.spotify_client_id {
        next.spotify_client_id = v.trim().to_string();
    }
    if let Some(v) = body.local_music_dir {
        next.local_music_dir = v.trim().to_string();
    }
    if let Some(v) = body.theme {
        next.theme = v.trim().to_string();
    }
    if let Some(v) = body.custom_css {
        next.custom_css = v;
    }
    if let Some(v) = body.volume {
        next.volume = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.85
        };
    }
    if let Some(v) = body.onboarding_complete {
        next.onboarding_complete = v;
    }
    if let Some(list) = body.favorite_genres {
        next.favorite_genres = list
            .into_iter()
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty())
            .take(16)
            .collect();
    }
    if let Some(list) = body.favorite_artists {
        next.favorite_artists = list
            .into_iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .take(24)
            .collect();
    }
    if let Some(v) = body.minimize_to_tray {
        next.minimize_to_tray = v;
    }
    if let Some(v) = body.eq_enabled {
        next.eq_enabled = v;
    }
    if let Some(v) = body.eq_preset {
        next.eq_preset = v.trim().to_ascii_lowercase();
    }
    if let Some(bands) = body.eq_bands {
        next.eq_bands = sanitize_eq_bands(&bands);
    }
    if let Some(sec) = body.crossfade_sec {
        next.crossfade_sec = sec;
    }
    if let Some(v) = body.discord_rpc_enabled {
        next.discord_rpc_enabled = v;
    }
    if let Some(v) = body.discord_client_id {
        next.discord_client_id = v.trim().to_string();
    }
    if let Some(v) = body.autoplay_enabled {
        next.autoplay_enabled = v;
    }
    if let Some(v) = body.sponsorblock_enabled {
        next.sponsorblock_enabled = v;
    }
    if let Some(v) = body.loudness_norm_enabled {
        next.loudness_norm_enabled = v;
    }
    Ok(())
}

async fn handle_settings(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SettingsPatch>,
) -> Response {
    let dir_changed = body.local_music_dir.is_some();
    let minimize_update = body.minimize_to_tray;
    let discord_changed = body.discord_rpc_enabled.is_some() || body.discord_client_id.is_some();
    let next = {
        let _guard = state.store_lock.lock().await;
        let mut next: Settings = match state.store.read_strict("settings.json") {
            Ok(s) => s,
            Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
        };

        if let Err(msg) = apply_settings_patch(&mut next, body) {
            return json_err(StatusCode::BAD_REQUEST, msg);
        }
        if let Some(v) = minimize_update {
            state.minimize_to_tray.store(v, Ordering::Relaxed);
        }
        if discord_changed {
            state
                .discord_rpc
                .configure(next.discord_rpc_enabled, next.discord_client_id.clone());
        }

        if let Err(e) = state.store.write("settings.json", &next) {
            return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
        }
        next
    };

    let local_track_count = if dir_changed {
        let audio = Arc::clone(&state.audio);
        let dir = next.local_music_dir.clone();
        tokio::task::spawn_blocking(move || audio.index_local_folder(&dir))
            .await
            .unwrap_or_else(|_| state.audio.local_track_count())
    } else {
        state.audio.local_track_count()
    };

    json_ok(json!({
        "ok": true,
        "settings": next,
        "localTrackCount": local_track_count,
    }))
}

async fn handle_backup_export(State(state): State<Arc<AppState>>) -> Response {
    let _guard = state.store_lock.lock().await;
    let library: Library = state.store.read("library.json");
    let settings: Settings = state.store.read("settings.json");
    let history: History = state.store.read("history.json");
    let bundle = build_backup_bundle(&library, &settings, &history);
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(bundle),
    )
        .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupImportBody {
    #[serde(default)]
    mode: ImportMode,
    backup: BackupBundle,
}

async fn handle_backup_import(
    State(state): State<Arc<AppState>>,
    Json(body): Json<BackupImportBody>,
) -> Response {
    let _guard = state.store_lock.lock().await;
    let mut library: Library = match state.store.read_strict("library.json") {
        Ok(v) => v,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let mut settings: Settings = match state.store.read_strict("settings.json") {
        Ok(v) => v,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let mut history: History = match state.store.read_strict("history.json") {
        Ok(v) => v,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };

    let summary = match apply_backup_bundle(
        body.backup,
        body.mode,
        &mut library,
        &mut settings,
        &mut history,
    ) {
        Ok(s) => s,
        Err(e) => return json_err(StatusCode::BAD_REQUEST, e),
    };

    if let Err(e) = state.store.write("library.json", &library) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    if let Err(e) = state.store.write("settings.json", &settings) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    if let Err(e) = state.store.write("history.json", &history) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    state.library_revision.fetch_add(1, Ordering::Relaxed);

    json_ok(json!({
        "ok": true,
        "summary": summary,
        "library": library,
        "settings": settings,
    }))
}

async fn handle_lan_sync_status(State(state): State<Arc<AppState>>) -> Response {
    let status = state.lan_sync.status().await;
    json_ok(json!({ "ok": true, "lanSync": status }))
}

async fn handle_lan_sync_start(State(state): State<Arc<AppState>>) -> Response {
    match state.lan_sync.start(Arc::clone(&state)).await {
        Ok(status) => json_ok(json!({ "ok": true, "lanSync": status })),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_lan_sync_stop(State(state): State<Arc<AppState>>) -> Response {
    state.lan_sync.stop().await;
    json_ok(json!({ "ok": true, "lanSync": crate::lan_sync::LanSyncStatus::default() }))
}

async fn handle_presence(
    State(state): State<Arc<AppState>>,
    Json(body): Json<PresenceUpdate>,
) -> Response {
    if let Err(msg) = validate_presence_update(&body) {
        return json_err(StatusCode::BAD_REQUEST, msg);
    }
    if body.playing && !body.title.trim().is_empty() {
        state.discord_rpc.update(body);
    } else {
        state.discord_rpc.clear();
    }
    json_ok(json!({ "ok": true }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AuthUrlBody {
    client_id: Option<String>,
}

async fn handle_spotify_auth_url(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AuthUrlBody>,
) -> Response {
    let client_id = {
        let _guard = state.store_lock.lock().await;
        let mut settings: Settings = match state.store.read_strict("settings.json") {
            Ok(s) => s,
            Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
        };
        let requested = body
            .client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let cid = requested
            .unwrap_or(settings.spotify_client_id.trim())
            .to_string();
        if !cid.is_empty() && cid != settings.spotify_client_id {
            settings.spotify_client_id = cid.clone();
            if let Err(e) = state.store.write("settings.json", &settings) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
        }
        cid
    };

    match state.spotify.create_auth_url(&client_id) {
        Ok(auth_url) => json_ok(json!({
            "ok": true,
            "authUrl": auth_url,
            "redirectUri": state.redirect_uri,
        })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_callback(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(err_param) = params.get("error") {
        let safe_err = html_escape(err_param);
        let html = format!(
            "<!doctype html><body style=\"background:#0d1015;color:#f3f4f6;font-family:system-ui;padding:32px\"><h2>Spotify connection canceled</h2><p>{safe_err}</p><p><a href=\"/\" style=\"color:#1ed760\">Return to PulsePlay</a></p></body>"
        );
        return (
            StatusCode::BAD_REQUEST,
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            )],
            html,
        )
            .into_response();
    }

    let code = params.get("code").map(String::as_str).unwrap_or("");
    let st = params.get("state").map(String::as_str).unwrap_or("");
    if let Err(e) = state.spotify.exchange_code(code, st).await {
        return json_err(StatusCode::BAD_REQUEST, e);
    }

    let settings: Settings = state.store.read("settings.json");
    match state.spotify.sync_account(&settings.spotify_client_id).await {
        Ok(mut synced) => {
            let _guard = state.store_lock.lock().await;
            let existing: Library = match state.store.read_strict("library.json") {
                Ok(lib) => lib,
                Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
            };
            let manual: Vec<Playlist> = existing
                .playlists
                .into_iter()
                .filter(|p| p.origin != "spotify-oauth")
                .collect();
            synced.playlists.extend(manual);
            if let Err(e) = state.store.write("library.json", &synced) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
            state.library_revision.fetch_add(1, Ordering::Relaxed);
            Redirect::to("/?connected=1").into_response()
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_spotify_sync(State(state): State<Arc<AppState>>) -> Response {
    let settings: Settings = state.store.read("settings.json");
    match state.spotify.sync_account(&settings.spotify_client_id).await {
        Ok(mut synced) => {
            let _guard = state.store_lock.lock().await;
            let existing: Library = match state.store.read_strict("library.json") {
                Ok(lib) => lib,
                Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
            };
            let manual: Vec<Playlist> = existing
                .playlists
                .into_iter()
                .filter(|p| p.origin != "spotify-oauth")
                .collect();
            synced.playlists.extend(manual);
            if let Err(e) = state.store.write("library.json", &synced) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
            json_ok(json!({ "ok": true, "library": synced }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_spotify_disconnect(State(state): State<Arc<AppState>>) -> Response {
    let _guard = state.store_lock.lock().await;
    if let Err(e) = state.store.write("session.json", &Session::default()) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    json_ok(json!({ "ok": true }))
}

#[derive(Deserialize, Default)]
struct ImportUrlBody {
    #[serde(default)]
    url: String,
}

async fn handle_import_url(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ImportUrlBody>,
) -> Response {
    match import_public_spotify_url(&state.http, &body.url).await {
        Ok(playlist) => {
            let _guard = state.store_lock.lock().await;
            let mut library: Library = match state.store.read_strict("library.json") {
                Ok(lib) => lib,
                Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
            };
            merge_imported_playlists(&mut library, vec![playlist.clone()]);
            if let Err(e) = state.store.write("library.json", &library) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
            json_ok(json!({ "ok": true, "playlist": playlist, "library": library }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
struct ImportTracksBody {
    #[serde(default)]
    urls: Vec<String>,
}

async fn handle_import_tracks(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ImportTracksBody>,
) -> Response {
    match import_bulk_track_urls(&state.http, &body.urls).await {
        Ok(tracks) => {
            let _guard = state.store_lock.lock().await;
            let mut library: Library = match state.store.read_strict("library.json") {
                Ok(lib) => lib,
                Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
            };
            let existing_ids: HashSet<String> =
                library.liked_tracks.iter().map(|t| t.id.clone()).collect();
            let imported_count = tracks.len();
            let mut added: Vec<Track> = tracks
                .into_iter()
                .filter(|t| !existing_ids.contains(&t.id))
                .collect();
            let added_count = added.len();
            added.extend(library.liked_tracks);
            library.liked_tracks = added;
            library.last_synced_at = Some(iso_now());
            if let Err(e) = state.store.write("library.json", &library) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
            json_ok(json!({
                "ok": true,
                "importedCount": imported_count,
                "addedCount": added_count,
                "library": library,
            }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
struct ImportFileBody {
    #[serde(default)]
    filename: String,
    #[serde(default)]
    content: String,
}

async fn handle_import_file(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ImportFileBody>,
) -> Response {
    let fname = if body.filename.trim().is_empty() {
        "Imported.csv"
    } else {
        body.filename.as_str()
    };
    match import_spotify_export_file(fname, &body.content) {
        Ok(playlists) => {
            let _guard = state.store_lock.lock().await;
            let mut library: Library = match state.store.read_strict("library.json") {
                Ok(lib) => lib,
                Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
            };
            merge_imported_playlists(&mut library, playlists.clone());
            if let Err(e) = state.store.write("library.json", &library) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
            json_ok(json!({ "ok": true, "playlists": playlists, "library": library }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
struct CreatePlaylistBody {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    track: Option<Track>,
}

async fn handle_playlist_create(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreatePlaylistBody>,
) -> Response {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Playlist name is required.");
    }
    let _guard = state.store_lock.lock().await;
    let mut library: Library = match state.store.read_strict("library.json") {
        Ok(lib) => lib,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };

    // If creating while adding a track and a playlist with the same name exists, add to it instead of duplicating.
    if let Some(track) = body.track.clone() {
        let lower = name.to_lowercase();
        if let Some(existing) = library
            .playlists
            .iter_mut()
            .find(|p| p.name.trim().to_lowercase() == lower)
        {
            let mut added = false;
            if !track.id.is_empty() && !existing.tracks.iter().any(|t| t.id == track.id) {
                if existing.image.is_empty() && !track.image.is_empty() {
                    existing.image = track.image.clone();
                }
                existing.tracks.insert(0, track);
                added = true;
            }
            let pl_clone = existing.clone();
            if let Err(e) = state.store.write("library.json", &library) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
            return json_ok(json!({
                "ok": true,
                "created": false,
                "added": added,
                "playlist": pl_clone,
                "library": library
            }));
        }
    }

    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut tracks = Vec::new();
    let mut image = String::new();
    if let Some(track) = body.track {
        if !track.image.is_empty() {
            image = track.image.clone();
        }
        tracks.push(track);
    }

    let playlist = Playlist {
        id: format!("pl_custom_{now_ms}_{}", library.playlists.len()),
        name,
        description: body.description.trim().to_string(),
        owner: "PulsePlay".to_string(),
        image,
        origin: "custom".to_string(),
        tracks,
    };
    library.playlists.insert(0, playlist.clone());
    if let Err(e) = state.store.write("library.json", &library) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    json_ok(json!({
        "ok": true,
        "created": true,
        "added": !playlist.tracks.is_empty(),
        "playlist": playlist,
        "library": library
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddTrackToPlaylistBody {
    #[serde(default)]
    playlist_id: String,
    track: Track,
}

async fn handle_playlist_add_track(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AddTrackToPlaylistBody>,
) -> Response {
    if body.playlist_id.trim().is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "playlistId is required.");
    }
    if body.track.title.trim().is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Track title is required.");
    }
    let _guard = state.store_lock.lock().await;
    let mut library: Library = match state.store.read_strict("library.json") {
        Ok(lib) => lib,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let Some(pl) = library.playlists.iter_mut().find(|p| p.id == body.playlist_id) else {
        return json_err(StatusCode::NOT_FOUND, "Playlist not found.");
    };

    let mut track = body.track;
    if track.id.trim().is_empty() {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        track.id = format!("tr_{now_ms}");
    }

    let already = pl.tracks.iter().any(|t| t.id == track.id);
    if !already {
        if pl.image.is_empty() && !track.image.is_empty() {
            pl.image = track.image.clone();
        }
        pl.tracks.insert(0, track);
    }
    let pl_clone = pl.clone();
    if let Err(e) = state.store.write("library.json", &library) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    json_ok(json!({
        "ok": true,
        "added": !already,
        "playlist": pl_clone,
        "library": library
    }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RemoveTrackFromPlaylistBody {
    #[serde(default)]
    playlist_id: String,
    #[serde(default)]
    track_id: String,
}

async fn handle_playlist_remove_track(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RemoveTrackFromPlaylistBody>,
) -> Response {
    let _guard = state.store_lock.lock().await;
    let mut library: Library = match state.store.read_strict("library.json") {
        Ok(lib) => lib,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let Some(pl) = library.playlists.iter_mut().find(|p| p.id == body.playlist_id) else {
        return json_err(StatusCode::NOT_FOUND, "Playlist not found.");
    };
    pl.tracks.retain(|t| t.id != body.track_id);
    let pl_clone = pl.clone();
    if let Err(e) = state.store.write("library.json", &library) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    json_ok(json!({
        "ok": true,
        "playlist": pl_clone,
        "library": library
    }))
}

#[derive(Deserialize, Default)]
struct DeletePlaylistBody {
    #[serde(default)]
    id: String,
}

async fn handle_playlist_delete(
    State(state): State<Arc<AppState>>,
    Json(body): Json<DeletePlaylistBody>,
) -> Response {
    let _guard = state.store_lock.lock().await;
    let mut library: Library = match state.store.read_strict("library.json") {
        Ok(lib) => lib,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    library.playlists.retain(|p| p.id != body.id);
    if let Err(e) = state.store.write("library.json", &library) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    json_ok(json!({ "ok": true, "library": library }))
}

async fn handle_home_feed(State(state): State<Arc<AppState>>) -> Response {
    let library: Library = state.store.read("library.json");
    let history: History = state.store.read("history.json");
    let settings: Settings = state.store.read("settings.json");

    match state.catalog.get_home_feed(&library, &history, &settings).await {
        Ok(feed) => {
            let mut val = serde_json::to_value(feed).unwrap_or_else(|_| json!({}));
            if let Some(map) = val.as_object_mut() {
                map.insert("ok".to_string(), Value::Bool(true));
            }
            json_ok(val)
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

pub fn is_allowed_cover_url(raw: &str) -> Option<Url> {
    let parsed = Url::parse(raw).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    let host = parsed.host_str()?.to_lowercase();
    if ALLOWED_COVER_HOSTS.iter().any(|h| *h == host) {
        Some(parsed)
    } else {
        None
    }
}

fn sanitize_cover_content_type(raw: Option<&str>) -> Option<&'static str> {
    let ct = raw.unwrap_or("image/jpeg").split(';').next()?.trim().to_lowercase();
    match ct.as_str() {
        "image/jpeg" | "image/jpg" => Some("image/jpeg"),
        "image/png" => Some("image/png"),
        "image/webp" => Some("image/webp"),
        "image/gif" => Some("image/gif"),
        "image/avif" => Some("image/avif"),
        _ => None,
    }
}

async fn handle_cover_proxy(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let raw = params.get("url").map(String::as_str).unwrap_or("");
    let Some(parsed) = is_allowed_cover_url(raw) else {
        return (StatusCode::BAD_REQUEST, "Disallowed cover host").into_response();
    };

    let Ok(up) = state.cover_http.get(parsed).send().await else {
        return (StatusCode::BAD_GATEWAY, "Cover fetch failed").into_response();
    };
    if !up.status().is_success() {
        return (StatusCode::BAD_GATEWAY, "Cover fetch failed").into_response();
    }
    if is_allowed_cover_url(up.url().as_str()).is_none() {
        return (StatusCode::BAD_REQUEST, "Disallowed redirect host").into_response();
    }
    if let Some(len) = up.content_length() {
        if len as usize > MAX_COVER_BYTES {
            return (StatusCode::BAD_GATEWAY, "Cover image too large").into_response();
        }
    }

    let raw_ct = up.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
    let Some(content_type) = sanitize_cover_content_type(raw_ct) else {
        return (StatusCode::BAD_GATEWAY, "Unsupported cover content type").into_response();
    };

    // Stream and bound body incrementally so chunked responses cannot OOM the server.
    let mut buf = Vec::with_capacity(
        up.content_length()
            .map(|n| (n as usize).min(MAX_COVER_BYTES))
            .unwrap_or(65_536),
    );
    let mut stream = up.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(bytes) = chunk else {
            return (StatusCode::BAD_GATEWAY, "Cover read failed").into_response();
        };
        if buf.len().saturating_add(bytes.len()) > MAX_COVER_BYTES {
            return (StatusCode::BAD_GATEWAY, "Cover image too large").into_response();
        }
        buf.extend_from_slice(&bytes);
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CACHE_CONTROL, "public, max-age=86400")
        .header(header::CONTENT_LENGTH, buf.len())
        .body(Body::from(buf))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn handle_radio(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let id = params
        .get("artistId")
        .or_else(|| params.get("id"))
        .map(String::as_str)
        .unwrap_or("");
    let name = params.get("name").map(String::as_str).unwrap_or("");
    let kind = if params.get("kind").map(String::as_str) == Some("mix") {
        "mix"
    } else {
        "radio"
    };

    match state.catalog.get_artist_radio(id, name, kind).await {
        Ok(station) => json_ok(json!({ "ok": true, "station": station })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AutoplayBody {
    #[serde(default)]
    track_id: String,
    #[serde(default)]
    artist_id: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    exclude_ids: Vec<String>,
    #[serde(default)]
    exclude_keys: Vec<String>,
    limit: Option<usize>,
}

async fn handle_autoplay(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AutoplayBody>,
) -> Response {
    if body.track_id.trim().is_empty()
        && body.artist_id.trim().is_empty()
        && body.artist.trim().is_empty()
        && body.title.trim().is_empty()
    {
        return json_err(
            StatusCode::BAD_REQUEST,
            "Provide a seed track or artist for autoplay.",
        );
    }
    let limit = body.limit.unwrap_or(12).clamp(1, 25);
    match state
        .catalog
        .get_autoplay_tracks(
            &body.track_id,
            &body.artist_id,
            &body.artist,
            &body.title,
            &body.exclude_ids,
            &body.exclude_keys,
            limit,
        )
        .await
    {
        Ok(tracks) => json_ok(json!({
            "ok": true,
            "tracks": tracks,
        })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
struct HistoryRecordBody {
    track: Option<Track>,
}

async fn handle_history_record(
    State(state): State<Arc<AppState>>,
    Json(body): Json<HistoryRecordBody>,
) -> Response {
    if let Some(track) = body.track {
        if !track.title.is_empty() && !track.artist.is_empty() {
            let _guard = state.store_lock.lock().await;
            let mut history: History = match state.store.read_strict("history.json") {
                Ok(h) => h,
                Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
            };
            history.recent_tracks.retain(|t| t.id != track.id);
            history.recent_tracks.insert(
                0,
                RecentTrack {
                    id: track.id,
                    title: track.title,
                    artist: track.artist,
                    artist_id: track.artist_id,
                    album: track.album,
                    duration_ms: track.duration_ms,
                    image: track.image,
                    youtube_id: track.youtube_id,
                    source: track.source,
                    played_at: iso_now(),
                },
            );
            history.recent_tracks.truncate(80);
            if let Err(e) = state.store.write("history.json", &history) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
            }
        }
    }
    json_ok(json!({ "ok": true }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StatsRecordBody {
    track: Option<Track>,
    #[serde(default)]
    listened_sec: u32,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    played_at_ms: Option<u64>,
}

async fn handle_stats_get(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let range = match StatsRange::parse(params.get("range").map(String::as_str)) {
        Ok(r) => r,
        Err(e) => return json_err(StatusCode::BAD_REQUEST, e),
    };
    let tz_offset = params
        .get("tzOffset")
        .and_then(|v| v.trim().parse::<i32>().ok())
        .unwrap_or(0);
    let stored: ListeningStatsStore = state.store.read(STATS_FILE_NAME);
    let summary = compute_stats_summary(&stored.events, range, now_epoch_ms(), tz_offset);
    json_ok(json!({ "ok": true, "stats": summary }))
}

async fn handle_stats_record(
    State(state): State<Arc<AppState>>,
    Json(body): Json<StatsRecordBody>,
) -> Response {
    let Some(track) = body.track else {
        return json_err(StatusCode::BAD_REQUEST, "track is required.");
    };
    let event = match build_listening_event(
        &track,
        body.listened_sec,
        body.session_id.as_deref(),
        body.played_at_ms,
    ) {
        Ok(ev) => ev,
        Err(e) => return json_err(StatusCode::BAD_REQUEST, e),
    };
    let _guard = state.store_lock.lock().await;
    match record_event_in_store(&state.store, event) {
        Ok(total_events) => json_ok(json!({ "ok": true, "totalEvents": total_events })),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_stats_clear(State(state): State<Arc<AppState>>) -> Response {
    let _guard = state.store_lock.lock().await;
    match clear_stats_in_store(&state.store) {
        Ok(()) => json_ok(json!({ "ok": true })),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_artist(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let id = params.get("id").map(String::as_str).unwrap_or("");
    let name = params.get("name").map(String::as_str).unwrap_or("");
    match state.catalog.get_artist_profile(id, name).await {
        Ok(artist) => json_ok(json!({ "ok": true, "artist": artist })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_album(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let id = params.get("id").map(String::as_str).unwrap_or("");
    match state.catalog.get_album_details(id).await {
        Ok(album) => json_ok(json!({ "ok": true, "album": album })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
struct LikedToggleBody {
    track: Option<Track>,
}

async fn handle_liked_toggle(
    State(state): State<Arc<AppState>>,
    Json(body): Json<LikedToggleBody>,
) -> Response {
    let Some(track) = body.track else {
        return json_err(StatusCode::BAD_REQUEST, "Invalid track payload.");
    };
    if track.id.is_empty() || track.title.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Invalid track payload.");
    }

    let _guard = state.store_lock.lock().await;
    let mut library: Library = match state.store.read_strict("library.json") {
        Ok(lib) => lib,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let liked = if let Some(idx) = library.liked_tracks.iter().position(|t| t.id == track.id) {
        library.liked_tracks.remove(idx);
        false
    } else {
        library.liked_tracks.insert(0, track);
        true
    };
    if let Err(e) = state.store.write("library.json", &library) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    json_ok(json!({ "ok": true, "liked": liked, "library": library }))
}

async fn handle_search(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let q = params.get("q").map(|s| s.trim()).unwrap_or("");
    if q.is_empty() {
        return json_ok(json!({
            "ok": true,
            "source": "none",
            "topResult": null,
            "tracks": [],
            "artists": [],
            "albums": [],
        }));
    }

    if let Ok(cat) = state.catalog.search_catalog(q).await {
        if !cat.tracks.is_empty() || !cat.artists.is_empty() || !cat.albums.is_empty() {
            let mut val = serde_json::to_value(cat).unwrap_or_else(|_| json!({}));
            if let Some(map) = val.as_object_mut() {
                map.insert("ok".to_string(), Value::Bool(true));
            }
            return json_ok(val);
        }
    }

    let settings: Settings = state.store.read("settings.json");
    if let Some(sp_tracks) = state
        .spotify
        .search_spotify(q, &settings.spotify_client_id)
        .await
    {
        if !sp_tracks.is_empty() {
            let top = serde_json::to_value(&sp_tracks[0]).ok().map(|item| TopResult {
                kind: "track".to_string(),
                item,
            });
            return json_ok(json!({
                "ok": true,
                "source": "spotify",
                "topResult": top,
                "tracks": sp_tracks,
                "artists": [],
                "albums": [],
            }));
        }
    }

    match state.audio.search_tracks_yt_dlp(q, 12).await {
        Ok(yt_tracks) => {
            let top = yt_tracks
                .first()
                .and_then(|t| serde_json::to_value(t).ok())
                .map(|item| TopResult {
                    kind: "track".to_string(),
                    item,
                });
            json_ok(json!({
                "ok": true,
                "source": "youtube",
                "topResult": top,
                "tracks": yt_tracks,
                "artists": [],
                "albums": [],
            }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LyricsQuery {
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration_ms: Option<u64>,
}

async fn handle_lyrics(
    State(state): State<Arc<AppState>>,
    Query(q): Query<LyricsQuery>,
) -> Response {
    let album_opt = if q.album.trim().is_empty() {
        None
    } else {
        Some(q.album.as_str())
    };
    match state
        .lyrics
        .fetch(&q.title, &q.artist, album_opt, q.duration_ms)
        .await
    {
        Ok(res) => json_ok(json!({
            "ok": true,
            "found": res.found,
            "synced": res.synced,
            "instrumental": res.instrumental,
            "lines": res.lines,
            "plainLyrics": res.plain_lyrics,
            "source": res.source,
        })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PinTrackBody {
    track: Track,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PinPlaylistBody {
    #[serde(default)]
    tracks: Vec<Track>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RemoveDownloadBody {
    #[serde(default)]
    track_id: String,
}

async fn handle_downloads_list(State(state): State<Arc<AppState>>) -> Response {
    let summary = state.downloads.summary().await;
    json_ok(json!({
        "ok": true,
        "tracks": summary.tracks,
        "offlineIds": summary.offline_ids,
        "count": summary.count,
        "totalBytes": summary.total_bytes,
        "activeJobs": summary.active_jobs,
    }))
}

async fn handle_downloads_pin(
    State(state): State<Arc<AppState>>,
    Json(body): Json<PinTrackBody>,
) -> Response {
    match state
        .downloads
        .pin_track(body.track, &state.audio, &state.stream_http)
        .await
    {
        Ok(entry) => {
            let summary = state.downloads.summary().await;
            json_ok(json!({
                "ok": true,
                "entry": entry,
                "offlineIds": summary.offline_ids,
                "count": summary.count,
                "totalBytes": summary.total_bytes,
                "activeJobs": summary.active_jobs,
            }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_downloads_pin_playlist(
    State(state): State<Arc<AppState>>,
    Json(body): Json<PinPlaylistBody>,
) -> Response {
    if body.tracks.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "No tracks provided.");
    }
    let total = body.tracks.len();
    let (queued, already_downloaded) = state.downloads.enqueue_batch(
        body.tracks,
        Arc::clone(&state.audio),
        state.stream_http.clone(),
    );
    let summary = state.downloads.summary().await;
    json_ok(json!({
        "ok": true,
        "queued": queued,
        "alreadyDownloaded": already_downloaded,
        "total": total,
        "offlineIds": summary.offline_ids,
        "count": summary.count,
        "totalBytes": summary.total_bytes,
        "activeJobs": summary.active_jobs,
    }))
}

async fn handle_downloads_remove(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RemoveDownloadBody>,
) -> Response {
    let id = body.track_id.trim();
    if id.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Track ID is required.");
    }
    match state.downloads.remove_track(id) {
        Ok(removed) => {
            let summary = state.downloads.summary().await;
            json_ok(json!({
                "ok": true,
                "removed": removed,
                "offlineIds": summary.offline_ids,
                "count": summary.count,
                "totalBytes": summary.total_bytes,
            }))
        }
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_downloads_clear(State(state): State<Arc<AppState>>) -> Response {
    match state.downloads.clear_all() {
        Ok(removed) => json_ok(json!({
            "ok": true,
            "removed": removed,
            "offlineIds": [],
            "count": 0,
            "totalBytes": 0,
        })),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_update_status(State(state): State<Arc<AppState>>) -> Response {
    let status = state.updater.status().await;
    json_ok(json!({ "ok": true, "status": status }))
}

async fn handle_update_check(State(state): State<Arc<AppState>>) -> Response {
    let status = state.updater.check_for_updates(true).await;
    json_ok(json!({ "ok": true, "status": status }))
}

async fn handle_update_download(State(state): State<Arc<AppState>>) -> Response {
    match state.updater.start_download().await {
        Ok(status) => json_ok(json!({ "ok": true, "status": status })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_update_apply(State(state): State<Arc<AppState>>) -> Response {
    match state.updater.apply_and_restart().await {
        Ok(version) => {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(350));
                std::process::exit(0);
            });
            json_ok(json!({
                "ok": true,
                "restarting": true,
                "version": version,
            }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ResolveBody {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    youtube_id: String,
    #[serde(default)]
    force_refresh: bool,
}

async fn handle_resolve(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ResolveBody>,
) -> Response {
    if !body.id.is_empty() && !body.force_refresh {
        if let Some(offline) = state.downloads.get_stream_entry(&body.id) {
            let encoded = encode_path_segment(&offline.id);
            return json_ok(json!({
                "ok": true,
                "streamUrl": format!("/api/stream/{encoded}"),
                "sourceType": "offline",
                "sourceTitle": offline.source_title,
                "durationMs": offline.duration_ms,
                "youtubeId": offline.youtube_id,
            }));
        }
        if let Some(cached) = state.audio_cache.get_stream_entry(&body.id) {
            let encoded = encode_path_segment(&cached.id);
            return json_ok(json!({
                "ok": true,
                "streamUrl": format!("/api/stream/{encoded}"),
                "sourceType": "cache",
                "sourceTitle": cached.source_title,
                "durationMs": cached.duration_ms,
                "youtubeId": cached.youtube_id,
            }));
        }
    }
    if body.force_refresh {
        state.audio.invalidate_innertube_session();
        if !body.youtube_id.is_empty() {
            state.audio.mark_innertube_failed(&body.youtube_id);
        }
        if !body.id.is_empty() {
            if let Some(prev) = state
                .audio
                .get_cached(&body.id)
                .or_else(|| state.audio_cache.get_stream_entry(&body.id))
            {
                if !prev.youtube_id.is_empty() {
                    state.audio.mark_innertube_failed(&prev.youtube_id);
                }
            }
            state.audio_cache.invalidate(&body.id);
            state.audio.invalidate_stream(&body.id, None);
        }
        if body.youtube_id.is_empty() && (!body.artist.is_empty() || !body.title.is_empty()) {
            state.audio.invalidate_yt_map(&body.artist, &body.title);
        }
    }
    match state
        .audio
        .resolve_track(ResolveInput {
            id: body.id,
            title: body.title,
            artist: body.artist,
            youtube_id: body.youtube_id,
        })
        .await
    {
        Ok(resolved) => {
            let encoded = encode_path_segment(&resolved.id);
            json_ok(json!({
                "ok": true,
                "streamUrl": format!("/api/stream/{encoded}"),
                "sourceType": resolved.kind,
                "sourceTitle": resolved.source_title,
                "durationMs": resolved.duration_ms,
                "youtubeId": resolved.youtube_id,
            }))
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

async fn handle_sponsorblock(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let mut video_id = params
        .get("videoId")
        .or_else(|| params.get("videoID"))
        .map(String::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if video_id.is_empty() {
        if let Some(track_id) = params.get("trackId").map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if let Some(entry) = state.audio.get_cached(track_id) {
                video_id = entry.youtube_id;
            } else if let Some(cached) = state.audio_cache.get_stream_entry(track_id) {
                video_id = cached.youtube_id;
            } else if let Some(offline) = state.downloads.get_stream_entry(track_id) {
                video_id = offline.youtube_id;
            }
        }
    }
    if video_id.is_empty() {
        return json_ok(json!({ "ok": true, "videoId": "", "segments": [] }));
    }
    match state.sponsorblock.get_segments(&video_id).await {
        Ok(segments) => json_ok(json!({
            "ok": true,
            "videoId": video_id,
            "segments": segments,
        })),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PrefetchBody {
    #[serde(default)]
    tracks: Vec<ResolveBody>,
    #[serde(default)]
    wait: bool,
}

async fn handle_prefetch(
    State(state): State<Arc<AppState>>,
    Json(body): Json<PrefetchBody>,
) -> Response {
    let items: Vec<ResolveInput> = body
        .tracks
        .into_iter()
        .take(6)
        .filter(|t| {
            t.id.is_empty()
                || (!state.downloads.is_downloaded(&t.id) && !state.audio_cache.has(&t.id))
        })
        .map(|t| ResolveInput {
            id: t.id,
            title: t.title,
            artist: t.artist,
            youtube_id: t.youtube_id,
        })
        .collect();
    let queued = items.len();
    let audio = Arc::clone(&state.audio);
    if body.wait {
        let resolved = audio.prefetch_tracks(items).await;
        return json_ok(json!({ "ok": true, "queued": queued, "resolved": resolved }));
    }
    tokio::spawn(async move {
        let _ = audio.prefetch_tracks(items).await;
    });
    json_ok(json!({ "ok": true, "queued": queued }))
}

fn encode_path_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn parse_byte_range(range_header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let trimmed = range_header.trim();
    if trimmed.len() < 6 || !trimmed[..6].eq_ignore_ascii_case("bytes=") {
        return None;
    }
    let spec = &trimmed[6..];
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;

    if start_s.is_empty() {
        // Suffix byte range: bytes=-N
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }

    let start: u64 = start_s.trim().parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total - 1)
    };
    if start > end {
        return None;
    }
    Some((start, end))
}

async fn serve_local_audio(
    entry: &StreamEntry,
    range_str: Option<&str>,
    is_head: bool,
) -> Response {
    let Ok(mut file) = tokio::fs::File::open(&entry.file_path).await else {
        return (StatusCode::NOT_FOUND, "Local file missing").into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return (StatusCode::NOT_FOUND, "Local file unreadable").into_response();
    };
    let total = meta.len();

    if let Some(rh) = range_str {
        let Some((start, end)) = parse_byte_range(rh, total) else {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
        };
        let len = end - start + 1;
        let body = if is_head {
            Body::empty()
        } else {
            if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            Body::from_stream(ReaderStream::new(file.take(len)))
        };
        Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, &entry.mime_type)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, len)
            .body(body)
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    } else {
        let body = if is_head {
            Body::empty()
        } else {
            Body::from_stream(ReaderStream::new(file))
        };
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, &entry.mime_type)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, total)
            .body(body)
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    }
}

async fn handle_stream(
    State(state): State<Arc<AppState>>,
    method: Method,
    AxumPath(track_id): AxumPath<String>,
    Query(params): Query<HashMap<String, String>>,
    req_headers: HeaderMap,
) -> Response {
    let is_head = method == Method::HEAD;
    let q_title = params.get("title").cloned().unwrap_or_default();
    let q_artist = params.get("artist").cloned().unwrap_or_default();
    let q_yt_id = params.get("youtubeId").cloned().unwrap_or_default();
    let force_refresh = params
        .get("refresh")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    if force_refresh {
        state.audio.invalidate_innertube_session();
        if !q_yt_id.is_empty() {
            state.audio.mark_innertube_failed(&q_yt_id);
        }
        if let Some(prev) = state
            .audio
            .get_cached(&track_id)
            .or_else(|| state.audio_cache.get_stream_entry(&track_id))
        {
            if !prev.youtube_id.is_empty() {
                state.audio.mark_innertube_failed(&prev.youtube_id);
            }
        }
        state.audio_cache.invalidate(&track_id);
        state.audio.invalidate_stream(&track_id, None);
        if q_yt_id.is_empty() && (!q_artist.is_empty() || !q_title.is_empty()) {
            state.audio.invalidate_yt_map(&q_artist, &q_title);
        }
    }

    let mut entry = if force_refresh {
        state.downloads.get_stream_entry(&track_id)
    } else {
        state
            .downloads
            .get_stream_entry(&track_id)
            .or_else(|| state.audio_cache.get_stream_entry(&track_id))
            .or_else(|| state.audio.get_cached(&track_id))
    };
    if entry.is_none() && (!q_title.is_empty() || !q_artist.is_empty() || !q_yt_id.is_empty()) {
        match state
            .audio
            .resolve_track(ResolveInput {
                id: track_id.clone(),
                title: q_title.clone(),
                artist: q_artist.clone(),
                youtube_id: q_yt_id.clone(),
            })
            .await
        {
            Ok(resolved) => entry = Some(resolved),
            Err(e) => return (StatusCode::BAD_GATEWAY, e).into_response(),
        }
    }

    let Some(mut entry) = entry else {
        return (StatusCode::NOT_FOUND, "Track not resolved").into_response();
    };

    let range_str = req_headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if entry.kind == "local" {
        return serve_local_audio(&entry, range_str.as_deref(), is_head).await;
    }

    let fetch_upstream = |target: &StreamEntry| {
        let mut req = if is_head {
            state.stream_http.head(&target.url)
        } else {
            state.stream_http.get(&target.url)
        };
        for (k, v) in &target.http_headers {
            if matches!(
                k.to_lowercase().as_str(),
                "user-agent" | "referer" | "accept-language"
            ) {
                req = req.header(k.as_str(), v.as_str());
            }
        }
        if let Some(ref rh) = range_str {
            req = req.header(header::RANGE, rh);
        }
        req.send()
    };

    let mut upstream = match fetch_upstream(&entry).await {
        Ok(r) => r,
        Err(e) => return (StatusCode::BAD_GATEWAY, format!("Stream failed: {e}")).into_response(),
    };

    let initial_ct_invalid = upstream.status().is_success()
        && normalize_stream_content_type(
            upstream
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            &entry.mime_type,
        )
        .is_none();

    if matches!(upstream.status().as_u16(), 400 | 403 | 404 | 410) || initial_ct_invalid {
        let stale_url = entry.url.clone();
        drop(upstream);
        state.audio.invalidate_innertube_session();
        if !entry.youtube_id.is_empty() {
            state.audio.mark_innertube_failed(&entry.youtube_id);
        }
        state.audio.invalidate_stream(&track_id, Some(&stale_url));
        let retry_title = if !q_title.is_empty() {
            q_title
        } else {
            entry.title.clone()
        };
        let retry_artist = if !q_artist.is_empty() {
            q_artist
        } else {
            entry.artist.clone()
        };
        let retry_yt_id = if !q_yt_id.is_empty() {
            q_yt_id
        } else {
            entry.youtube_id.clone()
        };
        if retry_yt_id.is_empty() && (!retry_artist.is_empty() || !retry_title.is_empty()) {
            state.audio.invalidate_yt_map(&retry_artist, &retry_title);
        }

        let refreshed = match state
            .audio
            .resolve_track(ResolveInput {
                id: track_id.clone(),
                title: retry_title,
                artist: retry_artist,
                youtube_id: retry_yt_id,
            })
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return (StatusCode::BAD_GATEWAY, format!("Stream re-resolve failed: {e}"))
                    .into_response();
            }
        };
        if refreshed.kind == "local" {
            return serve_local_audio(&refreshed, range_str.as_deref(), is_head).await;
        }
        entry = refreshed;
        upstream = match fetch_upstream(&entry).await {
            Ok(r) => r,
            Err(e) => {
                return (StatusCode::BAD_GATEWAY, format!("Stream retry failed: {e}"))
                    .into_response();
            }
        };
    }

    let up_status = upstream.status();
    if up_status == StatusCode::RANGE_NOT_SATISFIABLE {
        let mut builder = Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE);
        if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
            builder = builder.header(header::CONTENT_RANGE, cr);
        }
        return builder
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
    }
    if !up_status.is_success() && up_status != StatusCode::PARTIAL_CONTENT {
        return (StatusCode::BAD_GATEWAY, "Upstream audio error").into_response();
    }

    let Some(content_type) = normalize_stream_content_type(
        upstream
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        &entry.mime_type,
    ) else {
        return (StatusCode::BAD_GATEWAY, "Upstream returned non-audio content").into_response();
    };

    if !is_head
        && !state.downloads.is_downloaded(&entry.id)
        && !state.audio_cache.has(&entry.id)
    {
        state
            .audio_cache
            .cache_in_background(state.stream_http.clone(), entry.clone());
    }

    let mut builder = Response::builder()
        .status(up_status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store");

    if let Some(cl) = upstream.headers().get(header::CONTENT_LENGTH) {
        builder = builder.header(header::CONTENT_LENGTH, cl);
    }
    if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
        builder = builder.header(header::CONTENT_RANGE, cr);
    }

    let body = if is_head {
        Body::empty()
    } else {
        Body::from_stream(upstream.bytes_stream())
    };
    builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn mime_for_static(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    if lower.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".png") {
        "image/png"
    } else {
        "application/octet-stream"
    }
}

fn embedded_static(rel: &str) -> Option<(&'static [u8], &'static str)> {
    match rel {
        "index.html" => Some((EMBED_INDEX_HTML, "text/html; charset=utf-8")),
        "styles.css" => Some((EMBED_STYLES_CSS, "text/css; charset=utf-8")),
        "app.js" => Some((EMBED_APP_JS, "text/javascript; charset=utf-8")),
        "pulse-engine.js" => Some((EMBED_PULSE_ENGINE_JS, "text/javascript; charset=utf-8")),
        "favicon.png" => Some((EMBED_FAVICON_PNG, "image/png")),
        "favicon.ico" => Some((EMBED_FAVICON_ICO, "image/x-icon")),
        "favicon.svg" => Some((EMBED_FAVICON_SVG, "image/svg+xml")),
        _ => None,
    }
}

async fn handle_static(State(state): State<Arc<AppState>>, uri: Uri) -> Response {
    let raw_path = uri.path();
    let rel = if raw_path == "/" || raw_path.is_empty() {
        "index.html"
    } else {
        raw_path.trim_start_matches('/')
    };

    // Reject path separators, null bytes, and Windows NTFS alternate data stream ':' syntax.
    if rel.contains('\\') || rel.contains('\0') || rel.contains(':') {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }

    let rel_path = Path::new(rel);
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return (StatusCode::FORBIDDEN, "Forbidden").into_response(),
        }
    }

    // Prefer on-disk web/ files (using cached canonical root + async canonicalize), fall back to embedded assets.
    if let Some(ref canon_root) = state.canon_web_dir {
        let candidate = state.web_dir.join(rel_path);
        if let Ok(canon_file) = tokio::fs::canonicalize(&candidate).await {
            if canon_file.starts_with(canon_root) {
                if let Ok(meta) = tokio::fs::metadata(&canon_file).await {
                    if meta.is_file() {
                        if let Ok(bytes) = tokio::fs::read(&canon_file).await {
                            let mime = mime_for_static(rel);
                            return Response::builder()
                                .status(StatusCode::OK)
                                .header(header::CONTENT_TYPE, mime)
                                .header(header::CACHE_CONTROL, "no-cache")
                                .header(header::CONTENT_LENGTH, bytes.len())
                                .body(Body::from(bytes))
                                .unwrap_or_else(|_| {
                                    StatusCode::INTERNAL_SERVER_ERROR.into_response()
                                });
                        }
                    }
                }
            }
        }
    }

    if let Some((bytes, mime)) = embedded_static(rel) {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .header(header::CACHE_CONTROL, "no-cache")
            .header(header::CONTENT_LENGTH, bytes.len())
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{is_valid_youtube_id, make_yt_lookup_key, normalize_key, sanitize_youtube_id};
    use crate::spotify::{import_spotify_export_file, parse_csv_rows, parse_spotify_url};

    #[test]
    fn test_byte_range_parsing() {
        assert_eq!(parse_byte_range("bytes=0-1023", 5000), Some((0, 1023)));
        assert_eq!(parse_byte_range("BYTES=0-1023", 5000), Some((0, 1023)));
        assert_eq!(parse_byte_range("bytes=100-", 5000), Some((100, 4999)));
        assert_eq!(parse_byte_range("bytes=0-99999", 5000), Some((0, 4999)));
        assert_eq!(parse_byte_range("bytes=-500", 5000), Some((4500, 4999)));
        assert_eq!(parse_byte_range("bytes=-99999", 5000), Some((0, 4999)));
        assert_eq!(parse_byte_range("bytes=-0", 5000), None);
        assert_eq!(parse_byte_range("bytes=0-10", 0), None);
        assert_eq!(parse_byte_range("bytes=5000-5005", 5000), None);
        assert_eq!(parse_byte_range("bytes=500-100", 5000), None);
    }

    #[test]
    fn test_cover_host_allowlist_and_ct() {
        assert!(is_allowed_cover_url("https://cdn-images.dzcdn.net/images/cover/abc.jpg").is_some());
        assert!(is_allowed_cover_url("https://i.scdn.co/image/123").is_some());
        assert!(is_allowed_cover_url("http://i.scdn.co/image/123").is_none());
        assert!(is_allowed_cover_url("https://evil.com/i.scdn.co/x.jpg").is_none());
        assert!(is_allowed_cover_url("https://127.0.0.1:43821/api/state").is_none());
        assert_eq!(sanitize_cover_content_type(Some("image/jpeg; charset=binary")), Some("image/jpeg"));
        assert_eq!(sanitize_cover_content_type(Some("image/svg+xml")), None);
        assert_eq!(sanitize_cover_content_type(Some("text/html")), None);
    }

    #[test]
    fn test_youtube_id_and_keys() {
        assert!(is_valid_youtube_id("dQw4w9WgXcQ"));
        assert!(is_valid_youtube_id("abc_123-XYZ"));
        assert!(!is_valid_youtube_id("--exec=calc"));
        assert!(!is_valid_youtube_id("short"));
        assert!(!is_valid_youtube_id("dQw4w9WgXcQ?x=1"));
        assert_eq!(sanitize_youtube_id("", "yt_dQw4w9WgXcQ"), "dQw4w9WgXcQ");
        assert_eq!(sanitize_youtube_id("--bad-flag!", "yt_short"), "");
        // Multi-artist split matches legacy yt-map.json keys
        assert_eq!(
            make_yt_lookup_key("Marwan Pablo, Lege-Cy, HatemBas", "Shoft Kalam"),
            "marwan pablo::shoft kalam"
        );
        // Arabic diacritics stripped without splitting words
        assert_eq!(normalize_key("عُيُونِي"), "عيوني");
    }

    #[test]
    fn test_spotify_url_host_validation() {
        assert!(parse_spotify_url("https://open.spotify.com/track/3aNRHLEMMq3c42TnHAZfxE").is_some());
        assert!(parse_spotify_url("https://evilspotify.com/track/3aNRHLEMMq3c42TnHAZfxE").is_none());
        assert!(parse_spotify_url("https://spotify.com.attacker.com/track/3aNRHLEMMq3c42TnHAZfxE").is_none());
        assert!(parse_spotify_url("ftp://open.spotify.com/track/3aNRHLEMMq3c42TnHAZfxE").is_none());
    }

    #[test]
    fn test_csv_import() {
        let csv = "Track Name,Artist Name(s),Album Name,Duration (ms)\r\n\"Blinding Lights\",\"The Weeknd\",\"After Hours\",200040\r\n";
        let rows = parse_csv_rows(csv);
        assert_eq!(rows.len(), 2);
        let playlists = import_spotify_export_file("Favorites.csv", csv).expect("csv parse");
        assert_eq!(playlists.len(), 1);
        assert_eq!(playlists[0].tracks.len(), 1);
        assert_eq!(playlists[0].tracks[0].title, "Blinding Lights");
        assert_eq!(playlists[0].tracks[0].artist, "The Weeknd");
        assert_eq!(playlists[0].tracks[0].duration_ms, 200040);
    }

    #[test]
    fn test_custom_playlist_prepend_and_dedupe_model() {
        let mut pl = Playlist {
            id: "pl_custom_1".to_string(),
            name: "Night Drive".to_string(),
            origin: "custom".to_string(),
            ..Default::default()
        };
        let t1 = Track { id: "dz_1".to_string(), title: "First".to_string(), artist: "A".to_string(), ..Default::default() };
        let t2 = Track { id: "dz_2".to_string(), title: "Second".to_string(), artist: "B".to_string(), ..Default::default() };
        pl.tracks.insert(0, t1.clone());
        if !pl.tracks.iter().any(|x| x.id == t2.id) {
            pl.tracks.insert(0, t2.clone());
        }
        assert_eq!(pl.tracks.len(), 2);
        assert_eq!(pl.tracks[0].id, "dz_2");
        pl.tracks.retain(|x| x.id != "dz_2");
        assert_eq!(pl.tracks.len(), 1);
        assert_eq!(pl.tracks[0].id, "dz_1");
    }

    #[test]
    fn test_settings_eq_and_crossfade_validation() {
        let mut settings = Settings::default();
        assert!(!settings.eq_enabled);
        assert_eq!(settings.eq_preset, "flat");
        assert_eq!(settings.eq_bands.len(), 10);
        assert_eq!(settings.crossfade_sec, 0);
        assert!(settings.autoplay_enabled);

        let autoplay_off = SettingsPatch {
            autoplay_enabled: Some(false),
            sponsorblock_enabled: Some(false),
            loudness_norm_enabled: Some(true),
            ..Default::default()
        };
        apply_settings_patch(&mut settings, autoplay_off).expect("autoplay patch");
        assert!(!settings.autoplay_enabled);
        assert!(!settings.sponsorblock_enabled);
        assert!(settings.loudness_norm_enabled);

        let valid_patch = SettingsPatch {
            eq_enabled: Some(true),
            eq_preset: Some("Bass-Boost".to_string()),
            eq_bands: Some(vec![15.0, 5.0, 4.0, 2.0, 0.0, 0.0, 1.0, 2.0, 2.5, -18.0]),
            crossfade_sec: Some(6),
            ..Default::default()
        };
        apply_settings_patch(&mut settings, valid_patch).expect("valid eq patch");
        assert!(settings.eq_enabled);
        assert_eq!(settings.eq_preset, "bass-boost");
        assert_eq!(settings.eq_bands[0], 12.0);
        assert_eq!(settings.eq_bands[9], -12.0);
        assert_eq!(settings.crossfade_sec, 6);

        let bad_preset = SettingsPatch {
            eq_preset: Some("invalid-mode".to_string()),
            ..Default::default()
        };
        assert!(apply_settings_patch(&mut settings, bad_preset).is_err());

        let bad_band_len = SettingsPatch {
            eq_bands: Some(vec![1.0, 2.0, 3.0]),
            ..Default::default()
        };
        assert!(apply_settings_patch(&mut settings, bad_band_len).is_err());

        let bad_band_nan = SettingsPatch {
            eq_bands: Some(vec![f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
            ..Default::default()
        };
        assert!(apply_settings_patch(&mut settings, bad_band_nan).is_err());

        let bad_crossfade = SettingsPatch {
            crossfade_sec: Some(13),
            ..Default::default()
        };
        assert!(apply_settings_patch(&mut settings, bad_crossfade).is_err());

        assert!(settings.discord_rpc_enabled);
        let valid_discord = SettingsPatch {
            discord_rpc_enabled: Some(false),
            discord_client_id: Some("123456789012345678".to_string()),
            ..Default::default()
        };
        apply_settings_patch(&mut settings, valid_discord).expect("valid discord settings");
        assert!(!settings.discord_rpc_enabled);
        assert_eq!(settings.discord_client_id, "123456789012345678");

        let bad_discord = SettingsPatch {
            discord_client_id: Some("not-a-snowflake".to_string()),
            ..Default::default()
        };
        assert!(apply_settings_patch(&mut settings, bad_discord).is_err());
    }
}
