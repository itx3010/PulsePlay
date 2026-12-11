use crate::bundled_deps;
use crate::models::Track;
use crate::store::JsonStore;

use futures_util::future::join_all;
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::process::Command;
use tokio::sync::{watch, Mutex};
use url::Url;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const MAX_YT_MAP_ENTRIES: usize = 2000;
const MAX_STREAM_CACHE_ENTRIES: usize = 500;
const MAX_PREFETCH_BATCH: usize = 4;
const STREAM_EXPIRY_SAFETY_MS: u64 = 5 * 60 * 1000;
const DEFAULT_STREAM_TTL_MS: u64 = 3 * 60 * 60 * 1000;
const NEGATIVE_YTDLP_TTL: Duration = Duration::from_secs(5);
const YTDLP_VERSION_TIMEOUT: Duration = Duration::from_secs(25);
const INNERTUBE_PLAYER_TIMEOUT: Duration = Duration::from_secs(4);
const INNERTUBE_SESSION_TIMEOUT: Duration = Duration::from_secs(4);
const INNERTUBE_SESSION_TTL: Duration = Duration::from_secs(25 * 60);
const INNERTUBE_FAILURE_TTL: Duration = Duration::from_secs(5 * 60);
const MAX_INNERTUBE_FAILED_IDS: usize = 512;
const MIN_PREFERRED_FULL_TRACK_MS: u64 = 45_000;
const YTDLP_EXTRACTOR_PROFILES: &[&str] = &[
    "youtube:skip=hls,dash,translated_subs",
    "youtube:player_client=android,web_safari;skip=hls,dash,translated_subs",
];

const VISIONOS_CLIENT_NAME: &str = "VISIONOS";
const VISIONOS_CLIENT_NAME_ID: &str = "101";
const VISIONOS_CLIENT_VERSION: &str = "1.02";
const VISIONOS_DEVICE_MAKE: &str = "Apple";
const VISIONOS_DEVICE_MODEL: &str = "RealityDevice17,1";
const VISIONOS_OS_NAME: &str = "visionOS";
const VISIONOS_OS_VERSION: &str = "26.5.23O471";
const VISIONOS_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const YOUTUBE_BASE_COOKIES: &str = "PREF=hl=en&tz=UTC; SOCS=CAI";

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn is_valid_youtube_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn sanitize_youtube_id(raw: &str, track_id: &str) -> String {
    let candidate = if !raw.is_empty() {
        raw
    } else {
        track_id.strip_prefix("yt_").unwrap_or_default()
    };
    if is_valid_youtube_id(candidate) {
        candidate.to_string()
    } else {
        String::new()
    }
}

fn is_combining_mark(ch: char) -> bool {
    matches!(
        ch,
        '\u{0300}'..='\u{036F}'
            | '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06ED}'
    )
}

pub fn normalize_key(input: &str) -> String {
    static PAREN_RE: OnceLock<Regex> = OnceLock::new();
    let re = PAREN_RE.get_or_init(|| Regex::new(r"\([^)]*\)|\[[^\]]*\]").unwrap());
    let lower = input.to_lowercase();
    let stripped = re.replace_all(&lower, " ");
    let mut out = String::with_capacity(stripped.len());
    let mut prev_space = true;
    for ch in stripped.chars() {
        if is_combining_mark(ch) {
            continue;
        }
        if ch.is_alphanumeric() {
            out.push(ch);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

pub fn make_track_key(id: &str, artist: &str, title: &str) -> String {
    if !id.is_empty() {
        return id.to_string();
    }
    let digest = Sha256::digest(format!("{artist}::{title}").as_bytes());
    let mut hex = String::with_capacity(24);
    for b in digest.iter().take(12) {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn make_yt_lookup_key(artist: &str, title: &str) -> String {
    let primary_artist = artist.split(',').next().unwrap_or(artist);
    format!("{}::{}", normalize_key(primary_artist), normalize_key(title))
}

fn mime_from_ext(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "webm" | ".webm" => "audio/webm",
        "opus" | ".opus" | "ogg" | ".ogg" => "audio/ogg",
        "mp3" | ".mp3" => "audio/mpeg",
        "flac" | ".flac" => "audio/flac",
        "wav" | ".wav" => "audio/wav",
        _ => "audio/mp4",
    }
}

fn parse_stream_expiry_ms(raw_url: &str) -> u64 {
    let fallback = now_ms() + DEFAULT_STREAM_TTL_MS;
    if let Ok(u) = Url::parse(raw_url) {
        for (k, v) in u.query_pairs() {
            if k == "expire" {
                if let Ok(sec) = v.parse::<u64>() {
                    let exp_ms = sec.saturating_mul(1000).saturating_sub(STREAM_EXPIRY_SAFETY_MS);
                    if exp_ms > now_ms() {
                        return exp_ms;
                    }
                }
            }
        }
    }
    fallback
}

fn default_stream_headers() -> HashMap<String, String> {
    let mut h = HashMap::new();
    h.insert("User-Agent".to_string(), BROWSER_UA.to_string());
    h
}

pub fn is_playable_direct_stream_url(raw_url: &str) -> bool {
    let lower = raw_url.trim().to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return false;
    }
    if lower.contains(".m3u8")
        || lower.contains("manifest.googlevideo.com")
        || lower.contains("/api/manifest/")
    {
        return false;
    }
    true
}

pub fn normalize_stream_content_type(upstream_ct: Option<&str>, fallback_mime: &str) -> Option<String> {
    let fallback = if fallback_mime.trim().starts_with("audio/") {
        fallback_mime.trim()
    } else {
        "audio/mp4"
    };
    let Some(raw) = upstream_ct else {
        return Some(fallback.to_string());
    };
    let mime = raw.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if mime.is_empty() || mime == "application/octet-stream" {
        return Some(fallback.to_string());
    }
    if mime.starts_with("audio/") || mime.starts_with("video/") {
        return Some(raw.trim().to_string());
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtDlpStatus {
    pub available: bool,
    pub version: String,
    #[serde(default)]
    pub bundled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StreamEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String, // "local" | "remote"
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub http_headers: HashMap<String, String>,
    #[serde(default)]
    pub file_path: String,
    #[serde(default)]
    pub mime_type: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub source_title: String,
    #[serde(default)]
    pub youtube_id: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub expires_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct YtMapEntry {
    #[serde(default)]
    youtube_id: String,
    #[serde(default)]
    source_title: String,
    #[serde(default)]
    updated_at: u64,
}

#[derive(Debug, Clone)]
struct LocalAudioItem {
    file_path: PathBuf,
    mime_type: String,
    title: String,
    norm_name: String,
}

#[derive(Debug, Clone)]
struct ExtractedItem {
    youtube_id: String,
    ext: String,
    duration_ms: u64,
    url: String,
    user_agent: String,
    source_title: String,
}

#[derive(Debug, Clone)]
pub struct ResolveInput {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub youtube_id: String,
}

type InflightResult = Option<Result<StreamEntry, String>>;
type InflightMap = HashMap<String, watch::Receiver<InflightResult>>;

struct InflightGuard {
    map: Arc<StdMutex<InflightMap>>,
    key: String,
    tx: Option<watch::Sender<InflightResult>>,
}

impl InflightGuard {
    fn complete(mut self, result: Result<StreamEntry, String>) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Some(result));
        }
        if let Ok(mut guard) = self.map.lock() {
            guard.remove(&self.key);
        }
    }
}

impl Drop for InflightGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Some(Err("Audio resolution task aborted.".to_string())));
        }
        if let Ok(mut guard) = self.map.lock() {
            guard.remove(&self.key);
        }
    }
}

