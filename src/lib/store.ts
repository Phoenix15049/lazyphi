// Global app state + every operation the UI performs.
import { reactive, watch } from "vue";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { api, type HotkeyStatus, type PickedPoint, type Settings } from "./api";
import { DEFAULT_PLAYBACK, newAction, normalize, rawEvents, SPECS, validate, type Action, type Playback } from "./specs";
import { recordingToSteps } from "./convert";

export type Sheet = null | "add" | "points" | "recording";
export interface Toast {
  id: number;
  kind: "info" | "ok" | "error";
  text: string;
}
interface ConfirmReq {
  title: string;
  text: string;
  yes: string;
  no?: string;
  danger?: boolean;
  resolve: (v: "yes" | "no" | "cancel") => void;
}

export const store = reactive({
  actions: [] as Action[],
  playback: { ...DEFAULT_PLAYBACK } as Playback,
  path: null as string | null,
  dirty: false,
  selected: [] as number[],
  anchor: -1,
  editing: null as number | null,
  view: "main" as "main" | "settings",
  sheet: null as Sheet,
  pickedPoints: [] as PickedPoint[],
  recordingRow: -1,
  // runtime
  engine: "idle" as "idle" | "running" | "paused",
  current: -1,
  iter: { it: 0, total: 0 },
  rec: { state: "idle", seconds: 0, count: 0 } as { state: string; seconds: number; count: number },
  cursor: { x: 0, y: 0, color: "#000000", scale: 1 },
  settings: null as Settings | null,
  hotkeys: [] as HotkeyStatus[],
  lastHotkey: { action: "", at: 0 },
  picking: false,
  toasts: [] as Toast[],
  confirm: null as ConfirmReq | null,
  canUndo: false,
  canRedo: false,
  onboarding: false,
  version: "",
  admin: false,
  update: { state: "none", version: "", percent: 0 } as { state: "none" | "checking" | "available" | "loading"; version: string; percent: number },
});

// ================================================================== history
const undoStack: Action[][] = [];
const redoStack: Action[][] = [];
let lastKey: string | null = null;
let lastAt = 0;

const snapshot = () => store.actions.map((a) => ({ ...a }));

/** Call before every change. Edits with the same key within 1.5 s merge. */
function checkpoint(mergeKey: string | null = null) {
  const now = Date.now();
  if (mergeKey && mergeKey === lastKey && now - lastAt < 1500) {
    lastAt = now;
    return;
  }
  lastKey = mergeKey;
  lastAt = now;
  undoStack.push(snapshot());
  if (undoStack.length > 300) undoStack.shift();
  redoStack.length = 0;
  store.canUndo = true;
  store.canRedo = false;
}

function changed() {
  store.dirty = true;
}

export function undo() {
  const prev = undoStack.pop();
  if (!prev) return;
  redoStack.push(snapshot());
  store.actions = prev;
  lastKey = null;
  fixSelection();
  store.canUndo = undoStack.length > 0;
  store.canRedo = true;
  changed();
}

export function redo() {
  const next = redoStack.pop();
  if (!next) return;
  undoStack.push(snapshot());
  store.actions = next;
  lastKey = null;
  fixSelection();
  store.canUndo = true;
  store.canRedo = redoStack.length > 0;
  changed();
}

function resetHistory() {
  undoStack.length = 0;
  redoStack.length = 0;
  store.canUndo = store.canRedo = false;
  lastKey = null;
}

function fixSelection() {
  const n = store.actions.length;
  store.selected = store.selected.filter((i) => i < n);
  if (store.editing !== null && store.editing >= n) store.editing = null;
}

// ================================================================= mutation
export function insert(at: number, items: Action[], select = true) {
  checkpoint();
  at = Math.max(0, Math.min(at, store.actions.length));
  store.actions.splice(at, 0, ...items);
  if (select) setSelection(items.map((_, i) => at + i));
  changed();
}

export function remove(rows: number[]) {
  if (!rows.length) return;
  checkpoint();
  const set = new Set(rows);
  store.actions = store.actions.filter((_, i) => !set.has(i));
  const first = Math.min(...rows);
  store.editing = null;
  setSelection(store.actions.length ? [Math.min(first, store.actions.length - 1)] : []);
  changed();
}

/** Move `rows` so the block starts at index `dest` of the original list. */
export function moveRows(rows: number[], dest: number) {
  rows = [...new Set(rows)].sort((a, b) => a - b);
  if (!rows.length) return;
  checkpoint();
  const set = new Set(rows);
  const moving = rows.map((r) => store.actions[r]);
  const rest = store.actions.filter((_, i) => !set.has(i));
  dest -= rows.filter((r) => r < dest).length;
  dest = Math.max(0, Math.min(dest, rest.length));
  store.actions = [...rest.slice(0, dest), ...moving, ...rest.slice(dest)];
  setSelection(moving.map((_, i) => dest + i));
  if (store.editing !== null && set.has(store.editing)) store.editing = dest + rows.indexOf(store.editing);
  changed();
}

