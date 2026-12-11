use crate::tray::{self, MediaCommand};
#[cfg(not(windows))]
use std::path::Path;
#[cfg(not(windows))]
use std::sync::mpsc;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationDecision {
    AllowInApp,
    OpenExternal(String),
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeIpcCommand {
    ToggleFullscreen,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    WindowToggleMiniPlayer,
    WindowExitMiniPlayer,
}

pub const IPC_TOGGLE_FULLSCREEN: &str = "toggle-fullscreen";
pub const IPC_WINDOW_DRAG: &str = "window-drag";
pub const IPC_WINDOW_MINIMIZE: &str = "window-minimize";
pub const IPC_WINDOW_TOGGLE_MAXIMIZE: &str = "window-toggle-maximize";
pub const IPC_WINDOW_CLOSE: &str = "window-close";
pub const IPC_WINDOW_MINI_PLAYER: &str = "window-mini-player";
pub const IPC_WINDOW_EXIT_MINI_PLAYER: &str = "window-exit-mini-player";

pub fn parse_ipc_command(raw: &str) -> Option<NativeIpcCommand> {
    match raw.trim() {
        IPC_TOGGLE_FULLSCREEN => Some(NativeIpcCommand::ToggleFullscreen),
        IPC_WINDOW_DRAG => Some(NativeIpcCommand::WindowDrag),
        IPC_WINDOW_MINIMIZE => Some(NativeIpcCommand::WindowMinimize),
        IPC_WINDOW_TOGGLE_MAXIMIZE => Some(NativeIpcCommand::WindowToggleMaximize),
        IPC_WINDOW_CLOSE => Some(NativeIpcCommand::WindowClose),
        IPC_WINDOW_MINI_PLAYER => Some(NativeIpcCommand::WindowToggleMiniPlayer),
        IPC_WINDOW_EXIT_MINI_PLAYER => Some(NativeIpcCommand::WindowExitMiniPlayer),
        _ => None,
    }
}

pub fn classify_navigation_url(raw_url: &str, app_port: u16) -> NavigationDecision {
    let trimmed = raw_url.trim();
    if trimmed.eq_ignore_ascii_case("about:blank") {
        return NavigationDecision::AllowInApp;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return NavigationDecision::Block;
    };
    if parsed.scheme() == "http"
        && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"))
        && parsed.port_or_known_default() == Some(app_port)
    {
        return NavigationDecision::AllowInApp;
    }
    if let Ok(oauth_url) = tray::validate_external_oauth_url(trimmed) {
        return NavigationDecision::OpenExternal(oauth_url);
    }
    NavigationDecision::Block
}

pub fn media_command_script(cmd: MediaCommand) -> &'static str {
    match cmd {
        MediaCommand::PlayPause => "document.getElementById('btn-play')?.click();",
        MediaCommand::Next => "document.getElementById('btn-next')?.click();",
        MediaCommand::Prev => "document.getElementById('btn-prev')?.click();",
        MediaCommand::Stop => {
            "(() => { const a = document.getElementById('audio-el'); if (a && !a.paused) { a.pause(); } })();"
        }
    }
}

#[cfg(any(windows, test))]
const WEBVIEW_BROWSER_ARGS: &str =
    "--autoplay-policy=no-user-gesture-required --disable-features=Translate";