struct CachedYtDlp {
    status: YtDlpStatus,
    program: PathBuf,
    checked_at: Instant,
}

#[derive(Debug, Clone)]
struct InnerTubeSession {
    visitor_data: String,
    cookie_header: String,
    fetched_at: Instant,
}

pub struct AudioResolver {
    http: Client,
    store: Option<Arc<JsonStore>>,
    yt_dlp_status: Mutex<Option<CachedYtDlp>>,
    resolved_program: RwLock<Option<PathBuf>>,
    stream_cache: RwLock<HashMap<String, StreamEntry>>,
    yt_map: RwLock<HashMap<String, YtMapEntry>>,
    local_index: RwLock<Vec<LocalAudioItem>>,
    innertube_failed_ids: RwLock<HashMap<String, Instant>>,
    innertube_session: RwLock<Option<InnerTubeSession>>,
    innertube_session_lock: Mutex<()>,
    inflight: Arc<StdMutex<InflightMap>>,
    prefetching: Arc<StdMutex<HashSet<String>>>,
    prefetch_lock: Arc<Mutex<()>>,
}

struct PrefetchGuard {
    set: Arc<StdMutex<HashSet<String>>>,
    keys: Vec<String>,
}

impl Drop for PrefetchGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.set.lock() {
            for k in &self.keys {
                guard.remove(k);
            }
        }
    }
}

impl AudioResolver {
    pub fn new(http: Client, store: Option<Arc<JsonStore>>) -> Self {
        let mut yt_map = HashMap::new();
        let mut stream_cache = HashMap::new();

        if let Some(st) = &store {
            let saved_yt: HashMap<String, YtMapEntry> = st.read("yt-map.json");
            for (k, v) in saved_yt.into_iter().take(MAX_YT_MAP_ENTRIES) {
                let has_title = k
                    .split_once("::")
                    .map(|(_, t)| !t.trim().is_empty())
                    .unwrap_or(false);
                if has_title && is_valid_youtube_id(&v.youtube_id) {
                    yt_map.insert(k, v);
                }
            }

            let now = now_ms();
            let saved_streams: HashMap<String, StreamEntry> = st.read("stream-cache.json");
            for (k, mut v) in saved_streams.into_iter().take(MAX_STREAM_CACHE_ENTRIES) {
                if v.kind == "remote" && !v.url.is_empty() && v.expires_at > now {
                    if v.http_headers.is_empty() {
                        v.http_headers = default_stream_headers();
                    }
                    stream_cache.insert(k, v);
                }
            }
        }

        Self {
            http,
            store,
            yt_dlp_status: Mutex::new(None),
            resolved_program: RwLock::new(None),
            stream_cache: RwLock::new(stream_cache),
            yt_map: RwLock::new(yt_map),
            local_index: RwLock::new(Vec::new()),
            innertube_failed_ids: RwLock::new(HashMap::new()),
            innertube_session: RwLock::new(None),
            innertube_session_lock: Mutex::new(()),
            inflight: Arc::new(StdMutex::new(HashMap::new())),
            prefetching: Arc::new(StdMutex::new(HashSet::new())),
            prefetch_lock: Arc::new(Mutex::new(())),
        }
    }

    async fn resolve_yt_dlp_program(&self) -> Result<PathBuf, String> {
        if let Ok(guard) = self.resolved_program.read() {
            if let Some(ref p) = *guard {
                if p == Path::new("yt-dlp") || p.is_file() {
                    return Ok(p.clone());
                }
            }
        }

        let data_dir = self.store.as_deref().map(|s| s.data_dir().to_path_buf());
        let resolved = tokio::task::spawn_blocking(move || {
            bundled_deps::resolve_yt_dlp(data_dir.as_deref())
        })
        .await
        .unwrap_or_else(|_| bundled_deps::ResolvedYtDlp::SystemPath(PathBuf::from("yt-dlp")));

        match resolved {
            bundled_deps::ResolvedYtDlp::Bundled(p) | bundled_deps::ResolvedYtDlp::Sibling(p) => {
                if let Ok(mut guard) = self.resolved_program.write() {
                    *guard = Some(p.clone());
                }
                Ok(p)
            }
            bundled_deps::ResolvedYtDlp::SystemPath(_) => {
                let (status, program) = self.check_yt_dlp_inner().await;
                if !status.available {
                    return Err("yt-dlp is required to stream audio tracks (or configure a Local Music Folder in Settings).".to_string());
                }
                Ok(program)
            }
        }
    }

    async fn check_yt_dlp_inner(&self) -> (YtDlpStatus, PathBuf) {
        let mut guard = self.yt_dlp_status.lock().await;
        if let Some(cached) = guard.as_ref() {
            let program_still_valid = cached.program == Path::new("yt-dlp") || cached.program.is_file();
            if program_still_valid
                && (cached.status.available || cached.checked_at.elapsed() < NEGATIVE_YTDLP_TTL)
            {
                return (cached.status.clone(), cached.program.clone());
            }
        }

        let data_dir = self.store.as_deref().map(|s| s.data_dir().to_path_buf());
        let resolved = tokio::task::spawn_blocking(move || {
            bundled_deps::resolve_yt_dlp(data_dir.as_deref())
        })
        .await
        .unwrap_or_else(|_| bundled_deps::ResolvedYtDlp::SystemPath(PathBuf::from("yt-dlp")));

        let program = resolved.program().to_path_buf();
        let bundled = resolved.is_bundled();

        let mut cmd = Command::new(&program);
        cmd.arg("--version")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let status = match tokio::time::timeout(YTDLP_VERSION_TIMEOUT, cmd.output()).await {
            Ok(Ok(out)) if out.status.success() => YtDlpStatus {
                available: true,
                version: String::from_utf8_lossy(&out.stdout).trim().to_string(),
                bundled,
            },
            _ => YtDlpStatus {
                available: false,
                version: String::new(),
                bundled: false,
            },
        };
        if status.available {
            if let Ok(mut rp) = self.resolved_program.write() {
                *rp = Some(program.clone());
            }
        }
        *guard = Some(CachedYtDlp {
            status: status.clone(),
            program: program.clone(),
            checked_at: Instant::now(),
        });
        (status, program)
    }

    pub async fn check_yt_dlp(&self) -> YtDlpStatus {
        self.check_yt_dlp_inner().await.0
    }

