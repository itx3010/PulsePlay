# HANDOVER — PulsePlay

The memory of this repository: what it is, why it is shaped this way and what has bitten. Every
session that learns something a later one needs writes it here before it ends.

## 1. What this is

Standalone ad-free music player across Windows desktop (Rust + Web), Android (Kotlin/Compose), iOS
(SwiftUI), and Safari PWA with Spotify import, live catalog discovery, and beat-reactive themes.

## 2. How it is put together

Four self-contained clients share the same product concept and 17 themes (11 live animated + 6
static) while storing all personal user data locally:

- **Windows desktop (`src/`, `web/`, `build.rs`, `Cargo.toml`)** — single native Rust binary
  (`PulsePlay.exe`) using `tao 0.38` + `wry 0.58` (Microsoft Edge WebView2) + `axum` + `tokio` +
  `reqwest` + `windows-sys` (with optional `--gpui` `gpui 0.2.2` + `rodio 0.23.0`, legacy
  Chromium `--web`, and `--server-only` modes). By default launches a native Win32 WebView2 window
  (`src/webview_host.rs`) rendering the embedded original `web/*` UI served by the in-process
  loopback Axum server (`127.0.0.1:43821`, override via `PULSEPLAY_PORT`) with Win32
  Minimize-to-Tray, single-instance restore, and global hardware media keys (`src/tray.rs`).
  Resolves audio from a local folder or InnerTube/`yt-dlp` (`src/audio.rs`, automatically
  extracting compile-time bundled `yt-dlp.exe` and the WebView2 Evergreen Bootstrapper from
  `PulsePlay.exe` into `data/bin/` via `src/bundled_deps.rs` + `build.rs` with SHA-256 stamp
  verification, sibling/PATH fallback, and GPUI fallback if WebView2 is unavailable offline),
  queries Deezer catalog (`src/catalog.rs`), imports Spotify links/CSV/GDPR JSON/PKCE OAuth
  (`src/spotify.rs`), and persists settings/playlists/caches in gitignored `data/`
  (`src/store.rs`, `src/library_ops.rs`).
- **Safari PWA (`pwa/`)** — zero-server static web app deployed to GitHub Pages
  (`.github/workflows/pages-pwa.yml`). Modular ES modules in `pwa/js/` (`app.js`, `audio.js`,
  `deezer.js`, `spotify.js`, `store.js`, `themes.js`), tested with Node's built-in test runner
  (`node --test pwa/tests/pwa.test.mjs`).
- **Android app (`android/`)** — standalone Kotlin + Jetpack Compose + Media3 ExoPlayer + on-device
  `NewPipeExtractor` with `BeatAudioProcessor` and `MediaSessionService`. Built and unit-tested via
  Gradle (`./gradlew testDebugUnitTest assembleRelease assembleDebug`, CI in
  `.github/workflows/android-apk.yml`).
- **iOS app (`ios/`)** — standalone SwiftUI (`iOS 16+`) + `AVPlayer` + on-device InnerTube resolver
  generated via `XcodeGen` (`ios/project.yml`). Built and tested via macOS GitHub Actions
  (`.github/workflows/ios-ipa.yml`).

## 3. Decisions

Each of these was a choice. Read the reason before reversing one. Add the date and who decided.

1. **2026-12-09 (Alex)** — Native multi-platform stack (Rust + Win32 desktop, vanilla JS/CSS PWA,
   Kotlin/Compose Android, SwiftUI iOS) instead of the default Go/Next.js web stack, because
   PulsePlay is a local-first standalone desktop and mobile media player with no central server.
2. **2026-12-09 (Alex)** — Installed `groundwork` v0.19.0 for repo rules, Claude Code hooks,
   `.githooks/`, worktree scaffolding, UI/security/performance rules, and `relay-handoff`.
   Kept existing `.github/workflows/` untouched (GitHub-hosted runners on `itx3010/PulsePlay`).
3. **2026-12-09 (Alex)** — Migrated Windows desktop UI from Chromium `--app` web shell to a native
   GPU-rendered GPUI (`gpui 0.2.2`) app with native Rust audio (`rodio 0.23.0`), phased 1:1 with
   the existing web layout while keeping `web/`, `--server-only`, and `--web` intact.
4. **2026-12-10 (Alex)** — Switched the default Windows desktop host to a native Microsoft Edge
   WebView2 window (`tao 0.38` + `wry 0.58` in `src/webview_host.rs`) rendering the exact original
   `web/` UI from the in-process Axum server, because `gpui 0.2.2` lacks Unicode BiDi/RTL Arabic
   contextual glyph shaping on Windows, `rodio 0.23.0` default features lacked AAC/Opus decoders
   for `yt-dlp` streams, and the user wanted the exact original `web/` UI with zero Chromium
   browser chrome. Kept `--gpui`, `--web`, and `--server-only` flags intact.

## 4. Traps

What looked right and was wrong. One entry per trap: what happens, why, and how to avoid it.

1. **Git hooks are not active on a fresh clone** — `.githooks/` is tracked in git, but Git ignores
   it until `git config core.hooksPath .githooks` is run once per clone (`groundwork` sets it on
   install and `worktree-ready.mjs` sets it on new worktrees).
2. **CRLF breaks POSIX hooks on Windows** — `.gitattributes` forces LF endings on `.githooks/*`
   and `*.sh`. Do not remove `.gitattributes` or commit CRLF into `.githooks/`.
3. **Never commit `data/`** — `data/` holds local playlists, listening history, caches, and
   Spotify OAuth tokens. It is excluded via `.gitignore`; keep all personal state under `data/`.
4. **Hook overrides** — When a rare deliberate exception is needed, prefix the command with
   `PULSEPLAY_ALLOW_MAIN_COMMIT=1`, `PULSEPLAY_ALLOW_MAIN_PUSH=1`, `PULSEPLAY_ALLOW_COMMENTS=1`,
   `PULSEPLAY_ALLOW_BRANCH_SWITCH=1`, or `PULSEPLAY_ALLOW_ATTRIBUTION=1`.
5. **No self-hosted `active-server` runner on `itx3010/PulsePlay`** — Existing workflows target
   GitHub-hosted runners (`ubuntu-latest` / `macos-latest`). Do not add `groundwork --ops`
   workflows pointing at `active-server` unless a self-hosted runner is registered on the repo.
6. **GPUI 0.2.2 on Windows traps** — Disable `gpui`'s default `windows-manifest` feature in
   `Cargo.toml` so it does not clash with `winresource` in `build.rs`, AND embed the PerMonitorV2 +
   `Microsoft.Windows.Common-Controls` 6.0.0.0 manifest via `res.set_manifest(...)` in `build.rs`
   (otherwise `comctl32.dll` v5.82 loads without `TaskDialogIndirect` and exits `0xc0000139`);
   `RenderImage` expects premultiplied BGRA pixels; and `Application::run` must register
   `cx.on_window_closed` to call `cx.quit()` when `cx.windows().is_empty()` or closing the window
   leaves the process holding the single-instance mutex.
