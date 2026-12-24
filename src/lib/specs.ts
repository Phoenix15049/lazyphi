// Step schema. Every step is a plain JSON object with a `type`; the editor is
// generated from these specs and the Rust engine executes the same objects.
// The format is identical to LazyPhi 1 (.lzm files open in both).
import { markRaw, type Component } from "vue";
import {
  ArrowDownToLine, ArrowUpDown, ArrowUpFromLine, Braces, CircleDot, Hand, Hourglass, Keyboard, KeyRound,
  MessageSquareText, MousePointer2, MousePointerClick, Move, Move3D, Pipette, Repeat, Type,
} from "lucide-vue-next";

export type Action = { type: string; enabled: boolean; note: string; [k: string]: any };

export type FieldKind = "int" | "float" | "bool" | "choice" | "point" | "keys" | "text" | "multiline" | "color";

export interface Field {
  key: string;
  label: string;
  kind: FieldKind;
  default?: any;
  min?: number;
  max?: number;
  step?: number;
  suffix?: string;
  choices?: [string, string][];
  key2?: string; // y key of a point field
  visible?: (a: Action) => boolean;
  tip?: string;
  segmented?: boolean;
}

export type Category = "Mouse" | "Keyboard" | "Flow" | "Recording";

export interface Spec {
  type: string;
  label: string;
  category: Category;
  icon: Component;
  color: string; // css colour
  blurb: string;
  fields: Field[];
  describe: (a: Action) => string;
}

export const BUTTONS: [string, string][] = [["left", "Left"], ["right", "Right"], ["middle", "Middle"], ["x1", "Back"], ["x2", "Forward"]];
export const CURVES: [string, string][] = [["linear", "Linear"], ["smooth", "Smooth"], ["human", "Human"]];
const TARGETS: [string, string][] = [["point", "Position"], ["current", "Current cursor"]];

const C = {
  mouse: "var(--color-c-mouse)",
  move: "var(--color-c-move)",
  key: "var(--color-c-key)",
  flow: "var(--color-c-flow)",
  wait: "var(--color-c-wait)",
  rec: "var(--color-c-rec)",
};

const atPoint = (a: Action) => (a.target ?? "point") === "point";
export const ms = (v: number) => (Number(v) >= 1000 ? `${+(Number(v) / 1000).toFixed(2)} s` : `${Number(v)} ms`);
const pos = (a: Action, kx = "x", ky = "y") => `${a[kx] ?? 0}, ${a[ky] ?? 0}`;
const where = (a: Action) => (atPoint(a) ? pos(a) : "current position");
const btn = (a: Action) => (BUTTONS.find((b) => b[0] === (a.button ?? "left"))?.[1] ?? "Left");
const movePart = (a: Action) => (Number(a.move_ms) > 0 && atPoint(a) ? ` · glide ${ms(a.move_ms)}` : "");

const BUTTON: Field = { key: "button", label: "Button", kind: "choice", default: "left", choices: BUTTONS };
const TARGET: Field = { key: "target", label: "Where", kind: "choice", default: "point", choices: TARGETS, segmented: true };
const POINT: Field = { key: "x", key2: "y", label: "Position", kind: "point", default: 0, visible: atPoint };
const MOVE_MS: Field = {
  key: "move_ms", label: "Glide time", kind: "int", default: 0, max: 600000, step: 50, suffix: "ms", visible: atPoint,
  tip: "0 = jump instantly. Otherwise the cursor glides to the point over this time.",
};
const CURVE: Field = {
  key: "curve", label: "Curve", kind: "choice", default: "smooth", choices: CURVES, segmented: true,
  visible: (a) => Number(a.move_ms) > 0 && atPoint(a),
};
const JITTER: Field = {
  key: "jitter", label: "Random offset", kind: "int", default: 0, max: 1000, suffix: "px", visible: atPoint,
  tip: "Shift the position randomly by up to this many pixels each time.",
};