    pub fn cached_yt_dlp_status(&self) -> YtDlpStatus {
        if let Ok(guard) = self.yt_dlp_status.try_lock() {
            if let Some(cached) = guard.as_ref() {
                return cached.status.clone();
            }
        }
        if let Ok(guard) = self.resolved_program.read() {
            if guard.is_some() {
                return YtDlpStatus {
                    available: true,
                    version: String::new(),
                    bundled: bundled_deps::has_bundled_yt_dlp(),
                };
            }
        }
        let has_bundled = bundled_deps::has_bundled_yt_dlp();
        let has_extracted = self
            .store
            .as_deref()
            .map(|s| s.data_dir().join("bin").join(bundled_deps::YTDLP_BINARY_NAME).is_file())
            .unwrap_or(false);
        let has_sibling = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(bundled_deps::YTDLP_BINARY_NAME).is_file()))
            .unwrap_or(false);
        YtDlpStatus {
            available: has_bundled || has_extracted || has_sibling,
            version: String::new(),
            bundled: has_bundled || has_extracted,
        }
    }

    pub fn local_track_count(&self) -> usize {
        self.local_index.read().map(|v| v.len()).unwrap_or(0)
    }

    pub fn index_local_folder(&self, folder_path: &str) -> usize {
        let trimmed = folder_path.trim();
        let mut items = Vec::new();
        if !trimmed.is_empty() {
            let root = Path::new(trimmed);
            if root.is_dir() {
                walk_audio_dir(root, 0, &mut items);
            }
        }
        let count = items.len();
        if let Ok(mut guard) = self.local_index.write() {
            *guard = items;
        }
        count
    }

    fn find_local_match(&self, artist: &str, title: &str) -> Option<LocalAudioItem> {
        let norm_title = normalize_key(title);
        if norm_title.is_empty() {
            return None;
        }
        let primary_artist = artist.split(',').next().unwrap_or(artist);
        let norm_artist = normalize_key(primary_artist);

        let guard = self.local_index.read().ok()?;
        let mut best: Option<LocalAudioItem> = None;
        let mut best_score = 0u32;
        for item in guard.iter() {
            if !item.norm_name.contains(&norm_title) {
                continue;
            }
            let mut score = 2u32;
            if !norm_artist.is_empty() && item.norm_name.contains(&norm_artist) {
                score += 3;
            }
            if !norm_artist.is_empty() && item.norm_name == format!("{norm_artist} {norm_title}") {
                score += 2;
            }
            if score > best_score {
                best_score = score;
                best = Some(item.clone());
            }
        }
        best
    }

    fn persist_yt_map(&self) {
        let Some(store) = &self.store else { return };
        let snapshot: HashMap<String, YtMapEntry> = match self.yt_map.write() {
            Ok(mut guard) => {
                if guard.len() > MAX_YT_MAP_ENTRIES {
                    let mut all: Vec<(String, YtMapEntry)> = guard.drain().collect();
                    all.sort_by_key(|(_, v)| std::cmp::Reverse(v.updated_at));
                    all.truncate(MAX_YT_MAP_ENTRIES);
                    for (k, v) in all {
                        guard.insert(k, v);
                    }
                }
                guard.clone()
            }
            Err(_) => return,
        };
        let store = Arc::clone(store);
        tokio::task::spawn_blocking(move || {
            let _ = store.write("yt-map.json", &snapshot);
        });
    }

    fn persist_stream_cache(&self) {
        let Some(store) = &self.store else { return };
        let now = now_ms();
        let snapshot: HashMap<String, StreamEntry> = match self.stream_cache.write() {
            Ok(mut guard) => {
                guard.retain(|_, v| v.expires_at > now);
                let mut remotes: Vec<(String, StreamEntry)> = guard
                    .iter()
                    .filter(|(_, v)| v.kind == "remote" && !v.url.is_empty())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if remotes.len() > MAX_STREAM_CACHE_ENTRIES {
                    remotes.sort_by_key(|(_, v)| std::cmp::Reverse(v.expires_at));
                    let drop_keys: Vec<String> = remotes
                        .iter()
                        .skip(MAX_STREAM_CACHE_ENTRIES)
                        .map(|(k, _)| k.clone())
                        .collect();
                    for k in drop_keys {
                        guard.remove(&k);
                    }
                    remotes.truncate(MAX_STREAM_CACHE_ENTRIES);
                }
                remotes.into_iter().collect()
            }
            Err(_) => return,
        };
        let store = Arc::clone(store);
        tokio::task::spawn_blocking(move || {
            let _ = store.write("stream-cache.json", &snapshot);
        });
    }

    pub async fn lookup_youtube_id(&self, artist: &str, title: &str) -> Option<String> {
        let lookup_key = make_yt_lookup_key(artist, title);
        let has_title = lookup_key
            .split_once("::")
            .map(|(_, t)| !t.is_empty())
            .unwrap_or(false);
        if !has_title {
            return None;
        }
        if let Ok(guard) = self.yt_map.read() {
            if let Some(hit) = guard.get(&lookup_key) {
                if is_valid_youtube_id(&hit.youtube_id) {
                    return Some(hit.youtube_id.clone());
                }
            }
        }

        let query = format!("{artist} - {title} audio").trim().to_string();
        let body = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250101.00.00",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "query": query
        });

        let res = tokio::time::timeout(
            Duration::from_secs(6),
            self.http
                .post("https://www.youtube.com/youtubei/v1/search?prettyPrint=false")
                .header("Content-Type", "application/json")
                .header("User-Agent", BROWSER_UA)
                .json(&body)
                .send(),
        )
        .await
        .ok()?
        .ok()?;

        if !res.status().is_success() {
            return None;
        }
        let json: Value = res.json().await.ok()?;
        let (yt_id, src_title) = find_first_video_renderer(&json)?;
        if !is_valid_youtube_id(&yt_id) {
            return None;
        }

        if let Ok(mut guard) = self.yt_map.write() {
            guard.insert(
                lookup_key,
                YtMapEntry {
                    youtube_id: yt_id.clone(),
                    source_title: src_title,
                    updated_at: now_ms(),
                },
            );
        }
        self.persist_yt_map();
        Some(yt_id)
    }

    pub fn mark_innertube_failed(&self, youtube_id: &str) {
        if !is_valid_youtube_id(youtube_id) {
            return;
        }
        if let Ok(mut guard) = self.innertube_failed_ids.write() {
            guard.retain(|_, ts| ts.elapsed() < INNERTUBE_FAILURE_TTL);
            if guard.len() >= MAX_INNERTUBE_FAILED_IDS {
                if let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, ts)| *ts)
                    .map(|(k, _)| k.clone())
                {
                    guard.remove(&oldest_key);
                }
            }
            guard.insert(youtube_id.to_string(), Instant::now());
        }
    }

    fn is_innertube_failed(&self, youtube_id: &str) -> bool {
        let Ok(guard) = self.innertube_failed_ids.read() else {
            return false;
        };
        guard
            .get(youtube_id)
            .is_some_and(|ts| ts.elapsed() < INNERTUBE_FAILURE_TTL)
    }

    pub fn invalidate_innertube_session(&self) {
        if let Ok(mut guard) = self.innertube_session.write() {
            *guard = None;
        }
    }

    pub async fn warm_innertube_session(&self) {
        let _ = self.get_innertube_session(false).await;
    }

    async fn fetch_fresh_innertube_session(&self) -> Option<InnerTubeSession> {
        let resp = tokio::time::timeout(
            INNERTUBE_SESSION_TIMEOUT,
            self.http
                .get("https://www.youtube.com/sw.js_data")
                .header("User-Agent", VISIONOS_USER_AGENT)
                .header("Cookie", YOUTUBE_BASE_COOKIES)
                .send(),
        )
        .await
        .ok()?
        .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let cookie_header = build_innertube_cookie_header(resp.headers());
        let raw = tokio::time::timeout(INNERTUBE_SESSION_TIMEOUT, resp.text())
            .await
            .ok()?
            .ok()?;
        let visitor_data = parse_sw_js_data_visitor_id(&raw)?;
        Some(InnerTubeSession {
            visitor_data,
            cookie_header,
            fetched_at: Instant::now(),
        })
    }

    async fn get_innertube_session(&self, force_refresh: bool) -> Option<InnerTubeSession> {
        if !force_refresh {
            if let Ok(guard) = self.innertube_session.read() {
                if let Some(ref s) = *guard {
                    if s.fetched_at.elapsed() < INNERTUBE_SESSION_TTL {
                        return Some(s.clone());
                    }
                }
            }
        }
        let _refresh_guard = self.innertube_session_lock.lock().await;
        if !force_refresh {
            if let Ok(guard) = self.innertube_session.read() {
                if let Some(ref s) = *guard {
                    if s.fetched_at.elapsed() < INNERTUBE_SESSION_TTL {
                        return Some(s.clone());
                    }
                }
            }
        }
        let fresh = self.fetch_fresh_innertube_session().await?;
        if let Ok(mut guard) = self.innertube_session.write() {
            *guard = Some(fresh.clone());
        }
        Some(fresh)
    }

    async fn extract_with_innertube(&self, video_id: &str) -> Option<ExtractedItem> {
        if !is_valid_youtube_id(video_id) || self.is_innertube_failed(video_id) {
            return None;
        }
        for attempt in 0..2 {
            let Some(session) = self.get_innertube_session(attempt > 0).await else {
                return None;
            };
            let body = json!({
                "context": {
                    "client": {
                        "clientName": VISIONOS_CLIENT_NAME,
                        "clientVersion": VISIONOS_CLIENT_VERSION,
                        "deviceMake": VISIONOS_DEVICE_MAKE,
                        "deviceModel": VISIONOS_DEVICE_MODEL,
                        "userAgent": VISIONOS_USER_AGENT,
                        "osName": VISIONOS_OS_NAME,
                        "osVersion": VISIONOS_OS_VERSION,
                        "hl": "en",
                        "timeZone": "UTC",
                        "utcOffsetMinutes": 0,
                        "visitorData": session.visitor_data
                    }
                },
                "videoId": video_id,
                "playbackContext": {
                    "contentPlaybackContext": {
                        "html5Preference": "HTML5_PREF_WANTS"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            });

            let resp = match tokio::time::timeout(
                INNERTUBE_PLAYER_TIMEOUT,
                self.http
                    .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
                    .header("Content-Type", "application/json")
                    .header("User-Agent", VISIONOS_USER_AGENT)
                    .header("X-Youtube-Client-Name", VISIONOS_CLIENT_NAME_ID)
                    .header("X-Youtube-Client-Version", VISIONOS_CLIENT_VERSION)
                    .header("Origin", "https://www.youtube.com")
                    .header("X-Goog-Visitor-Id", &session.visitor_data)
                    .header("Cookie", &session.cookie_header)
                    .json(&body)
                    .send(),
            )
            .await
            {
                Ok(Ok(r)) if r.status().is_success() => r,
                _ => return None,
            };

            let Ok(Ok(payload)) =
                tokio::time::timeout(INNERTUBE_PLAYER_TIMEOUT, resp.json::<Value>()).await
            else {
                return None;
            };

            if let Some(item) =
                parse_innertube_player_response(video_id, &payload, VISIONOS_USER_AGENT)
            {
                return Some(item);
            }

            let status = payload
                .pointer("/playabilityStatus/status")
                .and_then(Value::as_str)
                .unwrap_or("");
            if status == "OK" {
                return None;
            }
            self.invalidate_innertube_session();
        }
        None
    }

    async fn extract_with_yt_dlp(&self, targets: &[String]) -> Result<Vec<ExtractedItem>, String> {
        let mut last_err = String::new();
        for profile in YTDLP_EXTRACTOR_PROFILES {
            match self.extract_with_yt_dlp_profile(targets, profile).await {
                Ok(items) if !items.is_empty() => return Ok(items),
                Ok(_) => {
                    last_err = "yt-dlp returned no playable direct audio stream.".to_string();
                }
                Err(e) => {
                    last_err = e;
                }
            }
        }
        Err(if last_err.is_empty() {
            "yt-dlp could not resolve a playable audio stream.".to_string()
        } else {
            last_err
        })
    }

    async fn extract_with_yt_dlp_profile(
        &self,
        targets: &[String],
        extractor_args: &str,
    ) -> Result<Vec<ExtractedItem>, String> {
        let program = self.resolve_yt_dlp_program().await?;

        let mut cmd = Command::new(&program);
        cmd.args([
            "--no-playlist",
            "--no-warnings",
            "--ignore-config",
            "--extractor-args",
            extractor_args,
            "-f",
            "bestaudio[ext=m4a][protocol^=http][protocol!=m3u8][protocol!=m3u8_native]/bestaudio[ext=webm][protocol^=http][protocol!=m3u8][protocol!=m3u8_native]/bestaudio[protocol^=http][protocol!=m3u8][protocol!=m3u8_native]/best[ext=mp4][protocol^=http]",
            "--print",
            "%(id)s\t%(ext)s\t%(duration)s\t%(url)s\t%(http_headers.User-Agent)s\t%(title)s",
        ])
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .kill_on_drop(true);
        let multi_or_search = targets.len() > 1 || targets.iter().any(|t| t.starts_with("ytsearch"));
        if multi_or_search {
            cmd.arg("--ignore-errors");
        }
        cmd.arg("--");
        for t in targets {
            cmd.arg(t);
        }
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = tokio::time::timeout(Duration::from_secs(25), cmd.output())
            .await
            .map_err(|_| "yt-dlp timed out while resolving audio stream.".to_string())?
            .map_err(|e| format!("Failed launching yt-dlp: {e}"))?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        if !output.status.success() && !(multi_or_search && !stdout.trim().is_empty()) {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("yt-dlp exited with {}", output.status)
            } else {
                stderr
            });
        }

        let mut parsed = Vec::new();
        for raw_line in stdout.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 4 || !is_playable_direct_stream_url(parts[3]) {
                continue;
            }
            let dur_ms = parts[2]
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| (v * 1000.0).round() as u64)
                .unwrap_or(0);
            let ua_raw = parts.get(4).copied().unwrap_or("").trim();
            let user_agent = if ua_raw.is_empty() || ua_raw.eq_ignore_ascii_case("na") {
                BROWSER_UA.to_string()
            } else {
                ua_raw.to_string()
            };
            let source_title = if parts.len() > 5 {
                parts[5..].join("\t")
            } else {
                String::new()
            };
            parsed.push(ExtractedItem {
                youtube_id: parts[0].to_string(),
                ext: parts[1].to_string(),
                duration_ms: dur_ms,
                url: parts[3].to_string(),
                user_agent,
                source_title,
            });
        }
        Ok(parsed)
    }

    fn insert_remote_entry(
        &self,
        key: &str,
        extracted: &ExtractedItem,
        title: &str,
        artist: &str,
        fallback_yt_id: &str,
    ) -> StreamEntry {
        let mut headers = default_stream_headers();
        if !extracted.user_agent.trim().is_empty() {
            headers.insert("User-Agent".to_string(), extracted.user_agent.clone());
        }
        let entry = StreamEntry {
            id: key.to_string(),
            kind: "remote".to_string(),
            url: extracted.url.clone(),
            http_headers: headers,
            file_path: String::new(),
            mime_type: mime_from_ext(&extracted.ext).to_string(),
            duration_ms: extracted.duration_ms,
            source_title: if !extracted.source_title.is_empty() {
                extracted.source_title.clone()
            } else {
                title.to_string()
            },
            youtube_id: if !extracted.youtube_id.is_empty() {
                extracted.youtube_id.clone()
            } else {
                fallback_yt_id.to_string()
            },
            artist: artist.to_string(),
            title: title.to_string(),
            expires_at: parse_stream_expiry_ms(&extracted.url),
        };
        if let Ok(mut guard) = self.stream_cache.write() {
            guard.insert(key.to_string(), entry.clone());
        }
        entry
    }

    pub async fn search_tracks_yt_dlp(&self, query: &str, limit: usize) -> Result<Vec<Track>, String> {
        let program = self
            .resolve_yt_dlp_program()
            .await
            .map_err(|_| "yt-dlp is not available for live search.".to_string())?;
        let safe_limit = limit.clamp(1, 20);
        let search_arg = format!("ytsearch{safe_limit}:{}", query.trim());

        let mut cmd = Command::new(&program);
        cmd.args([
            "--flat-playlist",
            "--no-warnings",
            "--ignore-config",
            "--dump-single-json",
            "--",
            &search_arg,
        ])
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = tokio::time::timeout(Duration::from_secs(20), cmd.output())
            .await
            .map_err(|_| "yt-dlp search timed out".to_string())?
            .map_err(|e| format!("yt-dlp search failed: {e}"))?;
        if !out.status.success() {
            return Err("yt-dlp search returned non-zero status".to_string());
        }

        let data: Value =
            serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid yt-dlp JSON: {e}"))?;
        let entries = data
            .get("entries")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(entries
            .into_iter()
            .filter_map(|e| {
                let id = e.get("id")?.as_str()?.to_string();
                let title = e.get("title")?.as_str()?.to_string();
                let thumb = e
                    .get("thumbnails")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.last())
                    .and_then(|t| t.get("url"))
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
                let dur = e
                    .get("duration")
                    .and_then(Value::as_f64)
                    .map(|s| (s * 1000.0).round() as u64)
                    .unwrap_or(0);
                Some(Track {
                    id: format!("yt_{id}"),
                    title,
                    artist: e
                        .get("channel")
                        .or_else(|| e.get("uploader"))
                        .and_then(Value::as_str)
                        .unwrap_or("YouTube Audio")
                        .to_string(),
                    album: "Search Result".to_string(),
                    duration_ms: dur,
                    image: thumb,
                    youtube_id: id,
                    source: "youtube".to_string(),
                    ..Track::default()
                })
            })
            .collect())
    }

    async fn resolve_uncached(&self, key: &str, input: ResolveInput) -> Result<StreamEntry, String> {
        let mut clean_yt_id = sanitize_youtube_id(&input.youtube_id, &input.id);
        if clean_yt_id.is_empty() && (!input.title.is_empty() || !input.artist.is_empty()) {
            if let Some(found) = self.lookup_youtube_id(&input.artist, &input.title).await {
                clean_yt_id = found;
            }
        }

        let mut extracted = None;
        if !clean_yt_id.is_empty() {
            extracted = self.extract_with_innertube(&clean_yt_id).await;
            if extracted.is_none() {
                let target = format!("https://www.youtube.com/watch?v={clean_yt_id}");
                if let Ok(list) = self.extract_with_yt_dlp(&[target]).await {
                    extracted = list.into_iter().next();
                }
            }
        }

        if extracted.is_none() {
            let search_target = format!("ytsearch3:{} - {} audio", input.artist, input.title);
            let list = self.extract_with_yt_dlp(&[search_target]).await?;
            extracted = pick_best_extracted_item(list);
            if let Some(ref ex) = extracted {
                let lookup_key = make_yt_lookup_key(&input.artist, &input.title);
                let has_title = lookup_key
                    .split_once("::")
                    .map(|(_, t)| !t.is_empty())
                    .unwrap_or(false);
                if has_title && is_valid_youtube_id(&ex.youtube_id) {
                    if let Ok(mut guard) = self.yt_map.write() {
                        guard.insert(
                            lookup_key,
                            YtMapEntry {
                                youtube_id: ex.youtube_id.clone(),
                                source_title: ex.source_title.clone(),
                                updated_at: now_ms(),
                            },
                        );
                    }
                    self.persist_yt_map();
                }
            }
        }

        let ex = extracted.ok_or_else(|| {
            format!(
                "No audio stream found for \"{} - {}\".",
                input.artist, input.title
            )
        })?;
        let entry = self.insert_remote_entry(key, &ex, &input.title, &input.artist, &clean_yt_id);
        self.persist_stream_cache();
        Ok(entry)
    }

    pub async fn resolve_track(self: &Arc<Self>, input: ResolveInput) -> Result<StreamEntry, String> {
        let key = make_track_key(&input.id, &input.artist, &input.title);

        if let Some(local) = self.find_local_match(&input.artist, &input.title) {
            let entry = StreamEntry {
                id: key.clone(),
                kind: "local".to_string(),
                url: String::new(),
                http_headers: HashMap::new(),
                file_path: local.file_path.to_string_lossy().to_string(),
                mime_type: local.mime_type,
                duration_ms: 0,
                source_title: local.title,
                youtube_id: String::new(),
                artist: input.artist,
                title: input.title,
                expires_at: now_ms() + 24 * 60 * 60 * 1000,
            };
            if let Ok(mut guard) = self.stream_cache.write() {
                guard.insert(key, entry.clone());
            }
            return Ok(entry);
        }

        if let Some(cached) = self.get_cached(&key) {
            return Ok(cached);
        }

        // Cancellation-safe, lost-wakeup-free inflight deduplication via watch channel + spawned task.
        let mut rx = {
            let mut map = self
                .inflight
                .lock()
                .map_err(|_| "Inflight lock poisoned".to_string())?;
            if let Some(existing_rx) = map.get(&key) {
                existing_rx.clone()
            } else {
                let (tx, rx) = watch::channel(None);
                map.insert(key.clone(), rx.clone());
                let resolver = Arc::clone(self);
                let inflight_map = Arc::clone(&self.inflight);
                let key_clone = key.clone();
                tokio::spawn(async move {
                    let guard = InflightGuard {
                        map: inflight_map,
                        key: key_clone.clone(),
                        tx: Some(tx),
                    };
                    let res = resolver.resolve_uncached(&key_clone, input).await;
                    guard.complete(res);
                });
                rx
            }
        };

        let val = rx
            .wait_for(|v| v.is_some())
            .await
            .map_err(|_| "Audio resolution channel closed.".to_string())?
            .clone();
        val.unwrap_or_else(|| Err("Audio resolution failed.".to_string()))
    }

    pub fn has_active_user_resolve(&self) -> bool {
        self.inflight
            .lock()
            .map(|guard| !guard.is_empty())
            .unwrap_or(false)
    }

    pub async fn prefetch_tracks(self: &Arc<Self>, tracks: Vec<ResolveInput>) -> usize {
        if tracks.is_empty() || self.has_active_user_resolve() {
            return 0;
        }

        let _prefetch_slot = self.prefetch_lock.lock().await;
        if self.has_active_user_resolve() {
            return 0;
        }

        let mut pending = Vec::new();
        let mut seen = HashSet::new();
        for t in tracks {
            if t.id.is_empty() && t.title.is_empty() {
                continue;
            }
            let key = make_track_key(&t.id, &t.artist, &t.title);
            if !seen.insert(key.clone()) {
                continue;
            }
            if self.get_cached(&key).is_some() {
                continue;
            }
            if self.find_local_match(&t.artist, &t.title).is_some() {
                let _ = self.resolve_track(t).await;
                continue;
            }
            pending.push((t, key));
            if pending.len() >= MAX_PREFETCH_BATCH {
                break;
            }
        }
        if pending.is_empty() {
            return 0;
        }

        let with_ids = join_all(pending.into_iter().map(|(t, key)| async move {
            let mut yt_id = sanitize_youtube_id(&t.youtube_id, &t.id);
            if yt_id.is_empty() && (!t.title.is_empty() || !t.artist.is_empty()) {
                if let Some(found) = self.lookup_youtube_id(&t.artist, &t.title).await {
                    yt_id = found;
                }
            }
            (t, key, yt_id)
        }))
        .await;

        let mut batch_items: Vec<(ResolveInput, String, String)> = Vec::new();
        let mut reserved_keys: Vec<String> = Vec::new();
        {
            let inflight_guard = self.inflight.lock().ok();
            let mut prefetch_guard = self.prefetching.lock().ok();
            for (t, key, yt_id) in with_ids {
                if yt_id.is_empty() || self.get_cached(&key).is_some() {
                    continue;
                }
                if inflight_guard
                    .as_ref()
                    .map(|m| m.contains_key(&key))
                    .unwrap_or(false)
                {
                    continue;
                }
                if let Some(ref mut pf) = prefetch_guard {
                    if !pf.insert(key.clone()) {
                        continue;
                    }
                    reserved_keys.push(key.clone());
                }
                batch_items.push((t, key, yt_id));
            }
        }
        let _prefetch_guard = PrefetchGuard {
            set: Arc::clone(&self.prefetching),
            keys: reserved_keys,
        };

        if batch_items.is_empty() || self.has_active_user_resolve() {
            return 0;
        }

        let mut ok_count = 0usize;
        let mut fallback_items = Vec::new();
        for (t, key, yt_id) in batch_items {
            if self.has_active_user_resolve() {
                break;
            }
            if self.get_cached(&key).is_some() {
                continue;
            }
            if let Some(ex) = self.extract_with_innertube(&yt_id).await {
                let _ = self.insert_remote_entry(&key, &ex, &t.title, &t.artist, &yt_id);
                ok_count += 1;
            } else {
                fallback_items.push((t, key, yt_id));
            }
        }

        if !fallback_items.is_empty() && !self.has_active_user_resolve() {
            let urls: Vec<String> = fallback_items
                .iter()
                .map(|(_, _, yt_id)| format!("https://www.youtube.com/watch?v={yt_id}"))
                .collect();

            let extracted_res = self
                .extract_with_yt_dlp_profile(&urls, YTDLP_EXTRACTOR_PROFILES[0])
                .await;
            let mut by_id: HashMap<String, ExtractedItem> = match extracted_res {
                Ok(list) => list.into_iter().map(|e| (e.youtube_id.clone(), e)).collect(),
                Err(_) => HashMap::new(),
            };

            for (t, key, yt_id) in fallback_items {
                if self.get_cached(&key).is_some() {
                    continue;
                }
                if let Some(ex) = by_id.remove(&yt_id) {
                    let _ = self.insert_remote_entry(&key, &ex, &t.title, &t.artist, &yt_id);
                    ok_count += 1;
                }
            }
        }
        if ok_count > 0 {
            self.persist_stream_cache();
        }
        ok_count
    }

    pub fn invalidate_yt_map(&self, artist: &str, title: &str) {
        let lookup_key = make_yt_lookup_key(artist, title);
        if lookup_key.is_empty() {
            return;
        }
        let removed = if let Ok(mut guard) = self.yt_map.write() {
            guard.remove(&lookup_key).is_some()
        } else {
            false
        };
        if removed {
            self.persist_yt_map();
        }
    }

    pub fn invalidate_stream(&self, id: &str, expected_url: Option<&str>) {
        if id.is_empty() {
            return;
        }
        let removed = if let Ok(mut guard) = self.stream_cache.write() {
            let should_remove = match guard.get(id) {
                Some(entry) => match expected_url {
                    Some(exp) => entry.url == exp,
                    None => true,
                },
                None => false,
            };
            if should_remove {
                guard.remove(id);
                true
            } else {
                false
            }
        } else {
            false
        };
        if removed {
            self.persist_stream_cache();
        }
    }

    pub fn get_cached(&self, id: &str) -> Option<StreamEntry> {
        let guard = self.stream_cache.read().ok()?;
        let entry = guard.get(id)?;
        if now_ms() >= entry.expires_at {
            return None;
        }
        Some(entry.clone())
    }
}