#[cfg(any(windows, test))]
const NATIVE_SHELL_INIT_SCRIPT: &str = r#"
(function () {
    window.__PULSEPLAY_NATIVE__ = true;
    function markNativeRoot() {
        if (document.documentElement) {
            document.documentElement.classList.add('native-window');
        }
    }
    function injectNativeShellStyle() {
        markNativeRoot();
        if (document.getElementById('pulseplay-native-shell-style')) return;
        const style = document.createElement('style');
        style.id = 'pulseplay-native-shell-style';
        style.textContent =
            'html, body { user-select: none; -webkit-user-select: none; overscroll-behavior: none; }' +
            'input, textarea, [contenteditable="true"] { user-select: text; -webkit-user-select: text; }' +
            '.inline-code { user-select: all; -webkit-user-select: all; }' +
            'img, a { -webkit-user-drag: none; }';
        (document.head || document.documentElement).appendChild(style);
    }
    markNativeRoot();
    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', injectNativeShellStyle, { once: true });
    } else {
        injectNativeShellStyle();
    }
    window.addEventListener('keydown', function (event) {
        if (event.key === 'F11') {
            event.preventDefault();
            if (window.ipc && typeof window.ipc.postMessage === 'function') {
                window.ipc.postMessage('toggle-fullscreen');
            }
            return;
        }
        if (event.ctrlKey && event.shiftKey && (event.key === 'M' || event.key === 'm')) {
            const tag = document.activeElement && document.activeElement.tagName;
            if (tag !== 'INPUT' && tag !== 'TEXTAREA') {
                event.preventDefault();
                if (window.ipc && typeof window.ipc.postMessage === 'function') {
                    window.ipc.postMessage('window-mini-player');
                }
            }
        }
    }, true);
    window.addEventListener('dragstart', function (event) {
        if (!(event.target && event.target.closest && event.target.closest('[draggable="true"]'))) {
            event.preventDefault();
        }
    }, true);
    window.addEventListener('mousedown', function (event) {
        if (event.button === 1) {
            event.preventDefault();
        }
    }, true);
    window.addEventListener('auxclick', function (event) {
        if (event.button === 1) {
            event.preventDefault();
        }
    }, true);
    window.addEventListener('wheel', function (event) {
        if (event.ctrlKey) {
            event.preventDefault();
        }
    }, { capture: true, passive: false });
})();
"#;

