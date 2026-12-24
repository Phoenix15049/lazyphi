// Development-only: runs the UI in a normal browser with a fake backend, for
// README screenshots and quick UI work. Loaded only by `vite` (dev) when the
// URL has ?mock=<scenario>; never part of a production build.
//
//   ?mock=main | update | playing | editor | settings | add | recording | tour&slide=1
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { Settings } from "../lib/api";

const SETTINGS: Settings = {
  hotkey_play: "f6",
  hotkey_pause: "f7",
  hotkey_record: "f9",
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
  rec_precision: "balanced",
  rec_default_mode: "auto",
  game_input: true,
  play_delay_s: 0,
  run_as_admin: false,
  check_updates: true,
  always_on_top: false,
  onboarded: true,
  recent_files: [],
  last_dir: "",
} as unknown as Settings;

const HOTKEYS = ["play", "pause", "record"].map((action) => ({ action, ok: true, error: "" }));

export function installMock(scenario: string) {
  mockWindows("main");
  mockIPC(
    (cmd) => {
      switch (cmd) {
        case "get_settings":
          return { ...SETTINGS, onboarded: scenario !== "tour" };
        case "set_settings":
        case "hotkey_status":
          return HOTKEYS;
        case "app_info":
          return { version: "2.1.0", admin: false, file: null };
        case "check_update":
          return scenario === "update" ? "2.2.0" : null;
        case "status":
          return { state: "idle", recording: "idle" };
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
  // render at the real window size, whatever the browser window is
  const st = document.createElement("style");
  // (transitions off: headless screenshots can catch a fade half-way)
  st.textContent =
    "#app{width:418px!important;height:716px!important;position:relative;overflow:hidden}" +
    "*,*::before,*::after{transition:none!important}";
  document.head.appendChild(st);
  const slide = Number(new URLSearchParams(location.search).get("slide") ?? 0);
  (window as any).__lzTourSlide = slide;
}

function fakeRecording() {
  const ev: any[] = [];
  let t = 0;
  for (let k = 0; k < 140; k++) {
    t += 0.008;
    ev.push(["m", +t.toFixed(5), 600 + Math.round(Math.sin(k / 9) * 180 + k * 3), 420 + Math.round(Math.cos(k / 7) * 120)]);
  }
  ev.push(["d", t + 0.05, "left", 1010, 430], ["u", t + 0.11, "left", 1010, 430]);
  ev.push(["kd", t + 0.6, 0x11, 0x1d, 0], ["kd", t + 0.68, 0x53, 0x1f, 0], ["ku", t + 0.75, 0x53, 0x1f, 0], ["ku", t + 0.8, 0x11, 0x1d, 0]);
  return ev;
}

export async function applyScenario(scenario: string) {
  const { store, insert, setSelection } = await import("../lib/store");
  const { newAction } = await import("../lib/specs");
  // wait for init()
  for (let n = 0; n < 100 && !store.settings; n++) await new Promise((r) => setTimeout(r, 20));

  if (scenario !== "tour" && scenario !== "empty") {
    insert(0, [
      newAction("comment", { text: "Export the daily report" }),
      newAction("click", { x: 1240, y: 312 }),
      newAction("type_text", { text: "Sales report – week 49" }),
      newAction("key_press", { keys: "ctrl+s" }),
      newAction("wait", { ms: 800, random_ms: 200 }),
      newAction("repeat_start", { count: 10 }),
      newAction("click", { x: 860, y: 540, clicks: 2 }),
      newAction("hold_key", { keys: "w", duration_ms: 1500 }),
      newAction("repeat_end"),
      newAction("wait_pixel", { x: 1500, y: 96, color: "#2fd27f" }),
      newAction("recording", { name: "Recording 1", events: fakeRecording(), start: [600, 420] }),
    ]);
    store.dirty = false;
    store.path = null;
  }
  store.cursor = { x: 1240, y: 312, color: "#7C5CFF", scale: 1.25 };
  setSelection(scenario === "main" ? [1] : []);

  switch (scenario) {
    case "playing":
      store.engine = "running";
      store.current = 6;
      store.iter = { it: 3, total: 0 };
      store.playback.repeat_mode = "forever";
      store.playback.loop_delay_ms = 1500;
      break;
    case "editor":
      store.editing = 1;
      break;
    case "settings":
      store.view = "settings";
      break;
    case "add":
      store.sheet = "add";
      break;
    case "recording":
      store.rec = { state: "recording", seconds: 12.4, count: 1873 };
      break;
  }
}