fn walk_audio_dir(dir: &Path, depth: usize, out: &mut Vec<LocalAudioItem>) {
    if depth > 6 || out.len() >= 10_000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if out.len() >= 10_000 {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            walk_audio_dir(&path, depth + 1, out);
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| format!(".{}", s.to_lowercase()))
                .unwrap_or_default();
            if matches!(
                ext.as_str(),
                ".mp3" | ".m4a" | ".mp4" | ".flac" | ".wav" | ".ogg" | ".opus" | ".webm"
            ) {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                let norm_name = normalize_key(&stem);
                out.push(LocalAudioItem {
                    file_path: path,
                    mime_type: mime_from_ext(&ext).to_string(),
                    title: stem,
                    norm_name,
                });
            }
        }
    }
}

fn find_first_video_renderer(val: &Value) -> Option<(String, String)> {
    match val {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(vid) = vr.get("videoId").and_then(Value::as_str) {
                    if is_valid_youtube_id(vid) {
                        let title = vr
                            .pointer("/title/runs/0/text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        return Some((vid.to_string(), title));
                    }
                }
            }
            for v in map.values() {
                if let Some(hit) = find_first_video_renderer(v) {
                    return Some(hit);
                }
            }
            None
        }
        Value::Array(arr) => {
            for v in arr {
                if let Some(hit) = find_first_video_renderer(v) {
                    return Some(hit);
                }
            }
            None
        }
        _ => None,
    }
}