#[cfg(windows)]
mod platform {
    use super::{
        classify_navigation_url, media_command_script, parse_ipc_command, NativeIpcCommand,
        NavigationDecision, NATIVE_SHELL_INIT_SCRIPT, WEBVIEW_BROWSER_ARGS,
    };
    use crate::tray::{self, MediaCommand};
    use std::path::Path;
    use std::sync::mpsc;
    use std::thread;
    use tao::dpi::LogicalSize;
    use tao::event::{ElementState, Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::keyboard::KeyCode;
    use tao::platform::run_return::EventLoopExtRunReturn;
    use tao::window::{Fullscreen, Icon, Theme, Window, WindowBuilder};
    use wry::{
        NewWindowResponse, Theme as WebViewTheme, WebContext, WebView, WebViewBuilder,
        WebViewBuilderExtWindows,
    };

    const EMBED_FAVICON_PNG: &[u8] = include_bytes!("../web/favicon.png");
    const NORMAL_DEFAULT_WIDTH: f64 = 1360.0;
    const NORMAL_DEFAULT_HEIGHT: f64 = 860.0;
    const NORMAL_MIN_WIDTH: f64 = 980.0;
    const NORMAL_MIN_HEIGHT: f64 = 640.0;
    const MINI_WIDTH: f64 = 380.0;
    const MINI_HEIGHT: f64 = 168.0;
    const MINI_MIN_WIDTH: f64 = 340.0;
    const MINI_MIN_HEIGHT: f64 = 152.0;

    #[derive(Debug)]
    enum UserEvent {
        Media(MediaCommand),
        Ipc(NativeIpcCommand),
    }

    struct WindowShellState {
        mini_mode: bool,
        saved_logical_size: LogicalSize<f64>,
        saved_maximized: bool,
        last_notified_maximized: bool,
    }

    impl WindowShellState {
        fn new() -> Self {
            Self {
                mini_mode: false,
                saved_logical_size: LogicalSize::new(NORMAL_DEFAULT_WIDTH, NORMAL_DEFAULT_HEIGHT),
                saved_maximized: false,
                last_notified_maximized: false,
            }
        }
    }

    fn load_window_icon() -> Option<Icon> {
        let rgba = image::load_from_memory(EMBED_FAVICON_PNG).ok()?.to_rgba8();
        let (width, height) = rgba.dimensions();
        Icon::from_rgba(rgba.into_raw(), width, height).ok()
    }

    fn toggle_fullscreen(window: &Window) {
        if window.fullscreen().is_some() {
            window.set_fullscreen(None);
        } else {
            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        }
    }

    fn begin_window_close(
        window: &Window,
        webview_slot: &mut Option<WebView>,
        control_flow: &mut ControlFlow,
    ) {
        window.set_visible(false);
        let _ = webview_slot.take();
        *control_flow = ControlFlow::Exit;
    }

    fn sync_maximized_ui(
        window: &Window,
        webview_slot: &Option<WebView>,
        shell: &mut WindowShellState,
        force: bool,
    ) {
        let is_max = window.is_maximized();
        if !force && is_max == shell.last_notified_maximized {
            return;
        }
        shell.last_notified_maximized = is_max;
        if let Some(ref wv) = webview_slot {
            let flag = if is_max { "true" } else { "false" };
            let script = format!(
                "document.documentElement.classList.toggle('window-maximized', {flag});"
            );
            let _ = wv.evaluate_script(&script);
        }
    }

    fn set_mini_player(
        window: &Window,
        webview_slot: &Option<WebView>,
        shell: &mut WindowShellState,
        enable: bool,
    ) {
        if enable == shell.mini_mode {
            return;
        }
        if enable {
            if window.fullscreen().is_some() {
                window.set_fullscreen(None);
            }
            shell.saved_maximized = window.is_maximized();
            if !shell.saved_maximized {
                let scale = window.scale_factor().max(0.5);
                let logical = window.inner_size().to_logical::<f64>(scale);
                if logical.width >= NORMAL_MIN_WIDTH && logical.height >= NORMAL_MIN_HEIGHT {
                    shell.saved_logical_size = logical;
                }
            }
            if shell.saved_maximized {
                window.set_maximized(false);
            }
            window.set_min_inner_size(Some(LogicalSize::new(MINI_MIN_WIDTH, MINI_MIN_HEIGHT)));
            window.set_inner_size(LogicalSize::new(MINI_WIDTH, MINI_HEIGHT));
            window.set_always_on_top(true);
            shell.mini_mode = true;
            if let Some(ref wv) = webview_slot {
                let _ = wv.evaluate_script(
                    "window.__PULSEPLAY_SET_MINI__ && window.__PULSEPLAY_SET_MINI__(true);",
                );
            }
        } else {
            window.set_always_on_top(false);
            window.set_min_inner_size(Some(LogicalSize::new(NORMAL_MIN_WIDTH, NORMAL_MIN_HEIGHT)));
            window.set_inner_size(shell.saved_logical_size);
            if shell.saved_maximized {
                window.set_maximized(true);
            }
            shell.mini_mode = false;
            if let Some(ref wv) = webview_slot {
                let _ = wv.evaluate_script(
                    "window.__PULSEPLAY_SET_MINI__ && window.__PULSEPLAY_SET_MINI__(false);",
                );
            }
        }
        sync_maximized_ui(window, webview_slot, shell, true);
    }

    pub fn run_webview_desktop(
        root_dir: &Path,
        port: u16,
        media_rx: mpsc::Receiver<MediaCommand>,
    ) -> Result<(), String> {
        let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
        let media_proxy = event_loop.create_proxy();
        let ipc_proxy = event_loop.create_proxy();

        let _media_bridge = thread::Builder::new()
            .name("pulseplay-webview-media-bridge".to_string())
            .spawn(move || {
                while let Ok(cmd) = media_rx.recv() {
                    if media_proxy.send_event(UserEvent::Media(cmd)).is_err() {
                        break;
                    }
                }
            });

        let mut window_builder = WindowBuilder::new()
            .with_title("Pulse Play")
            .with_decorations(false)
            .with_visible(false)
            .with_resizable(true)
            .with_inner_size(LogicalSize::new(NORMAL_DEFAULT_WIDTH, NORMAL_DEFAULT_HEIGHT))
            .with_min_inner_size(LogicalSize::new(NORMAL_MIN_WIDTH, NORMAL_MIN_HEIGHT))
            .with_theme(Some(Theme::Dark));
        if let Some(icon) = load_window_icon() {
            window_builder = window_builder.with_window_icon(Some(icon));
        }

        let window = window_builder
            .build(&event_loop)
            .map_err(|e| format!("Failed creating Pulse Play window: {e}"))?;

        let webview_data_dir = root_dir.join("data").join("webview2");
        let _ = std::fs::create_dir_all(&webview_data_dir);
        let mut web_context = WebContext::new(Some(webview_data_dir));

        let app_url = format!("http://127.0.0.1:{port}");
        let nav_port = port;
        let popup_port = port;
        let webview = WebViewBuilder::new_with_web_context(&mut web_context)
            .with_url(&app_url)
            .with_background_color((8, 8, 20, 255))
            .with_theme(WebViewTheme::Dark)
            .with_autoplay(true)
            .with_devtools(false)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            .with_hotkeys_zoom(false)
            .with_back_forward_navigation_gestures(false)
            .with_general_autofill_enabled(false)
            .with_additional_browser_args(WEBVIEW_BROWSER_ARGS)
            .with_initialization_script(NATIVE_SHELL_INIT_SCRIPT)
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |req| {
                if let Some(cmd) = parse_ipc_command(req.body()) {
                    let _ = ipc_proxy.send_event(UserEvent::Ipc(cmd));
                }
            })
            .with_navigation_handler(move |url| match classify_navigation_url(&url, nav_port) {
                NavigationDecision::AllowInApp => true,
                NavigationDecision::OpenExternal(target) => {
                    let _ = tray::open_external_url(&target);
                    false
                }
                NavigationDecision::Block => false,
            })
            .with_new_window_req_handler(move |url, _features| {
                if let NavigationDecision::OpenExternal(target) =
                    classify_navigation_url(&url, popup_port)
                {
                    let _ = tray::open_external_url(&target);
                }
                NewWindowResponse::Deny
            })
            .build(&window)
            .map_err(|e| {
                format!(
                    "Failed initializing Microsoft Edge WebView2: {e}\nMake sure Microsoft Edge WebView2 Runtime is installed, or launch with --web or --gpui."
                )
            })?;

        window.set_visible(true);
        let mut webview_slot = Some(webview);
        let mut shell = WindowShellState::new();
        event_loop.run_return(|event, _, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    begin_window_close(&window, &mut webview_slot, control_flow);
                }
                Event::WindowEvent {
                    event: WindowEvent::Focused(true),
                    ..
                } => {
                    if let Some(ref wv) = webview_slot {
                        let _ = wv.focus();
                    }
                }
                Event::WindowEvent {
                    event: WindowEvent::Resized(_),
                    ..
                } => {
                    sync_maximized_ui(&window, &webview_slot, &mut shell, false);
                }
                Event::WindowEvent {
                    event: WindowEvent::KeyboardInput { event, .. },
                    ..
                } if event.physical_key == KeyCode::F11
                    && event.state == ElementState::Pressed
                    && !event.repeat =>
                {
                    if shell.mini_mode {
                        set_mini_player(&window, &webview_slot, &mut shell, false);
                    }
                    toggle_fullscreen(&window);
                }
                Event::UserEvent(UserEvent::Ipc(cmd)) => match cmd {
                    NativeIpcCommand::ToggleFullscreen => {
                        if shell.mini_mode {
                            set_mini_player(&window, &webview_slot, &mut shell, false);
                        }
                        toggle_fullscreen(&window);
                    }
                    NativeIpcCommand::WindowDrag => {
                        let _ = window.drag_window();
                    }
                    NativeIpcCommand::WindowMinimize => {
                        window.set_minimized(true);
                    }
                    NativeIpcCommand::WindowToggleMaximize => {
                        if shell.mini_mode {
                            set_mini_player(&window, &webview_slot, &mut shell, false);
                            window.set_maximized(true);
                        } else if window.fullscreen().is_some() {
                            window.set_fullscreen(None);
                        } else {
                            window.set_maximized(!window.is_maximized());
                        }
                        sync_maximized_ui(&window, &webview_slot, &mut shell, true);
                    }
                    NativeIpcCommand::WindowClose => {
                        begin_window_close(&window, &mut webview_slot, control_flow);
                    }
                    NativeIpcCommand::WindowToggleMiniPlayer => {
                        let next = !shell.mini_mode;
                        set_mini_player(&window, &webview_slot, &mut shell, next);
                    }
                    NativeIpcCommand::WindowExitMiniPlayer => {
                        set_mini_player(&window, &webview_slot, &mut shell, false);
                    }
                },
                Event::UserEvent(UserEvent::Media(cmd)) => {
                    if let Some(ref wv) = webview_slot {
                        let _ = wv.evaluate_script(media_command_script(cmd));
                    }
                }
                _ => {}
            }
        });

        drop(webview_slot);
        Ok(())
    }
}