7. **`ShowWindowAsync` restore race in GPUI Win32 tray** — `GpuiTrayState::restore_app_window`
   calls `ShowWindowAsync(SW_RESTORE)` from the tray thread while the GPUI window lives on the
   main thread. Clearing `hidden_in_tray` immediately lets the 150ms `on_tick` timer observe
   `IsIconic(app) != 0` before GPUI processes `SW_RESTORE` and immediately re-hide the window.
   Keep the `restoring_until` grace window (`800ms`, cleared as soon as `IsIconic(app) == 0`).
8. **Swift `[Character]` treats `\r\n` as a single extended grapheme cluster** — In
   `ios/PulsePlay/Services/SpotifyImporter.swift`, `switch ch` over `Array(content)` did not match
   `case "\r":` or `case "\n":` on CRLF Exportify CSVs, collapsing all lines into one row. Always
   match `case "\r\n", "\r", "\n":` when scanning Swift `Character`s for line endings.
9. **`webview2-com-sys` links dynamically on MinGW GNU vs statically on MSVC** — On
   `x86_64-pc-windows-msvc` (CI), `webview2-com-sys` links `WebView2LoaderStatic.lib` into
   `PulsePlay.exe` (single-file binary). On `x86_64-pc-windows-gnu` (local MinGW), it imports
   `WebView2Loader.dll` dynamically and exits `0xC0000135` if the DLL is not beside the `.exe`.
   `build.rs` copies `WebView2Loader.dll` into `target/<profile>/` automatically for non-MSVC
   Windows builds; copy `WebView2Loader.dll` alongside `PulsePlay.exe` whenever relocating a
   MinGW-built binary (such as `build/PulsePlay.exe`).
10. **Never sign Android release APKs with an ephemeral CI `debug.keystore`** — Each GitHub
    Actions `ubuntu-latest` runner generates a random `~/.android/debug.keystore`, causing
    Android in-app updates to fail with *"App not installed as package conflicts with an existing
    package"*. Release APKs must always be signed with the persistent keystore stored in GitHub
    Actions secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
    `ANDROID_KEY_PASSWORD`; cert SHA-256 `A4:3E:59:A3:A0:46:7F:0C:FB:B3:B4:97:BF:74:F6:5F:B3:17:92:B8:53:03:27:D9:48:28:23:21:E6:75:84:5D`),
    enforced fail-closed by `PULSEPLAY_REQUIRE_RELEASE_SIGNING=true` in
    `android/app/build.gradle.kts` and `.github/workflows/android-apk.yml`.
11. **Never force `android_vr` ahead of `yt-dlp`'s default YouTube client** — Overriding
    `youtube:player_client=android_vr,android,tv_embedded,web` triggers YouTube's
    `LOGIN_REQUIRED` bot-check on Profile 1 and forces every track into Profile 2's 360p MP4
    video fallback (`itag=18`, 5–8× larger) or `ytsearch3` retries. Keep
    `youtube:skip=hls,dash,translated_subs` as `YTDLP_EXTRACTOR_PROFILES[0]` so `yt-dlp` uses its
    built-in default client chain and resolves audio-only `m4a` (`itag=140`, `HTTP 206 audio/mp4`)
    on the first invocation.
12. **YouTube `ANDROID`/`IOS` InnerTube URLs 403 on `Range: bytes=0-` and past 1 MB** — Without a
    GVS PO token, `ANDROID` and `IOS` `googlevideo.com` URLs reject Chromium `<audio>`'s open-ended
    `Range: bytes=0-` (and any byte past 1 MB) with `HTTP 403`, silently forcing every track into a
    >5s `yt-dlp.exe` retry waterfall. Use `VISIONOS` (`clientName: "VISIONOS"`, `clientVersion:
    "1.02"`, `X-Youtube-Client-Name: 101`) with a cached `https://www.youtube.com/sw.js_data`
    visitor session (`visitorData` + `Cookie`), and send `Range: bytes=0-` on background cache /
    offline downloads (39 MB/s vs 33 KB/s without `Range`). Also hide the Win32 `tao::Window`
    (`window.set_visible(false)`) BEFORE dropping `WebView` on close (and never call
    `ShowWindowAsync(SW_SHOW)` in `GpuiTrayState::shutdown_all`) so the unpainted white parent
    window never flashes on close.

## 5. Log

Newest first. One entry per change that a later reader needs the story of: what was done, what
was verified, what was left.

- **2026-12-11** — Android `v1.2.8` Parity (`VISIONOS` InnerTube Fast-Path & 512 MB LRU Disk Audio Cache, `feat/android-v1-2-8-visionos-and-audio-cache`):
  - **Native `VISIONOS` InnerTube Fast-Path (`YouTubeAudioResolver.kt`, `PulsePlayApp.kt`)**:
    - Ported desktop `v1.2.8`'s `VISIONOS` InnerTube client (`1.02`, `X-Youtube-Client-Name: 101`,
      cached `sw.js_data` visitor session pre-warmed at startup, 25-min TTL, 1-retry session refresh
      on non-`OK`, 4s call timeout, AAC-LC `itag=140`/`mp4a.40.2` preference over `audio/webm`) ahead
      of `NewPipeExtractor` (`StreamInfo.getInfo`), with a 5-minute per-video `innertubeFailedIds`
      backoff guard on `forceRefresh` / `invalidateCachedStream`.
  - **Automatic Bounded 512 MB LRU Disk Audio Cache (`AudioDiskCache.kt`, `PulsePlaybackService.kt`, `PlaybackController.kt`, `PulseViewModel.kt`, `ThemesSettingsScreen.kt`)**:
    - Added `AudioDiskCache` under `cacheDir/audio_cache` (`512 MB` / `400` tracks, `40 MB` max single
      track, `16 KB` min integrity check, SHA-256 filenames, `Range: bytes=0-` background downloads,
      atomic `.part` writes, `Content-Length` truncation rejection, startup orphan pruning, and LRU
      eviction).
    - Wrapped `OkHttpDataSource.Factory` in `DefaultDataSource.Factory` inside `PulsePlaybackService`
      so Media3 ExoPlayer plays both instant local `file://` cached audio and remote `https://`
      streams seamlessly, surfaced disk cache count & MB in Settings, bumped Android to `versionCode = 8`
      / `versionName = "1.2.8"`, and added `AndroidV128ParityTest.kt`.