fn pick_best_extracted_item(items: Vec<ExtractedItem>) -> Option<ExtractedItem> {
    if let Some(pos) = items
        .iter()
        .position(|item| item.duration_ms >= MIN_PREFERRED_FULL_TRACK_MS)
    {
        return items.into_iter().nth(pos);
    }
    items.into_iter().next()
}

fn parse_u64_field(val: Option<&Value>) -> Option<u64> {
    let v = val?;
    if let Some(n) = v.as_u64() {
        return Some(n);
    }
    if let Some(f) = v.as_f64().filter(|x| x.is_finite() && *x >= 0.0) {
        return Some(f.round() as u64);
    }
    v.as_str()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|x| x.is_finite() && *x >= 0.0)
        .map(|x| x.round() as u64)
}

fn parse_sw_js_data_visitor_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim_start();
    let body = trimmed.strip_prefix(")]}'").unwrap_or(trimmed).trim_start();
    let json: Value = serde_json::from_str(body).ok()?;
    let vd = json
        .pointer("/0/2/0/0/13")
        .and_then(Value::as_str)?
        .trim();
    if vd.len() < 16 {
        return None;
    }
    Some(vd.to_string())
}

fn build_innertube_cookie_header(headers: &reqwest::header::HeaderMap) -> String {
    let mut parts: Vec<String> = vec!["PREF=hl=en&tz=UTC".to_string(), "SOCS=CAI".to_string()];
    for val in headers.get_all(reqwest::header::SET_COOKIE) {
        if let Ok(raw) = val.to_str() {
            if let Some(pair) = raw.split(';').next().map(str::trim).filter(|s| s.contains('=')) {
                parts.push(pair.to_string());
            }
        }
    }
    parts.join("; ")
}

