//! LazyPhi - app glue: global state, hotkey dispatch, tray, windows, commands.
//!
//! Everything that must work while the UI is hidden (hotkeys, tray menu,
//! play/stop/record, the floating indicator) is driven from Rust, never from
//! the WebView, so it keeps working when the window is minimized or in the
//! tray.

pub mod engine;
pub mod hooks;
pub mod input;
pub mod keys;
pub mod picker;
pub mod recorder;
pub mod settings;
pub mod timing;
pub mod updater;
pub mod win;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, DeviceEventFilter, Emitter, Manager, WebviewWindow, WindowEvent};

use engine::{Engine, EngineEvent, Playback};
use hooks::{Action, HookMsg};
use settings::Settings;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    Ui,
    Hotkey,
    Tray,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RecState {
    Idle,
    Countdown,
    Recording,
}

struct TrayItems {
    play: MenuItem<tauri::Wry>,
    pause: MenuItem<tauri::Wry>,
    record: MenuItem<tauri::Wry>,
}

struct Core {
    app: AppHandle,
    engine: Engine,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    current: Mutex<(Vec<Value>, Playback)>,
    rec: Mutex<RecState>,
    rec_gen: AtomicU64,
    rec_look: AtomicBool,
    hidden_by_us: AtomicBool,
    play_state: Mutex<(&'static str, i64, u64, u64)>, // state, step, it, total
    /// Step/iteration changed since the UI ticker last pushed it. The engine
    /// thread only sets this flag - it never waits on the UI or a window.
    ui_dirty: AtomicBool,
    main_hwnd: AtomicIsize,
    indicator_hwnd: AtomicIsize,
    /// The program in front runs as administrator and we do not.
    blocked: AtomicBool,
    /// Bumped whenever the pill shows something new (see `notice`).
    indicator_gen: AtomicU64,
    /// The update found by the last check.
    update: Mutex<Option<updater::Release>>,
    /// Macro to open at start (kept across a restart).
    initial_file: Mutex<Option<String>>,
    indicator_shown: AtomicBool,
    capture_waiter: Mutex<Option<Sender<String>>>,
    tray: Mutex<Option<TrayItems>>,
    _tray_icon: Mutex<Option<TrayIcon>>,
}

static CORE: OnceLock<Arc<Core>> = OnceLock::new();

fn core() -> &'static Arc<Core> {
    CORE.get().expect("core not initialised")
}

// ===================================================================== core

impl Core {
    fn main_window(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window("main")
    }

    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    fn toast(&self, kind: &str, text: &str) {
        let _ = self.app.emit_to("main", "toast", json!({ "kind": kind, "text": text }));
    }

    // ------------------------------------------------------------- window
    fn show_main(&self) {
        self.set_webview_low_memory(false);
        if let Some(w) = self.main_window() {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        self.hidden_by_us.store(false, Ordering::SeqCst);
    }

    /// Bring the window back after playing / recording, unless the user is in a
    /// game: taking the focus would minimize it. Returns whether it was shown.
    fn restore_main(&self) -> bool {
        if win::in_game() {
            self.hidden_by_us.store(false, Ordering::SeqCst);
            return false;
        }
        self.show_main();
        true
    }

    /// Minimize according to the user's preference (tray or taskbar).
    fn hide_main(&self) {
        if let Some(w) = self.main_window() {
            if self.settings().minimize_to_tray {
                let _ = w.hide();
            } else {
                let _ = w.minimize();
            }
        }
        self.set_webview_low_memory(true);
    }

    /// Direct Win32 check - cheap and safe to call from any thread (Tauri's
    /// getters would wait for the UI thread).
    fn main_visible(&self) -> bool {
        win::window_shown(self.main_hwnd.load(Ordering::Relaxed))
    }

    /// While hidden (tray / playing), ask WebView2 to give memory back; normal
    /// again when shown.
    fn set_webview_low_memory(&self, low: bool) {
        let Some(w) = self.main_window() else { return };
        let _ = w.with_webview(move |pw| unsafe {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
            };
            use windows_core::Interface;
            if let Ok(cw) = pw.controller().CoreWebView2() {
                if let Ok(cw19) = cw.cast::<ICoreWebView2_19>() {
                    let _ = cw19.SetMemoryUsageTargetLevel(if low {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    });
                }
            }
        });
    }

