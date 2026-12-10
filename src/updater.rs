use crate::bundled_deps::sha256_file;
use crate::spotify::iso_now;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering as CmpOrdering;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use url::Url;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PERIODIC_UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(4 * 60 * 60);
const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/itx3010/PulsePlay/releases/latest";
const TARGET_ASSET_NAME: &str = "PulsePlay.exe";
const MAX_UPDATE_BYTES: u64 = 200 * 1024 * 1024;
const MIN_LIVE_EXE_BYTES: u64 = 1024 * 1024;
const MAX_CHECKSUM_TEXT_BYTES: usize = 256 * 1024;
const ALLOWED_UPDATE_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "uploads.github.com",
];

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre_release: Option<String>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let stripped = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        if stripped.is_empty() || stripped.len() > 64 {
            return None;
        }
        let without_build = stripped.split('+').next().unwrap_or(stripped);
        let (core, pre) = match without_build.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p.to_ascii_lowercase())),
            Some(_) => return None,
            None => (without_build, None),
        };
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 {
            return None;
        }
        let major = parts[0].parse::<u64>().ok()?;
        let minor = parts[1].parse::<u64>().ok()?;
        let patch = parts[2].parse::<u64>().ok()?;
        Some(Self {
            major,
            minor,
            patch,
            pre_release: pre,
        })
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre_release, &other.pre_release) {
                (None, None) => CmpOrdering::Equal,
                (None, Some(_)) => CmpOrdering::Greater,
                (Some(_), None) => CmpOrdering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (SemVer::parse(current), SemVer::parse(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn sanitize_version_filename(version: &str) -> Option<String> {
    let parsed = SemVer::parse(version)?;
    let mut out = format!("{}.{}.{}", parsed.major, parsed.minor, parsed.patch);
    if let Some(pre) = parsed.pre_release {
        let clean: String = pre
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
            .take(24)
            .collect();
        if !clean.is_empty() {
            out.push('-');
            out.push_str(&clean);
        }
    }
    Some(out)
}

pub fn is_valid_sha256_hex(raw: &str) -> bool {
    raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_allowed_update_url(raw: &str) -> Option<Url> {
    let parsed = Url::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if ALLOWED_UPDATE_HOSTS.iter().any(|h| *h == host) {
        Some(parsed)
    } else {
        None
    }
}

pub fn parse_digest_sha256(digest: &str) -> Option<String> {
    let trimmed = digest.trim();
    let hex = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))
        .unwrap_or(trimmed)
        .trim();
    if is_valid_sha256_hex(hex) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn extract_sha256_for_asset(text: &str, asset_name: &str) -> Option<String> {
    let needle = asset_name.to_ascii_lowercase();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if !lower.contains(&needle) {
            continue;
        }
        for token in trimmed.split(|c: char| {
            c.is_whitespace() || matches!(c, '`' | '*' | ':' | '=' | '(' | ')' | '|' | ',' | ';')
        }) {
            if let Some(hex) = parse_digest_sha256(token) {
                return Some(hex);
            }
        }
    }
    let tokens: Vec<&str> = text
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.len() == 1 {
        if let Some(hex) = parse_digest_sha256(tokens[0]) {
            return Some(hex);
        }
    }
    None
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubReleaseAsset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubRelease {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<GithubReleaseAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedReleaseCandidate {
    pub version: String,
    pub release_url: String,
    pub release_notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub sha256: Option<String>,
    pub checksum_asset_url: Option<String>,
}

fn is_checksum_asset_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower == "pulseplay.exe.sha256"
        || lower == "sha256sums.txt"
        || lower == "sha256sums"
        || lower == "checksums.txt"
        || lower == "checksums.sha256"
        || (lower.contains("sha256") && lower.ends_with(".txt"))
}

pub fn parse_release_candidate(release: &GithubRelease) -> Result<ParsedReleaseCandidate, String> {
    if release.draft || release.prerelease {
        return Err("Latest release is a draft or prerelease.".to_string());
    }
    let clean_version = sanitize_version_filename(&release.tag_name)
        .ok_or_else(|| format!("Invalid release version tag: {}", release.tag_name))?;
    let exe_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(TARGET_ASSET_NAME))
        .ok_or_else(|| format!("Release {clean_version} has no {TARGET_ASSET_NAME} asset."))?;
    let asset_url = is_allowed_update_url(&exe_asset.browser_download_url)
        .ok_or_else(|| "Release asset URL is not an allow-listed HTTPS GitHub host.".to_string())?
        .to_string();
    let release_url = is_allowed_update_url(&release.html_url)
        .map(|u| u.to_string())
        .unwrap_or_else(|| {
            format!("https://github.com/itx3010/PulsePlay/releases/tag/v{clean_version}")
        });

    let mut sha256 = exe_asset
        .digest
        .as_deref()
        .and_then(parse_digest_sha256);
    if sha256.is_none() {
        sha256 = extract_sha256_for_asset(&release.body, &exe_asset.name);
    }

    let checksum_asset_url = release
        .assets
        .iter()
        .find(|a| is_checksum_asset_name(&a.name))
        .and_then(|a| is_allowed_update_url(&a.browser_download_url))
        .map(|u| u.to_string());

    let notes = release.body.trim().chars().take(1200).collect::<String>();

    Ok(ParsedReleaseCandidate {
        version: clean_version,
        release_url,
        release_notes: notes,
        asset_name: exe_asset.name.clone(),
        asset_url,
        asset_size: exe_asset.size,
        sha256,
        checksum_asset_url,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedUpdateMeta {
    pub version: String,
    pub file_name: String,
    pub sha256: String,
    pub release_url: String,
    pub release_notes: String,
    pub asset_size: u64,
    pub staged_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    pub state: String,
    pub latest_version: Option<String>,
    pub release_url: Option<String>,
    pub release_notes: String,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub sha256: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub checked_at: Option<String>,
    pub staged_ready: bool,
    pub error: Option<String>,
}

impl UpdateStatus {
    pub fn initial() -> Self {
        Self {
            current_version: APP_VERSION.to_string(),
            state: "idle".to_string(),
            latest_version: None,
            release_url: None,
            release_notes: String::new(),
            asset_name: None,
            asset_size: 0,
            sha256: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            checked_at: None,
            staged_ready: false,
            error: None,
        }
    }
}

#[derive(Debug, Clone)]
struct PendingCandidate {
    version: String,
    release_url: String,
    release_notes: String,
    asset_url: String,
    asset_size: u64,
    sha256: String,
}

pub struct UpdateManager {
    api_http: Client,
    download_http: Client,
    updates_dir: PathBuf,
    status: RwLock<UpdateStatus>,
    candidate: RwLock<Option<PendingCandidate>>,
    staged: RwLock<Option<StagedUpdateMeta>>,
    last_notified_version: RwLock<Option<String>>,
}

impl UpdateManager {
    pub fn new(data_dir: &Path) -> Result<Self, String> {
        let user_agent = format!("PulsePlay/{APP_VERSION}");
        let api_http = Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent(&user_agent)
            .build()
            .map_err(|e| format!("Failed creating update API client: {e}"))?;

        let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                attempt.stop()
            } else if is_allowed_update_url(attempt.url().as_str()).is_some() {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        let download_http = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(180))
            .redirect(redirect_policy)
            .user_agent(&user_agent)
            .build()
            .map_err(|e| format!("Failed creating update download client: {e}"))?;

        let updates_dir = data_dir.join("updates");
        let mut initial_status = UpdateStatus::initial();
        let loaded_staged = load_valid_staged_meta(&updates_dir, APP_VERSION);
        if let Some(ref meta) = loaded_staged {
            initial_status.state = "ready".to_string();
            initial_status.latest_version = Some(meta.version.clone());
            initial_status.release_url = Some(meta.release_url.clone());
            initial_status.release_notes = meta.release_notes.clone();
            initial_status.asset_name = Some(TARGET_ASSET_NAME.to_string());
            initial_status.asset_size = meta.asset_size;
            initial_status.sha256 = Some(meta.sha256.clone());
            initial_status.downloaded_bytes = meta.asset_size;
            initial_status.total_bytes = meta.asset_size;
            initial_status.staged_ready = true;
        }

        Ok(Self {
            api_http,
            download_http,
            updates_dir,
            status: RwLock::new(initial_status),
            candidate: RwLock::new(None),
            staged: RwLock::new(loaded_staged),
            last_notified_version: RwLock::new(None),
        })
    }

    pub async fn status(&self) -> UpdateStatus {
        self.status.read().await.clone()
    }

    pub async fn take_unnotified_update(&self) -> Option<(String, String)> {
        let st = self.status.read().await.clone();
        if st.state != "available" && st.state != "ready" {
            return None;
        }
        let ver = st.latest_version.as_deref()?.trim();
        if ver.is_empty() {
            return None;
        }
        let mut last = self.last_notified_version.write().await;
        if last.as_deref() == Some(ver) {
            return None;
        }
        *last = Some(ver.to_string());
        Some(format_update_notification(ver, &st.release_notes, st.staged_ready))
    }

    pub async fn check_for_updates(&self, manual: bool) -> UpdateStatus {
        {
            let mut st = self.status.write().await;
            if st.state == "downloading" {
                return st.clone();
            }
            st.state = "checking".to_string();
            st.error = None;
        }

        let res = self
            .api_http
            .get(GITHUB_LATEST_RELEASE_URL)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await;

        let response = match res {
            Ok(r) => r,
            Err(e) => {
                return self
                    .finish_check_error(manual, format!("Could not reach GitHub Releases: {e}"))
                    .await;
            }
        };

        if !response.status().is_success() {
            let code = response.status();
            return self
                .finish_check_error(manual, format!("GitHub Releases returned HTTP {code}."))
                .await;
        }

        let release: GithubRelease = match response.json().await {
            Ok(r) => r,
            Err(e) => {
                return self
                    .finish_check_error(manual, format!("Invalid release metadata: {e}"))
                    .await;
            }
        };

        let parsed = match parse_release_candidate(&release) {
            Ok(p) => p,
            Err(msg) => return self.finish_check_error(manual, msg).await,
        };

        if !is_newer_version(APP_VERSION, &parsed.version) {
            let mut st = self.status.write().await;
            st.state = "up_to_date".to_string();
            st.latest_version = Some(parsed.version);
            st.release_url = Some(parsed.release_url);
            st.release_notes = parsed.release_notes;
            st.checked_at = Some(iso_now());
            st.staged_ready = false;
            st.error = None;
            return st.clone();
        }

        let resolved_sha = match parsed.sha256 {
            Some(s) => Some(s),
            None => match parsed.checksum_asset_url {
                Some(ref url) => self
                    .fetch_checksum_from_asset(url, &parsed.asset_name)
                    .await
                    .ok()
                    .flatten(),
                None => None,
            },
        };

        let Some(sha256) = resolved_sha else {
            return self
                .finish_check_error(
                    manual,
                    format!(
                        "Release v{} is missing a verified SHA-256 checksum.",
                        parsed.version
                    ),
                )
                .await;
        };

        let already_staged = {
            let staged_guard = self.staged.read().await;
            staged_guard.as_ref().is_some_and(|m| {
                m.version == parsed.version
                    && m.sha256 == sha256
                    && verify_staged_file(&self.updates_dir, m, MIN_LIVE_EXE_BYTES).is_ok()
            })
        };

        {
            let mut cand = self.candidate.write().await;
            *cand = Some(PendingCandidate {
                version: parsed.version.clone(),
                release_url: parsed.release_url.clone(),
                release_notes: parsed.release_notes.clone(),
                asset_url: parsed.asset_url,
                asset_size: parsed.asset_size,
                sha256: sha256.clone(),
            });
        }

        let mut st = self.status.write().await;
        st.latest_version = Some(parsed.version);
        st.release_url = Some(parsed.release_url);
        st.release_notes = parsed.release_notes;
        st.asset_name = Some(parsed.asset_name);
        st.asset_size = parsed.asset_size;
        st.sha256 = Some(sha256);
        st.checked_at = Some(iso_now());
        st.error = None;
        if already_staged {
            st.state = "ready".to_string();
            st.staged_ready = true;
            st.downloaded_bytes = parsed.asset_size;
            st.total_bytes = parsed.asset_size;
        } else {
            st.state = "available".to_string();
            st.staged_ready = false;
            st.downloaded_bytes = 0;
            st.total_bytes = parsed.asset_size;
        }
        st.clone()
    }

    async fn finish_check_error(&self, manual: bool, msg: String) -> UpdateStatus {
        let mut st = self.status.write().await;
        if st.staged_ready {
            st.state = "ready".to_string();
            st.error = if manual { Some(msg) } else { None };
        } else {
            st.state = if manual { "error" } else { "idle" }.to_string();
            st.error = if manual { Some(msg) } else { None };
        }
        st.checked_at = Some(iso_now());
        st.clone()
    }

    async fn fetch_checksum_from_asset(
        &self,
        url: &str,
        asset_name: &str,
    ) -> Result<Option<String>, String> {
        let valid_url = is_allowed_update_url(url)
            .ok_or_else(|| "Checksum asset URL is not allow-listed.".to_string())?;
        let resp = self
            .download_http
            .get(valid_url)
            .send()
            .await
            .map_err(|e| format!("Failed downloading checksum asset: {e}"))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Failed reading checksum asset: {e}"))?;
        if bytes.len() > MAX_CHECKSUM_TEXT_BYTES {
            return Err("Checksum asset exceeded size limit.".to_string());
        }
        let text = String::from_utf8_lossy(&bytes);
        Ok(extract_sha256_for_asset(&text, asset_name))
    }

    pub async fn start_download(self: &Arc<Self>) -> Result<UpdateStatus, String> {
        let cand = {
            let st = self.status.read().await;
            if st.state == "downloading" {
                return Ok(st.clone());
            }
            if st.staged_ready {
                return Ok(st.clone());
            }
            self.candidate.read().await.clone()
        };

        let Some(cand) = cand else {
            return Err("No update is currently available. Check for updates first.".to_string());
        };

        {
            let mut st = self.status.write().await;
            st.state = "downloading".to_string();
            st.downloaded_bytes = 0;
            st.total_bytes = cand.asset_size;
            st.error = None;
        }

        let manager = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(err) = manager.download_and_stage(cand).await {
                let mut st = manager.status.write().await;
                st.state = "error".to_string();
                st.error = Some(err);
                st.staged_ready = false;
            }
        });

        Ok(self.status.read().await.clone())
    }

    async fn download_and_stage(&self, cand: PendingCandidate) -> Result<(), String> {
        let valid_url = is_allowed_update_url(&cand.asset_url)
            .ok_or_else(|| "Update download URL is not allow-listed.".to_string())?;

        let resp = self
            .download_http
            .get(valid_url)
            .send()
            .await
            .map_err(|e| format!("Update download failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Update download returned HTTP {}.",
                resp.status()
            ));
        }

        if let Some(len) = resp.content_length() {
            if len > MAX_UPDATE_BYTES {
                return Err("Update binary exceeds maximum allowed size.".to_string());
            }
            let mut st = self.status.write().await;
            st.total_bytes = len;
        }

        fs::create_dir_all(&self.updates_dir)
            .map_err(|e| format!("Failed creating updates directory: {e}"))?;

        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        let tmp_path = self
            .updates_dir
            .join(format!("download-{}-{seq}.tmp", std::process::id()));
        let mut file = File::create(&tmp_path)
            .map_err(|e| format!("Failed creating temp update file: {e}"))?;

        let mut hasher = Sha256::new();
        let mut total_written: u64 = 0;
        let mut header_bytes = [0u8; 2];
        let mut header_len: usize = 0;
        let mut stream = resp.bytes_stream();

        while let Some(chunk_res) = stream.next().await {
            let chunk = match chunk_res {
                Ok(c) => c,
                Err(e) => {
                    drop(file);
                    let _ = fs::remove_file(&tmp_path);
                    return Err(format!("Download interrupted: {e}"));
                }
            };
            total_written = total_written.saturating_add(chunk.len() as u64);
            if total_written > MAX_UPDATE_BYTES {
                drop(file);
                let _ = fs::remove_file(&tmp_path);
                return Err("Update binary exceeded 200 MB safety limit.".to_string());
            }
            if header_len < 2 {
                let take = (2 - header_len).min(chunk.len());
                header_bytes[header_len..header_len + take].copy_from_slice(&chunk[..take]);
                header_len += take;
            }
            hasher.update(&chunk);
            if let Err(e) = file.write_all(&chunk) {
                drop(file);
                let _ = fs::remove_file(&tmp_path);
                return Err(format!("Failed writing update file: {e}"));
            }
            let mut st = self.status.write().await;
            st.downloaded_bytes = total_written;
            if st.total_bytes < total_written {
                st.total_bytes = total_written;
            }
        }

        if let Err(e) = file.flush() {
            drop(file);
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Failed flushing update file: {e}"));
        }
        drop(file);

        if let Err(err) = validate_downloaded_payload(
            total_written,
            &header_bytes[..header_len],
            &hasher.finalize(),
            &cand.sha256,
            MIN_LIVE_EXE_BYTES,
        ) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }

        let safe_ver = sanitize_version_filename(&cand.version)
            .ok_or_else(|| "Invalid update version.".to_string())?;
        let file_name = format!("PulsePlay-{safe_ver}.exe");
        let staged_path = self.updates_dir.join(&file_name);
        if staged_path.exists() {
            let _ = fs::remove_file(&staged_path);
        }
        fs::rename(&tmp_path, &staged_path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Failed staging verified update binary: {e}")
        })?;

        let meta = StagedUpdateMeta {
            version: cand.version.clone(),
            file_name,
            sha256: cand.sha256.clone(),
            release_url: cand.release_url.clone(),
            release_notes: cand.release_notes.clone(),
            asset_size: total_written,
            staged_at: iso_now(),
        };
        write_staged_meta(&self.updates_dir, &meta)?;

        {
            let mut staged_guard = self.staged.write().await;
            *staged_guard = Some(meta);
        }

        let mut st = self.status.write().await;
        st.state = "ready".to_string();
        st.staged_ready = true;
        st.downloaded_bytes = total_written;
        st.total_bytes = total_written;
        st.error = None;
        Ok(())
    }

    pub async fn apply_and_restart(&self) -> Result<String, String> {
        let meta = {
            let guard = self.staged.read().await;
            guard.clone()
        }
        .ok_or_else(|| "No verified update is staged for installation.".to_string())?;

        let staged_path = verify_staged_file(&self.updates_dir, &meta, MIN_LIVE_EXE_BYTES)?;
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Could not determine current executable path: {e}"))?;

        swap_binary_files(&current_exe, &staged_path, &meta.sha256, MIN_LIVE_EXE_BYTES)?;

        let meta_path = self.updates_dir.join("staged.json");
        let _ = fs::remove_file(&meta_path);
        if staged_path.exists() {
            let _ = fs::remove_file(&staged_path);
        }

        {
            let mut guard = self.staged.write().await;
            *guard = None;
        }

        spawn_relaunch(&current_exe, std::process::id())?;
        Ok(meta.version)
    }
}

