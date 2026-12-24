//! Small safe wrappers around the Win32 calls LazyPhi needs.
//!
//! Every coordinate here is a *physical* pixel: the process is made
//! Per-Monitor-V2 DPI aware before any window exists, so with 125 % / 150 %
//! scaling the numbers the user picks are exactly what SendInput uses.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    SRCCOPY,
};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetSystemMetrics, GetWindowRect, SetCursorPos, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

/// Marker put in `dwExtraInfo` of every event LazyPhi injects so our own
/// hooks can tell our events apart from the user's real input.
pub const INJECT_MARKER: usize = 0x4C5A_5048; // 'LZPH'

pub fn enable_dpi_awareness() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub struct HighResTimer;

impl HighResTimer {
    /// Raises the system timer resolution to 1 ms for as long as it lives.
    pub fn new() -> Self {
        unsafe { timeBeginPeriod(1) };
        HighResTimer
    }
}

impl Drop for HighResTimer {
    fn drop(&mut self) {
        unsafe { timeEndPeriod(1) };
    }
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

pub fn set_cursor_pos(x: i32, y: i32) {
    unsafe { SetCursorPos(x, y) };
}

/// (left, top, width, height) of the whole virtual desktop, physical px.
pub fn virtual_screen() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

pub fn key_down_now(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

pub fn window_rect(hwnd: isize) -> RECT {
    let mut r: RECT = unsafe { zeroed() };
    unsafe { GetWindowRect(hwnd as _, &mut r) };
    r
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Rects of the taskbar and the tray overflow popup (used to drop the click
/// that stopped a recording from the tray icon).
pub fn tray_rects() -> Vec<RECT> {
    let mut out = Vec::new();
    for class in ["Shell_TrayWnd", "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland"] {
        let cls = wide(class);
        let h = unsafe { FindWindowW(cls.as_ptr(), std::ptr::null()) };
        if !h.is_null() {
            out.push(window_rect(h as isize));
        }
    }
    out
}

pub fn rect_contains(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Capture a physical-pixel rectangle of the screen as top-down BGRA.
pub fn capture_screen(left: i32, top: i32, width: i32, height: i32) -> Vec<u8> {
    let mut buf = vec![0u8; (width.max(0) * height.max(0) * 4) as usize];
    if width <= 0 || height <= 0 {
        return buf;
    }
    unsafe {
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(mem, bmp as _);
        BitBlt(mem, 0, 0, width, height, screen, left, top, SRCCOPY | CAPTUREBLT);
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        GetDIBits(mem, bmp, 0, height as u32, buf.as_mut_ptr() as _, &mut bmi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
    }
    buf
}

/// RGB of one physical screen pixel.
pub fn pixel_color(x: i32, y: i32) -> (u8, u8, u8) {
    let b = capture_screen(x, y, 1, 1);
    (b[2], b[1], b[0])
}

pub fn hex(c: (u8, u8, u8)) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

pub fn parse_hex(s: &str) -> (u8, u8, u8) {
    let s = s.trim_start_matches('#');
    if s.len() != 6 {
        return (0, 0, 0);
    }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    (p(0), p(2), p(4))
}

/// Tiny xorshift RNG (no extra dependency needed for jitter / random waits).
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Rng(seed | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform float in [0, 1).
    pub fn f64(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform integer in [-n, n].
    pub fn spread(&mut self, n: i64) -> i64 {
        if n <= 0 {
            return 0;
        }
        (self.next() % (2 * n as u64 + 1)) as i64 - n
    }
}

/// Display scale (1.0 = 100 %, 1.25 = 125 %) of the monitor under a point.
pub fn scale_at(x: i32, y: i32) -> f64 {
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96u32, 96u32);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        dx as f64 / 96.0
    }
}

/// Put text on the clipboard (CF_UNICODETEXT). Retries briefly if another
/// program has the clipboard open.
pub fn set_clipboard_text(text: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        if !opened {
            return false;
        }
        let mut ok = false;
        EmptyClipboard();
        let bytes = wide.len() * 2;
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !h.is_null() {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                GlobalUnlock(h);
                // on success the clipboard owns the memory
                ok = !SetClipboardData(CF_UNICODETEXT, h as _).is_null();
            }
            if !ok {
                GlobalFree(h);
            }
        }
        CloseClipboard();
        ok
    }
}

/// Visible and not minimized.
pub fn window_shown(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    hwnd != 0 && unsafe { IsWindowVisible(hwnd as _) != 0 && IsIconic(hwnd as _) == 0 }
}

/// Open a web link in the default browser. Only https links are accepted.
pub fn open_url(url: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c == '"') {
        return false;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, target) = (w("open"), w(url));
    let r = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    r as isize > 32
}

// ------------------------------------------------------- games & elevation

pub fn foreground() -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe { GetForegroundWindow() as isize }
}

fn pid_of(hwnd: isize) -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd as _, &mut pid) };
    pid
}

