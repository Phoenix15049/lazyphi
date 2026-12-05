//! Key names <-> virtual keys <-> scan codes.
//!
//! A combo is lower-case names joined by '+', e.g. `ctrl+shift+s` or `w`.
//! Keys are injected by *scan code* whenever possible because games that use
//! DirectInput / raw keyboard ignore virtual-key-only events.

use std::collections::HashMap;
use std::sync::OnceLock;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyNameTextW, MapVirtualKeyW, MAPVK_VK_TO_VSC_EX};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeySpec {
    pub vk: u16,
    pub scan: u16,
    pub extended: bool,
}

struct Tables {
    by_name: HashMap<String, u16>,
    by_vk: HashMap<u16, String>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut named: Vec<(String, u16)> = [
            ("backspace", 0x08), ("tab", 0x09), ("clear", 0x0C), ("enter", 0x0D),
            ("shift", 0x10), ("ctrl", 0x11), ("alt", 0x12), ("pause", 0x13), ("capslock", 0x14),
            ("esc", 0x1B), ("space", 0x20), ("pageup", 0x21), ("pagedown", 0x22),
            ("end", 0x23), ("home", 0x24), ("left", 0x25), ("up", 0x26), ("right", 0x27), ("down", 0x28),
            ("printscreen", 0x2C), ("insert", 0x2D), ("delete", 0x2E),
            ("win", 0x5B), ("lwin", 0x5B), ("rwin", 0x5C), ("menu", 0x5D),
            ("num0", 0x60), ("num1", 0x61), ("num2", 0x62), ("num3", 0x63), ("num4", 0x64),
            ("num5", 0x65), ("num6", 0x66), ("num7", 0x67), ("num8", 0x68), ("num9", 0x69),
            ("num*", 0x6A), ("num+", 0x6B), ("num-", 0x6D), ("num.", 0x6E), ("num/", 0x6F),
            ("numlock", 0x90), ("scrolllock", 0x91),
            ("lshift", 0xA0), ("rshift", 0xA1), ("lctrl", 0xA2), ("rctrl", 0xA3), ("lalt", 0xA4), ("ralt", 0xA5),
            ("browserback", 0xA6), ("browserforward", 0xA7),
            ("volumemute", 0xAD), ("volumedown", 0xAE), ("volumeup", 0xAF),
            ("nexttrack", 0xB0), ("prevtrack", 0xB1), ("mediastop", 0xB2), ("playpause", 0xB3),
            (";", 0xBA), ("=", 0xBB), (",", 0xBC), ("-", 0xBD), (".", 0xBE), ("/", 0xBF), ("`", 0xC0),
            ("[", 0xDB), ("\\", 0xDC), ("]", 0xDD), ("'", 0xDE),
        ]
        .iter()
        .map(|(n, v)| (n.to_string(), *v))
        .collect();
        for i in 0..26u16 {
            named.push((((b'a' + i as u8) as char).to_string(), 0x41 + i));
        }
        for i in 0..10u16 {
            named.push((i.to_string(), 0x30 + i));
        }
        for i in 1..=24u16 {
            named.push((format!("f{i}"), 0x6F + i));
        }
        let mut by_name = HashMap::new();
        let mut by_vk = HashMap::new();
        for (n, v) in &named {
            by_name.insert(n.clone(), *v);
            by_vk.entry(*v).or_insert_with(|| n.clone());
        }
        for (v, n) in [(0x5B, "win"), (0xA0, "lshift"), (0xA1, "rshift"), (0xA2, "lctrl"),
                       (0xA3, "rctrl"), (0xA4, "lalt"), (0xA5, "ralt")] {
            by_vk.insert(v, n.to_string());
        }
        Tables { by_name, by_vk }
    })
}

const ALIASES: &[(&str, &str)] = &[
    ("control", "ctrl"), ("escape", "esc"), ("return", "enter"), ("del", "delete"), ("ins", "insert"),
    ("pgup", "pageup"), ("pgdn", "pagedown"), ("windows", "win"), ("cmd", "win"), ("super", "win"),
    ("plus", "="), ("minus", "-"), ("comma", ","), ("period", "."), ("slash", "/"), ("backslash", "\\"),
    ("apps", "menu"), ("prtsc", "printscreen"), ("caps", "capslock"), ("bksp", "backspace"),
];