- **2026-12-11** — Desktop `VISIONOS` InnerTube Fix, Non-Blocking Startup & Close White-Screen Fix (`fix/desktop-fast-visionos-and-close-flash`):
  - **Root cause of >5s wait (`src/audio.rs`, `src/server.rs`, `src/audio_cache.rs`, `src/downloads.rs`, `src/bundled_deps.rs`, `src/main.rs`)**:
    - `ANDROID`/`IOS` InnerTube URLs returned `HTTP 403` on WebView2 `<audio>`'s `Range: bytes=0-`
      and past 1 MB, causing `handle_stream` to clear `yt_map` and fall back to `yt-dlp.exe` on
      every track (>5s); `/api/state` also blocked app startup behind `yt-dlp.exe --version`.
    - Switched `extract_with_innertube` to YouTube's `VISIONOS` client (`1.02`, `X-Youtube-Client-Name: 101`)
      with a pre-warmed cached `sw.js_data` visitor session (1-retry session refresh on non-`OK`,
      ~150–250ms resolution + `HTTP 206` on `Range: bytes=0-` and full playback past 1 MB), preserved
      valid `youtube_id` on `handle_stream` retries instead of wiping `yt_map`, added `Range: bytes=0-`
      to `audio_cache` and `downloads` (~39 MB/s vs 33 KB/s throttled), and made `/api/state` use
      non-blocking `cached_yt_dlp_status()`.
  - **Root cause of white screen on close (`src/webview_host.rs`, `src/tray.rs`)**:
    - `webview_host.rs` dropped `webview_slot` while the Win32 parent window was still visible,
      exposing its unpainted white client area, and `GpuiTrayState::shutdown_all` called
      `ShowWindowAsync(app, SW_SHOW)` right before `WM_CLOSE`.
    - Added `begin_window_close()` calling `window.set_visible(false)` before `webview_slot.take()`
      on both `CloseRequested` and `WindowClose`, started `WindowBuilder` with `with_visible(false)`
      until WebView2 attaches, and removed `ShowWindowAsync(app, SW_SHOW)` from `shutdown_all()`.