export function update(row: number, key: string, value: any, merge = true) {
  const a = store.actions[row];
  if (!a || a[key] === value) return;
  checkpoint(merge ? `${row}:${key}` : null);
  store.actions[row] = rawEvents({ ...a, [key]: value });
  changed();
}

export function patch(row: number, values: Record<string, any>) {
  if (!store.actions[row]) return;
  checkpoint();
  store.actions[row] = rawEvents({ ...store.actions[row], ...values });
  changed();
}

export function replaceRows(row: number, count: number, items: Action[]) {
  checkpoint();
  store.actions.splice(row, count, ...items);
  store.editing = null;
  setSelection(items.map((_, i) => row + i));
  changed();
}

export function setPlayback<K extends keyof Playback>(key: K, value: Playback[K]) {
  if (store.playback[key] === value) return;
  store.playback = { ...store.playback, [key]: value };
  changed();
}

// ================================================================ selection
export function setSelection(rows: number[]) {
  store.selected = rows;
  store.anchor = rows.length ? rows[rows.length - 1] : -1;
}

export function clickRow(i: number, e: { ctrlKey?: boolean; shiftKey?: boolean; metaKey?: boolean }) {
  if (e.shiftKey && store.anchor >= 0) {
    const [a, b] = [Math.min(store.anchor, i), Math.max(store.anchor, i)];
    store.selected = Array.from({ length: b - a + 1 }, (_, k) => a + k);
  } else if (e.ctrlKey || e.metaKey) {
    store.selected = store.selected.includes(i) ? store.selected.filter((s) => s !== i) : [...store.selected, i].sort((x, y) => x - y);
    store.anchor = i;
  } else {
    setSelection([i]);
  }
}

const insertPos = () => (store.selected.length ? Math.max(...store.selected) + 1 : store.actions.length);

// ============================================================== step ops
export async function addStep(type: string) {
  store.sheet = null;
  if (type === "repeat_start") {
    const sel = [...store.selected].sort((a, b) => a - b);
    if (sel.length) {
      // wrap the selection in a repeat block
      const first = sel[0];
      const last = sel[sel.length - 1];
      checkpoint();
      store.actions.splice(last + 1, 0, newAction("repeat_end"));
      store.actions.splice(first, 0, newAction("repeat_start"));
      setSelection([first]);
      store.editing = first;
      changed();
      return;
    }
    const at = insertPos();
    insert(at, [newAction("repeat_start"), newAction("repeat_end")]);
    setSelection([at]);
    store.editing = at;
    return;
  }
  const a = newAction(type);
  const point = SPECS[type].fields.find((f) => f.kind === "point");
  if (point) {
    a.x = store.cursor.x;
    a.y = store.cursor.y;
  }
  const at = insertPos();
  insert(at, [a]);
  store.editing = at;
  if (point) await pickFor(at, point.key, point.key2!, type === "wait_pixel");
}

export function duplicate(rows = store.selected) {
  if (!rows.length) return;
  const sorted = [...rows].sort((a, b) => a - b);
  insert(sorted[sorted.length - 1] + 1, sorted.map((r) => structuredClone({ ...store.actions[r] })));
}

export function toggleEnabled(rows = store.selected) {
  if (!rows.length) return;
  checkpoint();
  const target = !rows.every((r) => store.actions[r].enabled);
  for (const r of rows) store.actions[r] = { ...store.actions[r], enabled: target };
  changed();
}

const CLIP = "lazyphi_actions";

export async function copy(rows = store.selected) {
  if (!rows.length) return;
  const items = [...rows].sort((a, b) => a - b).map((r) => store.actions[r]);
  await navigator.clipboard.writeText(JSON.stringify({ [CLIP]: items }));
  toast("info", `Copied ${items.length} step${items.length > 1 ? "s" : ""}`);
}

export async function paste() {
  try {
    const data = JSON.parse(await navigator.clipboard.readText());
    const items = (data[CLIP] as any[]).map(normalize);
    insert(insertPos(), items);
  } catch {
    /* clipboard does not hold steps */
  }
}

export async function pickFor(row: number, kx: string, ky: string, withColor = false) {
  if (store.picking) return;
  store.picking = true;
  try {
    const p = await api.pickPoint();
    if (p && store.actions[row]) {
      const v: Record<string, any> = { [kx]: p.x, [ky]: p.y };
      if (withColor && "color" in store.actions[row]) v.color = p.color;
      patch(row, v);
    }
  } finally {
    store.picking = false;
  }
}

