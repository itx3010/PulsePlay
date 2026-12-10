#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Prev,
    Stop,
}

#[cfg(windows)]
mod imp {
    use super::MediaCommand;
    use std::cell::Cell;
    use std::collections::HashSet;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE,
        HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, MAX_PATH, POINT, RECT, SYSTEMTIME, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
        COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, CreateProcessW, WaitForSingleObject, PROCESS_INFORMATION, STARTUPINFOW,
    };
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, MapVirtualKeyW, RegisterHotKey, SendInput, UnregisterHotKey, INPUT,
        INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_NOREPEAT, VK_F11, VK_MEDIA_NEXT_TRACK,
        VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
    };
    use windows_sys::Win32::UI::Shell::{
        SHBrowseForFolderW, SHGetPathFromIDListW, ShellExecuteW, Shell_NotifyIconW,
        BFFM_INITIALIZED, BFFM_SETSELECTIONW, BIF_EDITBOX, BIF_NEWDIALOGSTYLE,
        BIF_RETURNONLYFSDIRS, BROWSEINFOW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
        NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, EnumWindows, FindWindowW, GetClassNameW, GetCursorPos,
        GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindow, GetWindowLongPtrW,
        GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
        IsWindowVisible, IsZoomed, KillTimer, LoadImageW, MessageBoxW, PostMessageW,
        PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW,
        SetForegroundWindow, SetMenuDefaultItem, SetTimer, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, ShowWindowAsync, TrackPopupMenu, TranslateMessage, UnregisterClassW,
        CREATESTRUCTW, CW_USEDEFAULT, GWL_EXSTYLE, GWL_STYLE, GWLP_USERDATA, GW_OWNER, HICON,
        HWND_TOP, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, MB_ICONERROR, MB_OK,
        MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SM_CXICON, SM_CXSMICON, SM_CYICON,
        SM_CYSMICON, SWP_FRAMECHANGED, SWP_NOOWNERZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE,
        SW_SHOW, SW_SHOWNORMAL, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE,
        WM_CONTEXTMENU, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_NCCREATE, WM_NCDESTROY, WM_NULL, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETICON,
        WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_EX_TOOLWINDOW, WS_MAXIMIZE, WS_MAXIMIZEBOX,
        WS_MINIMIZEBOX, WS_OVERLAPPED, WS_THICKFRAME,
    };

    const IDI_PULSEPLAY_ICON: usize = 101;
    const TRAY_WND_CLASS: &str = "PulsePlayTrayWnd";
    const SINGLE_INSTANCE_MUTEX: &str = "Local\\PulsePlay_SingleInstance_v1";
    const RESTORE_MSG_NAME: &str = "PulsePlay_RestoreFromTray";

    const MSG_TRAY: u32 = WM_APP + 1;
    const MSG_NOTIFY_BALLOON: u32 = WM_APP + 2;
    const NIN_BALLOONUSERCLICK: u32 = 0x0405;
    static ACTIVE_TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static PENDING_BALLOON: Mutex<Option<(String, String)>> = Mutex::new(None);
    const TIMER_POLL_ID: usize = 1;
    const CMD_TOGGLE_SHOW: u32 = 1001;
    const CMD_TOGGLE_MIN_TO_TRAY: u32 = 1002;
    const CMD_TOGGLE_FS_ON_MAX: u32 = 1004;
    const CMD_EXIT: u32 = 1003;
    const CMD_MEDIA_PLAY_PAUSE: u32 = 1010;
    const CMD_MEDIA_NEXT: u32 = 1011;
    const CMD_MEDIA_PREV: u32 = 1012;
    const HOTKEY_MEDIA_PLAY_PAUSE: i32 = 1;
    const HOTKEY_MEDIA_NEXT: i32 = 2;
    const HOTKEY_MEDIA_PREV: i32 = 3;
    const HOTKEY_MEDIA_STOP: i32 = 4;
    const WAIT_OBJECT_0: u32 = 0;
    const STARTUP_GRACE: Duration = Duration::from_secs(10);

    pub fn local_hour() -> u32 {
        unsafe {
            let mut st: SYSTEMTIME = std::mem::zeroed();
            GetLocalTime(&mut st);
            u32::from(st.wHour)
        }
    }

    unsafe fn is_borderless_fullscreen(hwnd: HWND) -> bool {
        // A maximized window (IsZoomed != 0) still shows the Windows caption bar and overhangs
        // the monitor by -8px on each edge; never mistake it for borderless fullscreen.
        if IsZoomed(hwnd) != 0 {
            return false;
        }
        let mut wr: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut wr) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if mon.is_null() {
            return false;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let caption_hidden = (style & WS_CAPTION) == 0;
        let exact_monitor = wr.left == mi.rcMonitor.left
            && wr.top == mi.rcMonitor.top
            && wr.right == mi.rcMonitor.right
            && wr.bottom == mi.rcMonitor.bottom;
        caption_hidden || exact_monitor
    }

    unsafe fn send_f11_key() {
        let scan = MapVirtualKeyW(VK_F11 as u32, 0) as u16;
        let mut inputs: [INPUT; 2] = std::mem::zeroed();
        inputs[0].r#type = INPUT_KEYBOARD;
        inputs[0].Anonymous.ki = KEYBDINPUT {
            wVk: VK_F11,
            wScan: scan,
            dwFlags: 0,
            time: 0,
            dwExtraInfo: 0,
        };
        inputs[1].r#type = INPUT_KEYBOARD;
        inputs[1].Anonymous.ki = KEYBDINPUT {
            wVk: VK_F11,
            wScan: scan,
            dwFlags: KEYEVENTF_KEYUP,
            time: 0,
            dwExtraInfo: 0,
        };
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }

    unsafe fn apply_win32_borderless(hwnd: HWND) -> Option<(isize, RECT)> {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if mon.is_null() {
            return None;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return None;
        }
        let mut orig_rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut orig_rect) == 0 {
            return None;
        }
        let orig_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let strip_mask = (WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as isize;
        SetWindowLongPtrW(hwnd, GWL_STYLE, orig_style & !strip_mask);
        SetWindowPos(
            hwnd,
            HWND_TOP,
            mi.rcMonitor.left,
            mi.rcMonitor.top,
            mi.rcMonitor.right - mi.rcMonitor.left,
            mi.rcMonitor.bottom - mi.rcMonitor.top,
            SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        );
        Some((orig_style, orig_rect))
    }

    unsafe fn restore_win32_borderless(hwnd: HWND, orig_style: isize, orig_rect: RECT) {
        SetWindowLongPtrW(hwnd, GWL_STYLE, orig_style & !(WS_MAXIMIZE as isize));
        SetWindowPos(
            hwnd,
            HWND_TOP,
            orig_rect.left,
            orig_rect.top,
            (orig_rect.right - orig_rect.left).max(960),
            (orig_rect.bottom - orig_rect.top).max(640),
            SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        );
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn copy_wide_trunc(dst: &mut [u16], text: &str) {
        dst.fill(0);
        if dst.is_empty() {
            return;
        }
        let max_chars = dst.len() - 1;
        for (i, ch) in OsStr::new(text).encode_wide().take(max_chars).enumerate() {
            dst[i] = ch;
        }
    }

    fn signal_existing_instance() {
        unsafe {
            let restore_name = to_wide(RESTORE_MSG_NAME);
            let restore_msg = RegisterWindowMessageW(restore_name.as_ptr());
            let cls = to_wide(TRAY_WND_CLASS);
            let existing = FindWindowW(cls.as_ptr(), null());
            if !existing.is_null() && restore_msg != 0 {
                PostMessageW(existing, restore_msg, 0, 0);
            }
        }
    }

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    /// Acquires the single-instance mutex. Returns `None` if another instance is already running
    /// (after signaling it to restore from tray) or if mutex creation fails.
    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        let name = to_wide(SINGLE_INSTANCE_MUTEX);
        unsafe {
            let handle = CreateMutexW(null(), 1, name.as_ptr());
            let err = GetLastError();
            if handle.is_null() {
                if err == ERROR_ACCESS_DENIED {
                    signal_existing_instance();
                }
                return None;
            }
            if err == ERROR_ALREADY_EXISTS {
                signal_existing_instance();
                CloseHandle(handle);
                return None;
            }
            Some(SingleInstanceGuard { handle })
        }
    }

    pub fn show_update_notification(title: &str, body: &str) {
        let raw = ACTIVE_TRAY_HWND.load(Ordering::SeqCst);
        if raw == 0 {
            return;
        }
        if let Ok(mut guard) = PENDING_BALLOON.lock() {
            *guard = Some((title.to_string(), body.to_string()));
        }
        unsafe {
            let hwnd = raw as HWND;
            if IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, MSG_NOTIFY_BALLOON, 0, 0);
            }
        }
    }

    pub fn show_error_box(msg: &str) {
        let wmsg = to_wide(msg);
        let wtitle = to_wide("Pulse Play");
        unsafe {
            MessageBoxW(null_mut(), wmsg.as_ptr(), wtitle.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }

    fn find_app_browser() -> Option<PathBuf> {
        let mut candidates = Vec::new();
        if let Ok(pf) = std::env::var("ProgramFiles") {
            let p = PathBuf::from(pf);
            candidates.push(p.join("BraveSoftware\\Brave-Browser\\Application\\brave.exe"));
            candidates.push(p.join("Microsoft\\Edge\\Application\\msedge.exe"));
            candidates.push(p.join("Google\\Chrome\\Application\\chrome.exe"));
        }
        if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
            let p = PathBuf::from(pf86);
            candidates.push(p.join("Microsoft\\Edge\\Application\\msedge.exe"));
            candidates.push(p.join("Google\\Chrome\\Application\\chrome.exe"));
        }
        if let Ok(la) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(la);
            candidates.push(p.join("BraveSoftware\\Brave-Browser\\Application\\brave.exe"));
            candidates.push(p.join("Google\\Chrome\\Application\\chrome.exe"));
        }
        candidates.into_iter().find(|p| p.is_file())
    }

    fn collect_process_tree(root_pid: u32) -> HashSet<u32> {
        let mut pids = HashSet::new();
        if root_pid == 0 {
            return pids;
        }
        pids.insert(root_pid);

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return pids;
            }

            let mut edges: Vec<(u32, u32)> = Vec::new();
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut pe) != 0 {
                let mut guard = 0usize;
                loop {
                    guard += 1;
                    if guard > 32_768 {
                        break;
                    }
                    edges.push((pe.th32ParentProcessID, pe.th32ProcessID));
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);

            for _ in 0..6 {
                let mut added = false;
                for &(parent, child) in &edges {
                    if pids.contains(&parent) && pids.insert(child) {
                        added = true;
                    }
                }
                if !added {
                    break;
                }
            }
        }
        pids
    }

    struct FindAppWndCtx<'a> {
        pids: &'a HashSet<u32>,
        best: HWND,
        best_score: i32,
    }

    unsafe extern "system" fn enum_app_wnd_proc(hwnd: HWND, lp: LPARAM) -> i32 {
        let ctx = &mut *(lp as *mut FindAppWndCtx<'_>);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return 1;
        }

        let in_tree = ctx.pids.contains(&pid);
        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        let cls = if clen > 0 {
            String::from_utf16_lossy(&cls_buf[..clen as usize])
        } else {
            String::new()
        };
        if cls == TRAY_WND_CLASS {
            return 1;
        }
        let is_chrome_widget = cls.contains("Chrome_WidgetWin");

        let mut title_buf = [0u16; 256];
        let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = if tlen > 0 {
            String::from_utf16_lossy(&title_buf[..tlen as usize])
        } else {
            String::new()
        };
        let title_matches = title.contains("Pulse Play") || title.contains("PulsePlay");

        // Require either belonging to our launched browser process tree OR being a Chromium widget
        // titled Pulse Play/PulsePlay, preventing hijacking unrelated editors/Explorer windows.
        if !in_tree && !(is_chrome_widget && title_matches) {
            return 1;
        }
        if !is_chrome_widget {
            return 1;
        }
        if !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW) != 0 {
            return 1;
        }

        let mut score = 0i32;
        if in_tree {
            score += 100;
        }
        if title_matches {
            score += 80;
        }
        if is_chrome_widget {
            score += 40;
        }
        if IsWindowVisible(hwnd) != 0 {
            score += 30;
        }
        if tlen > 0 {
            score += 20;
        }
        if score > ctx.best_score {
            ctx.best_score = score;
            ctx.best = hwnd;
        }
        1
    }

    fn find_pulseplay_app_window(root_pid: u32) -> HWND {
        let pids = collect_process_tree(root_pid);
        let mut ctx = FindAppWndCtx {
            pids: &pids,
            best: null_mut(),
            best_score: -1,
        };
        unsafe {
            EnumWindows(Some(enum_app_wnd_proc), &mut ctx as *mut _ as LPARAM);
        }
        ctx.best
    }

    /// Heap-pinned tray window state accessed exclusively via shared `&TrayState` + `Cell`s,
    /// eliminating any `&mut` aliasing across re-entrant Win32 callbacks (`TrackPopupMenu`,
    /// `CreateWindowExW`, `DestroyWindow`, `SendMessageW`, `WM_TIMER`).
    struct TrayState {
        ui_proc: HANDLE,
        ui_root_pid: u32,
        fallback_mode: bool,
        app_url: String,
        launched_at: Instant,
        tray_hwnd: Cell<HWND>,
        app_hwnd: Cell<HWND>,
        icon_big: Cell<HICON>,
        icon_small: Cell<HICON>,
        taskbar_created_msg: u32,
        restore_msg: u32,
        tray_added: Cell<bool>,
        minimize_to_tray: Cell<bool>,
        fullscreen_on_maximize: Cell<bool>,
        // 0 = idle, 1 = send F11 next tick, 2..=3 = verify F11 worked else apply Win32 borderless
        fs_phase: Cell<u8>,
        f11_cooldown_until: Cell<Option<Instant>>,
        win32_borderless_saved: Cell<Option<(isize, RECT)>>,
        hidden_in_tray: Cell<bool>,
        seen_app_window: Cell<bool>,
        shown_tray_hint: Cell<bool>,
        in_menu: Cell<bool>,
    }

    impl TrayState {
        unsafe fn add_tray_icon(&self) {
            let hwnd = self.tray_hwnd.get();
            if hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = MSG_TRAY;
            nid.hIcon = if !self.icon_small.get().is_null() {
                self.icon_small.get()
            } else {
                self.icon_big.get()
            };
            copy_wide_trunc(&mut nid.szTip, "Pulse Play (Click to show/hide)");
            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                self.tray_added.set(true);
            }
        }

        unsafe fn show_custom_balloon(&self, title: &str, body: &str) {
            let hwnd = self.tray_hwnd.get();
            if !self.tray_added.get() || hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO;
            copy_wide_trunc(&mut nid.szInfoTitle, title);
            copy_wide_trunc(&mut nid.szInfo, body);
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }

        unsafe fn show_first_minimize_balloon(&self) {
            let hwnd = self.tray_hwnd.get();
            if !self.tray_added.get() || hwnd.is_null() || self.shown_tray_hint.get() {
                return;
            }
            self.shown_tray_hint.set(true);
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
            copy_wide_trunc(&mut nid.szInfoTitle, "Pulse Play minimized to tray");
            copy_wide_trunc(
                &mut nid.szInfo,
                "Music keeps playing in the background. Click the tray icon to restore.",
            );
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }

        unsafe fn remove_tray_icon(&self) {
            let hwnd = self.tray_hwnd.get();
            if !self.tray_added.get() || hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
            self.tray_added.set(false);
        }

        unsafe fn open_url_in_default_browser(&self) {
            let verb = to_wide("open");
            let url_w = to_wide(&self.app_url);
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                url_w.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }

        unsafe fn hide_app_window(&self, from_minimize: bool) {
            let app = self.app_hwnd.get();
            if app.is_null() || IsWindow(app) == 0 {
                return;
            }
            ShowWindow(app, SW_HIDE);
            self.hidden_in_tray.set(true);
            if from_minimize {
                self.show_first_minimize_balloon();
            }
        }

        unsafe fn restore_app_window(&self) {
            if self.fallback_mode {
                self.open_url_in_default_browser();
                return;
            }
            let mut app = self.app_hwnd.get();
            if app.is_null() || IsWindow(app) == 0 {
                app = find_pulseplay_app_window(self.ui_root_pid);
                self.app_hwnd.set(app);
            }
            if app.is_null() || IsWindow(app) == 0 {
                return;
            }
            self.hidden_in_tray.set(false);
            ShowWindow(app, SW_SHOW);
            if IsIconic(app) != 0 {
                ShowWindow(app, SW_RESTORE);
            }
            SetForegroundWindow(app);
        }

        unsafe fn toggle_app_visibility(&self) {
            if self.fallback_mode {
                self.open_url_in_default_browser();
                return;
            }
            let app = self.app_hwnd.get();
            if self.hidden_in_tray.get()
                || app.is_null()
                || IsWindow(app) == 0
                || IsIconic(app) != 0
                || IsWindowVisible(app) == 0
            {
                self.restore_app_window();
            } else {
                self.hide_app_window(false);
            }
        }

        unsafe fn show_tray_menu(&self) {
            if self.in_menu.replace(true) {
                return;
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                self.in_menu.set(false);
                return;
            }

            let app = self.app_hwnd.get();
            let currently_hidden = self.fallback_mode
                || self.hidden_in_tray.get()
                || app.is_null()
                || IsWindow(app) == 0
                || IsWindowVisible(app) == 0;

            let label_toggle = to_wide(if self.fallback_mode {
                "Open Pulse Play"
            } else if currently_hidden {
                "Show Pulse Play"
            } else {
                "Hide to Tray"
            });
            let label_min = to_wide("Minimize to Tray");
            let label_fs = to_wide("Hide Top Bar on Fullscreen");
            let label_exit = to_wide("Exit Pulse Play");

            AppendMenuW(menu, MF_STRING, CMD_TOGGLE_SHOW as usize, label_toggle.as_ptr());
            SetMenuDefaultItem(menu, CMD_TOGGLE_SHOW, 0);
            if !self.fallback_mode {
                AppendMenuW(
                    menu,
                    MF_STRING
                        | if self.minimize_to_tray.get() {
                            MF_CHECKED
                        } else {
                            MF_UNCHECKED
                        },
                    CMD_TOGGLE_MIN_TO_TRAY as usize,
                    label_min.as_ptr(),
                );
                AppendMenuW(
                    menu,
                    MF_STRING
                        | if self.fullscreen_on_maximize.get() {
                            MF_CHECKED
                        } else {
                            MF_UNCHECKED
                        },
                    CMD_TOGGLE_FS_ON_MAX as usize,
                    label_fs.as_ptr(),
                );
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, label_exit.as_ptr());

            let tray_hwnd = self.tray_hwnd.get();
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(tray_hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                tray_hwnd,
                null(),
            ) as u32;
            DestroyMenu(menu);
            PostMessageW(tray_hwnd, WM_NULL, 0, 0);
            self.in_menu.set(false);

            match cmd {
                CMD_TOGGLE_SHOW => self.toggle_app_visibility(),
                CMD_TOGGLE_MIN_TO_TRAY => {
                    let next = !self.minimize_to_tray.get();
                    self.minimize_to_tray.set(next);
                    if !next && self.hidden_in_tray.get() {
                        self.restore_app_window();
                    }
                }
                CMD_TOGGLE_FS_ON_MAX => {
                    let next = !self.fullscreen_on_maximize.get();
                    self.fullscreen_on_maximize.set(next);
                    if !next {
                        if let Some((orig_style, orig_rect)) = self.win32_borderless_saved.take() {
                            let app = self.app_hwnd.get();
                            if !app.is_null() && IsWindow(app) != 0 {
                                restore_win32_borderless(app, orig_style, orig_rect);
                            }
                        }
                    }
                }
                CMD_EXIT => {
                    PostMessageW(tray_hwnd, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
        }

        unsafe fn on_tick(&self) {
            if self.fallback_mode {
                return;
            }

            let mut app = self.app_hwnd.get();
            if app.is_null() || IsWindow(app) == 0 {
                let found = find_pulseplay_app_window(self.ui_root_pid);
                if !found.is_null() {
                    app = found;
                    self.app_hwnd.set(app);
                    self.seen_app_window.set(true);
                    let ib = self.icon_big.get();
                    let is = self.icon_small.get();
                    if !ib.is_null() {
                        SendMessageW(app, WM_SETICON, ICON_BIG as WPARAM, ib as LPARAM);
                    }
                    if !is.is_null() {
                        SendMessageW(app, WM_SETICON, ICON_SMALL as WPARAM, is as LPARAM);
                    }
                }
            }

            let app_alive = !app.is_null() && IsWindow(app) != 0;
            if self.minimize_to_tray.get()
                && !self.hidden_in_tray.get()
                && app_alive
                && IsIconic(app) != 0
            {
                self.fs_phase.set(0);
                self.hide_app_window(true);
                return;
            }

            // If we applied Win32 borderless fallback, let F11 toggle back to normal windowed mode.
            if let Some((orig_style, orig_rect)) = self.win32_borderless_saved.get() {
                let in_cooldown = self
                    .f11_cooldown_until
                    .get()
                    .map(|until| Instant::now() < until)
                    .unwrap_or(false);
                if !in_cooldown
                    && app_alive
                    && GetForegroundWindow() == app
                    && (GetAsyncKeyState(VK_F11 as i32) as u16 & 0x8000) != 0
                {
                    self.win32_borderless_saved.set(None);
                    restore_win32_borderless(app, orig_style, orig_rect);
                    self.f11_cooldown_until
                        .set(Some(Instant::now() + Duration::from_millis(700)));
                    return;
                }
            }

            // Multi-step Maximize -> Borderless Fullscreen state machine:
            // Phase 1: send hardware F11 after SW_RESTORE settles.
            // Phase 2..=3: verify Chromium entered native fullscreen; if not, apply Win32 borderless directly.
            let phase = self.fs_phase.get();
            if phase == 1 {
                if app_alive && !is_borderless_fullscreen(app) {
                    SetForegroundWindow(app);
                    if GetForegroundWindow() == app {
                        send_f11_key();
                        self.fs_phase.set(2);
                        self.f11_cooldown_until
                            .set(Some(Instant::now() + Duration::from_millis(900)));
                        return;
                    }
                    // Foreground lock blocked F11 injection -> apply Win32 borderless directly.
                    self.fs_phase.set(0);
                    if let Some(saved) = apply_win32_borderless(app) {
                        self.win32_borderless_saved.set(Some(saved));
                        self.f11_cooldown_until
                            .set(Some(Instant::now() + Duration::from_millis(700)));
                    }
                    return;
                }
                self.fs_phase.set(0);
                return;
            } else if phase >= 2 {
                if !app_alive || is_borderless_fullscreen(app) {
                    self.fs_phase.set(0);
                    return;
                }
                if phase < 3 {
                    self.fs_phase.set(phase + 1);
                    return;
                }
                // Chromium --app ignored F11 -> force clean Win32 borderless fullscreen so top bar disappears.
                self.fs_phase.set(0);
                if let Some(saved) = apply_win32_borderless(app) {
                    self.win32_borderless_saved.set(Some(saved));
                    self.f11_cooldown_until
                        .set(Some(Instant::now() + Duration::from_millis(700)));
                }
                return;
            }

            // Intercept clicking the Maximize square button -> hide Windows titlebar.
            if self.fullscreen_on_maximize.get()
                && !self.hidden_in_tray.get()
                && app_alive
                && IsIconic(app) == 0
                && IsZoomed(app) != 0
                && self.win32_borderless_saved.get().is_none()
            {
                let in_cooldown = self
                    .f11_cooldown_until
                    .get()
                    .map(|until| Instant::now() < until)
                    .unwrap_or(false);
                if !in_cooldown {
                    // Restore maximized flag first so exiting fullscreen (F11) returns to windowed mode cleanly.
                    ShowWindow(app, SW_RESTORE);
                    SetForegroundWindow(app);
                    self.fs_phase.set(1);
                    return;
                }
            }

            let ui_proc_exited =
                !self.ui_proc.is_null() && WaitForSingleObject(self.ui_proc, 0) == WAIT_OBJECT_0;

            // Detect closed/crashed window even while hidden_in_tray so no zombie tray icon remains.
            let window_gone = self.seen_app_window.get() && !app_alive;
            // Allow Chromium startup/profile-handoff grace before exiting if no window appeared yet.
            let startup_timed_out = !self.seen_app_window.get()
                && ui_proc_exited
                && !app_alive
                && self.launched_at.elapsed() >= STARTUP_GRACE;

            if window_gone || startup_timed_out {
                PostMessageW(self.tray_hwnd.get(), WM_CLOSE, 0, 0);
            }
        }

        unsafe fn shutdown_all(&self) {
            let hwnd = self.tray_hwnd.get();
            if !hwnd.is_null() {
                KillTimer(hwnd, TIMER_POLL_ID);
            }
            self.remove_tray_icon();

            let app = self.app_hwnd.get();
            if !app.is_null() && IsWindow(app) != 0 {
                ShowWindow(app, SW_SHOW);
                PostMessageW(app, WM_CLOSE, 0, 0);
            }
            if !self.ui_proc.is_null() {
                WaitForSingleObject(self.ui_proc, 2000);
            }
        }

        unsafe fn wnd_proc(&self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if self.taskbar_created_msg != 0 && msg == self.taskbar_created_msg {
                self.tray_added.set(false);
                self.add_tray_icon();
                return 0;
            }
            if self.restore_msg != 0 && msg == self.restore_msg {
                self.restore_app_window();
                return 0;
            }

            match msg {
                WM_TIMER if wp == TIMER_POLL_ID => {
                    self.on_tick();
                    0
                }
                MSG_TRAY => {
                    let event = lp as u32;
                    if event == NIN_BALLOONUSERCLICK {
                        self.restore_app_window();
                        return 0;
                    }
                    if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                        self.toggle_app_visibility();
                        return 0;
                    }
                    if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                        self.show_tray_menu();
                        return 0;
                    }
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
                MSG_NOTIFY_BALLOON => {
                    if let Ok(mut guard) = PENDING_BALLOON.lock() {
                        if let Some((title, body)) = guard.take() {
                            self.show_custom_balloon(&title, &body);
                        }
                    }
                    0
                }
                WM_QUERYENDSESSION => 1,
                WM_ENDSESSION => {
                    if wp != 0 {
                        self.shutdown_all();
                    }
                    0
                }
                WM_CLOSE => {
                    self.shutdown_all();
                    DestroyWindow(hwnd);
                    0
                }
                WM_DESTROY => {
                    self.remove_tray_icon();
                    self.tray_hwnd.set(null_mut());
                    PostQuitMessage(0);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wp, lp),
            }
        }
    }

    impl Drop for TrayState {
        fn drop(&mut self) {
            unsafe {
                let ib = self.icon_big.replace(null_mut());
                if !ib.is_null() {
                    DestroyIcon(ib);
                }
                let is = self.icon_small.replace(null_mut());
                if !is.is_null() {
                    DestroyIcon(is);
                }
            }
        }
    }

    unsafe extern "system" fn wnd_proc_thunk(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if msg == WM_NCCREATE {
                let cs = lp as *const CREATESTRUCTW;
                if !cs.is_null() {
                    let raw = (*cs).lpCreateParams as *const TrayState;
                    if !raw.is_null() {
                        // Own one strong Rc count for the lifetime of this HWND (released in WM_NCDESTROY).
                        Rc::increment_strong_count(raw);
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
                        let state = &*raw;
                        state.tray_hwnd.set(hwnd);
                    }
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }

            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr == 0 {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }

            if msg == WM_NCDESTROY {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                // Release the strong Rc count acquired in WM_NCCREATE.
                let _owned = Rc::from_raw(ptr as *const TrayState);
                return DefWindowProcW(hwnd, msg, wp, lp);
            }

            let state = &*(ptr as *const TrayState);
            state.wnd_proc(hwnd, msg, wp, lp)
        }));
        res.unwrap_or(0)
    }

    fn run_tray_loop(
        ui_proc: HANDLE,
        ui_root_pid: u32,
        fallback_mode: bool,
        app_url: &str,
    ) -> i32 {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(null());
            let tb_name = to_wide("TaskbarCreated");
            let restore_name = to_wide(RESTORE_MSG_NAME);
            let taskbar_created_msg = RegisterWindowMessageW(tb_name.as_ptr());
            let restore_msg = RegisterWindowMessageW(restore_name.as_ptr());

            let icon_big = LoadImageW(
                instance,
                IDI_PULSEPLAY_ICON as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXICON),
                GetSystemMetrics(SM_CYICON),
                LR_DEFAULTCOLOR,
            ) as HICON;
            let icon_small = LoadImageW(
                instance,
                IDI_PULSEPLAY_ICON as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_DEFAULTCOLOR,
            ) as HICON;

            let cls = to_wide(TRAY_WND_CLASS);
            let mut wc: WNDCLASSEXW = std::mem::zeroed();
            wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            wc.lpfnWndProc = Some(wnd_proc_thunk);
            wc.hInstance = instance;
            wc.hIcon = icon_big;
            wc.hIconSm = icon_small;
            wc.lpszClassName = cls.as_ptr();
            if RegisterClassExW(&wc) == 0 {
                if !icon_big.is_null() {
                    DestroyIcon(icon_big);
                }
                if !icon_small.is_null() {
                    DestroyIcon(icon_small);
                }
                return 1;
            }

            let state = Rc::new(TrayState {
                ui_proc,
                ui_root_pid,
                fallback_mode,
                app_url: app_url.to_string(),
                launched_at: Instant::now(),
                tray_hwnd: Cell::new(null_mut()),
                app_hwnd: Cell::new(null_mut()),
                icon_big: Cell::new(icon_big),
                icon_small: Cell::new(icon_small),
                taskbar_created_msg,
                restore_msg,
                tray_added: Cell::new(false),
                minimize_to_tray: Cell::new(true),
                fullscreen_on_maximize: Cell::new(true),
                fs_phase: Cell::new(0),
                f11_cooldown_until: Cell::new(None),
                win32_borderless_saved: Cell::new(None),
                hidden_in_tray: Cell::new(false),
                seen_app_window: Cell::new(false),
                shown_tray_hint: Cell::new(false),
                in_menu: Cell::new(false),
            });

            let title = to_wide("Pulse Play Tray");
            let tray_hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                Rc::as_ptr(&state) as *const _,
            );
            if tray_hwnd.is_null() {
                UnregisterClassW(cls.as_ptr(), instance);
                return 1;
            }

            state.add_tray_icon();
            SetTimer(tray_hwnd, TIMER_POLL_ID, 120, None);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            UnregisterClassW(cls.as_ptr(), instance);
            msg.wParam as i32
        }
    }

    pub fn run_desktop_host(root_dir: &Path, app_url: &str) -> i32 {
        let browser = find_app_browser();
        let mut ui_pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let mut started_ui = false;

        if let Some(browser_path) = browser {
            let profile_dir = root_dir.join("data").join("app-profile");
            let _ = std::fs::create_dir_all(&profile_dir);

            let cmd_str = format!(
                "\"{}\" --app={} --user-data-dir=\"{}\" --window-size=1320,840 --no-first-run --no-default-browser-check",
                browser_path.display(),
                app_url,
                profile_dir.display()
            );
            let mut cmd_wide = to_wide(&cmd_str);
            let cwd_wide = to_wide(&root_dir.to_string_lossy());

            unsafe {
                let mut si: STARTUPINFOW = std::mem::zeroed();
                si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
                if CreateProcessW(
                    null(),
                    cmd_wide.as_mut_ptr(),
                    null(),
                    null(),
                    0,
                    0,
                    null(),
                    cwd_wide.as_ptr(),
                    &si,
                    &mut ui_pi,
                ) != 0
                {
                    started_ui = true;
                    if !ui_pi.hThread.is_null() {
                        CloseHandle(ui_pi.hThread);
                        ui_pi.hThread = null_mut();
                    }
                }
            }
        }

        if started_ui {
            let code = run_tray_loop(ui_pi.hProcess, ui_pi.dwProcessId, false, app_url);
            unsafe {
                if !ui_pi.hProcess.is_null() {
                    CloseHandle(ui_pi.hProcess);
                }
            }
            code
        } else {
            // Fallback browser path: open default browser AND keep tray host alive so the
            // local HTTP server stays running until the user clicks "Exit Pulse Play".
            let verb = to_wide("open");
            let url_w = to_wide(app_url);
            unsafe {
                ShellExecuteW(
                    null_mut(),
                    verb.as_ptr(),
                    url_w.as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
            run_tray_loop(null_mut(), 0, true, app_url)
        }
    }
    pub fn open_external_url(url: &str) -> Result<(), String> {
        let validated = super::validate_external_oauth_url(url)?;
        let verb = to_wide("open");
        let url_w = to_wide(&validated);
        let rc = unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                url_w.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize
        };
        if rc <= 32 {
            return Err("Could not open your default browser for Spotify sign-in.".to_string());
        }
        Ok(())
    }

    struct FindGpuiWndCtx {
        target_pid: u32,
        best: HWND,
        best_score: i32,
    }

    unsafe extern "system" fn enum_gpui_wnd_proc(hwnd: HWND, lp: LPARAM) -> i32 {
        let ctx = &mut *(lp as *mut FindGpuiWndCtx);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != ctx.target_pid {
            return 1;
        }
        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        let cls = if clen > 0 {
            String::from_utf16_lossy(&cls_buf[..clen as usize])
        } else {
            String::new()
        };
        if cls == TRAY_WND_CLASS {
            return 1;
        }
        if !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW) != 0 {
            return 1;
        }
        let mut title_buf = [0u16; 256];
        let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = if tlen > 0 {
            String::from_utf16_lossy(&title_buf[..tlen as usize])
        } else {
            String::new()
        };
        let title_matches = title.contains("PulsePlay") || title.contains("Pulse Play");
        if !title_matches {
            return 1;
        }
        let mut score = 100i32;
        if IsWindowVisible(hwnd) != 0 {
            score += 30;
        }
        if score > ctx.best_score {
            ctx.best_score = score;
            ctx.best = hwnd;
        }
        1
    }

    fn find_gpui_app_window(pid: u32) -> HWND {
        let mut ctx = FindGpuiWndCtx {
            target_pid: pid,
            best: null_mut(),
            best_score: -1,
        };
        unsafe {
            EnumWindows(Some(enum_gpui_wnd_proc), &mut ctx as *mut _ as LPARAM);
        }
        ctx.best
    }

    struct GpuiTrayState {
        owner_pid: u32,
        tray_hwnd: Cell<HWND>,
        app_hwnd: Cell<HWND>,
        icon_big: Cell<HICON>,
        icon_small: Cell<HICON>,
        taskbar_created_msg: u32,
        restore_msg: u32,
        tray_added: Cell<bool>,
        minimize_to_tray: Arc<AtomicBool>,
        shutting_down: Arc<AtomicBool>,
        hidden_in_tray: Cell<bool>,
        restoring_until: Cell<Option<Instant>>,
        seen_app_window: Cell<bool>,
        shown_tray_hint: Cell<bool>,
        in_menu: Cell<bool>,
        media_tx: mpsc::Sender<MediaCommand>,
    }

    impl GpuiTrayState {
        unsafe fn register_media_hotkeys(&self) {
            let hwnd = self.tray_hwnd.get();
            if hwnd.is_null() {
                return;
            }
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_MEDIA_PLAY_PAUSE,
                MOD_NOREPEAT,
                u32::from(VK_MEDIA_PLAY_PAUSE),
            );
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_MEDIA_NEXT,
                MOD_NOREPEAT,
                u32::from(VK_MEDIA_NEXT_TRACK),
            );
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_MEDIA_PREV,
                MOD_NOREPEAT,
                u32::from(VK_MEDIA_PREV_TRACK),
            );
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_MEDIA_STOP,
                MOD_NOREPEAT,
                u32::from(VK_MEDIA_STOP),
            );
        }

        unsafe fn unregister_media_hotkeys(&self) {
            let hwnd = self.tray_hwnd.get();
            if hwnd.is_null() {
                return;
            }
            let _ = UnregisterHotKey(hwnd, HOTKEY_MEDIA_PLAY_PAUSE);
            let _ = UnregisterHotKey(hwnd, HOTKEY_MEDIA_NEXT);
            let _ = UnregisterHotKey(hwnd, HOTKEY_MEDIA_PREV);
            let _ = UnregisterHotKey(hwnd, HOTKEY_MEDIA_STOP);
        }
        unsafe fn add_tray_icon(&self) {
            let hwnd = self.tray_hwnd.get();
            if hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = MSG_TRAY;
            nid.hIcon = if !self.icon_small.get().is_null() {
                self.icon_small.get()
            } else {
                self.icon_big.get()
            };
            copy_wide_trunc(&mut nid.szTip, "Pulse Play (Click to show/hide)");
            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                self.tray_added.set(true);
            }
        }

        unsafe fn show_custom_balloon(&self, title: &str, body: &str) {
            let hwnd = self.tray_hwnd.get();
            if !self.tray_added.get() || hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO;
            copy_wide_trunc(&mut nid.szInfoTitle, title);
            copy_wide_trunc(&mut nid.szInfo, body);
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }

        unsafe fn show_first_minimize_balloon(&self) {
            let hwnd = self.tray_hwnd.get();
            if !self.tray_added.get() || hwnd.is_null() || self.shown_tray_hint.get() {
                return;
            }
            self.shown_tray_hint.set(true);
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
            copy_wide_trunc(&mut nid.szInfoTitle, "Pulse Play minimized to tray");
            copy_wide_trunc(
                &mut nid.szInfo,
                "Music keeps playing in the background. Click the tray icon to restore.",
            );
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }

        unsafe fn remove_tray_icon(&self) {
            let hwnd = self.tray_hwnd.get();
            if !self.tray_added.get() || hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
            self.tray_added.set(false);
        }

        unsafe fn ensure_app_window(&self) -> HWND {
            let mut app = self.app_hwnd.get();
            if app.is_null() || IsWindow(app) == 0 {
                let found = find_gpui_app_window(self.owner_pid);
                if !found.is_null() {
                    app = found;
                    self.app_hwnd.set(app);
                    self.seen_app_window.set(true);
                    let ib = self.icon_big.get();
                    let is = self.icon_small.get();
                    if !ib.is_null() {
                        PostMessageW(app, WM_SETICON, ICON_BIG as WPARAM, ib as LPARAM);
                    }
                    if !is.is_null() {
                        PostMessageW(app, WM_SETICON, ICON_SMALL as WPARAM, is as LPARAM);
                    }
                }
            }
            app
        }

        unsafe fn hide_app_window(&self, from_minimize: bool) {
            let app = self.ensure_app_window();
            if app.is_null() || IsWindow(app) == 0 {
                return;
            }
            self.restoring_until.set(None);
            ShowWindowAsync(app, SW_HIDE);
            self.hidden_in_tray.set(true);
            if from_minimize {
                self.show_first_minimize_balloon();
            }
        }

        unsafe fn restore_app_window(&self) {
            let app = self.ensure_app_window();
            if app.is_null() || IsWindow(app) == 0 {
                return;
            }
            self.hidden_in_tray.set(false);
            self.restoring_until
                .set(Some(Instant::now() + Duration::from_millis(800)));
            ShowWindowAsync(app, SW_RESTORE);
            ShowWindowAsync(app, SW_SHOW);
            SetForegroundWindow(app);
        }

        unsafe fn toggle_app_visibility(&self) {
            let app = self.ensure_app_window();
            if self.hidden_in_tray.get()
                || app.is_null()
                || IsWindow(app) == 0
                || IsIconic(app) != 0
                || IsWindowVisible(app) == 0
            {
                self.restore_app_window();
            } else {
                self.hide_app_window(false);
            }
        }

        unsafe fn show_tray_menu(&self) {
            if self.in_menu.replace(true) {
                return;
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                self.in_menu.set(false);
                return;
            }

            let app = self.ensure_app_window();
            let currently_hidden = self.hidden_in_tray.get()
                || app.is_null()
                || IsWindow(app) == 0
                || IsWindowVisible(app) == 0;
            let min_enabled = self.minimize_to_tray.load(Ordering::Relaxed);

            let label_toggle = to_wide(if currently_hidden {
                "Show Pulse Play"
            } else {
                "Hide to Tray"
            });
            let label_play = to_wide("Play / Pause");
            let label_next = to_wide("Next Track");
            let label_prev = to_wide("Previous Track");
            let label_min = to_wide("Minimize to Tray");
            let label_exit = to_wide("Exit Pulse Play");

            AppendMenuW(menu, MF_STRING, CMD_TOGGLE_SHOW as usize, label_toggle.as_ptr());
            SetMenuDefaultItem(menu, CMD_TOGGLE_SHOW, 0);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, CMD_MEDIA_PLAY_PAUSE as usize, label_play.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_MEDIA_NEXT as usize, label_next.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_MEDIA_PREV as usize, label_prev.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING | if min_enabled { MF_CHECKED } else { MF_UNCHECKED },
                CMD_TOGGLE_MIN_TO_TRAY as usize,
                label_min.as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, label_exit.as_ptr());

            let tray_hwnd = self.tray_hwnd.get();
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(tray_hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                tray_hwnd,
                null(),
            ) as u32;
            DestroyMenu(menu);
            PostMessageW(tray_hwnd, WM_NULL, 0, 0);
            self.in_menu.set(false);

            match cmd {
                CMD_TOGGLE_SHOW => self.toggle_app_visibility(),
                CMD_MEDIA_PLAY_PAUSE => {
                    let _ = self.media_tx.send(MediaCommand::PlayPause);
                }
                CMD_MEDIA_NEXT => {
                    let _ = self.media_tx.send(MediaCommand::Next);
                }
                CMD_MEDIA_PREV => {
                    let _ = self.media_tx.send(MediaCommand::Prev);
                }
                CMD_TOGGLE_MIN_TO_TRAY => {
                    let next = !self.minimize_to_tray.load(Ordering::Relaxed);
                    self.minimize_to_tray.store(next, Ordering::Relaxed);
                    if !next && self.hidden_in_tray.get() {
                        self.restore_app_window();
                    }
                }
                CMD_EXIT => {
                    PostMessageW(tray_hwnd, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
        }

        unsafe fn on_tick(&self) {
            if self.shutting_down.load(Ordering::SeqCst) {
                let hwnd = self.tray_hwnd.get();
                if !hwnd.is_null() {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
                return;
            }

            let app = self.ensure_app_window();
            let app_alive = !app.is_null() && IsWindow(app) != 0;

            if app_alive && IsIconic(app) == 0 {
                self.restoring_until.set(None);
            }

            let restoring = self
                .restoring_until
                .get()
                .is_some_and(|deadline| Instant::now() < deadline);

            if self.minimize_to_tray.load(Ordering::Relaxed)
                && !self.hidden_in_tray.get()
                && !restoring
                && app_alive
                && IsIconic(app) != 0
            {
                self.hide_app_window(true);
                return;
            }

            if self.seen_app_window.get() && !app_alive {
                let hwnd = self.tray_hwnd.get();
                if !hwnd.is_null() {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
        }

        unsafe fn shutdown_all(&self) {
            let hwnd = self.tray_hwnd.get();
            if !hwnd.is_null() {
                KillTimer(hwnd, TIMER_POLL_ID);
            }
            self.unregister_media_hotkeys();
            self.remove_tray_icon();

            if !self.shutting_down.load(Ordering::SeqCst) {
                let app = self.app_hwnd.get();
                if !app.is_null() && IsWindow(app) != 0 {
                    ShowWindowAsync(app, SW_SHOW);
                    PostMessageW(app, WM_CLOSE, 0, 0);
                }
            }
        }

        unsafe fn wnd_proc(&self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if self.taskbar_created_msg != 0 && msg == self.taskbar_created_msg {
                self.tray_added.set(false);
                self.add_tray_icon();
                return 0;
            }
            if self.restore_msg != 0 && msg == self.restore_msg {
                self.restore_app_window();
                return 0;
            }

            match msg {
                WM_HOTKEY => {
                    let cmd = match wp as i32 {
                        HOTKEY_MEDIA_PLAY_PAUSE => Some(MediaCommand::PlayPause),
                        HOTKEY_MEDIA_NEXT => Some(MediaCommand::Next),
                        HOTKEY_MEDIA_PREV => Some(MediaCommand::Prev),
                        HOTKEY_MEDIA_STOP => Some(MediaCommand::Stop),
                        _ => None,
                    };
                    if let Some(c) = cmd {
                        let _ = self.media_tx.send(c);
                    }
                    0
                }
                WM_TIMER if wp == TIMER_POLL_ID => {
                    self.on_tick();
                    0
                }
                MSG_TRAY => {
                    let event = lp as u32;
                    if event == NIN_BALLOONUSERCLICK {
                        self.restore_app_window();
                        return 0;
                    }
                    if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                        self.toggle_app_visibility();
                        return 0;
                    }
                    if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                        self.show_tray_menu();
                        return 0;
                    }
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
                MSG_NOTIFY_BALLOON => {
                    if let Ok(mut guard) = PENDING_BALLOON.lock() {
                        if let Some((title, body)) = guard.take() {
                            self.show_custom_balloon(&title, &body);
                        }
                    }
                    0
                }
                WM_QUERYENDSESSION => 1,
                WM_ENDSESSION => {
                    if wp != 0 {
                        self.shutdown_all();
                    }
                    0
                }
                WM_CLOSE => {
                    self.shutdown_all();
                    DestroyWindow(hwnd);
                    0
                }
                WM_DESTROY => {
                    ACTIVE_TRAY_HWND.compare_exchange(
                        hwnd as isize,
                        0,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    ).ok();
                    self.unregister_media_hotkeys();
                    self.remove_tray_icon();
                    self.tray_hwnd.set(null_mut());
                    PostQuitMessage(0);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wp, lp),
            }
        }
    }

    impl Drop for GpuiTrayState {
        fn drop(&mut self) {
            unsafe {
                let ib = self.icon_big.replace(null_mut());
                if !ib.is_null() {
                    DestroyIcon(ib);
                }
                let is = self.icon_small.replace(null_mut());
                if !is.is_null() {
                    DestroyIcon(is);
                }
            }
        }
    }

    unsafe extern "system" fn gpui_wnd_proc_thunk(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if msg == WM_NCCREATE {
                let cs = lp as *const CREATESTRUCTW;
                if !cs.is_null() {
                    let raw = (*cs).lpCreateParams as *const GpuiTrayState;
                    if !raw.is_null() {
                        Rc::increment_strong_count(raw);
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
                        let state = &*raw;
                        state.tray_hwnd.set(hwnd);
                    }
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }

            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if ptr == 0 {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }

            if msg == WM_NCDESTROY {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _owned = Rc::from_raw(ptr as *const GpuiTrayState);
                return DefWindowProcW(hwnd, msg, wp, lp);
            }

            let state = &*(ptr as *const GpuiTrayState);
            state.wnd_proc(hwnd, msg, wp, lp)
        }));
        res.unwrap_or(0)
    }

    pub struct GpuiTrayHandle {
        tray_hwnd: Arc<AtomicIsize>,
        shutting_down: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl GpuiTrayHandle {
        pub fn shutdown(&mut self) {
            self.shutting_down.store(true, Ordering::SeqCst);
            let raw = self.tray_hwnd.load(Ordering::SeqCst);
            if raw != 0 {
                unsafe {
                    PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
                }
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }

    impl Drop for GpuiTrayHandle {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    pub fn start_gpui_tray(
        minimize_to_tray: Arc<AtomicBool>,
        media_tx: mpsc::Sender<MediaCommand>,
    ) -> GpuiTrayHandle {
        let tray_hwnd_slot = Arc::new(AtomicIsize::new(0));
        let shutting_down = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<()>();

        let slot_bg = Arc::clone(&tray_hwnd_slot);
        let stop_bg = Arc::clone(&shutting_down);
        let owner_pid = std::process::id();

        let thread = thread::Builder::new()
            .name("pulseplay-gpui-tray".to_string())
            .spawn(move || unsafe {
                let instance: HINSTANCE = GetModuleHandleW(null());
                let tb_name = to_wide("TaskbarCreated");
                let restore_name = to_wide(RESTORE_MSG_NAME);
                let taskbar_created_msg = RegisterWindowMessageW(tb_name.as_ptr());
                let restore_msg = RegisterWindowMessageW(restore_name.as_ptr());

                let icon_big = LoadImageW(
                    instance,
                    IDI_PULSEPLAY_ICON as *const u16,
                    IMAGE_ICON,
                    GetSystemMetrics(SM_CXICON),
                    GetSystemMetrics(SM_CYICON),
                    LR_DEFAULTCOLOR,
                ) as HICON;
                let icon_small = LoadImageW(
                    instance,
                    IDI_PULSEPLAY_ICON as *const u16,
                    IMAGE_ICON,
                    GetSystemMetrics(SM_CXSMICON),
                    GetSystemMetrics(SM_CYSMICON),
                    LR_DEFAULTCOLOR,
                ) as HICON;

                let cls = to_wide(TRAY_WND_CLASS);
                let mut wc: WNDCLASSEXW = std::mem::zeroed();
                wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
                wc.lpfnWndProc = Some(gpui_wnd_proc_thunk);
                wc.hInstance = instance;
                wc.hIcon = icon_big;
                wc.hIconSm = icon_small;
                wc.lpszClassName = cls.as_ptr();
                if RegisterClassExW(&wc) == 0 {
                    if !icon_big.is_null() {
                        DestroyIcon(icon_big);
                    }
                    if !icon_small.is_null() {
                        DestroyIcon(icon_small);
                    }
                    let _ = ready_tx.send(());
                    return;
                }

                let state = Rc::new(GpuiTrayState {
                    owner_pid,
                    tray_hwnd: Cell::new(null_mut()),
                    app_hwnd: Cell::new(null_mut()),
                    icon_big: Cell::new(icon_big),
                    icon_small: Cell::new(icon_small),
                    taskbar_created_msg,
                    restore_msg,
                    tray_added: Cell::new(false),
                    minimize_to_tray,
                    shutting_down: Arc::clone(&stop_bg),
                    hidden_in_tray: Cell::new(false),
                    restoring_until: Cell::new(None),
                    seen_app_window: Cell::new(false),
                    shown_tray_hint: Cell::new(false),
                    in_menu: Cell::new(false),
                    media_tx,
                });

                let title = to_wide("Pulse Play Tray");
                let tray_hwnd = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPED,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    instance,
                    Rc::as_ptr(&state) as *const _,
                );
                if tray_hwnd.is_null() {
                    UnregisterClassW(cls.as_ptr(), instance);
                    let _ = ready_tx.send(());
                    return;
                }

                slot_bg.store(tray_hwnd as isize, Ordering::SeqCst);
                ACTIVE_TRAY_HWND.store(tray_hwnd as isize, Ordering::SeqCst);
                let _ = ready_tx.send(());

                if stop_bg.load(Ordering::SeqCst) {
                    DestroyWindow(tray_hwnd);
                    slot_bg.store(0, Ordering::SeqCst);
                    UnregisterClassW(cls.as_ptr(), instance);
                    return;
                }

                state.add_tray_icon();
                state.register_media_hotkeys();
                SetTimer(tray_hwnd, TIMER_POLL_ID, 150, None);

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                slot_bg.store(0, Ordering::SeqCst);
                UnregisterClassW(cls.as_ptr(), instance);
            })
            .ok();

        let _ = ready_rx.recv_timeout(Duration::from_millis(500));

        GpuiTrayHandle {
            tray_hwnd: tray_hwnd_slot,
            shutting_down,
            thread,
        }
    }

    fn resolve_initial_directory(raw: Option<&str>) -> Option<PathBuf> {
        let trimmed = raw?.trim().trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let path = PathBuf::from(trimmed);
        if path.is_dir() {
            Some(path)
        } else {
            path.parent()
                .filter(|p| p.is_dir())
                .map(|p| p.to_path_buf())
        }
    }

    unsafe extern "system" fn browse_folder_callback(
        hwnd: HWND,
        msg: u32,
        _lp: LPARAM,
        data: LPARAM,
    ) -> i32 {
        if msg == BFFM_INITIALIZED && data != 0 {
            SendMessageW(hwnd, BFFM_SETSELECTIONW, 1, data);
        }
        0
    }

    pub fn pick_spotify_export_file(initial_path: Option<&str>) -> Option<String> {
        unsafe {
            let co_hr = CoInitializeEx(
                null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            );
            let mut file_buf = vec![0u16; 32_768];
            let filter: Vec<u16> =
                "Spotify Export (*.csv;*.json)\0*.csv;*.json\0CSV Files (*.csv)\0*.csv\0JSON Files (*.json)\0*.json\0All Files (*.*)\0*.*\0\0"
                    .encode_utf16()
                    .collect();
            let title = to_wide("Select Spotify Export File (.csv or .json)");
            let init_dir_wide = resolve_initial_directory(initial_path)
                .map(|p| to_wide(&p.to_string_lossy()));

            let mut ofn: OPENFILENAMEW = std::mem::zeroed();
            ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
            ofn.hwndOwner = null_mut();
            ofn.lpstrFilter = filter.as_ptr();
            ofn.nFilterIndex = 1;
            ofn.lpstrFile = file_buf.as_mut_ptr();
            ofn.nMaxFile = file_buf.len() as u32;
            ofn.lpstrTitle = title.as_ptr();
            ofn.lpstrInitialDir = init_dir_wide
                .as_ref()
                .map(|w| w.as_ptr())
                .unwrap_or(null());
            ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

            let ok = GetOpenFileNameW(&mut ofn) != 0;
            if co_hr >= 0 {
                CoUninitialize();
            }
            if !ok {
                return None;
            }
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let selected = String::from_utf16_lossy(&file_buf[..len]).trim().to_string();
            if selected.is_empty() {
                None
            } else {
                Some(selected)
            }
        }
    }

    pub fn pick_local_music_folder(initial_dir: Option<&str>) -> Option<String> {
        unsafe {
            let co_hr = CoInitializeEx(
                null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            );
            let title = to_wide("Select your local music folder");
            let mut display_name = vec![0u16; MAX_PATH as usize];
            let init_dir_wide =
                resolve_initial_directory(initial_dir).map(|p| to_wide(&p.to_string_lossy()));

            let mut bi: BROWSEINFOW = std::mem::zeroed();
            bi.hwndOwner = null_mut();
            bi.pszDisplayName = display_name.as_mut_ptr();
            bi.lpszTitle = title.as_ptr();
            bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
            if let Some(ref wide) = init_dir_wide {
                bi.lpfn = Some(browse_folder_callback);
                bi.lParam = wide.as_ptr() as LPARAM;
            }

            let pidl = SHBrowseForFolderW(&mut bi);
            let result = if !pidl.is_null() {
                let mut path_buf = vec![0u16; 32_768];
                let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr()) != 0;
                CoTaskMemFree(pidl as *const _);
                if ok {
                    let len = path_buf
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(path_buf.len());
                    let selected = String::from_utf16_lossy(&path_buf[..len])
                        .trim()
                        .to_string();
                    if selected.is_empty() {
                        None
                    } else {
                        Some(selected)
                    }
                } else {
                    None
                }
            } else {
                None
            };

            if co_hr >= 0 {
                CoUninitialize();
            }
            result
        }
    }
}

pub fn validate_external_oauth_url(raw: &str) -> Result<String, String> {
    let parsed = url::Url::parse(raw.trim()).map_err(|_| "Invalid Spotify OAuth URL.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Only HTTPS Spotify OAuth URLs can be opened.".to_string());
    }
    if parsed.host_str() != Some("accounts.spotify.com") {
        return Err("Refusing to open non-Spotify URL.".to_string());
    }
    Ok(parsed.to_string())
}

#[cfg(windows)]
pub use imp::{
    acquire_single_instance, local_hour, open_external_url, pick_local_music_folder,
    pick_spotify_export_file, run_desktop_host, show_error_box, show_update_notification,
    start_gpui_tray, SingleInstanceGuard,
};

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

#[cfg(not(windows))]
pub struct GpuiTrayHandle;

#[cfg(not(windows))]
impl GpuiTrayHandle {
    pub fn shutdown(&mut self) {}
}

#[cfg(not(windows))]
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    Some(SingleInstanceGuard)
}

