//! Live tests with real input. Run: cargo test --test live -- --ignored --test-threads=1
use std::mem::size_of;
use std::sync::mpsc::channel;
use std::time::Duration;

use lazyphi_lib::hooks::{self, HookMsg};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

fn foreign_key(vk: u16, down: bool) {
    let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u16;
    let inp = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: KEYEVENTF_SCANCODE | if down { 0 } else { KEYEVENTF_KEYUP }, time: 0, dwExtraInfo: 0 },
        },
    };
    unsafe { SendInput(1, &inp, size_of::<INPUT>() as i32) };
}

#[test]
#[ignore]
fn keyboard_hook_sees_keys() {
    let (tx, rx) = channel();
    hooks::start(tx);
    hooks::set_monitor(true);
    std::thread::sleep(Duration::from_millis(200));
    foreign_key(0x10, true);
    foreign_key(0x10, false);
    let msg = rx.recv_timeout(Duration::from_secs(2)).expect("hook did not report the key");
    match msg {
        HookMsg::KeyMonitor { combo, vk, .. } => {
            assert_eq!(combo.as_str(), "shift");
            assert!(vk == 0x10 || vk == 0xA0);
        }
        _ => panic!("unexpected message"),
    }
}

#[test]
#[ignore]
fn send_shift_only() {
    foreign_key(0x10, true);
    foreign_key(0x10, false);
}

/// Test helper: LZ_KEYS="10,41 wait:200 75" presses each comma-joined combo in turn.
#[test]
#[ignore]
fn send_keys_env() {
    let spec = std::env::var("LZ_KEYS").unwrap_or_default();
    for part in spec.split_whitespace() {
        if let Some(ms) = part.strip_prefix("wait:") {
            std::thread::sleep(Duration::from_millis(ms.parse().unwrap_or(0)));
            continue;
        }
        let vks: Vec<u16> = part.split(',').filter_map(|v| u16::from_str_radix(v, 16).ok()).collect();
        for v in &vks {
            foreign_key(*v, true);
            std::thread::sleep(Duration::from_millis(25));
        }
        for v in vks.iter().rev() {
            foreign_key(*v, false);
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}