pub fn validate_downloaded_payload(
    byte_len: u64,
    header_bytes: &[u8],
    digest: &[u8],
    expected_sha256: &str,
    min_bytes: u64,
) -> Result<String, String> {
    if byte_len < min_bytes {
        return Err(format!(
            "Downloaded binary is too small ({byte_len} bytes)."
        ));
    }
    if byte_len > MAX_UPDATE_BYTES {
        return Err("Downloaded binary exceeds maximum allowed size.".to_string());
    }
    if header_bytes.len() < 2 || header_bytes[0] != 0x4D || header_bytes[1] != 0x5A {
        return Err("Downloaded file is not a valid Windows PE executable.".to_string());
    }
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if !is_valid_sha256_hex(&expected) {
        return Err("Expected SHA-256 digest is invalid.".to_string());
    }
    let mut actual = String::with_capacity(64);
    for b in digest {
        actual.push_str(&format!("{b:02x}"));
    }
    if !constant_time_eq(actual.as_bytes(), expected.as_bytes()) {
        return Err("SHA-256 verification failed: downloaded file checksum mismatch.".to_string());
    }
    Ok(actual)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn verify_staged_file(
    updates_dir: &Path,
    meta: &StagedUpdateMeta,
    min_bytes: u64,
) -> Result<PathBuf, String> {
    if !is_valid_sha256_hex(&meta.sha256) {
        return Err("Staged update metadata has an invalid SHA-256 digest.".to_string());
    }
    if meta.file_name.contains('/')
        || meta.file_name.contains('\\')
        || meta.file_name.contains("..")
    {
        return Err("Staged update filename is invalid.".to_string());
    }
    let path = updates_dir.join(&meta.file_name);
    let md = fs::metadata(&path)
        .map_err(|_| "Staged update file is missing on disk.".to_string())?;
    if !md.is_file() || md.len() < min_bytes || md.len() > MAX_UPDATE_BYTES {
        return Err("Staged update file failed size verification.".to_string());
    }
    let mut header = [0u8; 2];
    let mut file = File::open(&path)
        .map_err(|e| format!("Failed opening staged update file: {e}"))?;
    use std::io::Read;
    file.read_exact(&mut header)
        .map_err(|_| "Failed reading staged update executable header.".to_string())?;
    if header[0] != 0x4D || header[1] != 0x5A {
        return Err("Staged update is not a valid Windows PE executable.".to_string());
    }
    let actual = sha256_file(&path)?;
    if !constant_time_eq(actual.as_bytes(), meta.sha256.to_ascii_lowercase().as_bytes()) {
        return Err("Staged update failed SHA-256 integrity check.".to_string());
    }
    Ok(path)
}

fn load_valid_staged_meta(updates_dir: &Path, current_version: &str) -> Option<StagedUpdateMeta> {
    let meta_path = updates_dir.join("staged.json");
    let raw = fs::read_to_string(&meta_path).ok()?;
    let meta: StagedUpdateMeta = serde_json::from_str(&raw).ok()?;
    if !is_newer_version(current_version, &meta.version) {
        let _ = fs::remove_file(&meta_path);
        let _ = fs::remove_file(updates_dir.join(&meta.file_name));
        return None;
    }
    if verify_staged_file(updates_dir, &meta, MIN_LIVE_EXE_BYTES).is_ok() {
        Some(meta)
    } else {
        let _ = fs::remove_file(&meta_path);
        None
    }
}

fn write_staged_meta(updates_dir: &Path, meta: &StagedUpdateMeta) -> Result<(), String> {
    let payload = serde_json::to_string_pretty(meta)
        .map_err(|e| format!("Failed serializing staged update metadata: {e}"))?;
    let meta_path = updates_dir.join("staged.json");
    let tmp_path = updates_dir.join(format!("staged.{}.tmp", std::process::id()));
    fs::write(&tmp_path, payload.as_bytes())
        .map_err(|e| format!("Failed writing staged metadata: {e}"))?;
    if meta_path.exists() {
        let _ = fs::remove_file(&meta_path);
    }
    fs::rename(&tmp_path, &meta_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed committing staged metadata: {e}")
    })
}