export async function pickPointsFlow() {
  if (store.picking) return;
  store.picking = true;
  try {
    const pts = await api.pickPoints();
    if (pts && pts.length) {
      store.pickedPoints = pts;
      store.sheet = "points";
    }
  } finally {
    store.picking = false;
  }
}

export function convertRecording(row: number) {
  const steps = recordingToSteps(store.actions[row]?.events ?? []);
  if (!steps.length) {
    toast("info", "Nothing to convert: no clicks, keys or scrolls in this recording.");
    return;
  }
  replaceRows(row, 1, steps);
  toast("ok", `Converted into ${steps.length} steps · Ctrl+Z to undo`);
}

// ================================================================= playback
export async function play() {
  if (store.engine !== "idle") return api.stop();
  const err = validate(store.actions);
  if (err) return toast("error", err);
  await runSafe(store.actions, store.actions.map((_, i) => i), store.playback);
}

export async function playFrom(row: number) {
  const sub = store.actions.slice(row);
  const err = validate(sub);
  if (err) return toast("error", "Can't start inside a repeat block from here.");
  await runSafe(sub, sub.map((_, i) => row + i), { ...store.playback, repeat_mode: "times", repeat_count: 1 });
}

export async function testRows(rows = store.selected) {
  if (!rows.length || store.engine !== "idle") return;
  const sorted = [...rows].sort((a, b) => a - b);
  const acts = sorted.map((r) => store.actions[r]);
  const err = validate(acts);
  if (err) return toast("error", err);
  await runSafe(acts, sorted, { ...DEFAULT_PLAYBACK, speed: store.playback.speed });
}

async function runSafe(actions: Action[], rows: number[], playback: Playback) {
  try {
    await api.play(actions, rows, playback, true);
  } catch (e) {
    toast("error", String(e));
  }
}

// =================================================================== files
const FILTERS = [{ name: "LazyPhi macro", extensions: ["lzm", "json"] }];

export async function confirm(title: string, text: string, yes: string, no?: string, danger = false) {
  return new Promise<"yes" | "no" | "cancel">((resolve) => {
    store.confirm = { title, text, yes, no, danger, resolve };
  });
}

async function confirmDiscard(): Promise<boolean> {
  if (!store.dirty || !store.actions.length) return true;
  const r = await confirm("Unsaved changes", "Save the current macro before continuing?", "Save", "Don't save");
  if (r === "yes") return save();
  return r === "no";
}

export async function newFile() {
  if (!(await confirmDiscard())) return;
  store.actions = [];
  store.playback = { ...DEFAULT_PLAYBACK };
  store.path = null;
  store.editing = null;
  setSelection([]);
  resetHistory();
  store.dirty = false;
}

export async function openFile(path?: string) {
  if (!(await confirmDiscard())) return;
  if (!path) {
    const p = await openDialog({ filters: FILTERS, defaultPath: store.settings?.last_dir || undefined });
    if (!p || Array.isArray(p)) return;
    path = p;
  }
  try {
    const raw = JSON.parse(await api.readFile(path));
    const data = Array.isArray(raw) ? { actions: raw } : raw;
    store.actions = (data.actions ?? []).map(normalize);
    store.playback = { ...DEFAULT_PLAYBACK, ...(data.playback ?? {}) };
    store.path = path;
    store.editing = null;
    setSelection([]);
    resetHistory();
    store.dirty = false;
    addRecent(path);
    toast("ok", `Opened ${baseName(path)}`);
  } catch (e) {
    toast("error", `Could not open file: ${e}`);
  }
}

export async function save(): Promise<boolean> {
  if (!store.path) return saveAs();
  try {
    const data = { app: "LazyPhi", version: 1, playback: store.playback, actions: store.actions };
    await api.writeFile(store.path, JSON.stringify(data));
    store.dirty = false;
    addRecent(store.path);
    toast("ok", `Saved ${baseName(store.path)}`);
    return true;
  } catch (e) {
    toast("error", `Could not save: ${e}`);
    return false;
  }
}

export async function saveAs(): Promise<boolean> {
  const p = await saveDialog({ filters: FILTERS, defaultPath: store.path ?? `${store.settings?.last_dir ? store.settings.last_dir + "\\" : ""}macro.lzm` });
  if (!p) return false;
  store.path = p;
  return save();
}

export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;

function addRecent(path: string) {
  const s = store.settings;
  if (!s) return;
  s.recent_files = [path, ...s.recent_files.filter((p) => p !== path)].slice(0, 8);
  s.last_dir = path.replace(/[\\/][^\\/]*$/, "");
  saveSettings();
}

