# PulsePlay

Standalone ad-free music player for Windows 11 written in **Rust** (native **Microsoft Edge WebView2** desktop host via `tao` + `wry` rendering the embedded `web/` UI over an in-process `axum` + `tokio` + `reqwest` server + native Win32 system tray and global hardware media keys, with optional `--gpui` and `--web` modes) with Spotify library import, live catalog discovery, beat-reactive Pulse UI, animated live themes, and full-track ad-free audio playback.

## Highlights

- **Zero-prerequisite self-contained native binary (`PulsePlay.exe`)** — zero browser window, `node.exe`, Electron runtime, or manual prerequisite downloads required. CI release builds embed `yt-dlp.exe`, Microsoft's official Edge WebView2 Evergreen Bootstrapper (auto-installs WebView2 silently if missing, falling back to the built-in native GPUI UI when offline), statically linked `WebView2LoaderStatic.lib`, and the full `web/` UI directly into a single `PulsePlay.exe`. Renders the full beat-reactive `web/` interface with native Arabic RTL/Unicode shaping and instant HTML5 byte-range audio streaming inside a frameless themed Win32 WebView2 window (with always-on-top Mini Player `Ctrl+Shift+M`, Discord Rich Presence, 10-band EQ, crossfade, sleep timer, synced lyrics, offline downloads, and LAN QR backup/sync), while keeping `--gpui`, `--server-only`, and legacy Chromium `--web` modes intact.
- **11 Animated Live Themes + 6 Static Themes (17 Total):**
  - **Live Themes (GPU-rendered beat-reactive canvas behind frosted dark-glass panels):** `Cosmic Drift` (stars & asteroids), `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, `Abyssal Biolume`, `Velvet Synthwave`, `Emerald Matrix`, `Crimson Eclipse`, `Glacial Prism`, and `Golden Mirage`.
  - **Static Themes:** `Pulse Coral`, `Acid Lime`, `Hot Magenta`, `Spotify Dark`, `Midnight Mint`, and `Catppuccin Rose`.
- **Beat-Reactive UI & Full-Screen Live Pulse View:**
  - Lock-free Rodio PCM beat & 8-band spectrum tap driving adaptive album-art accent glows, a 72-bar deterministic heartbeat waveform scrubber, a 32-bar full-screen **Live Pulse View** (`F`), space-aware `"Made for you"` sidebar suggestions, `"About the Artist"` cards, Artist pages (`Fans also like`), Album pages, Recently Played history, Taste Picker onboarding (`Tune Vibe`), and Personalized Mixes & 3-portrait Radio Stations.
- **Spotify Library Import (3 ways — no Premium required):**
  1. **Public Spotify URLs & Bulk `Ctrl+A` → `Ctrl+C` paste** (zero API key, plus direct URL paste into the top search bar).
  2. **Exportify `.csv` / Spotify GDPR `.json`** (`Playlist1.json`, `YourLibrary.json`) via native Windows file picker (`Browse...`).
  3. **Official Spotify OAuth 2.0 PKCE** (`Redirect URI: http://127.0.0.1:43821/callback`).
- **Ad-Free Full-Track Playback:**
  - Matches an optional **Local Music Folder** (`MP3`, `FLAC`, `M4A`, `WAV`, `OGG`, `OPUS`, `WEBM`, selectable via native Windows folder picker) first.
  - Otherwise resolves ad-free audio via InnerTube + `yt-dlp` with persistent local caching, upcoming-queue prefetching, and automatic `403`/`410` URL refresh.
- **Native Win32 Desktop Integration & Keyboard Shortcuts:**
  - **Minimize-to-Tray** keeps audio playing in the background (click tray icon to show/hide, right-click for playback & exit menu, re-launching `PulsePlay.exe` restores the running window).
  - **Global Windows Hardware Media Keys** (`Play/Pause`, `Next`, `Previous`, `Stop`) work even when minimized to tray.
  - **In-App Shortcuts:** `Space` play/pause, `N`/`P` next/prev, `←`/`→` ±5s seek, `↑`/`↓` ±5% volume, `M` mute, `S` shuffle, `R` repeat, `Q` queue, `L` like, `F` Live Pulse View, `/` or `Ctrl+K` search, `Esc` close modal or Pulse View.