const list: Spec[] = [
  // ---------------------------------------------------------------- mouse
  {
    type: "click", label: "Click", category: "Mouse", icon: MousePointerClick, color: C.mouse,
    blurb: "Click a mouse button at a position",
    fields: [
      BUTTON, TARGET, POINT,
      { key: "clicks", label: "Clicks", kind: "int", default: 1, min: 1, max: 1000, tip: "2 = double click" },
      { key: "hold_ms", label: "Press time", kind: "int", default: 60, max: 600000, step: 10, suffix: "ms", tip: "How long the button stays down. With game-friendly input (Settings) at least 60 ms." },
      { key: "interval_ms", label: "Between clicks", kind: "int", default: 80, max: 600000, step: 10, suffix: "ms", visible: (a) => Number(a.clicks) > 1 },
      JITTER, MOVE_MS, CURVE,
    ],
    describe: (a) => `${btn(a)}${Number(a.clicks) > 1 ? ` ×${a.clicks}` : ""} at ${where(a)}${movePart(a)}`,
  },
  {
    type: "hold_mouse", label: "Hold mouse", category: "Mouse", icon: MousePointer2, color: C.mouse,
    blurb: "Press, hold for a while, release",
    fields: [BUTTON, TARGET, POINT, { key: "duration_ms", label: "Hold for", kind: "int", default: 1000, max: 86400000, step: 100, suffix: "ms" }, JITTER, MOVE_MS, CURVE],
    describe: (a) => `${btn(a)} for ${ms(a.duration_ms)} at ${where(a)}${movePart(a)}`,
  },
  {
    type: "mouse_down", label: "Button down", category: "Mouse", icon: ArrowDownToLine, color: C.mouse,
    blurb: "Press and keep a button down",
    fields: [BUTTON, TARGET, POINT, MOVE_MS, CURVE],
    describe: (a) => `${btn(a)} down at ${where(a)}`,
  },
  {
    type: "mouse_up", label: "Button up", category: "Mouse", icon: ArrowUpFromLine, color: C.mouse,
    blurb: "Release a held button",
    fields: [BUTTON, TARGET, POINT, MOVE_MS, CURVE],
    describe: (a) => `${btn(a)} up at ${where(a)}`,
  },
  {
    type: "move", label: "Move", category: "Mouse", icon: Move, color: C.move,
    blurb: "Move the cursor to a position",
    fields: [
      { key: "x", key2: "y", label: "Position", kind: "point", default: 0 },
      { key: "move_ms", label: "Glide time", kind: "int", default: 0, max: 600000, step: 50, suffix: "ms", tip: "0 = jump instantly" },
      { key: "curve", label: "Curve", kind: "choice", default: "smooth", choices: CURVES, segmented: true, visible: (a) => Number(a.move_ms) > 0 },
      { key: "jitter", label: "Random offset", kind: "int", default: 0, max: 1000, suffix: "px" },
    ],
    describe: (a) => `to ${pos(a)}${Number(a.move_ms) > 0 ? ` in ${ms(a.move_ms)}` : ""}`,
  },
  {
    type: "move_rel", label: "Move relative", category: "Mouse", icon: Move3D, color: C.move,
    blurb: "Move by an offset · turns the camera in 3D games",
    fields: [
      { key: "dx", label: "Move X by", kind: "int", default: 100, min: -100000, max: 100000, suffix: "px" },
      { key: "dy", label: "Move Y by", kind: "int", default: 0, min: -100000, max: 100000, suffix: "px" },
      { key: "move_ms", label: "Duration", kind: "int", default: 0, max: 600000, step: 50, suffix: "ms" },
      { key: "curve", label: "Curve", kind: "choice", default: "linear", choices: CURVES.slice(0, 2), segmented: true, visible: (a) => Number(a.move_ms) > 0 },
    ],
    describe: (a) => `by ${a.dx >= 0 ? "+" : ""}${a.dx}, ${a.dy >= 0 ? "+" : ""}${a.dy}${Number(a.move_ms) > 0 ? ` in ${ms(a.move_ms)}` : ""}`,
  },
  {
    type: "drag", label: "Drag", category: "Mouse", icon: Hand, color: C.mouse,
    blurb: "Press at A, move to B, release",
    fields: [
      BUTTON,
      { key: "x", key2: "y", label: "From", kind: "point", default: 0 },
      { key: "x2", key2: "y2", label: "To", kind: "point", default: 0 },
      { key: "move_ms", label: "Drag time", kind: "int", default: 500, max: 600000, step: 50, suffix: "ms" },
      { key: "curve", label: "Curve", kind: "choice", default: "smooth", choices: CURVES, segmented: true },
      { key: "pause_ms", label: "Settle time", kind: "int", default: 60, max: 10000, step: 10, suffix: "ms", tip: "Button is held still this long before moving and before releasing." },
    ],
    describe: (a) => `${pos(a)} → ${pos(a, "x2", "y2")} in ${ms(a.move_ms)}`,
  },
  {
    type: "scroll", label: "Scroll", category: "Mouse", icon: ArrowUpDown, color: C.mouse,
    blurb: "Turn the mouse wheel",
    fields: [
      { key: "direction", label: "Direction", kind: "choice", default: "down", choices: [["up", "Up"], ["down", "Down"], ["left", "Left"], ["right", "Right"]], segmented: true },
      { key: "amount", label: "Notches", kind: "int", default: 3, min: 1, max: 10000 },
      { key: "interval_ms", label: "Between notches", kind: "int", default: 30, max: 60000, step: 10, suffix: "ms" },
      TARGET, POINT,
    ],
    describe: (a) => `${a.direction} ×${a.amount} at ${where(a)}`,
  },
  // ------------------------------------------------------------- keyboard
  {
    type: "key_press", label: "Press key", category: "Keyboard", icon: Keyboard, color: C.key,
    blurb: "Tap a key, or several together like ctrl+space",
    fields: [
      { key: "keys", label: "Key", kind: "keys", default: "enter" },
      { key: "count", label: "Times", kind: "int", default: 1, min: 1, max: 100000 },
      { key: "hold_ms", label: "Press time", kind: "int", default: 60, max: 600000, step: 10, suffix: "ms", tip: "How long the keys stay down. With game-friendly input (Settings) at least 60 ms." },
      { key: "interval_ms", label: "Between presses", kind: "int", default: 80, max: 600000, step: 10, suffix: "ms", visible: (a) => Number(a.count) > 1 },
    ],
    describe: (a) => `${a.keys}${Number(a.count) > 1 ? ` ×${a.count}` : ""}`,
  },
  {
    type: "hold_key", label: "Hold key", category: "Keyboard", icon: KeyRound, color: C.key,
    blurb: "Hold keys for a time, e.g. W to walk",
    fields: [
      { key: "keys", label: "Key", kind: "keys", default: "w" },
      { key: "duration_ms", label: "Hold for", kind: "int", default: 1000, max: 86400000, step: 100, suffix: "ms" },
    ],
    describe: (a) => `${a.keys} for ${ms(a.duration_ms)}`,
  },
  {
    type: "key_down", label: "Key down", category: "Keyboard", icon: ArrowDownToLine, color: C.key,
    blurb: "Press keys and keep them down",
    fields: [{ key: "keys", label: "Key", kind: "keys", default: "shift" }],
    describe: (a) => `${a.keys} down`,
  },
  {
    type: "key_up", label: "Key up", category: "Keyboard", icon: ArrowUpFromLine, color: C.key,
    blurb: "Release held keys",
    fields: [{ key: "keys", label: "Key", kind: "keys", default: "shift" }],
    describe: (a) => `${a.keys} up`,
  },
  {
    type: "type_text", label: "Type text", category: "Keyboard", icon: Type, color: C.key,
    blurb: "Type text in any language",
    fields: [
      { key: "text", label: "Text", kind: "multiline", default: "" },
      { key: "char_delay_ms", label: "Per character", kind: "int", default: 15, max: 10000, step: 5, suffix: "ms" },
    ],
    describe: (a) => (a.text ? `“${String(a.text).replace(/\n/g, "⏎").slice(0, 48)}${String(a.text).length > 48 ? "…" : ""}”` : "empty"),
  },
  // ----------------------------------------------------------------- flow
  {
    type: "wait", label: "Wait", category: "Flow", icon: Hourglass, color: C.wait,
    blurb: "Pause before the next step",
    fields: [
      { key: "ms", label: "Wait", kind: "int", default: 1000, max: 86400000, step: 100, suffix: "ms" },
      { key: "random_ms", label: "+ random up to", kind: "int", default: 0, max: 86400000, step: 50, suffix: "ms", tip: "Adds a random 0…N ms each time." },
    ],
    describe: (a) => `${ms(a.ms)}${Number(a.random_ms) > 0 ? ` + 0–${ms(a.random_ms)}` : ""}`,
  },
  {
    type: "repeat_start", label: "Repeat", category: "Flow", icon: Repeat, color: C.flow,
    blurb: "Loop the steps inside the block",
    fields: [{ key: "count", label: "Repeat", kind: "int", default: 3, min: 0, max: 10000000, suffix: "×", tip: "0 = forever (until stopped)" }],
    describe: (a) => (Number(a.count) === 0 ? "forever" : `${a.count} times`),
  },
  {
    type: "repeat_end", label: "End repeat", category: "Flow", icon: Braces, color: C.flow,
    blurb: "", fields: [], describe: () => "",
  },
  {
    type: "wait_pixel", label: "Wait for color", category: "Flow", icon: Pipette, color: C.wait,
    blurb: "Wait until a pixel turns (or stops being) a colour",
    fields: [
      { key: "x", key2: "y", label: "Pixel", kind: "point", default: 0 },
      { key: "color", label: "Color", kind: "color", default: "#ffffff" },
      { key: "tolerance", label: "Tolerance", kind: "int", default: 10, max: 255, tip: "Max difference per RGB channel" },
      { key: "mode", label: "Wait until", kind: "choice", default: "match", choices: [["match", "Matches"], ["differ", "Differs"]], segmented: true },
      { key: "timeout_ms", label: "Timeout", kind: "int", default: 10000, max: 86400000, step: 500, suffix: "ms", tip: "0 = wait forever" },
      { key: "on_timeout", label: "On timeout", kind: "choice", default: "continue", choices: [["continue", "Continue"], ["stop", "Stop"]], segmented: true },
      { key: "poll_ms", label: "Check every", kind: "int", default: 50, min: 1, max: 60000, step: 10, suffix: "ms" },
    ],
    describe: (a) => `${pos(a)} ${a.mode === "differ" ? "≠" : "="} ${String(a.color).toUpperCase()}`,
  },
  {
    type: "comment", label: "Note", category: "Flow", icon: MessageSquareText, color: "var(--color-faint)",
    blurb: "A label to organise long macros",
    fields: [{ key: "text", label: "Text", kind: "text", default: "" }],
    describe: (a) => a.text || "—",
  },
  // ------------------------------------------------------------ recording
  {
    type: "recording", label: "Recording", category: "Recording", icon: CircleDot, color: C.rec,
    blurb: "Recorded input with its original timing",
    fields: [
      { key: "speed", label: "Speed", kind: "float", default: 1, min: 0.05, max: 50, step: 0.25, suffix: "×" },
      { key: "mode", label: "Movement", kind: "choice", default: "absolute", choices: [["absolute", "Positions"], ["relative", "Raw (games)"], ["none", "Clicks only"]], segmented: true, tip: "Positions: desktop & apps · Raw: 3D game camera · Clicks only: no cursor path" },
      { key: "restore_start", label: "Start where recorded", kind: "bool", default: true, visible: (a) => a.mode === "absolute" },
      { key: "smooth", label: "Glide between points", kind: "bool", default: false, visible: (a) => a.mode === "absolute", tip: "Moves the cursor continuously between recorded points. On for Smooth-precision recordings." },
    ],
    describe: (a) => {
      const ev: any[] = a.events ?? [];
      const dur = ev.length ? ev[ev.length - 1][1] : 0;
      const clicks = ev.filter((e) => e[0] === "d").length;
      const keys = ev.filter((e) => e[0] === "kd").length;
      return `${dur.toFixed(1)} s · ${clicks} clicks · ${keys} keys${Number(a.speed) !== 1 ? ` · ${a.speed}×` : ""}`;
    },
  },
];