/** Close the first-start tour and remember it was seen. */
export function finishOnboarding() {
  store.onboarding = false;
  if (store.settings && !store.settings.onboarded) {
    store.settings.onboarded = true;
    saveSettings();
  }
}

export async function saveSettings() {
  if (!store.settings) return;
  store.hotkeys = await api.setSettings({ ...store.settings });
}

export async function requestClose(fromQuit = false) {
  if (!fromQuit && store.settings?.close_to_tray) {
    await api.minimize();
    return;
  }
  if (!(await confirmDiscard())) return;
  await api.quit();
}

// ======================================================== restart & update
/** Restart with administrator rights (Windows asks for permission). */
export async function restartAsAdmin() {
  if (!(await confirmDiscard())) return;
  if (!(await api.restartAsAdmin(store.path))) toast("info", "LazyPhi keeps running without administrator rights.");
}

export async function checkForUpdate(manual = false) {
  if (store.update.state === "checking" || store.update.state === "loading") return;
  store.update.state = "checking";
  try {
    const v = await api.checkUpdate();
    store.update = { state: v ? "available" : "none", version: v ?? "", percent: 0 };
    if (!v && manual) toast("ok", "You have the latest version.");
  } catch (e) {
    store.update.state = "none";
    if (manual) toast("error", String(e)); // being offline at start is fine
  }
}

export async function installUpdate() {
  if (store.update.state !== "available" || !(await confirmDiscard())) return;
  store.update.state = "loading";
  store.update.percent = 0;
  try {
    await api.installUpdate(store.path); // the app restarts
  } catch (e) {
    store.update.state = "available";
    toast("error", String(e));
  }
}

// ================================================================== toasts
let toastId = 0;
export function toast(kind: Toast["kind"], text: string) {
  const id = ++toastId;
  store.toasts.push({ id, kind, text });
  if (store.toasts.length > 3) store.toasts.shift();
  setTimeout(() => (store.toasts = store.toasts.filter((t) => t.id !== id)), kind === "error" ? 5000 : 2600);
}

// ==================================================================== init
let syncTimer: number | undefined;

export async function init() {
  const info = await api.appInfo();
  store.version = info.version;
  store.admin = info.admin;
  store.settings = await api.getSettings();
  if (!store.settings.onboarded) store.onboarding = true;
  store.hotkeys = await api.hotkeyStatus();
  const st = await api.status();
  store.engine = st.state as any;
  store.rec.state = st.recording;

  // keep Rust's copy current so hotkeys/tray play the latest macro
  watch(
    () => [store.actions, store.playback],
    () => {
      clearTimeout(syncTimer);
      syncTimer = window.setTimeout(() => api.sync(store.actions, store.playback), 120);
    },
    { deep: true, immediate: true },
  );

  await listen<string>("engine-state", (e) => (store.engine = e.payload as any));
  await listen<number>("engine-step", (e) => {
    if (store.engine !== "idle") store.current = e.payload; // ignore a late update after stop
  });
  await listen<{ it: number; total: number }>("engine-iter", (e) => (store.iter = e.payload));
  await listen<string>("engine-finished", (e) => {
    store.current = -1;
    if (e.payload !== "Finished" && e.payload !== "Stopped") toast(e.payload.startsWith("Fail") ? "info" : "error", e.payload);
  });
  await listen<any>("rec-state", (e) => (store.rec = e.payload));
  await listen<any>("rec-done", (e) => {
    const { events, start, mode, smooth } = e.payload;
    if (!events.length) return toast("info", "Nothing was recorded.");
    const n = store.actions.filter((a) => a.type === "recording").length + 1;
    const a = newAction("recording", { events, start, mode, smooth: !!smooth, name: `Recording ${n}` });
    insert(insertPos(), [a]);
    toast("ok", `Recorded ${events.length} events`);
  });
  await listen<{ x: number; y: number; color: string; scale: number }>("cursor", (e) => (store.cursor = e.payload));
  await listen<string>("hotkey", (e) => (store.lastHotkey = { action: e.payload, at: Date.now() }));
  await listen<{ kind: Toast["kind"]; text: string }>("toast", (e) => toast(e.payload.kind, e.payload.text));
  await listen<number>("update-progress", (e) => (store.update.percent = e.payload));
  await listen("needs-admin", async () => {
    const r = await confirm(
      "This app runs as administrator",
      "Windows blocks LazyPhi's keys and clicks there unless LazyPhi is started as administrator too.",
      "Restart as admin",
    );
    if (r === "yes") restartAsAdmin();
  });
  if (info.file) openFile(info.file);
  if (store.settings.check_updates) setTimeout(() => checkForUpdate(), 1500);
  await listen("request-close", () => requestClose());
  await listen("request-quit", () => requestClose(true));
}