## Requirements

- **End users (Windows 10/11 x64):** Just `PulsePlay.exe` — zero extra downloads. `yt-dlp.exe`, the Microsoft Edge WebView2 Evergreen Bootstrapper, and `WebView2LoaderStatic.lib` (MSVC CI builds) are bundled directly inside `PulsePlay.exe` and extracted automatically into `data/bin/` on first run.
- **Building from source:** Rust toolchain (`cargo`), plus optional `assets/vendor/yt-dlp.exe` and `assets/vendor/MicrosoftEdgeWebview2Setup.exe` (or `PULSEPLAY_BUNDLE_YTDLP` / `PULSEPLAY_BUNDLE_WEBVIEW2_SETUP`) to embed prerequisites into a local release build.
- **Optional:** Chromium browser (Brave, Edge, or Chrome) only if launching the legacy `--web` mode.

## Build & Run

```powershell
# Build optimized release binary (outputs target\release\PulsePlay.exe)
cargo build --release -j 4

# Run Rust & PWA unit tests
cargo test -j 4
node --test pwa/tests/pwa.test.mjs

# Launch native WebView2 desktop app (default)
.\target\release\PulsePlay.exe

# Or launch experimental GPUI native renderer
.\target\release\PulsePlay.exe --gpui

# Or run headless HTTP server only (default port 43821, override via PULSEPLAY_PORT)
.\target\release\PulsePlay.exe --server-only

# Or launch legacy Chromium --app web shell fallback
.\target\release\PulsePlay.exe --web
```

## Standalone Android App (`android/`)

PulsePlay also ships a standalone native **Android** app (`Kotlin` + `Jetpack Compose` + `Media3 ExoPlayer` + on-device `NewPipeExtractor`) that requires **no PC server and no `yt-dlp` binary**:

- **Ad-Free On-Device Streaming & Background Playback:** Resolves YouTube audio directly on-device via `NewPipeExtractor` with TTL caching and queue prefetching, played through a `MediaSessionService` foreground notification with lock-screen & Bluetooth controls.
- **Zero-Permission Beat-Reactive Engine:** Custom ExoPlayer `BeatAudioProcessor` taps decoded PCM frames directly to drive real-time bass energy, beat-ring ripples, a 72-bar heartbeat waveform scrubber, and a 48-bar live spectrum visualizer.
- **Full Discovery & Zero-Premium Spotify Import:** Deezer home feed (Arab Trending, Global Pop & Rap, Top Mixes, Artist Radio Stations, Favorite Artists), Search with YouTube fallback, Artist pages (`Fans also like`), Album pages, plus public Spotify URL, bulk track link, Exportify `.csv`, and Spotify GDPR `.json` imports.
- **All 17 Themes:** All 11 animated live Canvas themes (`Cosmic Drift`, `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, `Abyssal Biolume`, `Velvet Synthwave`, `Emerald Matrix`, `Crimson Eclipse`, `Glacial Prism`, `Golden Mirage`) + 6 static dark themes.

```powershell
# Run Android unit tests and build APKs locally (requires JDK 21 & Android SDK 34)
cd android
.\gradlew.bat testDebugUnitTest assembleRelease assembleDebug
# Outputs:
#   android\app\build\outputs\apk\release\app-release.apk
#   android\app\build\outputs\apk\debug\app-debug.apk
```

A GitHub Actions workflow (`.github/workflows/android-apk.yml`) also builds and uploads `PulsePlay-Android.apk` automatically.

## Standalone iOS App (`ios/`)

PulsePlay also ships a standalone native **SwiftUI iOS** app (`iOS 16.0+`, `Swift 5.9`, `AVPlayer`, `MPNowPlayingInfoCenter`, on-device InnerTube resolver) that requires **no PC server and no `yt-dlp` binary**:

- **Ad-Free On-Device Streaming & Background Audio:** Pure-Swift `YouTubeAudioResolver` queries InnerTube Search & multi-client Player (`IOS`, `ANDROID_VR`, `TVHTML5`) for native `AVPlayer` AAC/M4A & HLS streams with TTL caching, persistent video mapping, and next-2 queue prefetching. Supports background audio (`UIBackgroundModes: audio`), lock-screen artwork, Control Center scrubbing, and headphone unplug pause.
- **Beat-Reactive UI & 17 Themes:** Native GPU-accelerated SwiftUI `TimelineView` + `Canvas` engine for all 11 animated live themes (`Cosmic Drift`, `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, `Abyssal Biolume`, `Velvet Synthwave`, `Emerald Matrix`, `Crimson Eclipse`, `Glacial Prism`, `Golden Mirage`) + 6 static dark themes, adaptive album-art accent glow, 72-bar deterministic heartbeat waveform scrubber, and 48-bar live spectrum visualizer.
- **Full Discovery & Zero-Premium Spotify Import:** Deezer home feed (Arab Trending, Global Charts, Top Mixes, Tri-Avatar Artist Radio Stations, Favorite Artists), debounced Search with YouTube fallback, Artist pages (`Fans also like`), Album pages, plus public Spotify URL, bulk track links, Exportify `.csv`, and Spotify GDPR `.json` imports via the iOS Files picker.