pub fn old_backup_path(exe_path: &Path) -> PathBuf {
    let mut os = exe_path.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

pub fn swap_binary_files(
    current_exe: &Path,
    staged_exe: &Path,
    expected_sha256: &str,
    min_bytes: u64,
) -> Result<(), String> {
    let md = fs::metadata(staged_exe)
        .map_err(|e| format!("Staged executable unavailable: {e}"))?;
    if !md.is_file() || md.len() < min_bytes || md.len() > MAX_UPDATE_BYTES {
        return Err("Staged executable failed size verification.".to_string());
    }
    let staged_hash = sha256_file(staged_exe)?;
    if !constant_time_eq(
        staged_hash.as_bytes(),
        expected_sha256.trim().to_ascii_lowercase().as_bytes(),
    ) {
        return Err("Refusing to swap binary: SHA-256 verification failed.".to_string());
    }

    let backup_path = old_backup_path(current_exe);
    if backup_path.exists() {
        let _ = fs::remove_file(&backup_path);
    }

    fs::rename(current_exe, &backup_path).map_err(|e| {
        format!(
            "Failed moving running executable to {}: {e}",
            backup_path.display()
        )
    })?;

    let install_result = match fs::rename(staged_exe, current_exe) {
        Ok(()) => Ok(()),
        Err(_) => fs::copy(staged_exe, current_exe)
            .map(|_| ())
            .map_err(|e| format!("Failed copying staged update into place: {e}")),
    };

    if let Err(err) = install_result {
        let _ = fs::remove_file(current_exe);
        let _ = fs::rename(&backup_path, current_exe);
        return Err(err);
    }

    let installed_hash = sha256_file(current_exe).unwrap_or_default();
    if !constant_time_eq(
        installed_hash.as_bytes(),
        expected_sha256.trim().to_ascii_lowercase().as_bytes(),
    ) {
        let _ = fs::remove_file(current_exe);
        let _ = fs::rename(&backup_path, current_exe);
        return Err("Post-swap SHA-256 check failed; restored previous version.".to_string());
    }

    Ok(())
}

pub fn cleanup_old_binary_at(exe_path: &Path) -> bool {
    let backup = old_backup_path(exe_path);
    if !backup.exists() {
        return false;
    }
    for _ in 0..5 {
        if fs::remove_file(&backup).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    false
}

pub fn cleanup_old_binaries(root_dir: &Path) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = cleanup_old_binary_at(&exe);
    }
    let updates_dir = root_dir.join("data").join("updates");
    if let Ok(entries) = fs::read_dir(&updates_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("tmp") {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

fn spawn_relaunch(exe_path: &Path, old_pid: u32) -> Result<(), String> {
    let mut cmd = std::process::Command::new(exe_path);
    cmd.arg("--after-update").arg(old_pid.to_string());
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Updated binary installed, but relaunch failed: {e}"))
}

pub fn wait_for_previous_instance(args: &[String]) {
    let Some(idx) = args.iter().position(|a| a == "--after-update") else {
        return;
    };
    let old_pid = args
        .get(idx + 1)
        .and_then(|s| s.trim().parse::<u32>().ok());
    #[cfg(windows)]
    if let Some(pid) = old_pid {
        wait_pid_windows(pid, 6000);
        return;
    }
    let _ = old_pid;
    std::thread::sleep(Duration::from_millis(600));
}

#[cfg(windows)]
fn wait_pid_windows(pid: u32, timeout_ms: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, timeout_ms);
            CloseHandle(handle);
        } else {
            std::thread::sleep(Duration::from_millis(400));
        }
    }
}

