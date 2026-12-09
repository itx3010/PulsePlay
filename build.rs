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
    }
}
