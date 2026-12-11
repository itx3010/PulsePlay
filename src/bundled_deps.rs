use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

include!(concat!(env!("OUT_DIR"), "/bundled_deps_meta.rs"));

#[cfg(windows)]
pub const YTDLP_BINARY_NAME: &str = "yt-dlp.exe";
#[cfg(not(windows))]
pub const YTDLP_BINARY_NAME: &str = "yt-dlp";

pub const YTDLP_STAMP_NAME: &str = "yt-dlp.sha256";
#[cfg(any(windows, test))]
pub const WEBVIEW2_SETUP_BINARY_NAME: &str = "MicrosoftEdgeWebview2Setup.exe";
#[cfg(any(windows, test))]
pub const WEBVIEW2_SETUP_STAMP_NAME: &str = "MicrosoftEdgeWebview2Setup.sha256";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

static EXTRACT_LOCK: Mutex<()> = Mutex::new(());
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedYtDlp {
    Bundled(PathBuf),
    Sibling(PathBuf),
    SystemPath(PathBuf),
}

impl ResolvedYtDlp {
    pub fn program(&self) -> &Path {
        match self {
            Self::Bundled(p) | Self::Sibling(p) | Self::SystemPath(p) => p.as_path(),
        }
    }

    pub fn is_bundled(&self) -> bool {
        matches!(self, Self::Bundled(_))
    }
}

#[cfg(test)]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

fn fallback_bin_dir() -> PathBuf {
    #[cfg(windows)]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("PulsePlay").join("bin");
        }
    }
    std::env::temp_dir().join("pulseplay-bin")
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Failed opening {}: {e}", path.display()))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(hex)
}

fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn atomic_write_bytes(dir: &Path, target: &Path, bytes: &[u8], executable: bool) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed creating directory {}: {e}", dir.display()))?;
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bundled.bin");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let tmp = dir.join(format!("{file_name}.{}.{seq}.tmp", std::process::id()));

    fs::write(&tmp, bytes).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed writing temp file {}: {e}", tmp.display())
    })?;

    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = executable;

    let mut last_err = None;
    for attempt in 0..6 {
        match fs::rename(&tmp, target) {
            Ok(()) => {
                last_err = None;
                break;
            }
            Err(e) => {
                last_err = Some(e);
                if attempt < 5 {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }

    if let Some(e) = last_err {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed moving temp file to {}: {e}", target.display()));
    }
    Ok(())
}

pub fn extract_bundled_binary(
    bin_dir: &Path,
    file_name: &str,
    stamp_name: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Option<PathBuf>, String> {
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if bytes.is_empty() || !is_valid_sha256_hex(&expected) {
        return Ok(None);
    }

    let _guard = EXTRACT_LOCK
        .lock()
        .map_err(|_| "Bundled binary extract lock poisoned.".to_string())?;

    let target = bin_dir.join(file_name);
    let stamp = bin_dir.join(stamp_name);

    let stamp_matches = fs::read_to_string(&stamp)
        .ok()
        .map(|s| s.trim().to_ascii_lowercase() == expected)
        .unwrap_or(false);
    let len_matches = fs::metadata(&target)
        .map(|m| m.is_file() && m.len() == bytes.len() as u64)
        .unwrap_or(false);
    if stamp_matches && len_matches {
        if let Ok(actual_hash) = sha256_file(&target) {
            if actual_hash == expected {
                return Ok(Some(target));
            }
        }
    }

    atomic_write_bytes(bin_dir, &target, bytes, true)?;
    atomic_write_bytes(bin_dir, &stamp, expected.as_bytes(), false)?;
    Ok(Some(target))
}

pub fn resolve_yt_dlp_with(
    data_dir: Option<&Path>,
    exe_dir: Option<&Path>,
    bundled_bytes: &[u8],
    bundled_sha256: &str,
) -> ResolvedYtDlp {
    if !bundled_bytes.is_empty() {
        if let Some(dir) = data_dir {
            let bin_dir = dir.join("bin");
            if let Ok(Some(path)) = extract_bundled_binary(
                &bin_dir,
                YTDLP_BINARY_NAME,
                YTDLP_STAMP_NAME,
                bundled_bytes,
                bundled_sha256,
            ) {
                return ResolvedYtDlp::Bundled(path);
            }
        }
        let fallback_dir = fallback_bin_dir();
        if let Ok(Some(path)) = extract_bundled_binary(
            &fallback_dir,
            YTDLP_BINARY_NAME,
            YTDLP_STAMP_NAME,
            bundled_bytes,
            bundled_sha256,
        ) {
            return ResolvedYtDlp::Bundled(path);
        }
    }

    if let Some(ed) = exe_dir {
        let sibling = ed.join(YTDLP_BINARY_NAME);
        if sibling.is_file() {
            return ResolvedYtDlp::Sibling(sibling);
        }
    }

    if let Some(dir) = data_dir {
        let extracted = dir.join("bin").join(YTDLP_BINARY_NAME);
        if extracted.is_file() {
            return ResolvedYtDlp::Bundled(extracted);
        }
    }

    ResolvedYtDlp::SystemPath(PathBuf::from("yt-dlp"))
}

pub fn has_bundled_yt_dlp() -> bool {
    !BUNDLED_YTDLP_BYTES.is_empty()
}

pub fn resolve_yt_dlp(data_dir: Option<&Path>) -> ResolvedYtDlp {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    resolve_yt_dlp_with(
        data_dir,
        exe_dir.as_deref(),
        BUNDLED_YTDLP_BYTES,
        BUNDLED_YTDLP_SHA256,
    )
}

#[cfg(windows)]
pub fn ensure_webview2_runtime(root_dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    if wry::webview_version().is_ok() {
        return Ok(());
    }

    let bin_dir = root_dir.join("data").join("bin");
    let mut installer = extract_bundled_binary(
        &bin_dir,
        WEBVIEW2_SETUP_BINARY_NAME,
        WEBVIEW2_SETUP_STAMP_NAME,
        BUNDLED_WEBVIEW2_SETUP_BYTES,
        BUNDLED_WEBVIEW2_SETUP_SHA256,
    )
    .ok()
    .flatten()
    .or_else(|| {
        let fallback_dir = fallback_bin_dir();
        extract_bundled_binary(
            &fallback_dir,
            WEBVIEW2_SETUP_BINARY_NAME,
            WEBVIEW2_SETUP_STAMP_NAME,
            BUNDLED_WEBVIEW2_SETUP_BYTES,
            BUNDLED_WEBVIEW2_SETUP_SHA256,
        )
        .ok()
        .flatten()
    });

    if installer.is_none() {
        installer = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(WEBVIEW2_SETUP_BINARY_NAME)))
            .filter(|p| p.is_file());
    }

    let Some(setup_path) = installer else {
        return Err(
            "Microsoft Edge WebView2 Runtime is not installed and no bundled WebView2 bootstrapper was found."
                .to_string(),
        );
    };

    let status = std::process::Command::new(&setup_path)
        .args(["/silent", "/install"])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Failed launching bundled WebView2 bootstrapper: {e}"))?;

    if wry::webview_version().is_ok() {
        return Ok(());
    }

    Err(format!(
        "WebView2 Runtime bootstrapper exited with {status} and WebView2 Runtime is still unavailable."
    ))
}

#[cfg(not(windows))]
pub fn ensure_webview2_runtime(_root_dir: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        extract_bundled_binary, resolve_yt_dlp_with, sha256_hex, ResolvedYtDlp,
        WEBVIEW2_SETUP_BINARY_NAME, WEBVIEW2_SETUP_STAMP_NAME, YTDLP_BINARY_NAME,
        YTDLP_STAMP_NAME,
    };
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(label: &str) -> PathBuf {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        let dir = std::env::temp_dir().join(format!(
            "pulseplay_bundled_deps_{label}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn test_extract_bundled_binary_writes_and_is_idempotent() {
        let root = temp_test_dir("idempotent");
        let bin_dir = root.join("bin");
        let payload = b"fake-yt-dlp-executable-payload-v1";
        let sha = sha256_hex(payload);

        let first = extract_bundled_binary(&bin_dir, YTDLP_BINARY_NAME, YTDLP_STAMP_NAME, payload, &sha)
            .expect("first extract")
            .expect("some path");
        assert_eq!(first, bin_dir.join(YTDLP_BINARY_NAME));
        assert_eq!(fs::read(&first).expect("read extracted"), payload);
        assert_eq!(
            fs::read_to_string(bin_dir.join(YTDLP_STAMP_NAME)).expect("read stamp"),
            sha
        );

        let mtime_before = fs::metadata(&first).expect("stat").modified().ok();
        let second = extract_bundled_binary(&bin_dir, YTDLP_BINARY_NAME, YTDLP_STAMP_NAME, payload, &sha)
            .expect("second extract")
            .expect("some path");
        assert_eq!(second, first);
        let mtime_after = fs::metadata(&second).expect("stat").modified().ok();
        assert_eq!(mtime_before, mtime_after);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_extract_bundled_binary_refreshes_corrupt_or_outdated_file() {
        let root = temp_test_dir("refresh");
        let bin_dir = root.join("bin");
        let payload_v1 = b"bundled-webview2-setup-v1-bytes";
        let sha_v1 = sha256_hex(payload_v1);

        let path = extract_bundled_binary(
            &bin_dir,
            WEBVIEW2_SETUP_BINARY_NAME,
            WEBVIEW2_SETUP_STAMP_NAME,
            payload_v1,
            &sha_v1,
        )
        .expect("v1 extract")
        .expect("v1 path");

        let mut corrupt_same_len = payload_v1.to_vec();
        corrupt_same_len[0] ^= 0xFF;
        fs::write(&path, &corrupt_same_len).expect("corrupt binary");

        extract_bundled_binary(
            &bin_dir,
            WEBVIEW2_SETUP_BINARY_NAME,
            WEBVIEW2_SETUP_STAMP_NAME,
            payload_v1,
            &sha_v1,
        )
        .expect("repair extract")
        .expect("repaired path");
        assert_eq!(fs::read(&path).expect("read repaired"), payload_v1);

        let payload_v2 = b"bundled-webview2-setup-v2-newer-binary-payload";
        let sha_v2 = sha256_hex(payload_v2);
        extract_bundled_binary(
            &bin_dir,
            WEBVIEW2_SETUP_BINARY_NAME,
            WEBVIEW2_SETUP_STAMP_NAME,
            payload_v2,
            &sha_v2,
        )
        .expect("v2 extract")
        .expect("v2 path");
        assert_eq!(fs::read(&path).expect("read v2"), payload_v2);
        assert_eq!(
            fs::read_to_string(bin_dir.join(WEBVIEW2_SETUP_STAMP_NAME)).expect("stamp v2"),
            sha_v2
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_extract_bundled_binary_empty_returns_none() {
        let root = temp_test_dir("empty");
        let bin_dir = root.join("bin");
        let res = extract_bundled_binary(&bin_dir, YTDLP_BINARY_NAME, YTDLP_STAMP_NAME, &[], "")
            .expect("empty extract");
        assert_eq!(res, None);
        assert!(!bin_dir.join(YTDLP_BINARY_NAME).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_resolve_yt_dlp_precedence() {
        let root = temp_test_dir("precedence");
        let data_dir = root.join("data");
        let exe_dir = root.join("exe");
        fs::create_dir_all(&data_dir).expect("data_dir");
        fs::create_dir_all(&exe_dir).expect("exe_dir");

        let fallback = resolve_yt_dlp_with(Some(&data_dir), Some(&exe_dir), &[], "");
        assert_eq!(fallback, ResolvedYtDlp::SystemPath(PathBuf::from("yt-dlp")));
        assert!(!fallback.is_bundled());

        let pre_extracted = data_dir.join("bin").join(YTDLP_BINARY_NAME);
        fs::create_dir_all(pre_extracted.parent().unwrap()).expect("bin_dir");
        fs::write(&pre_extracted, b"existing-extracted").expect("write extracted");

        let from_existing = resolve_yt_dlp_with(Some(&data_dir), Some(&exe_dir), &[], "");
        assert_eq!(from_existing, ResolvedYtDlp::Bundled(pre_extracted.clone()));
        assert!(from_existing.is_bundled());

        let sibling = exe_dir.join(YTDLP_BINARY_NAME);
        fs::write(&sibling, b"sibling-binary").expect("write sibling");

        let from_sibling = resolve_yt_dlp_with(Some(&data_dir), Some(&exe_dir), &[], "");
        assert_eq!(from_sibling, ResolvedYtDlp::Sibling(sibling.clone()));
        assert!(!from_sibling.is_bundled());

        let bundled_bytes = b"compiled-in-yt-dlp-binary";
        let bundled_sha = sha256_hex(bundled_bytes);
        let from_bundled =
            resolve_yt_dlp_with(Some(&data_dir), Some(&exe_dir), bundled_bytes, &bundled_sha);
        assert_eq!(from_bundled, ResolvedYtDlp::Bundled(pre_extracted.clone()));
        assert!(from_bundled.is_bundled());
        assert_eq!(fs::read(&pre_extracted).expect("read refreshed"), bundled_bytes);

        let _ = fs::remove_dir_all(&root);
    }
}
