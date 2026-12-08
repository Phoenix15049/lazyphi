//! Global input hooks on one dedicated thread with a Win32 message loop.
//!
//! * Global hotkeys are detected two ways at once: a low-level keyboard hook
//!   (sees keys even if another program registered the same hotkey) and
//!   `RegisterHotKey` (still works while an elevated window has focus, where
//!   low-level hooks of a normal process are not called). A short de-dupe
//!   window makes sure one press fires once.
//! * Hotkeys are handled entirely in Rust, so they work whether the UI is
//!   focused, minimized, hidden in the tray, or busy.
//! * The mouse hook and Raw Input are only installed while recording.
//!
//! Hook callbacks only touch a few mutexes and a channel, so they return in
//! microseconds and add no noticeable input latency.

use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK,
    RIDEV_REMOVE, RID_INPUT, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::keys;
use crate::recorder::{RecordOptions, RecordSink};
use crate::win::{self, INJECT_MARKER};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Play,
    Pause,
    Record,
}

pub enum HookMsg {
    Hotkey(Action),
    Captured(String),
    /// Key tester report. `via`: "hook" (low-level keyboard hook) or
    /// "hotkey" (the RegisterHotKey fallback).
    KeyMonitor { combo: String, vk: u16, via: &'static str },
}

#[derive(Clone)]
struct Binding {
    action: Action,
    vk: u16,
    mods: u32,
}

#[derive(Default)]
struct Capture {
    down: Vec<u16>,
    held: HashSet<u16>,
}

struct Shared {
    tx: Sender<HookMsg>,
    bindings: Mutex<Vec<Binding>>,
    reg_ids: Mutex<HashMap<i32, Action>>,
    held_hotkeys: Mutex<HashSet<u16>>,
    swallow_up: Mutex<HashSet<u16>>,
    capture: Mutex<Option<Capture>>,
    monitor: AtomicBool,
    recorder: Mutex<Option<RecordSink>>,
    last_fire: Mutex<HashMap<Action, Instant>>,
    queue: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();
static TID: AtomicU32 = AtomicU32::new(0);
static KB_HOOK: AtomicUsize = AtomicUsize::new(0);
/// Re-install the keyboard hook this often. Windows silently removes a
/// low-level hook if it is ever slow to answer (e.g. the PC was under heavy
/// load); re-installing makes the hook self-healing and keeps it first in the
/// chain, so other programs' hooks cannot swallow our hotkeys.
const REHOOK_MS: u32 = 5_000;

const WM_CALL: u32 = WM_APP + 1;

thread_local! {
    static MOUSE_HOOK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static RAW_HWND: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn shared() -> &'static Shared {
    SHARED.get().expect("hooks not started")
}

// ---------------------------------------------------------------- public API

/// Start the hook thread. Messages (hotkeys, captured keys) arrive on `tx`.
pub fn start(tx: Sender<HookMsg>) {
    if SHARED.get().is_some() {
        return;
    }
    let _ = SHARED.set(Shared {
        tx,
        bindings: Mutex::new(Vec::new()),
        reg_ids: Mutex::new(HashMap::new()),
        held_hotkeys: Mutex::new(HashSet::new()),
        swallow_up: Mutex::new(HashSet::new()),
        capture: Mutex::new(None),
        monitor: AtomicBool::new(false),
        recorder: Mutex::new(None),
        last_fire: Mutex::new(HashMap::new()),
        queue: Mutex::new(Vec::new()),
    });
    let (ready_tx, ready_rx) = channel();
    std::thread::Builder::new()
        .name("lazyphi-hooks".into())
        .spawn(move || thread_main(ready_tx))
        .expect("spawn hook thread");
    let _ = ready_rx.recv_timeout(Duration::from_secs(5));
}

/// Run a closure on the hook thread and wait for its result.
fn on_hook_thread<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    let (tx, rx) = channel();
    shared().queue.lock().unwrap().push(Box::new(move || {
        let _ = tx.send(f());
    }));
    unsafe { PostThreadMessageW(TID.load(Ordering::SeqCst), WM_CALL, 0, 0) };
    rx.recv_timeout(Duration::from_secs(3)).ok()
}

pub struct HotkeyStatus {
    pub action: Action,
    pub ok: bool,
    pub error: String,
}

/// Replace all hotkeys. A plain key (no modifiers) also fires while
/// Ctrl/Shift/Alt are held, which matters in games (e.g. sprinting).
pub fn set_hotkeys(list: &[(Action, String)]) -> Vec<HotkeyStatus> {
    let mut bindings = Vec::new();
    let mut status = Vec::new();
    for (action, combo) in list {
        match keys::parse_combo(combo) {
            Ok(specs) if !specs.is_empty() => {
                let main = specs.last().unwrap().vk;
                let mut mods = 0u32;
                for s in &specs[..specs.len() - 1] {
                    mods |= match keys::normalize_vk(s.vk) {
                        0x11 => MOD_CONTROL,
                        0x12 => MOD_ALT,
                        0x10 => MOD_SHIFT,
                        0x5B => MOD_WIN,
                        _ => 0,
                    };
                }
                bindings.push(Binding { action: *action, vk: main, mods });
                status.push(HotkeyStatus { action: *action, ok: true, error: String::new() });
            }
            Ok(_) => status.push(HotkeyStatus { action: *action, ok: false, error: "empty".into() }),
            Err(e) => status.push(HotkeyStatus { action: *action, ok: false, error: e }),
        }
    }
    *shared().bindings.lock().unwrap() = bindings.clone();
    // RegisterHotKey fallback (best effort - the keyboard hook is primary).
    on_hook_thread(move || {
        let mut ids = shared().reg_ids.lock().unwrap();
        for id in ids.keys() {
            unsafe { UnregisterHotKey(null_mut(), *id) };
        }
        ids.clear();
        let mut next = 0x100;
        for b in &bindings {
            let variants: Vec<u32> = if b.mods == 0 { (0..16).collect() } else { vec![b.mods] };
            for m in variants {
                let ok = unsafe {
                    RegisterHotKey(null_mut(), next, (m | MOD_NOREPEAT) as HOT_KEY_MODIFIERS, b.vk as u32)
                };
                if ok != 0 {
                    ids.insert(next, b.action);
                }
                next += 1;
            }
        }
    });
    status
}

/// The next key/combo the user presses is sent as `HookMsg::Captured` (and
/// swallowed, so e.g. F6 does not trigger playback while you assign it).
pub fn start_capture() {
    *shared().capture.lock().unwrap() = Some(Capture::default());
}

pub fn cancel_capture() {
    *shared().capture.lock().unwrap() = None;
}

/// While on, every key press is reported as `HookMsg::KeyMonitor` (hotkey
/// tester in Settings - shows what LazyPhi actually receives). Hotkeys are
/// reported instead of triggered, so F6 can be tested without starting
/// playback.
pub fn set_monitor(on: bool) {
    shared().monitor.store(on, Ordering::SeqCst);
    if on {
        rehook();
    }
}

/// Re-install the keyboard hook now (e.g. the key tester saw a key in our
/// window that the hook missed).
pub fn rehook() {
    on_hook_thread(install_kb_hook);
}

/// Install a fresh keyboard hook, then remove the old one (no gap).
fn install_kb_hook() {
    unsafe {
        let hmod = GetModuleHandleW(null());
        let new = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), hmod, 0);
        if new.is_null() {
            return; // keep the old one
        }
        let old = KB_HOOK.swap(new as usize, Ordering::SeqCst);
        if old != 0 {
            UnhookWindowsHookEx(old as _);
        }
    }
}

