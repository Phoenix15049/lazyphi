import { invoke } from "@tauri-apps/api/core";
import type { Action, Playback } from "./specs";

export interface Settings {
  version: number;
  hotkey_play: string;
  hotkey_pause: string;
  hotkey_record: string;
  failsafe: boolean;
  minimize_to_tray: boolean;
  close_to_tray: boolean;
  hide_on_play: boolean;
  restore_after_play: boolean;
  hide_on_record: boolean;
  show_indicator: boolean;
  countdown_s: number;
  rec_moves: boolean;
  rec_raw: boolean;
  rec_clicks: boolean;
  rec_wheel: boolean;
  rec_keys: boolean;
  rec_precision: "high" | "balanced" | "smooth";
  rec_default_mode: string;
  game_input: boolean;
  play_delay_s: number;
  run_as_admin: boolean;
  check_updates: boolean;
  always_on_top: boolean;
  onboarded: boolean;
  recent_files: string[];
  last_dir: string;
}

export interface HotkeyStatus {
  action: "play" | "pause" | "record";
  combo: string;
  ok: boolean;
  error: string;
}

export interface PickedPoint {
  x: number;
  y: number;
  color: string;
}

export const api = {
  ready: () => invoke("app_ready"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<HotkeyStatus[]>("set_settings", { settings }),
  hotkeyStatus: () => invoke<HotkeyStatus[]>("hotkey_status"),
  sync: (actions: Action[], playback: Playback) => invoke("sync_macro", { actions, playback }),
  play: (actions: Action[], rows: number[], playback: Playback, hide: boolean) =>
    invoke<void>("play", { actions, rows, playback, hide }),
  stop: () => invoke("stop"),
  togglePause: () => invoke("toggle_pause"),
  toggleRecord: () => invoke("toggle_record"),
  status: () => invoke<{ state: string; recording: string }>("status"),
  pickPoint: (hint = "") => invoke<PickedPoint | null>("pick", { mode: "point", hint }),
  pickPoints: (hint = "") => invoke<PickedPoint[] | null>("pick", { mode: "points", hint }),
  captureKey: () => invoke<string | null>("capture_key"),
  cancelCapture: () => invoke("cancel_capture"),
  setKeyMonitor: (on: boolean) => invoke("set_key_monitor", { on }),
  rehook: () => invoke("rehook"),
  openUrl: (url: string) => invoke<boolean>("open_url", { url }),
  pickColor: () => invoke<{ x: number; y: number; color: string; copied: boolean } | null>("pick_color"),
  moveCursor: (x: number, y: number) => invoke("move_cursor", { x, y }),
  readFile: (path: string) => invoke<string>("read_file", { path }),
  writeFile: (path: string, contents: string) => invoke<void>("write_file", { path, contents }),
  appInfo: () => invoke<{ version: string; admin: boolean; file: string | null }>("app_info"),
  restartAsAdmin: (open: string | null) => invoke<boolean>("restart_as_admin", { open }),
  checkUpdate: () => invoke<string | null>("check_update"),
  installUpdate: (open: string | null) => invoke<void>("install_update", { open }),
  minimize: () => invoke("window_minimize"),
  quit: () => invoke("quit_app"),
};
