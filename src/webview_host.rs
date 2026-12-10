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
const IPC_TOGGLE_FULLSCREEN: &str = "toggle-fullscreen";
#[cfg(any(windows, test))]
const WEBVIEW_BROWSER_ARGS: &str =
    "--autoplay-policy=no-user-gesture-required --disable-features=Translate";
#[cfg(any(windows, test))]
const NATIVE_SHELL_INIT_SCRIPT: &str = r#"
(function () {
    function injectNativeShellStyle() {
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
        classify_navigation_url, media_command_script, NavigationDecision, IPC_TOGGLE_FULLSCREEN,
        NATIVE_SHELL_INIT_SCRIPT, WEBVIEW_BROWSER_ARGS,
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
        NewWindowResponse, Theme as WebViewTheme, WebContext, WebViewBuilder,
        WebViewBuilderExtWindows,
    };

    const EMBED_FAVICON_PNG: &[u8] = include_bytes!("../web/favicon.png");

    #[derive(Debug)]
    enum UserEvent {
        Media(MediaCommand),
        ToggleFullscreen,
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
            .with_inner_size(LogicalSize::new(1360.0_f64, 860.0_f64))
            .with_min_inner_size(LogicalSize::new(980.0_f64, 640.0_f64))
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
                if req.body() == IPC_TOGGLE_FULLSCREEN {
                    let _ = ipc_proxy.send_event(UserEvent::ToggleFullscreen);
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

        let mut webview_slot = Some(webview);
        event_loop.run_return(|event, _, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    let _ = webview_slot.take();
                    *control_flow = ControlFlow::Exit;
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
                    event: WindowEvent::KeyboardInput { event, .. },
                    ..
                } if event.physical_key == KeyCode::F11
                    && event.state == ElementState::Pressed
                    && !event.repeat =>
                {
                    toggle_fullscreen(&window);
                }
                Event::UserEvent(UserEvent::ToggleFullscreen) => {
                    toggle_fullscreen(&window);
                }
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
        classify_navigation_url, media_command_script, NavigationDecision, IPC_TOGGLE_FULLSCREEN,
        NATIVE_SHELL_INIT_SCRIPT, WEBVIEW_BROWSER_ARGS,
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
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("user-select: none"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("input, textarea"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("dragstart"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("event.button === 1"));
        assert!(NATIVE_SHELL_INIT_SCRIPT.contains("event.ctrlKey"));
    }
}