### Sideloading `PulsePlay-iOS.ipa`

Download the unsigned `PulsePlay-iOS.ipa` from [GitHub Releases](https://github.com/itx3010/PulsePlay/releases) (or the `iOS IPA Build` Actions artifact) and install it with **AltStore**, **SideStore**, **Sideloadly**, or **TrollStore**.

### Building Locally (macOS + Xcode 16 + XcodeGen)

```bash
cd ios
brew install xcodegen
xcodegen generate
xcodebuild test -project PulsePlay.xcodeproj -scheme PulsePlay -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO
```

A GitHub Actions macOS workflow (`.github/workflows/ios-ipa.yml`) runs `XCTest` and packages `PulsePlay-iOS.ipa` automatically.

## iPhone Safari Web App / PWA (`pwa/`) — Zero PC, Zero Sideloading

Open **[https://itx3010.github.io/PulsePlay/](https://itx3010.github.io/PulsePlay/)** in Safari on your iPhone, tap **Share (↑)** → **Add to Home Screen**, and launch **PulsePlay** full-screen with zero PC, zero sideloading, and zero 7-day expiration:

- **100% Standalone in Safari:** Deezer catalog discovery (Arab + Global Home Feed, Search, Artist Profiles with *Fans Also Like*, Albums, Artist Radio), full-length native `<audio>` M4A streaming with iOS Lock Screen & Control Center (`MediaSession`), automatic YouTube IFrame + Deezer Preview fallback, all 17 themes (11 Live GPU Canvas + 6 Static), 72-bar heartbeat waveform scrubber, 48-bar beat visualizer, and local Spotify import (Exportify `.csv`, Spotify GDPR `.json`, Bulk Track Links).
- Deployed automatically to GitHub Pages via `.github/workflows/pages-pwa.yml`.

## How to Upload Your Spotify Playlists (Using Exportify — Free, No Premium Needed)

Works on **iPhone Safari Web App, iOS, Android, and Windows**:

1. Open **[Exportify](https://exportify.net/)** (or [watsonbox.github.io/exportify](https://watsonbox.github.io/exportify/)) in your browser and sign in with your Spotify account.
2. Click **Export** next to any playlist (or **Export All**) to download the `.csv` file to your device (on iPhone, it saves to the **Files** app under **Downloads**).
3. Open **PulsePlay** → tap **Import** (or **Library → Spotify Import**) → tap **Choose File** and pick your downloaded `.csv` file.
4. Your entire playlist imports instantly and stays saved locally on your device.

## Privacy & Local Data

All user settings, imported playlists, listening history, caches, and OAuth tokens are stored strictly locally in `data/` (excluded via `.gitignore`) and never leave your machine.