    fn hide_for_run(&self) {
        if self.main_visible() {
            self.hidden_by_us.store(true, Ordering::SeqCst);
            self.hide_main();
        }
    }

    fn our_hwnds(&self) -> Vec<isize> {
        ["main", "indicator"]
            .iter()
            .filter_map(|l| self.app.get_webview_window(l))
            .filter_map(|w| w.hwnd().ok().map(|h| h.0 as isize))
            .collect()
    }

    // ---------------------------------------------------------- indicator
    fn indicator(&self, kind: &str, title: &str, detail: &str) {
        let s = self.settings();
        if !s.show_indicator {
            return;
        }
        let Some(w) = self.app.get_webview_window("indicator") else { return };
        self.indicator_gen.fetch_add(1, Ordering::SeqCst);
        let hint = match kind {
            "rec" | "countdown" => format!("{} stop", s.hotkey_record.to_uppercase()),
            "play" | "pause" => format!("{} stop  ·  {} pause", s.hotkey_play.to_uppercase(), s.hotkey_pause.to_uppercase()),
            _ => String::new(),
        };
        let _ = self.app.emit_to(
            "indicator",
            "indicator",
            json!({ "kind": kind, "title": title, "detail": detail, "hint": hint }),
        );
        if !self.indicator_shown.swap(true, Ordering::SeqCst) {
            // Shown and hidden with plain Win32 calls only: Tauri's show()
            // activates the window, so the keys of a macro would go to the
            // pill instead of the game.
            if let Ok(Some(m)) = w.primary_monitor() {
                let scale = m.scale_factor();
                let (ww, wh) = ((520.0 * scale) as i32, (64.0 * scale) as i32);
                let x = m.position().x + (m.size().width as i32 - ww) / 2;
                let y = m.position().y + (10.0 * scale) as i32;
                win::show_overlay(self.indicator_hwnd.load(Ordering::Relaxed), x, y, ww, wh);
            }
        }
    }

    fn hide_indicator(&self) {
        if self.indicator_shown.swap(false, Ordering::SeqCst) {
            win::hide_overlay(self.indicator_hwnd.load(Ordering::Relaxed));
        }
    }