#[cfg(not(windows))]
pub fn local_hour() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ((secs / 3600) % 24) as u32
}

#[cfg(not(windows))]
pub fn start_gpui_tray(
    _minimize_to_tray: std::sync::Arc<std::sync::atomic::AtomicBool>,
    _media_tx: std::sync::mpsc::Sender<MediaCommand>,
) -> GpuiTrayHandle {
    GpuiTrayHandle
}

#[cfg(not(windows))]
pub fn open_external_url(url: &str) -> Result<(), String> {
    let _ = validate_external_oauth_url(url)?;
    Ok(())
}

#[cfg(not(windows))]
pub fn pick_spotify_export_file(_initial_path: Option<&str>) -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn pick_local_music_folder(_initial_dir: Option<&str>) -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn show_update_notification(_title: &str, _body: &str) {}

#[cfg(not(windows))]
pub fn show_error_box(msg: &str) {
    eprintln!("Pulse Play error: {msg}");
}

#[cfg(not(windows))]
pub fn run_desktop_host(_root_dir: &std::path::Path, _app_url: &str) -> i32 {
    0
}

#[cfg(test)]
mod tests {
    use super::validate_external_oauth_url;

    #[test]
    fn test_validate_external_oauth_url_allowlist() {
        assert!(validate_external_oauth_url("https://accounts.spotify.com/authorize?client_id=abc").is_ok());
        assert!(validate_external_oauth_url("http://accounts.spotify.com/authorize").is_err());
        assert!(validate_external_oauth_url("https://evil.example.com/authorize").is_err());
        assert!(validate_external_oauth_url("file:///C:/Windows/System32/cmd.exe").is_err());
    }
}
