use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkey_play: String,
    pub hotkey_pause: String,
    pub hotkey_record: String,
    /// Stop when the mouse is pushed into the top-left corner.
    pub failsafe: bool,
    /// Minimizing (title bar button, on play, on record) hides to the tray.
    pub minimize_to_tray: bool,
    /// The window's close button hides to the tray instead of quitting.
    pub close_to_tray: bool,
    pub hide_on_play: bool,
    pub restore_after_play: bool,
    pub hide_on_record: bool,
    pub show_indicator: bool,
    pub countdown_s: u32,
    pub rec_moves: bool,
    pub rec_raw: bool,
    pub rec_clicks: bool,
    pub rec_wheel: bool,
    pub rec_keys: bool,
    pub rec_precision: crate::recorder::Precision,
    pub rec_default_mode: String,
    pub always_on_top: bool,
    /// The first-start tour was seen.
    pub onboarded: bool,
    pub recent_files: Vec<String>,
    pub last_dir: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey_play: "f6".into(),
            hotkey_pause: "f7".into(),
            hotkey_record: "f9".into(),
            failsafe: true,
            minimize_to_tray: true,
            close_to_tray: false,
            hide_on_play: true,
            restore_after_play: true,
            hide_on_record: true,
            show_indicator: true,
            countdown_s: 3,
            rec_moves: true,
            rec_raw: true,
            rec_clicks: true,
            rec_wheel: true,
            rec_keys: true,
            rec_precision: crate::recorder::Precision::Balanced,
            rec_default_mode: "absolute".into(),
            always_on_top: false,
            onboarded: false,
            recent_files: Vec::new(),
            last_dir: String::new(),
        }
    }
}

impl Settings {
    pub fn load(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }
}
