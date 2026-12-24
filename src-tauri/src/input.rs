//! Mouse & keyboard injection through SendInput.
//!
//! Every event carries `INJECT_MARKER` so our hooks ignore it. Pressed
//! buttons / keys are tracked so `release_all` always leaves the system clean
//! when playback stops.

use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Mutex;
use std::time::Instant;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use crate::keys::{normalize_vk, spec_from_vk, KeySpec, VK_ONLY};
use crate::win::{virtual_screen, INJECT_MARKER};

pub const WHEEL_DELTA: i32 = 120;

fn send(inputs: &[INPUT]) {
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
}

fn mouse(flags: u32, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx, dy, mouseData: data as _, dwFlags: flags, time: 0, dwExtraInfo: INJECT_MARKER },
        },
    }
}

fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: INJECT_MARKER },
        },
    }
}

fn button_flags(button: &str) -> (u32, u32, i32) {
    match button {
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        "x1" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        "x2" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
    }
}

/// The key LazyPhi pressed last (to tell it apart from a hotkey press).
static LAST_KEY: Mutex<Option<(u16, Instant)>> = Mutex::new(None);

/// Did LazyPhi itself press this key a moment ago?
pub fn just_injected(vk: u16) -> bool {
    LAST_KEY.lock().unwrap().is_some_and(|(v, t)| v == normalize_vk(vk) && t.elapsed().as_millis() < 100)
}

#[derive(Default)]
struct Pressed {
    buttons: Vec<String>,
    keys: HashMap<(u16, u16, bool), KeySpec>,
    order: Vec<(u16, u16, bool)>,
}

#[derive(Default)]
pub struct InputSim {
    pressed: Mutex<Pressed>,
}

impl InputSim {
    pub fn new() -> Self {
        Self::default()
    }

    /// Move to an exact physical pixel with a real (absolute) mouse event.
    /// Aiming at the pixel centre makes Windows' floor() land exactly on it
    /// (verified at 125 % scaling).
    pub fn move_abs(&self, x: i32, y: i32) {
        let (l, t, w, h) = virtual_screen();
        let nx = (((x - l) as f64 + 0.5) * 65536.0 / w as f64) as i32;
        let ny = (((y - t) as f64 + 0.5) * 65536.0 / h as f64) as i32;
        send(&[mouse(
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | MOUSEEVENTF_MOVE_NOCOALESCE,
            nx,
            ny,
            0,
        )]);
    }

    /// Relative move: what FPS-style games read (raw delta).
    pub fn move_rel(&self, dx: i32, dy: i32) {
        if dx != 0 || dy != 0 {
            send(&[mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_MOVE_NOCOALESCE, dx, dy, 0)]);
        }
    }

    pub fn button(&self, button: &str, down: bool) {
        let (d, u, data) = button_flags(button);
        send(&[mouse(if down { d } else { u }, 0, 0, data)]);
        let mut p = self.pressed.lock().unwrap();
        p.buttons.retain(|b| b != button);
        if down {
            p.buttons.push(button.to_string());
        }
    }

    pub fn wheel(&self, delta: i32, horizontal: bool) {
        send(&[mouse(if horizontal { MOUSEEVENTF_HWHEEL } else { MOUSEEVENTF_WHEEL }, 0, 0, delta)]);
    }

    pub fn key(&self, spec: KeySpec, down: bool) {
        if down {
            *LAST_KEY.lock().unwrap() = Some((normalize_vk(spec.vk), Instant::now()));
        }
        let mut flags = if down { 0 } else { KEYEVENTF_KEYUP };
        if spec.extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if spec.scan != 0 {
            flags |= KEYEVENTF_SCANCODE;
        }
        send(&[key(spec.vk, spec.scan, flags)]);
        let id = (spec.vk, spec.scan, spec.extended);
        let mut p = self.pressed.lock().unwrap();
        p.order.retain(|k| *k != id);
        if down {
            p.keys.insert(id, spec);
            p.order.push(id);
        } else {
            p.keys.remove(&id);
        }
    }

    /// Replay a recorded key exactly as it was captured.
    pub fn key_raw(&self, vk: u16, scan: u16, ext: bool, down: bool) {
        let scan = if VK_ONLY.contains(&vk) { 0 } else { scan };
        let ext = ext && scan != 0x36; // right Shift, see RecordSink::on_key
        self.key(KeySpec { vk, scan, extended: ext }, down);
    }

    /// Type arbitrary Unicode text. `between` runs between characters
    /// (delays + cancellation); returning Err stops typing.
    pub fn text<E>(&self, text: &str, mut between: impl FnMut() -> Result<(), E>) -> Result<(), E> {
        let enter = spec_from_vk(0x0D);
        let tab = spec_from_vk(0x09);
        let chars: Vec<char> = text.chars().filter(|c| *c != '\r').collect();
        for (i, ch) in chars.iter().enumerate() {
            match ch {
                '\n' => {
                    self.key(enter, true);
                    self.key(enter, false);
                }
                '\t' => {
                    self.key(tab, true);
                    self.key(tab, false);
                }
                c => {
                    let mut units = [0u16; 2];
                    let units = c.encode_utf16(&mut units);
                    let mut evs: Vec<INPUT> = units.iter().map(|u| key(0, *u, KEYEVENTF_UNICODE)).collect();
                    evs.extend(units.iter().map(|u| key(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)));
                    send(&evs);
                }
            }
            if i + 1 < chars.len() {
                between()?;
            }
        }
        Ok(())
    }

    /// Release every button / key we still hold (safety on stop / pause).
    pub fn release_all(&self) {
        let (buttons, keys) = {
            let p = self.pressed.lock().unwrap();
            let keys: Vec<KeySpec> = p.order.iter().rev().filter_map(|k| p.keys.get(k).copied()).collect();
            (p.buttons.clone(), keys)
        };
        for b in buttons {
            self.button(&b, false);
        }
        for k in keys {
            self.key(k, false);
        }
    }
}
