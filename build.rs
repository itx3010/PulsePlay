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
        if let Err(e) = res.compile() {
            panic!("Failed compiling Windows icon resource: {e}");
        }
    }
}