    /// Show a message in the pill for a moment (the window is hidden).
    fn notice(&self, kind: &str, title: &str, detail: &str) {
        self.indicator(kind, title, detail);
        let gen = self.indicator_gen.load(Ordering::SeqCst);
        let me = core().clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2500));
            if me.indicator_gen.load(Ordering::SeqCst) == gen {
                me.hide_indicator();
            }
        });
    }

    /// Windows ignores our input while an administrator program is in front.
    /// Checked twice a second while playing or recording.
    fn check_blocked(&self) {
        if win::foreground_blocks_us() && !self.blocked.swap(true, Ordering::SeqCst) {
            self.ui_dirty.store(true, Ordering::Release);
        }
    }

    /// After playing / recording: tell the window if input was blocked.
    fn report_blocked(&self) {
        if self.blocked.swap(false, Ordering::SeqCst) {
            let _ = self.app.emit_to("main", "needs-admin", ());
        }
    }

    // --------------------------------------------------------------- tray
    fn update_tray(&self) {
        let s = self.settings();
        let running = self.engine.is_running();
        let paused = self.engine.is_paused();
        let rec = *self.rec.lock().unwrap();
        if let Some(t) = self.tray.lock().unwrap().as_ref() {
            let _ = t.play.set_text(format!("{}\t{}", if running { "Stop" } else { "Play" }, s.hotkey_play.to_uppercase()));
            let _ = t.pause.set_text(format!("{}\t{}", if paused { "Resume" } else { "Pause" }, s.hotkey_pause.to_uppercase()));
            let _ = t.pause.set_enabled(running);
            let _ = t.record.set_text(format!(
                "{}\t{}",
                if rec == RecState::Idle { "Record" } else { "Stop recording" },
                s.hotkey_record.to_uppercase()
            ));
        }
        if let Some(tray) = self._tray_icon.lock().unwrap().as_ref() {
            let tip = if running {
                if paused { "LazyPhi - paused" } else { "LazyPhi - playing" }
            } else if rec != RecState::Idle {
                "LazyPhi - recording"
            } else {
                "LazyPhi"
            };
            let _ = tray.set_tooltip(Some(tip));
        }
    }

    // ----------------------------------------------------------- playback
    fn play(&self, actions: Vec<Value>, rows: Vec<i64>, pb: Playback, hide: bool) -> Result<(), String> {
        if *self.rec.lock().unwrap() != RecState::Idle {
            return Err("Stop recording first.".into());
        }
        let s = self.settings();
        self.engine.set_failsafe(s.failsafe);
        self.engine.set_game_input(s.game_input);
        self.blocked.store(false, Ordering::SeqCst);
        // Started from our own window: give the program behind it time to get
        // the focus back, or the first keys are lost.
        let lead = if win::we_have_focus() { (s.play_delay_s as f64).max(0.2) } else { 0.0 };
        self.engine.play(actions, rows, pb, lead)?;
        if hide && s.hide_on_play {
            self.hide_for_run();
        }
        Ok(())
    }

    fn toggle_play(&self, source: Source) {
        if *self.rec.lock().unwrap() != RecState::Idle {
            return;
        }
        if self.engine.is_running() {
            self.engine.stop();
            return;
        }
        if source == Source::Hotkey && self.settings().hotkey_play.contains('+') {
            // e.g. Ctrl+Alt+P: the macro must not run with Ctrl+Alt held
            for _ in 0..60 {
                if ![0x10, 0x11, 0x12, 0x5B, 0x5C].iter().any(|v| win::key_down_now(*v)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let (actions, pb) = self.current.lock().unwrap().clone();
        let rows = (0..actions.len() as i64).collect();
        if let Err(e) = self.play(actions, rows, pb, true) {
            self.toast("error", &e);
            if source != Source::Ui && !self.main_visible() {
                // tell the user even though the window is hidden
                self.notice("error", "Can't play", &e);
            }
        }
    }

    fn on_engine(&self, ev: EngineEvent) {
        match ev {
            EngineEvent::State(s) => {
                self.play_state.lock().unwrap().0 = s;
                let _ = self.app.emit_to("main", "engine-state", s);
                self.update_tray();
                self.refresh_play_indicator();
            }
            // Hot path (every step of the macro): just record it; the UI
            // ticker pushes the latest value to the window and the pill.
            EngineEvent::Step(i) => {
                self.play_state.lock().unwrap().1 = i;
                self.ui_dirty.store(true, Ordering::Release);
            }
            EngineEvent::Iteration(it, total) => {
                {
                    let mut p = self.play_state.lock().unwrap();
                    p.2 = it;
                    p.3 = total;
                }
                self.ui_dirty.store(true, Ordering::Release);
            }
            EngineEvent::Finished(reason) => {
                self.ui_dirty.store(false, Ordering::Release);
                self.hide_indicator();
                let _ = self.app.emit_to("main", "engine-finished", &reason);
                if self.hidden_by_us.swap(false, Ordering::SeqCst) && self.settings().restore_after_play {
                    self.restore_main();
                }
                self.report_blocked();
                self.update_tray();
            }
        }
    }

    /// Runs on its own thread: pushes step/iteration changes to the UI at most
    /// ~20 times a second, only while something changed.
    fn ui_tick(&self) {
        if !self.ui_dirty.swap(false, Ordering::AcqRel) || !self.engine.is_running() {
            return;
        }
        let (_, step, it, total) = *self.play_state.lock().unwrap();
        if self.main_visible() {
            let _ = self.app.emit_to("main", "engine-step", step);
            let _ = self.app.emit_to("main", "engine-iter", json!({ "it": it, "total": total }));
        }
        self.refresh_play_indicator();
    }

    fn refresh_play_indicator(&self) {
        if !self.engine.is_running() {
            return;
        }
        let (state, step, it, total) = *self.play_state.lock().unwrap();
        let run = if total > 0 { format!("Run {it} of {total}") } else { format!("Run {it}") };
        let detail = if step >= 0 { format!("Step {}  ·  {run}", step + 1) } else { run };
        if self.blocked.load(Ordering::SeqCst) {
            self.indicator("error", "This app runs as administrator", "Restart LazyPhi as admin");
        } else if state == "paused" {
            self.indicator("pause", "Paused", &detail);
        } else {
            self.indicator("play", "Playing", &detail);
        }
    }

    // ---------------------------------------------------------- recording
    fn toggle_record(&self, source: Source) {
        if self.engine.is_running() {
            return;
        }
        let state = *self.rec.lock().unwrap();
        match state {
            RecState::Idle => self.begin_countdown(),
            RecState::Countdown => {
                self.rec_gen.fetch_add(1, Ordering::SeqCst);
                *self.rec.lock().unwrap() = RecState::Idle;
                self.hide_indicator();
                self.emit_rec_state();
                self.restore_main();
            }
            RecState::Recording => self.stop_recording(source),
        }
        self.update_tray();
    }

    fn begin_countdown(&self) {
        *self.rec.lock().unwrap() = RecState::Countdown;
        let gen = self.rec_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if self.settings().hide_on_record {
            self.hide_for_run();
        }
        self.emit_rec_state();
        let me = core().clone();
        std::thread::spawn(move || {
            let n = me.settings().countdown_s;
            for i in (1..=n).rev() {
                if me.rec_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                me.indicator("countdown", &format!("Recording in {i}…"), "Get ready");
                let _ = me.app.emit_to("main", "rec-state", json!({ "state": "countdown", "seconds": i, "count": 0 }));
                std::thread::sleep(Duration::from_secs(1));
            }
            if me.rec_gen.load(Ordering::SeqCst) != gen {
                return;
            }
            let s = me.settings();
            hooks::start_recording(recorder::RecordOptions {
                moves: s.rec_moves,
                raw: s.rec_raw,
                clicks: s.rec_clicks,
                wheel: s.rec_wheel,
                keys: s.rec_keys,
                precision: s.rec_precision,
            });
            *me.rec.lock().unwrap() = RecState::Recording;
            me.blocked.store(false, Ordering::SeqCst);
            me.update_tray();
            // how often the mouse was steering a camera (for "auto" mode)
            let (mut ticks, mut look) = (0u32, 0u32);
            while me.rec_gen.load(Ordering::SeqCst) == gen {
                let Some((t, n)) = hooks::recording_stats() else { break };
                let time = format!("{:02}:{:05.2}", (t / 60.0) as u32, t % 60.0);
                ticks += 1;
                look += win::mouse_look() as u32;
                me.rec_look.store(look * 2 > ticks, Ordering::SeqCst);
                if ticks % 5 == 0 {
                    me.check_blocked();
                }
                if me.blocked.load(Ordering::SeqCst) {
                    me.indicator("error", "This app runs as administrator", "Restart LazyPhi as admin");
                } else {
                    me.indicator("rec", &format!("REC  {time}"), &format!("{n} events"));
                }
                let _ = me.app.emit_to("main", "rec-state", json!({ "state": "recording", "seconds": t, "count": n }));
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }

    fn stop_recording(&self, source: Source) {
        self.rec_gen.fetch_add(1, Ordering::SeqCst);
        let result = hooks::stop_recording();
        *self.rec.lock().unwrap() = RecState::Idle;
        self.hide_indicator();
        let mut count = 0;
        if let Some((mut events, start)) = result {
            // drop the click that stopped the recording (our window / tray)
            if source != Source::Hotkey {
                let mut rects = win::tray_rects();
                if self.main_visible() {
                    if let Some(h) = self.our_hwnds().first() {
                        rects.push(win::window_rect(*h));
                    }
                }
                recorder::trim_trailing_click(&mut events, |x, y| rects.iter().any(|r| win::rect_contains(r, x, y)));
            }
            let st = self.settings();
            let mode = match st.rec_default_mode.as_str() {
                "auto" if self.rec_look.load(Ordering::SeqCst) => "relative",
                "auto" => "absolute",
                m => m,
            };
            count = events.len();
            let smooth = st.rec_precision == recorder::Precision::Smooth;
            let _ = self.app.emit_to("main", 
                "rec-done",
                json!({ "events": events, "start": [start.0, start.1], "mode": mode, "smooth": smooth }),
            );
        }
        self.emit_rec_state();
        self.hidden_by_us.store(false, Ordering::SeqCst);
        if !self.restore_main() {
            self.notice("ok", "Recording saved", &format!("{count} events"));
        }
        self.report_blocked();
    }

    fn emit_rec_state(&self) {
        let s = match *self.rec.lock().unwrap() {
            RecState::Idle => "idle",
            RecState::Countdown => "countdown",
            RecState::Recording => "recording",
        };
        let _ = self.app.emit_to("main", "rec-state", json!({ "state": s, "seconds": 0, "count": 0 }));
    }

    // ------------------------------------------------------------ hotkeys
    fn apply_hotkeys(&self) -> Vec<Value> {
        let s = self.settings();
        let list = [
            (Action::Play, s.hotkey_play.clone()),
            (Action::Pause, s.hotkey_pause.clone()),
            (Action::Record, s.hotkey_record.clone()),
        ];
        hooks::set_hotkeys(&list)
            .into_iter()
            .zip(list.iter())
            .map(|(st, (_, combo))| json!({ "action": st.action, "combo": combo, "ok": st.ok, "error": st.error }))
            .collect()
    }

    fn dispatch(&self, msg: HookMsg) {
        match msg {
            HookMsg::Hotkey(a) => {
                let _ = self.app.emit_to("main", "hotkey", a);
                match a {
                    Action::Play => self.toggle_play(Source::Hotkey),
                    Action::Pause => self.engine.toggle_pause(),
                    Action::Record => self.toggle_record(Source::Hotkey),
                }
            }
            HookMsg::CaptureProgress(combo) => {
                let _ = self.app.emit_to("main", "capture-progress", combo);
            }
            HookMsg::Captured(combo) => {
                if let Some(tx) = self.capture_waiter.lock().unwrap().take() {
                    let _ = tx.send(combo);
                }
            }
            HookMsg::KeyMonitor { combo, vk, via } => {
                let _ = self.app.emit_to("main", "key-monitor", json!({ "combo": combo, "vk": vk, "via": via }));
            }
        }
    }
}

// ================================================================= commands

#[derive(Serialize)]
struct Status {
    state: &'static str,
    recording: &'static str,
}

#[tauri::command]
fn app_ready() {
    let c = core();
    if let Some(w) = c.main_window() {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn get_settings() -> Settings {
    core().settings()
}

#[tauri::command]
fn set_settings(settings: Settings) -> Vec<Value> {
    let c = core();
    settings.save(&c.settings_path);
    if let Some(w) = c.main_window() {
        let _ = w.set_always_on_top(settings.always_on_top);
    }
    c.engine.set_failsafe(settings.failsafe);
    c.engine.set_game_input(settings.game_input);
    *c.settings.lock().unwrap() = settings;
    let st = c.apply_hotkeys();
    c.update_tray();
    st
}

#[tauri::command]
fn hotkey_status() -> Vec<Value> {
    core().apply_hotkeys()
}

#[tauri::command]
fn sync_macro(actions: Vec<Value>, playback: Playback) {
    *core().current.lock().unwrap() = (actions, playback);
}

#[tauri::command]
fn play(actions: Vec<Value>, rows: Vec<i64>, playback: Playback, hide: bool) -> Result<(), String> {
    core().play(actions, rows, playback, hide)
}

#[tauri::command]
fn stop() {
    core().engine.stop();
}

#[tauri::command]
fn toggle_pause() {
    core().engine.toggle_pause();
}

#[tauri::command]
fn toggle_record() {
    let c = core();
    c.toggle_record(Source::Ui);
}

#[tauri::command]
fn status() -> Status {
    let c = core();
    let state = if !c.engine.is_running() {
        "idle"
    } else if c.engine.is_paused() {
        "paused"
    } else {
        "running"
    };
    let recording = match *c.rec.lock().unwrap() {
        RecState::Idle => "idle",
        RecState::Countdown => "countdown",
        RecState::Recording => "recording",
    };
    Status { state, recording }
}

#[tauri::command]
async fn pick(mode: String, hint: String) -> Option<Value> {
    let c = core().clone();
    if c.engine.is_running() || *c.rec.lock().unwrap() != RecState::Idle {
        return None;
    }
    let hwnds = c.our_hwnds();
    let mode = match mode.as_str() {
        "points" => picker::Mode::Points,
        "region" => picker::Mode::Region,
        _ => picker::Mode::Point,
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        picker::set_capture_excluded(&hwnds, true);
        std::thread::sleep(Duration::from_millis(70)); // let DWM apply it
        let r = picker::pick(mode, &hint);
        picker::set_capture_excluded(&hwnds, false);
        r
    })
    .await
    .ok()
    .flatten();
    if let Some(w) = c.main_window() {
        let _ = w.set_focus();
    }
    result.map(|r| serde_json::to_value(r).unwrap_or(Value::Null))
}

/// Eyedropper: pick a pixel on screen and copy its colour to the clipboard.
#[tauri::command]
async fn pick_color() -> Option<Value> {
    let r = pick("point".into(), "Pick a colour - it will be copied to the clipboard".into()).await?;
    let color = r.get("color").and_then(|c| c.as_str())?.to_uppercase();
    let copied = win::set_clipboard_text(&color);
    Some(json!({ "x": r["x"], "y": r["y"], "color": color, "copied": copied }))
}

#[tauri::command]
async fn capture_key() -> Option<String> {
    let (tx, rx) = channel();
    *core().capture_waiter.lock().unwrap() = Some(tx);
    hooks::start_capture();
    let r = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(Duration::from_secs(30)).ok()).await.ok().flatten();
    hooks::cancel_capture();
    r
}

#[tauri::command]
fn cancel_capture() {
    hooks::cancel_capture();
    core().capture_waiter.lock().unwrap().take();
}

#[tauri::command]
fn set_key_monitor(on: bool) {
    hooks::set_monitor(on);
}

#[tauri::command]
fn open_url(url: String) -> bool {
    win::open_url(&url)
}

#[tauri::command]
fn rehook() {
    hooks::rehook();
}

#[tauri::command]
fn app_info() -> Value {
    json!({
        "version": core().app.package_info().version.to_string(),
        "admin": win::is_elevated(),
        "file": core().initial_file.lock().unwrap().take(),
    })
}

fn exit_for_restart() {
    let c = core();
    c.engine.stop();
    c.engine.sim().release_all();
    c.app.exit(0);
}

/// Restart with administrator rights. False if the user said no.
#[tauri::command]
async fn restart_as_admin(open: Option<String>) -> bool {
    let ok = tauri::async_runtime::spawn_blocking(move || {
        std::env::current_exe().is_ok_and(|exe| win::relaunch(&exe, true, open.as_deref()))
    })
    .await
    .unwrap_or(false);
    if ok {
        exit_for_restart();
    }
    ok
}

/// Version number of a newer release, if there is one.
#[tauri::command]
async fn check_update() -> Result<Option<String>, String> {
    let current = core().app.package_info().version.to_string();
    let found = tauri::async_runtime::spawn_blocking(move || updater::check(updater::RELEASES, &current))
        .await
        .map_err(|e| e.to_string())??;
    let version = found.as_ref().map(|r| r.version.clone());
    *core().update.lock().unwrap() = found;
    Ok(version)
}

/// Download the update found by `check_update`, replace this exe, restart.
#[tauri::command]
async fn install_update(open: Option<String>) -> Result<(), String> {
    let c = core();
    if c.engine.is_running() || *c.rec.lock().unwrap() != RecState::Idle {
        return Err("Stop playing or recording first.".into());
    }
    let release = c.update.lock().unwrap().clone().ok_or("No update found.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut last = 101;
        let data = updater::download(updater::RELEASES, &release, &mut |n| {
            let percent = n * 100 / release.size;
            if percent != last {
                last = percent;
                let _ = core().app.emit_to("main", "update-progress", percent);
            }
        })?;
        updater::replace_exe(&exe, &data)?;
        if !win::relaunch(&exe, false, open.as_deref()) {
            updater::restore_exe(&exe);
            return Err("The new version could not be started, so the old one was kept.".to_string());
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;
    exit_for_restart();
    Ok(())
}

#[tauri::command]
fn move_cursor(x: i32, y: i32) {
    win::set_cursor_pos(x, y);
}

#[tauri::command]
fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn write_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(|e| e.to_string())
}

#[tauri::command]
fn window_minimize() {
    core().hide_main();
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    let c = core();
    c.engine.stop();
    c.engine.sim().release_all();
    app.exit(0);
}

// ===================================================================== run

#[derive(Default)]
struct Args {
    /// Process to wait for before starting (restart / update).
    wait: Option<u32>,
    open: Option<String>,
}

fn parse_args() -> Args {
    let mut out = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--wait" => out.wait = it.next().and_then(|p| p.parse().ok()),
            "--open" => out.open = it.next(),
            _ => {}
        }
    }
    out
}

/// "Always run as administrator": restart elevated before anything else
/// starts. True if this process should exit.
fn elevate_at_start(args: &Args) -> bool {
    let Some(dir) = std::env::var_os("APPDATA") else { return false };
    let path = PathBuf::from(dir).join("com.lazyphi.app").join("settings.json");
    Settings::load(&path).run_as_admin
        && !win::is_elevated()
        && std::env::current_exe().is_ok_and(|exe| win::relaunch(&exe, true, args.open.as_deref()))
}

pub fn run() {
    let args = parse_args();
    if let Some(pid) = args.wait {
        win::wait_for_exit(pid, 15_000);
    }
    if elevate_at_start(&args) {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        updater::clean_up(&exe);
    }
    win::enable_dpi_awareness();
    let timer = win::HighResTimer::new();
    // Start the input hooks before the GUI exists, so the hook thread is
    // fully running before the webview/event loop start.
    let (hook_tx, hook_rx) = channel::<HookMsg>();
    hooks::start(hook_tx);
    let hook_rx = Mutex::new(Some(hook_rx));

    tauri::Builder::default()
        // Required for the keyboard hook, see hooks.rs.
        .device_event_filter(DeviceEventFilter::Always)
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {
            if let Some(c) = CORE.get() {
                c.show_main();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&settings_path);
            let engine = Engine::new(Arc::new(|ev| {
                if let Some(c) = CORE.get() {
                    c.on_engine(ev);
                }
            }));
            let shared = Arc::new(Core {
                app: handle.clone(),
                engine,
                settings: Mutex::new(settings.clone()),
                settings_path,
                current: Mutex::new((Vec::new(), Playback::default())),
                rec: Mutex::new(RecState::Idle),
                rec_gen: AtomicU64::new(0),
                rec_look: AtomicBool::new(false),
                hidden_by_us: AtomicBool::new(false),
                play_state: Mutex::new(("idle", -1, 0, 0)),
                ui_dirty: AtomicBool::new(false),
                main_hwnd: AtomicIsize::new(0),
                indicator_hwnd: AtomicIsize::new(0),
                blocked: AtomicBool::new(false),
                indicator_gen: AtomicU64::new(0),
                update: Mutex::new(None),
                initial_file: Mutex::new(args.open.clone()),
                indicator_shown: AtomicBool::new(false),
                capture_waiter: Mutex::new(None),
                tray: Mutex::new(None),
                _tray_icon: Mutex::new(None),
            });
            let _ = CORE.set(shared.clone());
            if let Some(h) = shared.main_window().and_then(|w| w.hwnd().ok()) {
                shared.main_hwnd.store(h.0 as isize, Ordering::Relaxed);
            }

            if let Some(w) = app.get_webview_window("indicator") {
                let _ = w.set_ignore_cursor_events(true);
                if let Ok(h) = w.hwnd() {
                    shared.indicator_hwnd.store(h.0 as isize, Ordering::Relaxed);
                }
            }

            // hooks + dispatcher thread (hotkeys work no matter what the UI does)
            let rx = hook_rx.lock().unwrap().take().expect("hook receiver");
            std::thread::Builder::new().name("lazyphi-dispatch".into()).spawn(move || {
                while let Ok(msg) = rx.recv() {
                    if let Some(c) = CORE.get() {
                        c.dispatch(msg);
                    }
                }
            })?;
            shared.apply_hotkeys();
            shared.engine.set_failsafe(settings.failsafe);

            // tray
            let show = MenuItem::with_id(app, "show", "Show LazyPhi", true, None::<&str>)?;
            let play = MenuItem::with_id(app, "play", "Play", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "Pause", false, None::<&str>)?;
            let record = MenuItem::with_id(app, "record", "Record", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit LazyPhi", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&show, &PredefinedMenuItem::separator(app)?, &play, &pause, &record, &PredefinedMenuItem::separator(app)?, &quit],
            )?;
            let tray = TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("icon"))
                .tooltip("LazyPhi")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let c = core();
                    match event.id.as_ref() {
                        "show" => c.show_main(),
                        "play" => c.toggle_play(Source::Tray),
                        "pause" => c.engine.toggle_pause(),
                        "record" => c.toggle_record(Source::Tray),
                        "quit" => {
                            c.show_main();
                            let _ = app.emit_to("main", "request-quit", ());
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|_tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        let c = core();
                        if c.main_visible() {
                            c.hide_main();
                        } else {
                            c.show_main();
                        }
                    }
                })
                .build(app)?;
            *shared.tray.lock().unwrap() = Some(TrayItems { play, pause, record });
            *shared._tray_icon.lock().unwrap() = Some(tray);
            shared.update_tray();

            if let Some(w) = shared.main_window() {
                let _ = w.set_always_on_top(settings.always_on_top);
            }

            // live cursor position / colour for the status bar (only while
            // the window is on screen; the colour is the costly part, so it is
            // read when the cursor moved, or every 0.5 s while it rests)
            let cc = shared.clone();
            std::thread::Builder::new().name("lazyphi-cursor".into()).spawn(move || {
                let mut last = (i32::MIN, i32::MIN, (0u8, 0u8, 0u8));
                let mut scale = 1.0;
                let mut idle_ticks = 0u32;
                loop {
                    std::thread::sleep(Duration::from_millis(100));
                    if !cc.main_visible() {
                        continue;
                    }
                    let (x, y) = win::cursor_pos();
                    let moved = (x, y) != (last.0, last.1);
                    idle_ticks = if moved { 0 } else { idle_ticks + 1 };
                    if !moved && idle_ticks % 5 != 0 {
                        continue;
                    }
                    let col = win::pixel_color(x, y);
                    if (x, y, col) != last {
                        if moved {
                            scale = win::scale_at(x, y);
                        }
                        last = (x, y, col);
                        let _ = cc.app.emit_to(
                            "main",
                            "cursor",
                            json!({ "x": x, "y": y, "color": win::hex(col), "scale": scale }),
                        );
                    }
                }
            })?;

            // step / iteration updates for the window and the status pill
            let tc = shared.clone();
            std::thread::Builder::new().name("lazyphi-ui".into()).spawn(move || {
                let mut n = 0u32;
                loop {
                    std::thread::sleep(Duration::from_millis(50));
                    n = n.wrapping_add(1);
                    if n % 10 == 0 && tc.engine.is_running() {
                        tc.check_blocked();
                    }
                    tc.ui_tick();
                }
            })?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    // the UI decides (unsaved changes, close-to-tray)
                    api.prevent_close();
                    let _ = window.emit("request-close", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_ready,
            get_settings,
            set_settings,
            hotkey_status,
            sync_macro,
            play,
            stop,
            toggle_pause,
            toggle_record,
            status,
            pick,
            capture_key,
            cancel_capture,
            set_key_monitor,
            pick_color,
            rehook,
            app_info,
            restart_as_admin,
            check_update,
            install_update,
            open_url,
            move_cursor,
            read_file,
            write_file,
            window_minimize,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running LazyPhi");
    drop(timer);
}