export const SPECS: Record<string, Spec> = Object.fromEntries(list.map((s) => [s.type, s]));
export const PALETTE: { category: Category; items: Spec[] }[] = (["Mouse", "Keyboard", "Flow"] as Category[]).map((c) => ({
  category: c,
  items: list.filter((s) => s.category === c && s.type !== "repeat_end"),
}));

export function newAction(type: string, overrides: Record<string, any> = {}): Action {
  const a: Action = { type, enabled: true, note: "" };
  for (const f of SPECS[type].fields) {
    a[f.key] = structuredClone(f.default);
    if (f.kind === "point" && f.key2) a[f.key2] = 0;
  }
  return rawEvents(Object.assign(a, overrides));
}

export function normalize(a: any): Action {
  if (!a || !SPECS[a.type]) throw new Error(`Unknown step type: ${a?.type}`);
  return rawEvents(Object.assign(newAction(a.type), a));
}

/**
 * Recorded events can be 100k+ small arrays. They are only ever replaced as
 * a whole, never mutated, so keep them out of Vue's reactivity: no proxy per
 * event (RAM) and no deep-watch walk over them on every edit (CPU).
 */
export function rawEvents<T extends Record<string, any>>(a: T): T {
  if (Array.isArray(a.events)) markRaw(a.events);
  return a;
}