fn ext_from_innertube_mime(mime_lower: &str) -> &'static str {
    if mime_lower.starts_with("audio/webm") {
        "webm"
    } else if mime_lower.starts_with("audio/ogg") {
        "ogg"
    } else {
        "m4a"
    }
}

fn parse_innertube_player_response(
    video_id: &str,
    json: &Value,
    user_agent: &str,
) -> Option<ExtractedItem> {
    let status = json
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)?;
    if status != "OK" {
        return None;
    }

    let formats = json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)?;

    let mut best: Option<((bool, u8, u64), &Value, String, &'static str)> = None;
    for fmt in formats {
        let Some(url) = fmt.get("url").and_then(Value::as_str) else {
            continue;
        };
        if !is_playable_direct_stream_url(url) {
            continue;
        }
        let Some(mime) = fmt.get("mimeType").and_then(Value::as_str) else {
            continue;
        };
        let mime_lower = mime.trim().to_ascii_lowercase();
        if !mime_lower.starts_with("audio/") {
            continue;
        }

        let is_default_audio = fmt
            .get("audioTrack")
            .and_then(|t| t.get("audioIsDefault"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let is_mp4 = mime_lower.starts_with("audio/mp4");
        let is_aac_lc = is_mp4
            && (mime_lower.contains("mp4a.40.2")
                || fmt.get("itag").and_then(Value::as_u64) == Some(140));
        let rank: u8 = if is_aac_lc {
            4
        } else if is_mp4 {
            3
        } else if mime_lower.starts_with("audio/webm") {
            2
        } else {
            1
        };
        let bitrate = parse_u64_field(fmt.get("averageBitrate"))
            .or_else(|| parse_u64_field(fmt.get("bitrate")))
            .unwrap_or(0);
        let score = (is_default_audio, rank, bitrate);

        let replace = match &best {
            Some((best_score, _, _, _)) => score > *best_score,
            None => true,
        };
        if replace {
            let ext = ext_from_innertube_mime(&mime_lower);
            best = Some((score, fmt, url.to_string(), ext));
        }
    }

    let (_, chosen_fmt, url, ext) = best?;
    let length_sec_ms = parse_u64_field(json.pointer("/videoDetails/lengthSeconds"))
        .map(|s| s.saturating_mul(1000))
        .unwrap_or(0);
    let approx_ms = parse_u64_field(chosen_fmt.get("approxDurationMs")).unwrap_or(0);
    let duration_ms = if length_sec_ms > 0 {
        length_sec_ms
    } else {
        approx_ms
    };
    let source_title = json
        .pointer("/videoDetails/title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let resolved_id = json
        .pointer("/videoDetails/videoId")
        .and_then(Value::as_str)
        .filter(|s| is_valid_youtube_id(s))
        .unwrap_or(video_id)
        .to_string();
    let ua = if user_agent.trim().is_empty() {
        BROWSER_UA.to_string()
    } else {
        user_agent.to_string()
    };

    Some(ExtractedItem {
        youtube_id: resolved_id,
        ext: ext.to_string(),
        duration_ms,
        url,
        user_agent: ua,
        source_title,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        build_innertube_cookie_header, is_playable_direct_stream_url,
        normalize_stream_content_type, parse_innertube_player_response,
        parse_sw_js_data_visitor_id, pick_best_extracted_item, AudioResolver, ExtractedItem,
        ResolveInput, VISIONOS_CLIENT_NAME, VISIONOS_CLIENT_NAME_ID, VISIONOS_CLIENT_VERSION,
        VISIONOS_USER_AGENT, YTDLP_EXTRACTOR_PROFILES, YTDLP_VERSION_TIMEOUT,
    };
    use reqwest::header::{HeaderMap, HeaderValue, SET_COOKIE};
    use serde_json::json;
    use std::sync::Arc;
    use tokio::sync::watch;

    #[test]
    fn test_playable_direct_stream_url_rejects_hls_manifests() {
        assert!(is_playable_direct_stream_url(
            "https://rr1---sn.googlevideo.com/videoplayback?itag=140&mime=audio%2Fmp4"
        ));
        assert!(!is_playable_direct_stream_url(
            "https://manifest.googlevideo.com/api/manifest/hls_playlist/expire/123/index.m3u8"
        ));
        assert!(!is_playable_direct_stream_url(
            "https://example.com/audio/master.m3u8?token=abc"
        ));
        assert!(!is_playable_direct_stream_url("not-a-url"));
    }

    #[test]
    fn test_normalize_stream_content_type_filters_non_audio_and_octet_stream() {
        assert_eq!(
            normalize_stream_content_type(Some("audio/mp4"), "audio/webm"),
            Some("audio/mp4".to_string())
        );
        assert_eq!(
            normalize_stream_content_type(Some("application/octet-stream"), "audio/mp4"),
            Some("audio/mp4".to_string())
        );
        assert_eq!(
            normalize_stream_content_type(None, "audio/webm"),
            Some("audio/webm".to_string())
        );
        assert_eq!(
            normalize_stream_content_type(Some("text/html; charset=utf-8"), "audio/mp4"),
            None
        );
        assert_eq!(
            normalize_stream_content_type(Some("application/vnd.apple.mpegurl"), "audio/mp4"),
            None
        );
    }

    #[test]
    fn test_ytdlp_profiles_and_full_track_selection() {
        assert!(YTDLP_VERSION_TIMEOUT.as_secs() >= 20);
        assert!(YTDLP_EXTRACTOR_PROFILES.len() >= 2);
        assert_eq!(
            YTDLP_EXTRACTOR_PROFILES[0],
            "youtube:skip=hls,dash,translated_subs"
        );
        assert!(!YTDLP_EXTRACTOR_PROFILES[0].contains("android_vr"));

        let short_clip = ExtractedItem {
            youtube_id: "short000001".to_string(),
            ext: "m4a".to_string(),
            duration_ms: 28_000,
            url: "https://rr1---sn.googlevideo.com/videoplayback?itag=140".to_string(),
            user_agent: "ua".to_string(),
            source_title: "Short clip".to_string(),
        };
        let full_track = ExtractedItem {
            youtube_id: "full0000002".to_string(),
            ext: "m4a".to_string(),
            duration_ms: 215_000,
            url: "https://rr2---sn.googlevideo.com/videoplayback?itag=140".to_string(),
            user_agent: "ua".to_string(),
            source_title: "Full song".to_string(),
        };
        let picked = pick_best_extracted_item(vec![short_clip, full_track]).expect("picked");
        assert_eq!(picked.youtube_id, "full0000002");
    }

    #[tokio::test]
    async fn test_prefetch_yields_when_user_resolve_inflight() {
        let resolver = Arc::new(AudioResolver::new(reqwest::Client::new(), None));
        assert!(!resolver.has_active_user_resolve());

        let (_tx, rx) = watch::channel(None);
        resolver
            .inflight
            .lock()
            .expect("inflight lock")
            .insert("active_track".to_string(), rx);
        assert!(resolver.has_active_user_resolve());

        let count = resolver
            .prefetch_tracks(vec![ResolveInput {
                id: "bg_track".to_string(),
                title: "Song".to_string(),
                artist: "Artist".to_string(),
                youtube_id: "dQw4w9WgXcQ".to_string(),
            }])
            .await;
        assert_eq!(count, 0);

        resolver
            .inflight
            .lock()
            .expect("inflight lock")
            .remove("active_track");
        assert!(!resolver.has_active_user_resolve());
    }

    #[test]
    fn test_innertube_visionos_config_and_response_parsing() {
        assert_eq!(VISIONOS_CLIENT_NAME, "VISIONOS");
        assert_eq!(VISIONOS_CLIENT_NAME_ID, "101");
        assert_eq!(VISIONOS_CLIENT_VERSION, "1.02");
        assert!(VISIONOS_USER_AGENT.contains("Safari"));

        let sw_raw = ")]}'\n[[null,null,[[[null,null,null,null,null,null,null,null,null,null,null,null,null,\"CgtDLWFoZjI4RHNTWSjy1e_YBjIKCgJKTxIEGgAgIw\"]]]]]";
        assert_eq!(
            parse_sw_js_data_visitor_id(sw_raw),
            Some("CgtDLWFoZjI4RHNTWSjy1e_YBjIKCgJKTxIEGgAgIw".to_string())
        );
        assert_eq!(parse_sw_js_data_visitor_id(")]}'\n[[null,null,[[[]]]]]"), None);

        let mut hdrs = HeaderMap::new();
        hdrs.append(SET_COOKIE, HeaderValue::from_static("YSC=abc123; Path=/; HttpOnly"));
        hdrs.append(SET_COOKIE, HeaderValue::from_static("GPS=1; Path=/"));
        let cookie = build_innertube_cookie_header(&hdrs);
        assert!(cookie.contains("PREF=hl=en&tz=UTC"));
        assert!(cookie.contains("SOCS=CAI"));
        assert!(cookie.contains("YSC=abc123"));
        assert!(cookie.contains("GPS=1"));

        let payload = json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": {
                "videoId": "dQw4w9WgXcQ",
                "title": "Rick Astley - Never Gonna Give You Up",
                "lengthSeconds": "213"
            },
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "itag": 251,
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "averageBitrate": 160000,
                        "url": "https://rr1---sn.googlevideo.com/videoplayback?itag=251"
                    },
                    {
                        "itag": 140,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "averageBitrate": 129000,
                        "url": "https://rr1---sn.googlevideo.com/videoplayback?itag=140"
                    },
                    {
                        "itag": 141,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "averageBitrate": 256000,
                        "audioTrack": { "audioIsDefault": false },
                        "url": "https://rr1---sn.googlevideo.com/videoplayback?itag=141&dub=1"
                    },
                    {
                        "itag": 18,
                        "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"",
                        "averageBitrate": 500000,
                        "url": "https://rr1---sn.googlevideo.com/videoplayback?itag=18"
                    }
                ]
            }
        });

        let parsed = parse_innertube_player_response("dQw4w9WgXcQ", &payload, VISIONOS_USER_AGENT)
            .expect("parsed stream");
        assert_eq!(parsed.youtube_id, "dQw4w9WgXcQ");
        assert_eq!(parsed.ext, "m4a");
        assert_eq!(parsed.duration_ms, 213_000);
        assert_eq!(parsed.user_agent, VISIONOS_USER_AGENT);
        assert_eq!(parsed.source_title, "Rick Astley - Never Gonna Give You Up");
        assert!(parsed.url.contains("itag=140"));
    }

    #[test]
    fn test_innertube_parser_rejects_non_ok_hls_and_cipher_only_and_falls_back_to_webm() {
        let non_ok = json!({
            "playabilityStatus": { "status": "LOGIN_REQUIRED" },
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 140,
                    "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                    "url": "https://rr1---sn.googlevideo.com/videoplayback?itag=140"
                }]
            }
        });
        assert!(parse_innertube_player_response("dQw4w9WgXcQ", &non_ok, "ua").is_none());

        let cipher_and_hls = json!({
            "playabilityStatus": { "status": "OK" },
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "itag": 140,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "signatureCipher": "s=abc&sp=sig&url=https%3A%2F%2Fexample.com"
                    },
                    {
                        "itag": 234,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "url": "https://manifest.googlevideo.com/api/manifest/hls_playlist/index.m3u8"
                    }
                ]
            }
        });
        assert!(parse_innertube_player_response("dQw4w9WgXcQ", &cipher_and_hls, "ua").is_none());

        let webm_only = json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": { "title": "Opus Track" },
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 251,
                    "mimeType": "audio/webm; codecs=\"opus\"",
                    "bitrate": 142000,
                    "approxDurationMs": "185400",
                    "url": "https://rr2---sn.googlevideo.com/videoplayback?itag=251"
                }]
            }
        });
        let parsed =
            parse_innertube_player_response("dQw4w9WgXcQ", &webm_only, "ua").expect("webm track");
        assert_eq!(parsed.ext, "webm");
        assert_eq!(parsed.duration_ms, 185_400);
        assert_eq!(parsed.source_title, "Opus Track");
    }

    #[test]
    fn test_innertube_failed_id_guard() {
        let resolver = AudioResolver::new(reqwest::Client::new(), None);
        assert!(!resolver.is_innertube_failed("dQw4w9WgXcQ"));
        resolver.mark_innertube_failed("not-valid");
        assert!(!resolver.is_innertube_failed("not-valid"));
        resolver.mark_innertube_failed("dQw4w9WgXcQ");
        assert!(resolver.is_innertube_failed("dQw4w9WgXcQ"));
    }
}
