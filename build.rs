use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

fn sha256_file(path: &Path) -> Result<String, String> {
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

fn resolve_bundle_source(env_var: &str, default_rel_path: &str) -> Option<PathBuf> {
    println!("cargo:rerun-if-env-changed={env_var}");
    println!("cargo:rerun-if-changed={default_rel_path}");

    if let Ok(raw) = std::env::var(env_var) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            println!("cargo:rerun-if-changed={}", p.display());
            if !p.is_file() {
                panic!("{env_var} points to missing file: {}", p.display());
            }
            return Some(p);
        }
    }

    let default_path = PathBuf::from(default_rel_path);
    if default_path.is_file() {
        return Some(default_path);
    }
    None
}

fn stage_bundled_binary(
    env_var: &str,
    default_rel_path: &str,
    out_dir: &Path,
    out_bin_name: &str,
    required: bool,
) -> String {
    let dest = out_dir.join(out_bin_name);
    let Some(src) = resolve_bundle_source(env_var, default_rel_path) else {
        if required {
            panic!(
                "PULSEPLAY_REQUIRE_BUNDLED_DEPS=1 requires {default_rel_path} (or {env_var}) to be present."
            );
        }
        let needs_empty = fs::metadata(&dest).map(|m| m.len() != 0).unwrap_or(true);
        if needs_empty {
            fs::write(&dest, []).unwrap_or_else(|e| {
                panic!("Failed creating empty placeholder {}: {e}", dest.display())
            });
        }
        return String::new();
    };

    let src_len = fs::metadata(&src)
        .unwrap_or_else(|e| panic!("Failed stat {}: {e}", src.display()))
        .len();
    if src_len == 0 {
        panic!("Bundled dependency {} is empty.", src.display());
    }

    let src_hash = sha256_file(&src).unwrap_or_else(|e| panic!("{e}"));
    let dest_matches = fs::metadata(&dest)
        .map(|m| m.len() == src_len)
        .unwrap_or(false)
        && sha256_file(&dest).ok().as_deref() == Some(src_hash.as_str());

    if !dest_matches {
        fs::copy(&src, &dest).unwrap_or_else(|e| {
            panic!(
                "Failed staging {} to {}: {e}",
                src.display(),
                dest.display()
            )
        });
    }
    src_hash
}

fn generate_bundled_deps() {
    println!("cargo:rerun-if-env-changed=PULSEPLAY_REQUIRE_BUNDLED_DEPS");
    let required = std::env::var("PULSEPLAY_REQUIRE_BUNDLED_DEPS")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));

    let ytdlp_sha = stage_bundled_binary(
        "PULSEPLAY_BUNDLE_YTDLP",
        "assets/vendor/yt-dlp.exe",
        &out_dir,
        "bundled_yt_dlp.bin",
        required,
    );
    let webview2_sha = stage_bundled_binary(
        "PULSEPLAY_BUNDLE_WEBVIEW2_SETUP",
        "assets/vendor/MicrosoftEdgeWebview2Setup.exe",
        &out_dir,
        "bundled_webview2_setup.bin",
        required,
    );

    let meta_path = out_dir.join("bundled_deps_meta.rs");
    let meta_content = format!(
        "pub const BUNDLED_YTDLP_BYTES: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/bundled_yt_dlp.bin\"));\n\
         pub const BUNDLED_YTDLP_SHA256: &str = \"{ytdlp_sha}\";\n\
         pub const BUNDLED_WEBVIEW2_SETUP_BYTES: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/bundled_webview2_setup.bin\"));\n\
         pub const BUNDLED_WEBVIEW2_SETUP_SHA256: &str = \"{webview2_sha}\";\n"
    );
    let existing = fs::read_to_string(&meta_path).ok();
    if existing.as_deref() != Some(meta_content.as_str()) {
        fs::write(&meta_path, meta_content)
            .unwrap_or_else(|e| panic!("Failed writing {}: {e}", meta_path.display()));
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/pulseplay.ico");
    println!("cargo:rerun-if-changed=web/index.html");
    println!("cargo:rerun-if-changed=web/styles.css");
    println!("cargo:rerun-if-changed=web/app.js");
    println!("cargo:rerun-if-changed=web/pulse-engine.js");
    println!("cargo:rerun-if-changed=web/favicon.png");
    println!("cargo:rerun-if-changed=web/favicon.ico");
    println!("cargo:rerun-if-changed=web/favicon.svg");

    generate_bundled_deps();

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/pulseplay.ico", "101");
        res.set("FileDescription", "PulsePlay Ad-Free Music Player");
        res.set("ProductName", "PulsePlay");
        res.set("InternalName", "PulsePlay");
        res.set("OriginalFilename", "PulsePlay.exe");
        res.set_manifest(
            r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
    <asmv3:application>
        <asmv3:windowsSettings>
            <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
            <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
        </asmv3:windowsSettings>
    </asmv3:application>
    <dependency>
        <dependentAssembly>
            <assemblyIdentity type="win32"
                name="Microsoft.Windows.Common-Controls"
                version="6.0.0.0" processorArchitecture="*"
                publicKeyToken="6595b64144ccf1df" />
        </dependentAssembly>
    </dependency>
</assembly>
"#,
        );
        if let Err(e) = res.compile() {
            panic!("Failed compiling Windows icon resource: {e}");
        }

        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
            let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
                Ok("x86_64") => "x64",
                Ok("x86") => "x86",
                Ok("aarch64") => "arm64",
                _ => "x64",
            };
            if let Ok(out_dir) = std::env::var("OUT_DIR") {
                let mut cursor = Some(PathBuf::from(out_dir));
                let mut build_dir = None;
                while let Some(dir) = cursor {
                    if dir.file_name().and_then(|n| n.to_str()) == Some("build") {
                        build_dir = Some(dir);
                        break;
                    }
                    cursor = dir.parent().map(|p| p.to_path_buf());
                }
                if let Some(build_dir) = build_dir {
                    if let Some(profile_dir) = build_dir.parent() {
                        let mut candidates = Vec::new();
                        if let Ok(entries) = fs::read_dir(&build_dir) {
                            for entry in entries.flatten() {
                                let name = entry.file_name();
                                let name_str = name.to_string_lossy();
                                if name_str == "webview2-com-sys" {
                                    if let Ok(hashes) = fs::read_dir(entry.path()) {
                                        for hash_dir in hashes.flatten() {
                                            candidates.push(
                                                hash_dir
                                                    .path()
                                                    .join("out")
                                                    .join(arch)
                                                    .join("WebView2Loader.dll"),
                                            );
                                        }
                                    }
                                } else if name_str.starts_with("webview2-com-sys-") {
                                    candidates.push(
                                        entry
                                            .path()
                                            .join("out")
                                            .join(arch)
                                            .join("WebView2Loader.dll"),
                                    );
                                }
                            }
                        }
                        if let Some(dll) = candidates.into_iter().find(|p| p.is_file()) {
                            let _ = fs::copy(&dll, profile_dir.join("WebView2Loader.dll"));
                        }
                    }
                }
            }
        }
    }
}
