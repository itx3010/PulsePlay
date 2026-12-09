# PulsePlay

Standalone ad-free desktop music player for Windows 11 written in **Rust** (`axum` + `tokio` + `reqwest` + native Win32 system tray, Minimize-to-Tray, and Maximize-to-Borderless-Fullscreen) with Spotify library import, live catalog discovery, beat-reactive Pulse UI, animated live themes, and full-track ad-free audio playback.

## Highlights

- **Single self-contained native binary (`PulsePlay.exe`)** — zero `node.exe` or Electron runtime required (~6.6 MB). Embeds the multi-resolution Windows icon (`assets/pulseplay.ico`) and fallback `web/` assets.
- **6 Animated Live Themes + 6 Static Themes:**
  - **Live Themes (beat-reactive canvas behind frosted dark-glass panels, 0% CPU when hidden):** `Cosmic Drift` (stars & asteroids), `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, and `Abyssal Biolume`.
  - **Static Themes:** `Pulse Coral`, `Acid Lime`, `Hot Magenta`, `Spotify Dark`, `Midnight Mint`, `Catppuccin Rose`, plus a live **Custom CSS** editor.
- **Beat-Reactive UI & Live Pulse View:**
  - Web Audio API bass-reactive heartbeat waveform scrubber, beat rings, 48-bar full-screen **Live Pulse View**, space-aware `Made for you` sidebar recommendations, Artist pages (`Fans also like`), Album pages, and Personalized Mixes & Radio Stations.
- **Spotify Library Import (3 ways — no Premium required):**
  1. **Public Spotify URLs & Bulk `Ctrl+A` → `Ctrl+C` paste** (zero API key).
  2. **Exportify `.csv` / Spotify GDPR `.json`** (`Playlist1.json`, `YourLibrary.json`).
  3. **Official Spotify OAuth 2.0 PKCE** (`Redirect URI: http://127.0.0.1:43821/callback`).
- **Ad-Free Full-Track Playback:**
  - Matches an optional **Local Music Folder** (`MP3`, `FLAC`, `M4A`, `WAV`, `OGG`, `OPUS`, `WEBM`) first.
  - Otherwise resolves ad-free audio via InnerTube + `yt-dlp` with persistent local caching, hover/queue prefetching, HTTP `Range` streaming, and automatic `403`/`410` URL refresh.
- **Native Win32 Desktop Integration:**
  - **Minimize-to-Tray** keeps audio playing in the background (click tray icon to show/hide, right-click for menu, re-launching `PulsePlay.exe` restores the running window).
  - **Hide Top Bar on Fullscreen** turns clicking the Maximize `□` square into borderless fullscreen (press `F11` to exit).

## Requirements

- Windows 10/11 (x64)
- A Chromium browser installed (Brave, Edge, or Chrome — used in frameless `--app` mode)
- [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) on `PATH` for online streaming (optional if using a Local Music Folder)
- Rust toolchain (`cargo`) to build from source

## Build & Run

```powershell
# Build optimized release binary (outputs target\release\PulsePlay.exe)
cargo build --release

# Run tests
cargo test

# Launch desktop app
.\target\release\PulsePlay.exe

# Or run headless HTTP server only (default port 43821, override via PULSEPLAY_PORT)
.\target\release\PulsePlay.exe --server-only
```

## Standalone Android App (`android/`)

PulsePlay also ships a standalone native **Android** app (`Kotlin` + `Jetpack Compose` + `Media3 ExoPlayer` + on-device `NewPipeExtractor`) that requires **no PC server and no `yt-dlp` binary**:

- **Ad-Free On-Device Streaming & Background Playback:** Resolves YouTube audio directly on-device via `NewPipeExtractor` with TTL caching and queue prefetching, played through a `MediaSessionService` foreground notification with lock-screen & Bluetooth controls.
- **Zero-Permission Beat-Reactive Engine:** Custom ExoPlayer `BeatAudioProcessor` taps decoded PCM frames directly to drive real-time bass energy, beat-ring ripples, a 72-bar heartbeat waveform scrubber, and a 48-bar live spectrum visualizer.
- **Full Discovery & Zero-Premium Spotify Import:** Deezer home feed (Arab Trending, Global Pop & Rap, Top Mixes, Artist Radio Stations, Favorite Artists), Search with YouTube fallback, Artist pages (`Fans also like`), Album pages, plus public Spotify URL, bulk track link, Exportify `.csv`, and Spotify GDPR `.json` imports.
- **All 12 Themes:** All 6 animated live Canvas themes (`Cosmic Drift`, `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, `Abyssal Biolume`) + 6 static dark themes.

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
- **Beat-Reactive UI & 12 Themes:** Native GPU-accelerated SwiftUI `TimelineView` + `Canvas` engine for all 6 animated live themes (`Cosmic Drift`, `Aurora Borealis`, `Cyber Rain`, `Sakura Breeze`, `Solar Ember`, `Abyssal Biolume`) + 6 static dark themes, adaptive album-art accent glow, 72-bar deterministic heartbeat waveform scrubber, and 48-bar live spectrum visualizer.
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

- **100% Standalone in Safari:** Deezer catalog discovery (Arab + Global Home Feed, Search, Artist Profiles with *Fans Also Like*, Albums, Artist Radio), full-length native `<audio>` M4A streaming with iOS Lock Screen & Control Center (`MediaSession`), automatic YouTube IFrame + Deezer Preview fallback, all 12 themes (6 Live GPU Canvas + 6 Static), 72-bar heartbeat waveform scrubber, 48-bar beat visualizer, and local Spotify import (Exportify `.csv`, Spotify GDPR `.json`, Bulk Track Links).
- Deployed automatically to GitHub Pages via `.github/workflows/pages-pwa.yml`.

## How to Upload Your Spotify Playlists (Using Exportify — Free, No Premium Needed)

Works on **iPhone Safari Web App, iOS, Android, and Windows**:

1. Open **[Exportify](https://exportify.net/)** (or [watsonbox.github.io/exportify](https://watsonbox.github.io/exportify/)) in your browser and sign in with your Spotify account.
2. Click **Export** next to any playlist (or **Export All**) to download the `.csv` file to your device (on iPhone, it saves to the **Files** app under **Downloads**).
3. Open **PulsePlay** → tap **Import** (or **Library → Spotify Import**) → tap **Choose File** and pick your downloaded `.csv` file.
4. Your entire playlist imports instantly and stays saved locally on your device.

## Privacy & Local Data

All user settings, imported playlists, listening history, caches, and OAuth tokens are stored strictly locally in `data/` (excluded via `.gitignore`) and never leave your machine.