- **2026-12-11** — Desktop Native Rust InnerTube Fast-Path & Bounded LRU Disk Audio Cache (`feat/desktop-fast-innertube-and-audio-cache`):
  - **Native Rust InnerTube Fast-Path (`src/audio.rs`)**:
    - Added `extract_with_innertube()` and `parse_innertube_player_response()` querying YouTube's
      `/youtubei/v1/player?prettyPrint=false` over the pooled keep-alive `reqwest::Client` using
      verified mobile profiles (`ANDROID` -> `ANDROID_VR` -> `IOS`, 4s per-profile timeout),
      preferring default-track AAC-LC `audio/mp4` (`mp4a.40.2` / `itag=140`) over `audio/webm`,
      rejecting non-`OK` statuses, HLS manifests, and `signatureCipher`-only entries, and attaching
      the profile's matched `User-Agent` (~143ms vs ~3,280ms `yt-dlp.exe` cold start).
    - Wired InnerTube ahead of `yt-dlp.exe` in both `resolve_uncached()` and `prefetch_tracks()`
      with transparent fallback to `extract_with_yt_dlp` (keeping `YTDLP_EXTRACTOR_PROFILES`
      unchanged per §4 Trap #11), plus a 5-minute per-video `innertube_failed_ids` backoff guard
      triggered on HTTP `400|403|404|410`, invalid content-type retries, and `forceRefresh` so
      blocked InnerTube streams immediately fall back to `yt-dlp.exe` without retry loops.
  - **Automatic Bounded 512 MB LRU Disk Audio Cache (`src/audio_cache.rs`, `src/server.rs`, `src/main.rs`)**:
    - Added `AudioCacheManager` storing played tracks under `data/audio-cache/` with SHA-256
      generated filenames, `data/audio-cache.json` index, `512 MB` total cap, `40 MB` single-track
      cap, `16 KB` minimum integrity check, `400`-track cap, `Content-Length` truncation rejection,
      atomic `.part` rename, startup orphan/missing-file pruning, and LRU eviction by
      `last_accessed_at` (with throttled access-timestamp persistence).
    - Wired `audio_cache` into `AppState`: `/api/resolve` and `/api/stream/{id}` serve cached
      tracks directly via `serve_local_audio` (HTTP 206 byte-ranges from disk, `"sourceType": "cache"`),
      non-HEAD remote streams trigger deduplicated non-blocking `cache_in_background`,
      `forceRefresh` invalidates cached entries, `/api/prefetch` skips already-cached/offline IDs,
      `/api/sponsorblock` checks `audio_cache` for `youtube_id`, and `/api/health` exposes
      `audioCacheCount`/`audioCacheBytes`.
  - **Verification**: `cargo check -j 4` (0 warnings in touched files), `cargo test -j 4` (`84/84`,
    including 3 InnerTube parser/guard tests and 5 disk cache/LRU/mock-HTTP background tests), and
    `node --test pwa/tests/pwa.test.mjs` (`22/22`) all green.

- **2026-12-11** — Windows Desktop Library Render Performance Fix (`fix/pc-library-render-performance`):
  - **Root causes fixed (`web/app.js`, `web/pulse-engine.js`, `web/styles.css`)**:
    - Replaced `O(N²)` `isTrackLiked()` linear scans with a memoized `Set` (`getLikedIdSet()`),
      cutting 2,000-track liked checks from `39.44ms` to `0.39ms` (`101×` faster).
    - Upgraded `buildTrackTable()` to progressive chunked rendering (`60` initial rows in a
      `DocumentFragment` + `IntersectionObserver` scroll-chunking + keyboard/fallback `Load more`),
      delegated `tbody` events (`5` listeners per table instead of `10 × N`), cached SVG template
      cloning (`cloneCachedSvg`), and `decoding="async"` thumbnails while still passing the full
      playlist array to `playTrackList()` so Play All, Shuffle, Next, and pre-buffering work across
      the entire list.
    - Made `renderQueue()` lazy while the Queue tab is hidden (`0` DOM writes on play when closed)
      and windowed/chunked (`80` rows around `state.queueIndex` with delegated clicks and progressive
      scroll loading) when open; reduced `highlightPlayingRows()` to `O(1)` queries on active rows;
      memoized `renderSidebar()` playlist DOM rebuilds; and fixed `renderDownloadsView()` calling
      undefined `createTrackTable()` instead of `buildTrackTable()`.
    - Eliminated 60fps forced synchronous style recalc & layout in `PulseEngine.startLoop()`
      (`web/pulse-engine.js`): cached `waveCanvas` width via `ResizeObserver` and theme colors with
      throttled sampling before writes, skipped redundant `:root` `--beat-energy`/`--beat-scale`
      writes when unchanged/paused (`0` writes/sec idle vs `120`/sec before), and skipped idle
      waveform redraws.
    - Added `table-layout: fixed`, explicit action/album column widths, and CSS `contain` /
      `content-visibility` rules in `web/styles.css`.
  - **Verification**: `cargo test -j 4` (`76/76`), `node --test pwa/tests/pwa.test.mjs` (`22/22`),
    and `node --check web/app.js web/pulse-engine.js` all green.

- **2026-12-11** — Desktop & Android Next-Track Audio Pre-Buffering + Search/Scroll Serial Prefetch (`feat/prebuffer-and-search-prefetch`):
  - **Windows Desktop (`src/audio.rs`, `src/server.rs`, `web/index.html`, `web/pulse-engine.js`, `web/app.js`)**:
    - Added a standby `<audio id="audio-el-next">` deck connected into `PulseEngine`'s shared Web Audio
      EQ/compressor/gain/analyser chain (`audioEls` + `setActiveAudioEl`), pre-resolving and pre-buffering
      the next sequential queue track (+1) after playback starts and hot-swapping decks in `playQueueIndex`
      for instant transitions (with automatic retry fallback if the pre-buffered stream errors).
    - Serialized Rust `AudioResolver::prefetch_tracks` with `prefetch_lock` and `has_active_user_resolve`
      yielding so background prefetches never run concurrently or compete with user clicks, and added
      `wait: true` support to `POST /api/prefetch` so client `AbortController` cancellation drops the
      handler and kills `yt-dlp` via `kill_on_drop(true)`.
    - Added a cancellable serial low-priority prefetcher in `web/app.js` that pre-resolves tracks +2/+3
      in playlists, serially pre-resolves the top 5 search results after a `300ms` settle delay, observes
      visible rows on scroll (`IntersectionObserver`) + hover/focus, and cancels immediately on track
      clicks, new search input, or navigation.
  - **Android (`YouTubeAudioResolver.kt`, `PlaybackController.kt`, `PulseViewModel.kt`, `SearchScreen.kt`, `PulsePlayRoot.kt`)**:
    - Added `activeUserResolves` yielding, `isCached`, `selectPrefetchCandidates`, and cancellable serial
      `prefetchTracksSerially` to `YouTubeAudioResolver`.
    - Upgraded `PlaybackController` to pre-resolve and queue the next sequential track (+1) directly onto
      ExoPlayer (`addMediaItem`) for native gapless pre-buffering and instant `onMediaItemTransition` /
      `skipNext()` promotion, followed by serialized pre-resolving of tracks +2 and +3, while clearing
      queued items cleanly on shuffle/repeat/queue changes and recovering cleanly if item 1 errors.
    - Wired `PulseViewModel` and `SearchScreen` (`LazyListState` visible-item tracking) to serially
      pre-resolve the top 5 search results after typing settles plus visible rows on scroll, cancelling
      immediately on typing, clearing, leaving search, or tapping any track.
  - **Verification**: `cargo test` (`76/76`), `node --test pwa/tests/pwa.test.mjs` (`22/22`),
    `node --check web/app.js web/pulse-engine.js`, and Android `./gradlew testDebugUnitTest` (JDK 17)
    all green.

- **2026-12-11** — Android Playback Hardening, Auto-Retry & `v1.2.4` Release (PRs #36, #37, #39):
  - **PR #36 (`fix/android-playback-hardening`)**: hardened `PlaybackController.kt` to retry fresh
    full-stream resolution once after invalidating expired cached URLs on `onPlayerError`, removed
    automatic parallel `prefetchTracks` bursts in `loadAndPlayIndex` and `startTrackRadio`,
    serialized `YouTubeAudioResolver.prefetchTracks` and added `forceRefresh`, added semantic
    `warning` token to `PulseThemeSpec`, and surfaced a `30s preview` badge in `MiniPlayerBar`
    plus a persistent `Playing 30s preview` notice with plain-English fallback reason and one-tap
    **Retry** button in `NowPlayingOverlay`.
  - **PR #37 (`fix/android-auto-retry-preview`)**: added automatic single background full-track
    retry (`2.5s` delay, `shouldAutoRetryPreviewFallback`) when a track lands on the 30-second
    preview, seamlessly upgrading the active `MediaItem` from the current playback position
    (`computeUpgradeResumePositionMs`) while preserving play/pause state and showing live retry
    status in `MiniPlayerBar` and `NowPlayingOverlay`.
  - **Version `1.2.4`**: bumped `Cargo.toml`/`Cargo.lock` and `android/app/build.gradle.kts`
    (`versionCode = 6`, `versionName = "1.2.4"`) with unit tests in `ReliabilityFixesTest.kt`.

- **2026-12-11** — Desktop Fast & Reliable Stream Playback (`fix/desktop-fast-reliable-playback`):
  - Restored `youtube:skip=hls,dash,translated_subs` as `YTDLP_EXTRACTOR_PROFILES[0]` in
    `src/audio.rs` (keeping `android,web_safari` as fallback-only Profile 2), fixing the `v1.2.3`
    regression where hardcoded `android_vr` hit YouTube bot-checks and degraded every track to slow
    `itag=18` MP4 video or `RETRYING`/`ERROR` failures.
  - Added fast cached `resolve_yt_dlp_program` so track extraction no longer stalls behind startup
    `yt-dlp --version`, and decoupled `prefetch_tracks` from `self.inflight` using a dedicated
    `prefetching` set and single-profile fast path so background prefetches never block user clicks
    or propagate prefetch errors.
  - Refactored `playQueueIndex` in `web/app.js` to resolve via `POST /api/resolve` first (eliminating
    blind 3× `yt-dlp` retry waterfalls and surfacing real errors immediately), moved
    `preResolveNext()` after playback starts to avoid competing with the active track, and reset
    waveform progress (`pulseEngine.setProgress(0)`), skip markers, and timestamps on track switch
    and when `duration <= 0` so stale progress never lingers at `0:00 / 0:00`.

- **2026-12-10** — Android v1.2.0 Full Parity & Release `v1.2.0` APK Refresh (PR #30,
  `feat/android-v1-2-0-parity`):
  - **In-App Auto-Updater**: bumped `versionCode = 2` / `versionName = "1.2.0"`, added
    `REQUEST_INSTALL_PACKAGES` and `FileProvider` (`android/app/src/main/res/xml/file_paths.xml`),
    implemented `AppUpdater.kt` (SemVer parser, GitHub Releases `latest` parser for
    `PulsePlay-Android.apk`, strict HTTPS GitHub host allowlist, SHA-256 verification against asset
    `digest` / `SHA256SUMS.txt` / release body, APK ZIP magic check, and `FileProvider` package
    installer with `ACTION_MANAGE_UNKNOWN_APP_SOURCES` guidance), plus dismissible
    `UpdateAvailableBanner` in `PulsePlayRoot` and **App Updates** card in `ThemesSettingsScreen`.
  - **Endless Radio / Smart Autoplay**: persisted `autoplayEnabled` (default `true`) in
    `AppSettings`/`PulseStore`, added `DeezerCatalogClient.deduplicateRadioTracks` and
    `getRelatedTracksForSeed`, wired `PlaybackController.onTrackEnded()` auto-append and
    `startTrackRadio`, track `⋯` menu / Now Playing **Start Radio**, and Autoplay toggles in Queue
    sheet & Settings.
  - **SponsorBlock Auto-Skip & Volume Normalization**: added `sponsorblockEnabled` (default `true`)
    and `loudnessNormEnabled` (default `false`), fail-open cached `SponsorBlockClient.kt`,
    auto-skip in `PlaybackController` with waveform segment markers and `SponsorSkipUndoBanner`,
    and `LoudnessEnhancer` wired via `onAudioSessionIdChanged` in `PulsePlaybackService.kt`.
  - **Local Listening Stats ("Pulse Wrapped")**: added `ListeningStats.kt` + `PulseStore`
    (`listening_stats.json`, 5,000-event cap, session-ID upsert), seek-safe listening session
    tracking in `PlaybackController`, **Pulse Wrapped** highlight card in `LibraryScreen`,
    `PulseWrappedScreen` (`DetailRoute.Wrapped`) across all 17 themes, and 1080×1350 PNG Share Card
    via `WrappedShareCardRenderer.kt` + `FileProvider` + `ACTION_SEND`.
  - **Verification & Release `v1.2.0` Refresh**: added `AndroidV120ParityTest.kt` (24/24 Android
    unit tests + `assembleRelease`/`assembleDebug`/`lintVitalRelease` green locally and in CI
    `Android APK Build` run `48516142276`), 73/73 Rust tests, and 22/22 PWA tests. Downloaded the
    CI-built `PulsePlay-Android.apk` (`16,534,656` bytes, SHA-256
    `d115ba70dabe7148ab2a03d4e746617cac1e4fe089e8cdbe2cf478ecb7572a73`), refreshed
    `PulsePlay-Android.apk`, `SHA256SUMS.txt` (matching all three hosted Release `v1.2.0` binary
    digests), and Release `v1.2.0` notes.

- **2026-12-10** — PulsePlay v1.2.0 4-Feature Release (PRs #25–#28):
  - **PR #25 (`feat/in-app-auto-updater`)**: added `src/updater.rs` (non-blocking GitHub Releases
    `latest` check on launch + manual check in Settings, semver tag comparison against `Cargo.toml`
    `1.2.0`, SHA-256 verification against release checksums/digests, staged download under
    `data/updates/`, safe Windows `.exe` self-swap + `.old` cleanup on next launch) and
    `/api/update/*` routes + toast/Settings card in `web/`.
  - **PR #26 (`feat/endless-radio-autoplay`)**: added persisted Autoplay toggle (Queue panel +
    Settings) and per-track/artist "Start Radio" across Desktop (`src/catalog.rs`, `src/server.rs`,
    `web/`) and Safari PWA (`pwa/`, `sw.js` `v11`), fetching and deduplicating related Deezer tracks
    (`/track/{id}/related`, `/artist/{id}/radio`, `/artist/{id}/top`) when the queue ends with repeat
    off.
  - **PR #27 (`feat/sponsorblock-and-loudness`)**: added fail-open cached SponsorBlock API segment
    fetching (`src/sponsorblock.rs`, `pwa/js/sponsorblock.js`) for `music_offtopic`, `intro`,
    `outro`, `sponsor`, `selfpromo`, and `interaction` segments with auto-skip, Undo toast, seek-bar
    segment markers, and Settings toggle; added Web Audio API loudness normalization
    (`DynamicsCompressorNode` + makeup gain alongside existing 10-band EQ/crossfade) across Desktop
    (`web/pulse-engine.js`) and Safari PWA (`pwa/js/audio.js`, `sw.js` `v12`).
  - **PR #28 (`feat/local-listening-stats`)**: added 100% local listening stats persistence and
    analytics (`src/stats.rs` -> `data/listening-stats.json`, `/api/stats`, `/api/stats/record`,
    `/api/stats/clear`; `pwa/js/stats.js` + `PulseStore` `pulseplay_pwa_stats_v1`, `sw.js` `v13`)
    with seek-safe real-time listening session tracking, timezone-aware streaks, `This Week` /
    `This Month` / `All Time` timeframes, themed **Pulse Wrapped** sidebar/Library views across all
    17 themes, and one-click 1080×1350 Canvas PNG share-card export. Verified 73/73 Rust tests (0
    Rust warnings) and 22/22 PWA tests.

- **2026-12-10** — Desktop Stream Recovery & Safari PWA 2x Duration Fix
  (`fix/desktop-stream-and-safari-duration`): hardened `src/audio.rs` (`extract_with_yt_dlp` now
  enforces direct non-HLS HTTP(S) formats, rejects `.m3u8`/`manifest.googlevideo.com` URLs,
  forwards `yt-dlp`'s matched `User-Agent`, uses `ytsearch3:` with `--ignore-errors`, and exposes
  `invalidate_yt_map` + `normalize_stream_content_type`), hardened `/api/stream/{id}` and
  `/api/resolve` in `src/server.rs` (`?refresh=1` / `forceRefresh`, retry on `400|403|404|410` or
  non-audio `Content-Type`, normalizing `application/octet-stream`), and upgraded `web/app.js`
  (`playQueueIndex` auto-retries with cache-busting `?refresh=1`, falls back to `previewUrl`,
  surfaces real backend errors instead of raw `"The element has no supported sources."`, and
  `togglePlayPause` recovers errored `<audio>` elements); fixed iOS Safari's 2x HE-AAC/fMP4
  duration bug in `pwa/js/audio.js` (`reconcileAudioDuration` detects inflated `audio.duration`
  vs known video/track duration, clamps progress, auto-advances at real track end, prefers AAC-LC
  `mp4a.40.2` / progressive `itag 18` over HE-AAC `mp4a.40.5`, and strengthens extended-video
  penalties in `scoreCandidate`), bumped `pwa/sw.js` to `v10`, and added Rust & PWA unit tests.

- **2026-12-10** — Self-Contained Windows `PulsePlay.exe` Bundling (`feat/self-contained-windows-exe`):
  added compile-time prerequisite bundling in `build.rs` (staging optional or required
  `assets/vendor/yt-dlp.exe` and `assets/vendor/MicrosoftEdgeWebview2Setup.exe` — or
  `PULSEPLAY_BUNDLE_YTDLP` / `PULSEPLAY_BUNDLE_WEBVIEW2_SETUP` — into `OUT_DIR` with SHA-256
  stamps and `PULSEPLAY_REQUIRE_BUNDLED_DEPS=1` fail-closed CI guard, keeping `assets/vendor/`
  gitignored); added `src/bundled_deps.rs` with serialized atomic extraction into `data/bin/`
  (SHA-256 idempotency + corrupt/outdated auto-refresh), `yt-dlp` resolution precedence (bundled ->
  sibling -> pre-extracted -> `PATH`), and silent WebView2 Evergreen Bootstrapper install
  (`/silent /install`) when `wry::webview_version()` is missing; wired GPUI fallback in
  `src/main.rs` if WebView2 cannot initialize offline, updated `src/audio.rs` (`YtDlpStatus.bundled`
  and cached resolved executable path across `check_yt_dlp`, `extract_with_yt_dlp`, and
  `search_tracks_yt_dlp`) + UI badges in `web/app.js` and `src/ui/views.rs`; updated
  `.github/workflows/desktop-windows.yml` to download and verify (PE `MZ` magic + size) both
  prerequisites before building the single-file MSVC `PulsePlay.exe`; updated `README.md` (including
  17 themes parity across all platforms).

- **2026-12-10** — Safari PWA Playback/Playlist Fixes & 5 New Animated Live Themes
  (`feat/safari-fixes-and-live-themes`): fixed Safari PWA playback timing (stopped
  `unlockAudioOnGesture()` from clobbering loaded audio URLs with silent WAV, added finite duration
  reconciliation, 250ms poll fallback, YouTube IFrame track-start gating and 4.5s stall recovery,
  and `navigator.mediaSession` playback/position sync), fixed stuck play/pause logo (separated
  `"beat"` ticks from `"state"` emits and cached button DOM state in `pwa/js/app.js`), added
  unmistakable add-to-playlist controls across the mini player, Now Playing, track/queue rows, and
  an always-visible `+ Add Songs` live search sheet inside every playlist; added 5 new animated
  beat-reactive live themes (`velvet-synthwave`, `emerald-matrix`, `crimson-eclipse`,
  `glacial-prism`, `golden-mirage` — bringing PulsePlay to 11 live + 6 static = 17 themes) in full
  parity across Safari PWA (`pwa/`, `sw.js` `v9`), Desktop Web (`web/`), GPUI Rust (`src/ui/`),
  Android (`android/`), and iOS (`ios/`).

- **2026-12-10** — Desktop Native Polish: Discord Rich Presence, Custom Frameless Themed Titlebar
  & Compact Always-on-Top Mini Player (`feat/desktop-native-polish`): added `src/discord_rpc.rs`
  (zero-crate Windows named-pipe IPC client for `\\.\pipe\discord-ipc-0..9` with binary LE frame
  codec, Listening `type: 2` activity formatting with cover art & live timestamps, background
  coalescing worker thread with 15s reconnect backoff, and non-Windows no-op stub), extended
  `Settings` / `SettingsPatch` with `discord_rpc_enabled` (default `true`) and validated optional
  `discord_client_id`, and added `POST /api/presence` in `src/server.rs`; upgraded
  `src/webview_host.rs` to `.with_decorations(false)` with `window-drag`, `window-minimize`,
  `window-toggle-maximize`, `window-close`, `window-mini-player`, and `window-exit-mini-player`
  IPC commands plus `Ctrl+Shift+M` Always-on-Top compact `380x168` Mini Player saving/restoring
  prior window size and maximized state; added themed topbar window controls (only in native
  WebView2 via `html.native-window`), glassmorphic beat-reactive Mini Player layout
  (`body.mini-player-mode`), and Discord Rich Presence settings in `web/`.

- **2026-12-10** — Cross-Device Library Backup & Opt-In LAN Wi-Fi QR Sync
  (`feat/backup-and-lan-sync`): added `src/backup.rs` (`BackupBundle` schema v1 export/import with
  strict bounds, merge deduplication, replace mode, and explicit exclusion of `spotifyClientId`,
  `localMusicDir`, and `session.json` tokens), `src/lan_sync.rs` (disabled-by-default temporary LAN
  listener on `0.0.0.0:<ephemeral_port>` with 6-digit pairing code, constant-time code check,
  per-IP rate limiting, 10-minute auto-expiry, mobile-friendly landing page + CORS `/sync/export`
  & `/sync/import`, and zero-dependency pure-Rust QR code SVG encoder), wired `/api/backup/*` and
  `/api/lan-sync/*` in `src/server.rs`, added Desktop Backup & LAN QR Sync panel in `web/`, and
  added Safari PWA `exportBackupBundle` / `importBackupBundle` + LAN Pull/Push UI in `pwa/`
  (`sw.js` `v7`). Verified 45/45 Rust tests and 15/15 PWA tests.

- **2026-12-10** — 10-Band EQ, Crossfade & Sleep Timer (`feat/audio-eq-crossfade-sleep`):
  extended `Settings` and `SettingsPatch` in `src/models.rs` and `src/server.rs` with strict
  boundary validation for `eq_enabled`, `eq_preset`, 10-band `eq_bands` (`-12.0..=12.0` dB), and
  `crossfade_sec` (`0..=12`); inserted a 10-band `BiquadFilterNode` chain (`32 Hz` lowshelf,
  `64..8k Hz` peaking, `16k Hz` highshelf) plus a rampable `GainNode` into `PulseEngine`
  (`web/pulse-engine.js`) driving live EQ, smooth gain-ramped crossfade with manual-seek/skip
  cancellation, and Sleep Timer (Off/15m/30m/45m/60m/End of Track with gentle fade-out and live
  player-bar countdown badge) via the Audio Controls popover (`E`) and full 10-band vertical EQ
  in Themes & Audio (`web/`); added Sleep Timer bottom sheet + 10-band EQ presets/sliders to
  Safari PWA (`pwa/`, `sw.js` `v6`) with Rust and Node unit tests (40/40 Rust, 14/14 PWA).

- **2026-12-10** — Offline Downloads & Pinning (`feat/offline-downloads-pinning`):
  added `src/downloads.rs` (`DownloadManager` storing pinned tracks under `data/downloads/` with
  SHA-256 generated filenames, 80 MB single-file cap, atomic writes, background batch pinning,
  and `data/downloads.json` index); wired offline-first lookup in `/api/stream/{id}` and
  `/api/resolve` plus `/api/downloads`, `/api/downloads/pin`, `/api/downloads/pin-playlist`,
  `/api/downloads/remove`, and `/api/downloads/clear` in `src/server.rs`; added Desktop sidebar
  Downloads view, per-track and Now Playing pin toggles, playlist Download Offline CTA, and
  `"Offline"` source tag in `web/`.

- **2026-12-10** — Synced Lyrics via LRCLIB (`feat/synced-lyrics-lrclib`):
  added `src/lyrics.rs` (`LyricsClient`, `parse_lrc`, bounded `data/lyrics-cache.json`, candidate
  scoring, 8s timeout) and `GET /api/lyrics` in `src/server.rs`; wired Desktop right-panel Lyrics
  tab, player-bar `L` shortcut toggle, and full-screen Pulse View synced lyrics panel with
  click-to-seek and RTL (`dir="auto"`) support in `web/`; added direct LRCLIB client
  `pwa/js/lyrics.js`, PWA Now Playing lyrics toggle, `pwa/sw.js` cache bump (`v5`), and unit
  tests in Rust and `pwa/tests/pwa.test.mjs`.

- **2026-12-10** — WebView2 native-shell hardening (`fix/desktop-hide-webview-browser-chrome`):
  disabled WebView2 browser giveaways in `src/webview_host.rs` (default right-click context menus,
  browser accelerator keys `F5`/`Ctrl+R`/`F12`/`Ctrl+P`/`Ctrl+S`/`Ctrl+F`, DevTools, zoom
  hotkeys & pinch zoom, back/forward swipe gestures, Edge autofill popups, browser downloads, and
  Edge Translate prompt via `--disable-features=Translate`; forced `wry::Theme::Dark`), and added
  `NATIVE_SHELL_INIT_SCRIPT` suppressing UI chrome text selection (preserving `<input>`,
  `<textarea>`, and `.inline-code`), image/link drag ghosts, middle-click autoscroll, and
  `Ctrl+Wheel` zoom while keeping `F11` fullscreen IPC.

- **2026-12-10** — Native Windows WebView2 desktop host (`feat/desktop-native-webview2-host`):
  added `tao 0.38` + `wry 0.58` (`src/webview_host.rs`) as the default desktop shell in
  `src/main.rs` rendering the exact original `web/` UI over the in-process loopback Axum server
  (with dark title bar, embedded icon, persistent `data/webview2` profile, autoplay enabled,
  allow-listed URL navigation routing `https://accounts.spotify.com` to the system browser, `F11`
  borderless fullscreen toggle, and full Win32 tray + global hardware media key bridging via
  `tray::start_gpui_tray`). Kept `--gpui`, `--web`, and `--server-only` flags intact and added
  automatic MinGW `WebView2Loader.dll` staging in `build.rs`. Verified `cargo test -j 4` (33/33
  passed, 0 Rust warnings), `node --test pwa/tests/pwa.test.mjs` (12/12 passed), `cargo build
  --release -j 4` (18.03 MB stripped `PulsePlay.exe` synced to `build/PulsePlay.exe`), live
  `/api/resolve` (3.28s) + `/api/stream/` byte-range HTTP 206 (`audio/mp4`, 65,536 bytes in
  110ms) on Tamally Maak, live native WebView2 visual QA (1376x899), minimize-to-tray +
  single-instance restore, and clean `WM_CLOSE` exit 0 with 0 leftover processes.

- **2026-12-10** — Multi-platform reliability, Windows Desktop CI, and unit test hardening (PRs
  #9–#13):
  - **PR #9** (`chore/docs-and-desktop-ci`): updated `README.md` for native GPUI + Rodio desktop and
    added `.github/workflows/desktop-windows.yml` (`Windows Desktop CI` `test-and-build` green on
    `windows-latest` MSVC).
  - **PR #10 & PR #11** (`pwa/`): fixed silent WAV unlock premature `playing`/`ended` track-0 skip,
    stream cache eviction on `<audio>` error, YouTube iframe settlement + stale-token cancellation,
    `createTimeoutSignal` Safari < 16.4 fallback, navigation-only offline fallback in `pwa/sw.js`,
    offline empty `homeError` surfacing (`isHomeFeedEmpty`), tagged `PulseStore` notifications
    preserving playlist scroll/filter across `recordPlay()`, and non-numeric `btnNpArtist` name
    lookup fallback (`resolveArtistNavigationTarget`). Verified `node --test pwa/tests/pwa.test.mjs`
    (12/12 passed).
  - **PR #13** (`android/`): synchronized `PlaybackController` connect with a `Mutex`, evicted
    broken cached streams on `onPlayerError` with loop-safe `previewUrl` fallback, replaced
    non-atomic `failed` counter in `SpotifyImporter` with `AtomicInteger`, moved CSV/GDPR file
    import off Main onto `Dispatchers.IO`, serialized `PulseStore` read-modify-write inside
    `writeMutex`, surfaced offline `homeError` + stale detail-route guards in `PulseViewModel`, and
    added `ReliabilityFixesTest.kt`. Verified `./gradlew testDebugUnitTest assembleRelease
    assembleDebug` (17/17 unit tests + APK builds green on CI).
  - **PR #12** (`ios/`): observed `AVPlayerItem.status == .failed` and
    `.AVPlayerItemFailedToPlayToEndTime` with `YouTubeAudioResolver` cache eviction + loop-safe
    `previewUrl` fallback, cleaned up `timeObserver`/observers in `deinit`, gated 30Hz beat `Timer`
    on `isPlaying`, guarded `seekTo` when `durationMs <= 0`, moved CSV/JSON export import off
    `@MainActor`, switched track-list `ForEach` loops to index-qualified IDs, fixed `SearchView`
    quick-seed debounce race and `DetailViews` `dismiss()`-before-delete ordering, fixed Swift
    `\r\n` grapheme cluster CSV parsing in `SpotifyImporter.parseCsvRows`, and added 4 XCTests.
    Verified macOS CI `build-ipa` + `unit-tests` (14/14 XCTests green).

- **2026-12-10** — GPUI Phase 5 visual parity & tray restore race fix: added adaptive album-art
  accent extraction (`extract_album_accent` + `CoverCache::accent_for` in `src/ui/covers.rs`,
  `ThemePalette::with_dynamic_accent` in `src/ui/theme.rs`) driving the Player Bar waveform/border
  and full-screen Pulse View ambient glow/visualizer/halo; replaced plain seek bars with a 72-bar
  GPU-painted deterministic heartbeat waveform scrubber (`generate_heartbeat_profile` +
  `waveform_slider` in `src/ui/slider.rs`) with live beat boost around the playhead; added
  space-aware `"Made for you"` sidebar recommendations (`build_sidebar_suggestion_pool` +
  `sidebar_suggestion_limit` in `src/ui/app.rs`) with `"Tune"` CTA and inline quick-play; and fixed
  the `ShowWindowAsync` tray restore race in `src/tray.rs` (`restoring_until` guard). Verified
  `cargo test -j 4` (31/31, 0 Rust warnings), `node --test pwa/tests/pwa.test.mjs` (7/7),
  `cargo build --release -j 4` (18.45 MB / 17.59 MiB stripped `PulsePlay.exe`), live visual
  screenshot QA of Home + Live Pulse View, and 3x back-to-back minimize-to-tray + single-instance
  restore + `WM_CLOSE` exit 0 stress check.
- **2026-12-10** — GPUI Phase 4 Pulse View, Home/Search parity, About Artist, and Win32 pickers:
  added immersive full-screen Pulse View (`TogglePulseView` via `F` scoped to
  `PulsePlayShell && !PulseTextInput`, cover click in Player Bar and Right Panel, expand button,
  GPU 32-bar mirrored beat-reactive visualizer + ambient glow in `src/ui/pulse_canvas.rs`,
  clickable artist link, drag-to-seek slider, transport/like/add controls, `Esc` closes modals
  first then Pulse View); added Home & Search parity in `src/ui/views.rs` (`HomeFeed.made_for_you`
  editorial shelf with region filtering and quick-play autoplay, `"Your imported playlists"` Home
  shelf, 3-portrait Radio Station collage with `RADIO` badge and autoplay, Search
  `top_result.kind == "artist"` card with circular portrait, fan count, Artist view navigation,
  and Play top tracks); added cached Right Panel `"About the Artist"` card (`NowPlayingArtistInfo`
  + 64-entry `np_artist_cache` in `src/ui/app.rs` with portrait banner, fan/album counts, and
  `"View Artist Page"` CTA); wired off-UI-thread native Windows file/folder pickers
  (`GetOpenFileNameW` with `OFN_NOCHANGEDIR` and `.csv`/`.json` filters, `SHBrowseForFolderW` with
  initial folder callback in `src/tray.rs`) to Settings `"Browse..."` buttons with a `dialog_open`
  re-entrancy guard and cross-platform stubs. Verified `cargo test -j 4` (25/25), `node --test
  pwa/tests/pwa.test.mjs` (7/7), `cargo build --release -j 4` (18.4 MB / 17.56 MiB stripped
  `PulsePlay.exe`, 0 Rust compiler warnings), and live release GPUI window + Win32 tray +
  minimize-to-tray + single-instance restore (`exit 0`) + `WM_CLOSE` (`exit 0`, 0 orphan tray
  windows) + `--server-only` HTTP 200.
- **2026-12-09** — GPUI Phase 3 polish & release verification: added full keyboard playback
  shortcuts (`Space`, `N`/`P`, `←`/`→` ±5s seek, `↑`/`↓` ±5% volume, `M`, `S`, `R`, `Q`, `L`,
  `/`/`Ctrl+K`) scoped to `PulsePlayShell && !PulseTextInput` so text inputs are never hijacked;
  wired global Windows hardware media keys (`RegisterHotKey` for `VK_MEDIA_PLAY_PAUSE`,
  `VK_MEDIA_NEXT_TRACK`, `VK_MEDIA_PREV_TRACK`, `VK_MEDIA_STOP`) plus tray menu Play/Pause/Next/Prev
  controls in `src/tray.rs`; added `ViewRoute::History` ("Recently Played") with sidebar nav,
  Home shelf, full metadata persistence (`album`, `duration_ms`, `youtube_id`, `source`), and
  Clear History; added playlist rename/description edit (`update_playlist_details` +
  `ModalState::EditPlaylist`); added two-step Taste-Picker / Onboarding modal ("Tune Vibe")
  persisting `favorite_genres`, `favorite_artists`, and `onboarding_complete`; added Spotify URL
  auto-import from topbar search, live 3-bar equalizer indicator on playing track rows, Windows
  local-time greeting (`GetLocalTime`), and Settings shortcuts reference card. Verified
  `cargo test -j 4` (20/20), `node --test pwa/tests/pwa.test.mjs` (7/7),
  `cargo build --release -j 4` (18.2 MB stripped `PulsePlay.exe`, 0 Rust warnings), and live
  release GPUI window + Win32 tray + minimize-to-tray + single-instance restore + `WM_CLOSE`
  exit 0 + `--server-only` HTTP 200.
- **2026-12-09** — GPUI Phase 2B: added tabbed Settings (`Themes`, `Spotify Import`, `Audio & Tray`)
  with full Spotify import & sync UI (public playlist/album/track URL, bulk track links into Liked
  Songs with live link counter, Exportify CSV / GDPR JSON file path import, PKCE OAuth connect with
  allow-listed browser launch, Redirect URI copy, sync/disconnect, and automatic callback reload via
  `AppState::library_revision`); added in-playlist multi-token track filter (`ViewRoute::Playlist`)
  and queue track reorder (up/down/remove/clear) in the Queue panel; wired background Win32
  Minimize-to-Tray + single-instance restore (`PulsePlayTrayWnd` + `ShowWindowAsync`) for the native
  GPUI window with persisted `settings.minimize_to_tray`. Verified `cargo test -j 4` (19/19),
  `node --test pwa/tests/pwa.test.mjs` (7/7), `cargo build -j 4`, live GPUI minimize-to-tray +
  single-instance restore + `WM_CLOSE` clean shutdown, and `--server-only` HTTP 200.
- **2026-12-09** — GPUI Phase 2A: added lock-free `BeatTapSource` PCM beat/8-band spectrum tap in
  `src/native_audio.rs`, GPU-rendered beat-reactive canvas scenes for all 6 live themes in
  `src/ui/pulse_canvas.rs`, adaptive 30fps/8fps ticker, continuous drag-to-seek/scrub sliders in
  `src/ui/slider.rs`, live 8-band spectrum strip in Now Playing, and beat-pulsing transport button.
- **2026-12-09** — Transferred Windows desktop UI to native GPUI (`gpui 0.2.2`) + native Rust
  audio (`rodio 0.23.0`) in Phase 1 (`src/native_audio.rs`, `src/library_ops.rs`, `src/ui/*`),
  keeping `web/`, `--server-only`, and `--web` fallback intact. Includes all 12 theme palettes,
  Home/Search/Liked/Playlist/Artist/Album/Station/Settings views, playlist & queue CRUD, cover art
  LRU cache, keyboard shortcuts, and clean `on_window_closed` shutdown.
- **2026-12-09** — Installed `groundwork` v0.19.0 (`CLAUDE.md`, `AGENTS.md`, `HANDOVER.md`,
  `NEXT_STEPS.md`, `.claude/` hooks/rules/skills, `.githooks/`, `.agents/rules/`,
  `scripts/new-worktree.mjs`, `.gitattributes`), added `relay-handoff` skill and relay rules, and
  updated `.gitignore` for `.agent/`. Verified `cargo test` (5/5 passed), `node --test
  pwa/tests/pwa.test.mjs` (7/7 passed), and git/Claude hook checks.