export function title(a: Action): string {
  if (a.type === "recording" && a.name) return a.name;
  return SPECS[a.type]?.label ?? a.type;
}

export function describe(a: Action): string {
  try {
    return SPECS[a.type].describe(a);
  } catch {
    return "";
  }
}

export function blockDepths(actions: Action[]): number[] {
  const out: number[] = [];
  let d = 0;
  for (const a of actions) {
    if (a.type === "repeat_end" && a.enabled) d = Math.max(0, d - 1);
    out.push(d);
    if (a.type === "repeat_start" && a.enabled) d++;
  }
  return out;
}

export function validate(actions: Action[]): string | null {
  const stack: number[] = [];
  for (let i = 0; i < actions.length; i++) {
    const a = actions[i];
    if (!a.enabled) continue;
    if (a.type === "repeat_start") stack.push(i);
    else if (a.type === "repeat_end") {
      if (!stack.length) return `Step ${i + 1}: "End repeat" has no matching "Repeat".`;
      stack.pop();
    }
  }
  if (stack.length) return `Step ${stack[stack.length - 1] + 1}: "Repeat" has no matching "End repeat".`;
  return null;
}

export interface Playback {
  repeat_mode: "times" | "forever" | "duration";
  repeat_count: number;
  duration_s: number;
  loop_delay_ms: number;
  speed: number;
}

export const DEFAULT_PLAYBACK: Playback = { repeat_mode: "times", repeat_count: 1, duration_s: 60, loop_delay_ms: 0, speed: 1 };