pub fn start_recording(opts: RecordOptions) {
    let raw = opts.raw;
    *shared().recorder.lock().unwrap() = Some(RecordSink::new(opts, win::cursor_pos()));
    on_hook_thread(move || mouse_capture(true, raw));
}

/// Stop recording and return (events, start position).
pub fn stop_recording() -> Option<(Vec<serde_json::Value>, (i32, i32))> {
    on_hook_thread(|| mouse_capture(false, false));
    let mut sink = shared().recorder.lock().unwrap().take()?;
    sink.finish();
    Some((sink.events, sink.start_pos))
}

pub fn recording_stats() -> Option<(f64, usize)> {
    shared().recorder.lock().unwrap().as_ref().map(|s| (s.elapsed(), s.events.len()))
}

pub fn is_recording() -> bool {
    shared().recorder.lock().unwrap().is_some()
}

// ------------------------------------------------------------------ thread

fn thread_main(ready: Sender<()>) {
    unsafe {
        TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mut msg: MSG = zeroed();
        // make sure the thread has a message queue before anyone posts to it
        PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
        let hmod = GetModuleHandleW(null());
        install_kb_hook();
        SetTimer(null_mut(), 0, REHOOK_MS, None);
        create_raw_window(hmod);
        let _ = ready.send(());
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd.is_null() {
                if msg.message == WM_CALL {
                    let jobs: Vec<_> = std::mem::take(&mut *shared().queue.lock().unwrap());
                    for job in jobs {
                        job();
                    }
                    continue;
                }
                if msg.message == WM_TIMER {
                    install_kb_hook();
                    continue;
                }
                if msg.message == WM_HOTKEY {
                    let s = shared();
                    let action = s.reg_ids.lock().unwrap().get(&(msg.wParam as i32)).copied();
                    if let Some(a) = action {
                        if s.monitor.load(Ordering::Relaxed) {
                            let vk = ((msg.lParam as usize >> 16) & 0xFFFF) as u16;
                            let _ = s.tx.send(HookMsg::KeyMonitor { combo: keys::combo_from_vks(&[vk]), vk, via: "hotkey" });
                        } else {
                            fire(a);
                        }
                    }
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn create_raw_window(hmod: windows_sys::Win32::Foundation::HMODULE) {
    let class = wide("LazyPhiRawInput");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(raw_wnd_proc),
        hInstance: hmod,
        lpszClassName: class.as_ptr(),
        ..zeroed()
    };
    RegisterClassExW(&wc);
    let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), hmod, null());
    RAW_HWND.with(|h| h.set(hwnd as usize));
}

fn mouse_capture(on: bool, raw: bool) {
    unsafe {
        let hmod = GetModuleHandleW(null());
        MOUSE_HOOK.with(|h| {
            if on && h.get() == 0 {
                h.set(SetWindowsHookExW(WH_MOUSE_LL, Some(ms_proc), hmod, 0) as usize);
            } else if !on && h.get() != 0 {
                UnhookWindowsHookEx(h.get() as _);
                h.set(0);
            }
        });
        let hwnd = RAW_HWND.with(|h| h.get());
        let dev = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x02,
            dwFlags: if on && raw { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: if on && raw { hwnd as HWND } else { null_mut() },
        };
        RegisterRawInputDevices(&dev, 1, size_of::<RAWINPUTDEVICE>() as u32);
    }
}

fn fire(action: Action) {
    let s = shared();
    {
        let mut last = s.last_fire.lock().unwrap();
        let now = Instant::now();
        if let Some(t) = last.get(&action) {
            if now.duration_since(*t) < Duration::from_millis(150) {
                return; // same press seen by both the hook and RegisterHotKey
            }
        }
        last.insert(action, now);
    }
    let _ = s.tx.send(HookMsg::Hotkey(action));
}

fn mods_match(required: u32) -> bool {
    if required == 0 {
        return true;
    }
    let groups = [
        (MOD_CONTROL, [0x11, 0xA2, 0xA3]),
        (MOD_ALT, [0x12, 0xA4, 0xA5]),
        (MOD_SHIFT, [0x10, 0xA0, 0xA1]),
        (MOD_WIN, [0x5B, 0x5C, 0x5C]),
    ];
    groups.iter().all(|(bit, vks)| {
        let held = vks.iter().any(|v| win::key_down_now(*v));
        held == (required & bit != 0)
    })
}

// --------------------------------------------------------------- callbacks

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let at = Instant::now();
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != INJECT_MARKER && handle_key(at, k, wparam as u32) {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// Returns true to swallow the key.
fn handle_key(at: Instant, k: &KBDLLHOOKSTRUCT, msg: u32) -> bool {
    let s = shared();
    let vk = k.vkCode as u16;
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;

    // 1. capturing a combo for a setting / step
    {
        let mut cap = s.capture.lock().unwrap();
        if let Some(c) = cap.as_mut() {
            let nvk = keys::normalize_vk(vk);
            let mut done = None;
            if down {
                if c.held.insert(nvk) && !c.down.contains(&nvk) {
                    c.down.push(nvk);
                }
                if !keys::is_modifier(nvk) {
                    done = Some(keys::combo_from_vks(&c.down));
                }
            } else {
                c.held.remove(&nvk);
                if c.held.is_empty() && !c.down.is_empty() {
                    done = Some(keys::combo_from_vks(&c.down));
                }
            }
            if let Some(combo) = done {
                // swallow the releases of keys that are still down
                let mut sw = s.swallow_up.lock().unwrap();
                for v in &c.held {
                    sw.insert(*v);
                    for raw in [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5C] {
                        if keys::normalize_vk(raw) == *v {
                            sw.insert(raw);
                        }
                    }
                }
                sw.insert(vk);
                *cap = None;
                let _ = s.tx.send(HookMsg::Captured(combo));
            }
            return true;
        }
    }

    // 2. release of a key we swallowed earlier
    if !down {
        s.held_hotkeys.lock().unwrap().remove(&vk);
        if s.swallow_up.lock().unwrap().remove(&vk) {
            return true;
        }
    }

    // 3. hotkey tester
    if down && s.monitor.load(Ordering::Relaxed) {
        let mut held: Vec<u16> = [0x11u16, 0x12, 0x10, 0x5B]
            .into_iter()
            .filter(|m| win::key_down_now(*m as i32) && *m != keys::normalize_vk(vk))
            .collect();
        held.push(keys::normalize_vk(vk));
        let _ = s.tx.send(HookMsg::KeyMonitor { combo: keys::combo_from_vks(&held), vk, via: "hook" });
    }

    // 4. global hotkeys (only reported, not triggered, while testing keys)
    if down && !s.monitor.load(Ordering::Relaxed) {
        let hit = s.bindings.lock().unwrap().iter().find(|b| b.vk == vk && mods_match(b.mods)).map(|b| b.action);
        if let Some(action) = hit {
            if s.held_hotkeys.lock().unwrap().insert(vk) {
                fire(action); // first press, not auto-repeat
            }
            s.swallow_up.lock().unwrap().insert(vk);
            return true;
        }
    }

    // 5. recording
    if let Some(sink) = s.recorder.lock().unwrap().as_mut() {
        sink.on_key(at, vk, k.scanCode as u16, k.flags & LLKHF_EXTENDED != 0, down);
    }
    false
}

unsafe extern "system" fn ms_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let at = Instant::now();
        let m = &*(lparam as *const MSLLHOOKSTRUCT);
        if m.dwExtraInfo != INJECT_MARKER {
            if let Some(sink) = shared().recorder.lock().unwrap().as_mut() {
                let (x, y) = (m.pt.x, m.pt.y);
                match wparam as u32 {
                    WM_MOUSEMOVE => sink.on_move(at, x, y),
                    WM_LBUTTONDOWN => sink.on_button(at, "left", true, x, y),
                    WM_LBUTTONUP => sink.on_button(at, "left", false, x, y),
                    WM_RBUTTONDOWN => sink.on_button(at, "right", true, x, y),
                    WM_RBUTTONUP => sink.on_button(at, "right", false, x, y),
                    WM_MBUTTONDOWN => sink.on_button(at, "middle", true, x, y),
                    WM_MBUTTONUP => sink.on_button(at, "middle", false, x, y),
                    WM_XBUTTONDOWN | WM_XBUTTONUP => {
                        let b = if (m.mouseData >> 16) & 0xFFFF == 1 { "x1" } else { "x2" };
                        sink.on_button(at, b, wparam as u32 == WM_XBUTTONDOWN, x, y)
                    }
                    WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                        let delta = ((m.mouseData >> 16) & 0xFFFF) as u16 as i16 as i32;
                        sink.on_wheel(at, delta, wparam as u32 == WM_MOUSEHWHEEL, x, y)
                    }
                    _ => {}
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn raw_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        let at = Instant::now();
        let mut raw: RAWINPUT = zeroed();
        let mut size = size_of::<RAWINPUT>() as u32;
        let n = GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            &mut raw as *mut _ as _,
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if n != u32::MAX && n > 0 && raw.header.dwType == RIM_TYPEMOUSE {
            let m = raw.data.mouse;
            let absolute = m.usFlags & 0x01 != 0;
            if !absolute && m.ulExtraInformation as usize != INJECT_MARKER && (m.lLastX != 0 || m.lLastY != 0) {
                if let Some(sink) = shared().recorder.lock().unwrap().as_mut() {
                    sink.on_raw(at, m.lLastX, m.lLastY);
                }
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
