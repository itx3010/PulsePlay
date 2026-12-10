fn main() {
    println!("cargo:rerun-if-changed=assets/pulseplay.ico");
    println!("cargo:rerun-if-changed=web/index.html");
    println!("cargo:rerun-if-changed=web/styles.css");
    println!("cargo:rerun-if-changed=web/app.js");
    println!("cargo:rerun-if-changed=web/pulse-engine.js");
    println!("cargo:rerun-if-changed=web/favicon.png");
    println!("cargo:rerun-if-changed=web/favicon.ico");
    println!("cargo:rerun-if-changed=web/favicon.svg");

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
                let mut cursor = Some(std::path::PathBuf::from(out_dir));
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
                        if let Ok(entries) = std::fs::read_dir(&build_dir) {
                            for entry in entries.flatten() {
                                let name = entry.file_name();
                                let name_str = name.to_string_lossy();
                                if name_str == "webview2-com-sys" {
                                    if let Ok(hashes) = std::fs::read_dir(entry.path()) {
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
                            let _ =
                                std::fs::copy(&dll, profile_dir.join("WebView2Loader.dll"));
                        }
                    }
                }
            }
        }
    }
}
