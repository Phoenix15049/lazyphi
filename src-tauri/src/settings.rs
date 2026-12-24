use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Format of the saved file (0 = LazyPhi 2.0).
    pub version: u32,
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
    /// auto | absolute | relative | none
    pub rec_default_mode: String,
    /// Keep presses long enough for games (see engine.rs).
    pub game_input: bool,
    /// Seconds between clicking Play in the window and the first step.
    pub play_delay_s: u32,
    /// Ask for administrator rights at every start.
    pub run_as_admin: bool,
    /// Look for a new version on GitHub at start.
    pub check_updates: bool,
    pub always_on_top: bool,
    /// The first-start tour was seen.
    pub onboarded: bool,
    pub recent_files: Vec<String>,
    pub last_dir: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: VERSION,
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
            rec_default_mode: "auto".into(),
            game_input: true,
            play_delay_s: 0,
            run_as_admin: false,
            check_updates: true,
            always_on_top: false,
            onboarded: false,
            recent_files: Vec::new(),
            last_dir: String::new(),
        }
    }
}

impl Settings {
    pub fn load(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path).ok().map(|s| Self::parse(&s)).unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let Ok(raw) = serde_json::from_str::<serde_json::Value>(text) else { return Self::default() };
        let old = raw.get("version").is_none();
        let mut s: Settings = serde_json::from_value(raw).unwrap_or_default();
        if old && s.rec_default_mode == "absolute" {
            // 2.0 had no "auto" and saved its default for everybody
            s.rec_default_mode = "auto".into();
        }
        s.version = VERSION;
        s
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_settings_from_2_0() {
        let s = Settings::parse(r#"{"hotkey_play":"f8","rec_default_mode":"absolute","onboarded":true}"#);
        assert_eq!((s.hotkey_play.as_str(), s.rec_default_mode.as_str(), s.onboarded), ("f8", "auto", true));
        assert!(s.game_input && s.check_updates);
        let again = Settings::parse(r#"{"version":1,"rec_default_mode":"absolute"}"#);
        assert_eq!(again.rec_default_mode, "absolute");
    }
}