pub const MODIFIER_VKS: [u16; 11] = [0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];
const MODIFIER_ORDER: [&str; 12] = ["ctrl", "lctrl", "rctrl", "alt", "lalt", "ralt", "shift", "lshift", "rshift", "win", "lwin", "rwin"];
/// Keys whose scan code is unreliable to inject -> sent by VK only.
pub const VK_ONLY: [u16; 12] = [0x13, 0x2C, 0x90, 0xA6, 0xA7, 0xAD, 0xAE, 0xAF, 0xB0, 0xB1, 0xB2, 0xB3];
const FORCE_EXTENDED: [u16; 16] = [0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2D, 0x2E, 0x5B, 0x5C, 0x5D, 0x6F, 0xA3, 0xA5];

pub fn is_modifier(vk: u16) -> bool {
    MODIFIER_VKS.contains(&vk)
}

pub fn vk_name(vk: u16) -> String {
    tables().by_vk.get(&vk).cloned().unwrap_or_else(|| format!("vk{vk:02x}"))
}

/// Human readable name of a recorded key (falls back to the layout's name).
pub fn describe(vk: u16, scan: u16, ext: bool) -> String {
    if let Some(n) = tables().by_vk.get(&vk) {
        return n.clone();
    }
    if scan != 0 {
        let mut buf = [0u16; 64];
        let lparam = ((scan as i32) << 16) | if ext { 1 << 24 } else { 0 };
        let n = unsafe { GetKeyNameTextW(lparam, buf.as_mut_ptr(), 64) };
        if n > 0 {
            return String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
        }
    }
    format!("vk{vk:02x}")
}

pub fn vk_from_name(name: &str) -> Result<u16, String> {
    let mut n = name.trim().to_lowercase();
    if let Some((_, to)) = ALIASES.iter().find(|(a, _)| *a == n) {
        n = to.to_string();
    }
    if let Some(v) = tables().by_name.get(&n) {
        return Ok(*v);
    }
    if let Some(hex) = n.strip_prefix("vk") {
        if let Ok(v) = u16::from_str_radix(hex, 16) {
            return Ok(v);
        }
    }
    Err(format!("Unknown key: {name}"))
}

pub fn spec_from_vk(vk: u16) -> KeySpec {
    let sc = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC_EX) };
    let ext = matches!(sc >> 8, 0xE0 | 0xE1) || FORCE_EXTENDED.contains(&vk);
    let scan = if VK_ONLY.contains(&vk) { 0 } else { (sc & 0xFF) as u16 };
    KeySpec { vk, scan, extended: ext }
}

/// `"ctrl+shift+s"` -> specs in press order. A lone `+` means the '=' key.
pub fn parse_combo(text: &str) -> Result<Vec<KeySpec>, String> {
    let text = text.trim();
    let mut parts: Vec<String> = Vec::new();
    let mut buf = String::new();
    for ch in text.chars() {
        if ch == '+' && !buf.is_empty() {
            parts.push(std::mem::take(&mut buf));
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        parts.push(buf);
    }
    parts
        .iter()
        .map(|p| vk_from_name(if p == "+" { "=" } else { p }).map(spec_from_vk))
        .collect()
}

/// Build a combo string from pressed virtual keys (modifiers first).
pub fn combo_from_vks(vks: &[u16]) -> String {
    let names: Vec<String> = vks.iter().map(|v| vk_name(*v)).collect();
    let mut mods: Vec<&String> = names.iter().filter(|n| MODIFIER_ORDER.contains(&n.as_str())).collect();
    mods.sort_by_key(|n| MODIFIER_ORDER.iter().position(|m| m == n).unwrap_or(99));
    let rest = names.iter().filter(|n| !MODIFIER_ORDER.contains(&n.as_str()));
    mods.into_iter().chain(rest).cloned().collect::<Vec<_>>().join("+")
}

/// Left/right modifiers become their generic key (nicer combos).
pub fn normalize_vk(vk: u16) -> u16 {
    match vk {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        0x5C => 0x5B,
        v => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse() {
        let c = parse_combo("ctrl+shift+s").unwrap();
        assert_eq!(c.iter().map(|k| k.vk).collect::<Vec<_>>(), vec![0x11, 0x10, 0x53]);
        assert!(parse_combo("up").unwrap()[0].extended);
        assert!(parse_combo("rctrl").unwrap()[0].extended);
        assert_eq!(parse_combo("ctrl++").unwrap()[1].vk, 0xBB);
        assert_eq!(parse_combo("printscreen").unwrap()[0].scan, 0);
        assert!(parse_combo("nope").is_err());
        assert_eq!(combo_from_vks(&[0x53, 0x10, 0x11]), "ctrl+shift+s");
    }
}