/// Does the focused window belong to LazyPhi?
pub fn we_have_focus() -> bool {
    let h = foreground();
    h != 0 && pid_of(h) == std::process::id()
}

/// Another program's focused window that covers a whole monitor (not the
/// desktop itself, and not just a maximized window).
fn foreground_fullscreen() -> bool {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowLongW, GWL_STYLE, WS_CAPTION};
    let h = foreground();
    if h == 0 || we_have_focus() {
        return false;
    }
    unsafe {
        let mut buf = [0u16; 64];
        let n = GetClassNameW(h as _, buf.as_mut_ptr(), 64);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        if class == "Progman" || class == "WorkerW" {
            return false;
        }
        if GetWindowLongW(h as _, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION {
            return false;
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(h as _, MONITOR_DEFAULTTONEAREST), &mut mi);
        let (r, m) = (window_rect(h), mi.rcMonitor);
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

fn cursor_hidden() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorInfo, CURSORINFO, CURSOR_SHOWING};
    unsafe {
        let mut ci: CURSORINFO = zeroed();
        ci.cbSize = size_of::<CURSORINFO>() as u32;
        GetCursorInfo(&mut ci) != 0 && ci.flags & CURSOR_SHOWING == 0
    }
}

/// The program hid the cursor *and* confined it: a 3D game is steering with
/// the mouse. (Hidden alone is not enough - editors hide it while you type.)
pub fn cursor_locked() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClipCursor;
    if !cursor_hidden() {
        return false;
    }
    let mut r: RECT = unsafe { zeroed() };
    unsafe { GetClipCursor(&mut r) };
    let (_, _, w, h) = virtual_screen();
    r.right - r.left < w || r.bottom - r.top < h
}

/// The mouse currently drives a camera rather than a cursor.
pub fn mouse_look() -> bool {
    cursor_locked() || (cursor_hidden() && foreground_fullscreen())
}

/// The user is inside a game: do not take the focus away (exclusive
/// full-screen games would minimize).
pub fn in_game() -> bool {
    !we_have_focus() && (foreground_fullscreen() || cursor_locked())
}

/// Some(true) = elevated, None = Windows does not let us look.
fn process_elevated(pid: u32) -> Option<bool> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut token = null_mut();
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut token);
        CloseHandle(p);
        if ok == 0 {
            return None;
        }
        let mut e: TOKEN_ELEVATION = zeroed();
        let mut len = 0;
        let ok = GetTokenInformation(token, TokenElevation, &mut e as *mut _ as _, size_of::<TOKEN_ELEVATION>() as u32, &mut len);
        CloseHandle(token);
        (ok != 0).then_some(e.TokenIsElevated != 0)
    }
}

pub fn is_elevated() -> bool {
    process_elevated(std::process::id()) == Some(true)
}

/// The focused program runs as administrator and we do not: Windows silently
/// drops all our input to it and hides its input from us.
pub fn foreground_blocks_us() -> bool {
    let h = foreground();
    h != 0 && !we_have_focus() && !is_elevated() && process_elevated(pid_of(h)) != Some(false)
}

/// Show a window at a position, on top, without ever taking the focus.
pub fn show_overlay(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW};
    unsafe { SetWindowPos(hwnd as _, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
}

pub fn hide_overlay(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe { ShowWindow(hwnd as _, SW_HIDE) };
}

// ----------------------------------------------------------------- restart

/// Start this exe again; the new process waits for this one to exit first.
/// `admin` shows the Windows permission prompt. False if it was declined.
pub fn relaunch(exe: &std::path::Path, admin: bool, open: Option<&str>) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let mut args = format!("--wait {}", std::process::id());
    if let Some(p) = open.filter(|p| !p.contains('"')) {
        args += &format!(" --open \"{p}\"");
    }
    let file: Vec<u16> = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (verb, args) = (wide(if admin { "runas" } else { "open" }), wide(&args));
    let r = unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), args.as_ptr(), std::ptr::null(), SW_SHOWNORMAL)
    };
    r as isize > 32
}

/// Wait until another process has exited (at most `ms`).
pub fn wait_for_exit(pid: u32, ms: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !p.is_null() {
            WaitForSingleObject(p, ms);
            CloseHandle(p);
        }
    }
}