pub fn format_update_notification(version: &str, release_notes: &str, staged_ready: bool) -> (String, String) {
    let clean_ver = version.trim().trim_start_matches(['v', 'V']);
    let title = if staged_ready {
        format!("PulsePlay v{clean_ver} ready to install")
    } else {
        format!("PulsePlay v{clean_ver} available")
    };
    let highlight = release_notes
        .lines()
        .map(|l| l.trim())
        .find(|l| {
            !l.is_empty()
                && !l.starts_with('#')
                && !l.starts_with("```")
                && !l.to_ascii_lowercase().contains("sha-256")
        })
        .map(|l| {
            l.trim_start_matches(['-', '*', '•', ' '])
                .replace("**", "")
                .replace('`', "")
        })
        .filter(|s| !s.is_empty());
    let body = match highlight {
        Some(line) => {
            let trimmed: String = line.chars().take(180).collect();
            format!("{trimmed} Click to open PulsePlay and update.")
        }
        None if staged_ready => {
            "Verified update is ready. Click to open PulsePlay and restart.".to_string()
        }
        None => "Click to view what's new and update PulsePlay in one click.".to_string(),
    };
    (title, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundled_deps::sha256_hex;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        let dir = std::env::temp_dir().join(format!(
            "pulseplay_updater_{label}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn test_semver_parsing_and_comparison() {
        assert_eq!(
            SemVer::parse("v1.2.0"),
            Some(SemVer {
                major: 1,
                minor: 2,
                patch: 0,
                pre_release: None
            })
        );
        assert!(is_newer_version("1.2.0", "v1.2.1"));
        assert!(is_newer_version("1.2.0", "1.10.0"));
        assert!(is_newer_version("1.9.9", "2.0.0"));
        assert!(is_newer_version("1.2.0-rc.1", "1.2.0"));
        assert!(!is_newer_version("1.2.0", "1.2.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));
        assert!(!is_newer_version("1.2.0", "1.2.0-beta.1"));
        assert!(!is_newer_version("1.2.0", "not-a-version"));
        assert_eq!(SemVer::parse("1.2"), None);
    }

    #[test]
    fn test_validate_update_download_url() {
        assert!(is_allowed_update_url(
            "https://github.com/itx3010/PulsePlay/releases/download/v1.3.0/PulsePlay.exe"
        )
        .is_some());
        assert!(is_allowed_update_url(
            "https://objects.githubusercontent.com/github-production-release-asset-123/PulsePlay.exe"
        )
        .is_some());
        assert!(is_allowed_update_url(
            "https://release-assets.githubusercontent.com/assets/PulsePlay.exe"
        )
        .is_some());
        assert!(is_allowed_update_url("http://github.com/itx3010/PulsePlay/PulsePlay.exe").is_none());
        assert!(is_allowed_update_url("https://evil.example.com/PulsePlay.exe").is_none());
        assert!(is_allowed_update_url("file:///C:/PulsePlay.exe").is_none());
    }

    #[test]
    fn test_extract_sha256_from_digest_and_checksum_text() {
        let valid_hash = "a".repeat(64);
        assert_eq!(
            parse_digest_sha256(&format!("sha256:{valid_hash}")),
            Some(valid_hash.clone())
        );
        assert_eq!(parse_digest_sha256("sha256:abcd"), None);

        let sums = format!(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  other.apk\n\
             {valid_hash}  PulsePlay.exe\n"
        );
        assert_eq!(
            extract_sha256_for_asset(&sums, "PulsePlay.exe"),
            Some(valid_hash.clone())
        );

        let body = format!("- `PulsePlay.exe`: `{valid_hash}`\n");
        assert_eq!(
            extract_sha256_for_asset(&body, "PulsePlay.exe"),
            Some(valid_hash.clone())
        );

        let unrelated = format!("{valid_hash}  unrelated.zip\n");
        assert_eq!(extract_sha256_for_asset(&unrelated, "PulsePlay.exe"), None);
    }

    #[test]
    fn test_parse_release_candidate_selects_windows_asset_and_checksum() {
        let hash = "b".repeat(64);
        let release = GithubRelease {
            tag_name: "v1.3.0".to_string(),
            html_url: "https://github.com/itx3010/PulsePlay/releases/tag/v1.3.0".to_string(),
            body: "Release highlights".to_string(),
            draft: false,
            prerelease: false,
            assets: vec![
                GithubReleaseAsset {
                    name: "PulsePlay.apk".to_string(),
                    browser_download_url: "https://github.com/itx3010/PulsePlay/releases/download/v1.3.0/PulsePlay.apk".to_string(),
                    size: 5_000_000,
                    digest: None,
                },
                GithubReleaseAsset {
                    name: "PulsePlay.exe".to_string(),
                    browser_download_url: "https://github.com/itx3010/PulsePlay/releases/download/v1.3.0/PulsePlay.exe".to_string(),
                    size: 18_500_000,
                    digest: Some(format!("sha256:{hash}")),
                },
            ],
        };
        let parsed = parse_release_candidate(&release).expect("parse release");
        assert_eq!(parsed.version, "1.3.0");
        assert_eq!(parsed.asset_name, "PulsePlay.exe");
        assert_eq!(parsed.sha256, Some(hash));

        let mut draft = release.clone();
        draft.draft = true;
        assert!(parse_release_candidate(&draft).is_err());

        let mut bad_host = release;
        bad_host.assets[1].browser_download_url = "https://attacker.example/PulsePlay.exe".to_string();
        assert!(parse_release_candidate(&bad_host).is_err());
    }

    #[test]
    fn test_validate_downloaded_payload_enforces_pe_and_sha256() {
        let mut pe_payload = vec![0u8; 256];
        pe_payload[0] = 0x4D;
        pe_payload[1] = 0x5A;
        let digest = Sha256::digest(&pe_payload);
        let expected = sha256_hex(&pe_payload);

        assert!(
            validate_downloaded_payload(pe_payload.len() as u64, &pe_payload[..2], &digest, &expected, 64)
                .is_ok()
        );

        let wrong_sha = "f".repeat(64);
        assert!(
            validate_downloaded_payload(pe_payload.len() as u64, &pe_payload[..2], &digest, &wrong_sha, 64)
                .is_err()
        );

        let non_pe = vec![0x7F, 0x45, 0x4C, 0x46];
        let non_pe_digest = Sha256::digest(&non_pe);
        let non_pe_sha = sha256_hex(&non_pe);
        assert!(
            validate_downloaded_payload(non_pe.len() as u64, &non_pe[..2], &non_pe_digest, &non_pe_sha, 2)
                .is_err()
        );
    }

    #[test]
    fn test_self_swap_and_old_cleanup_and_rollback_protection() {
        let dir = temp_dir("swap");
        let current = dir.join("PulsePlay.exe");
        let staged = dir.join("staged-v1.3.0.exe");

        let old_bytes = b"MZ-old-version-binary-payload-v1.2.0-bytes";
        let new_bytes = b"MZ-new-version-binary-payload-v1.3.0-bytes-longer";
        fs::write(&current, old_bytes).expect("write current");
        fs::write(&staged, new_bytes).expect("write staged");

        let wrong_sha = "0".repeat(64);
        assert!(swap_binary_files(&current, &staged, &wrong_sha, 16).is_err());
        assert_eq!(fs::read(&current).expect("untouched current"), old_bytes);

        let new_sha = sha256_hex(new_bytes);
        swap_binary_files(&current, &staged, &new_sha, 16).expect("swap succeeds");
        assert_eq!(fs::read(&current).expect("new current"), new_bytes);
        let backup = old_backup_path(&current);
        assert!(backup.exists());
        assert_eq!(fs::read(&backup).expect("backup content"), old_bytes);

        assert!(cleanup_old_binary_at(&current));
        assert!(!backup.exists());
        assert!(!cleanup_old_binary_at(&current));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_format_update_notification_extracts_highlight_and_ready_state() {
        let (title, body) = super::format_update_notification(
            "v1.2.3",
            "## What's New\n- **10-Band Equalizer** added\n- Bug fixes",
            false,
        );
        assert_eq!(title, "PulsePlay v1.2.3 available");
        assert!(body.contains("10-Band Equalizer added"));
        assert!(!body.contains("**"));

        let (ready_title, ready_body) = super::format_update_notification("1.2.3", "", true);
        assert_eq!(ready_title, "PulsePlay v1.2.3 ready to install");
        assert!(ready_body.contains("restart"));
    }
}