#[cfg(windows)]
pub use platform::run_webview_desktop;

#[cfg(not(windows))]
pub fn run_webview_desktop(
    _root_dir: &Path,
    _port: u16,
    _media_rx: mpsc::Receiver<MediaCommand>,
) -> Result<(), String> {
    Err("Native WebView2 host is only available on Windows. Use --gpui or --server-only.".to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        classify_navigation_url, media_command_script, parse_ipc_command, NativeIpcCommand,
        NavigationDecision, IPC_TOGGLE_FULLSCREEN, IPC_WINDOW_CLOSE, IPC_WINDOW_DRAG,
        IPC_WINDOW_EXIT_MINI_PLAYER, IPC_WINDOW_MINIMIZE, IPC_WINDOW_MINI_PLAYER,
        IPC_WINDOW_TOGGLE_MAXIMIZE, NATIVE_SHELL_INIT_SCRIPT, WEBVIEW_BROWSER_ARGS,
    };
    use crate::tray::MediaCommand;

    #[test]
    fn test_navigation_allowlist() {
        assert_eq!(
            classify_navigation_url("http://127.0.0.1:43821/", 43821),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_navigation_url("http://127.0.0.1:43821/api/stream/abc?title=hi", 43821),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_navigation_url("http://localhost:43821/?connected=1", 43821),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_navigation_url("about:blank", 43821),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_navigation_url(
                "https://accounts.spotify.com/authorize?client_id=abc",
                43821
            ),
            NavigationDecision::OpenExternal(
                "https://accounts.spotify.com/authorize?client_id=abc".to_string()
            )
        );
        assert_eq!(
            classify_navigation_url("http://127.0.0.1:9999/", 43821),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_navigation_url("https://127.0.0.1:43821/", 43821),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_navigation_url("http://accounts.spotify.com/authorize", 43821),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_navigation_url("https://evil.example.com/phish", 43821),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_navigation_url("file:///C:/Windows/System32/cmd.exe", 43821),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_navigation_url("javascript:alert(1)", 43821),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_navigation_url("not a valid url", 43821),
            NavigationDecision::Block
        );
    }

    #[test]
    fn test_media_command_scripts() {
        assert!(media_command_script(MediaCommand::PlayPause).contains("btn-play"));
        assert!(media_command_script(MediaCommand::Next).contains("btn-next"));
        assert!(media_command_script(MediaCommand::Prev).contains("btn-prev"));
        assert!(media_command_script(MediaCommand::Stop).contains("audio-el"));
        assert!(media_command_script(MediaCommand::Stop).contains("pause()"));
    }

    #[test]
    fn test_native_shell_hardening_constants() {
        assert!(WEBVIEW_BROWSER_ARGS.contains("--autoplay-policy=no-user-gesture-required"));
        assert!(WEBVIEW_BROWSER_ARGS.contains("--disable-features=Translate"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains(IPC_TOGGLE_FULLSCREEN));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains(IPC_WINDOW_MINI_PLAYER));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("__PULSEPLAY_NATIVE__"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("native-window"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("user-select: none"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("input, textarea"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("dragstart"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("event.button === 1"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("event.ctrlKey"));
    }

    #[test]
    fn test_ipc_command_parsing() {
        assert_eq!(
            parse_ipc_command(IPC_TOGGLE_FULLSCREEN),
            Some(NativeIpcCommand::ToggleFullscreen)
        );
        assert_eq!(
            parse_ipc_command(IPC_WINDOW_DRAG),
            Some(NativeIpcCommand::WindowDrag)
        );
        assert_eq!(
            parse_ipc_command(IPC_WINDOW_MINIMIZE),
            Some(NativeIpcCommand::WindowMinimize)
        );
        assert_eq!(
            parse_ipc_command(IPC_WINDOW_TOGGLE_MAXIMIZE),
            Some(NativeIpcCommand::WindowToggleMaximize)
        );
        assert_eq!(
            parse_ipc_command(IPC_WINDOW_CLOSE),
            Some(NativeIpcCommand::WindowClose)
        );
        assert_eq!(
            parse_ipc_command(IPC_WINDOW_MINI_PLAYER),
            Some(NativeIpcCommand::WindowToggleMiniPlayer)
        );
        assert_eq!(
            parse_ipc_command(IPC_WINDOW_EXIT_MINI_PLAYER),
            Some(NativeIpcCommand::WindowExitMiniPlayer)
        );
        assert_eq!(parse_ipc_command("unknown-cmd"), None);
        assert_eq!(parse_ipc_command(""), None);
    }
}
