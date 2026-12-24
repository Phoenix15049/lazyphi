<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AlertTriangle, ArrowLeft, Check, Github, Globe, GraduationCap, Keyboard, Radar } from "lucide-vue-next";
import { api, type Settings } from "../lib/api";
import { captureCombo, captured } from "../lib/capture";
import { comboLabels, hotkeyError } from "../lib/keys";
import { checkForUpdate, restartAsAdmin, saveSettings, store, toast } from "../lib/store";
import NumberField from "./ui/NumberField.vue";
import Segmented from "./ui/Segmented.vue";
import Switch from "./ui/Switch.vue";

const s = store.settings!;
const set = <K extends keyof Settings>(k: K, v: Settings[K]) => {
  s[k] = v;
  saveSettings();
};

// ------------------------------------------------------------- hotkeys
const hotkeys: { key: "hotkey_play" | "hotkey_pause" | "hotkey_record"; action: string; label: string; hint: string }[] = [
  { key: "hotkey_play", action: "play", label: "Play / Stop", hint: "Start or stop playback" },
  { key: "hotkey_pause", action: "pause", label: "Pause / Resume", hint: "Pause and release held keys" },
  { key: "hotkey_record", action: "record", label: "Record", hint: "Start or stop recording" },
];
const capturing = ref("");

async function change(key: (typeof hotkeys)[number]["key"]) {
  if (capturing.value) {
    await api.cancelCapture();
    capturing.value = "";
    return;
  }
  capturing.value = key;
  try {
    const combo = await captureCombo();
    if (combo && capturing.value === key) {
      const clash = hotkeys.find((h) => h.key !== key && s[h.key] === combo);
      const bad = hotkeyError(combo);
      if (bad) toast("error", bad);
      else if (clash) toast("error", `${combo.toUpperCase()} is already used for ${clash.label}`);
      else set(key, combo);
    }
  } finally {
    capturing.value = "";
  }
}

const status = (action: string) => store.hotkeys.find((h) => h.action === action);

// --------------------------------------------------------- key tester
// One "press" collects every report that arrives within PRESS_MS: from the
// global keyboard hook, from the RegisterHotKey fallback and from this
// window's own keydown. If the window saw a key the hook missed, the hook is
// re-installed and the user is told.
const PRESS_MS = 350;
type Press = { at: number; combo: string; vk: number; hook: boolean; hotkey: boolean; win: boolean };
const testing = ref(false);
const lastKey = ref<Press | null>(null);
const hookMissed = ref(false);
let unlisten: UnlistenFn | null = null;
let checkTimer = 0;

function press(patch: Partial<Press>) {
  const now = Date.now();
  const cur = lastKey.value;
  if (cur && now - cur.at < PRESS_MS) {
    // hook reports carry the full combo; keep the most complete one
    lastKey.value = { ...cur, ...patch, combo: patch.combo && (patch.hook || !cur.hook) ? patch.combo : cur.combo, vk: patch.hook ? patch.vk! : cur.vk };
  } else {
    lastKey.value = { at: now, combo: "", vk: 0, hook: false, hotkey: false, win: false, ...patch };
    clearTimeout(checkTimer);
    checkTimer = window.setTimeout(() => {
      const p = lastKey.value;
      if (p && p.win && !p.hook) {
        hookMissed.value = true;
        api.rehook();
      }
    }, PRESS_MS);
  }
  if (patch.hook) hookMissed.value = false;
}

function domCombo(e: KeyboardEvent) {
  const parts: string[] = [];
  if (e.ctrlKey && e.key !== "Control") parts.push("ctrl");
  if (e.altKey && e.key !== "Alt") parts.push("alt");
  if (e.shiftKey && e.key !== "Shift") parts.push("shift");
  if (e.metaKey && e.key !== "Meta") parts.push("win");
  const k = e.key === " " ? "space" : e.key === "Control" ? "ctrl" : e.key === "Meta" ? "win" : e.key.length === 1 ? e.key.toLowerCase() : e.key.toLowerCase();
  parts.push(k);
  return parts.join("+");
}

function onTesterKey(e: KeyboardEvent) {
  if (e.key === "Escape") return; // still closes Settings
  // keep test presses away from the app's own shortcuts (Ctrl+S, Space, ...)
  e.preventDefault();
  e.stopPropagation();
  if (e.repeat) return;
  press({ win: true, combo: domCombo(e) });
}

async function toggleTester() {
  testing.value = !testing.value;
  if (testing.value) {
    lastKey.value = null;
    hookMissed.value = false;
    unlisten = await listen<{ combo: string; vk: number; via: string }>("key-monitor", (e) =>
      e.payload.via === "hook" ? press({ hook: true, combo: e.payload.combo, vk: e.payload.vk }) : press({ hotkey: true, combo: e.payload.combo }),
    );
    window.addEventListener("keydown", onTesterKey, true);
    await api.setKeyMonitor(true);
  } else {
    await api.setKeyMonitor(false);
    window.removeEventListener("keydown", onTesterKey, true);
    unlisten?.();
    unlisten = null;
    lastKey.value = null;
  }
}

onBeforeUnmount(() => {
  if (testing.value) api.setKeyMonitor(false);
  window.removeEventListener("keydown", onTesterKey, true);
  clearTimeout(checkTimer);
  unlisten?.();
  if (capturing.value) api.cancelCapture();
});

const precisionHint: Record<string, string> = {
  high: "Every movement the mouse reports (up to 1000/s). Most exact, largest recordings.",
  balanced: "Up to 250 samples/s. Looks identical in practice, far smaller.",
  smooth: "Keeps only the shape of the path and glides between points. Ideal for long recordings.",
};

const modeHint: Record<string, string> = {
  auto: "Raw if the mouse was steering a 3D game camera, positions otherwise.",
  absolute: "The cursor visits the same screen positions. For desktop and apps.",
  relative: "The mouse moves by the same amounts. For 3D game cameras.",
  none: "No mouse movement, only clicks and keys.",
};

const recWhat: { k: keyof Settings; label: string }[] = [
  { k: "rec_clicks", label: "Clicks" },
  { k: "rec_keys", label: "Keyboard" },
  { k: "rec_moves", label: "Cursor path" },
  { k: "rec_raw", label: "Raw motion" },
  { k: "rec_wheel", label: "Wheel" },
];
</script>

<template>
  <div class="absolute inset-x-0 top-11 bottom-7 z-30 flex flex-col bg-panel">
    <div class="flex h-14 shrink-0 items-center gap-2 border-b border-line px-2">
      <button class="icon-btn" title="Back (Esc)" @click="store.view = 'main'"><ArrowLeft :size="18" /></button>
      <div class="text-[14px] font-semibold">Settings</div>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto px-4 py-4">
      <!-- hotkeys -->
      <div class="section-title mb-2">Global hotkeys</div>
      <div class="card mb-2 divide-y divide-line">
        <div v-for="h in hotkeys" :key="h.key" class="flex items-center gap-3 px-3 py-2.5">
          <div class="min-w-0 flex-1">
            <div class="text-[12.5px] font-medium">{{ h.label }}</div>
            <div class="text-[11px] text-faint">{{ h.hint }}</div>
          </div>
          <div class="flex items-center gap-1">
            <template v-if="capturing === h.key">
              <span class="flex items-center gap-1.5 text-[11.5px] text-accent"><span class="size-1.5 animate-pulse rounded-full bg-accent" />{{ captured ? comboLabels(captured).join(" + ") : "Press keys…" }}</span>
            </template>
            <template v-else>
              <span v-for="(l, i) in comboLabels(s[h.key])" :key="i" class="kbd !h-6 !min-w-6 !text-[11px] !text-fg">{{ l }}</span>
              <Check v-if="status(h.action)?.ok" :size="13" class="ml-1 text-ok" />
              <AlertTriangle v-else :size="13" class="ml-1 text-warn" :title="status(h.action)?.error" />
            </template>
          </div>
          <button class="btn h-7 !px-2.5 text-[12px]" :class="capturing === h.key ? '!border-accent/60' : ''" @click="change(h.key)">
            {{ capturing === h.key ? "Cancel" : "Change" }}
          </button>
        </div>
      </div>
      <p class="mb-2 px-1 text-[11px] leading-relaxed text-faint">
        Does a game already use one of these? Pick any other key or combination (e.g. Pause, Scroll Lock, Ctrl+Alt+P).
        While LazyPhi runs, its hotkeys are not passed on to other programs.
      </p>

      <!-- key tester -->
      <div class="card mb-5 overflow-hidden">
        <button class="flex w-full items-center gap-3 px-3 py-2.5 text-left" @click="toggleTester">
          <div class="grid size-8 place-items-center rounded-lg bg-accent-soft text-accent"><Radar :size="16" /></div>
          <div class="min-w-0 flex-1">
            <div class="text-[12.5px] font-medium">Test your keys</div>
            <div class="text-[11px] text-faint">See exactly what LazyPhi receives when you press a key</div>
          </div>
          <Switch :model-value="testing" @update:model-value="toggleTester" />
        </button>
        <Transition name="fade">
          <div v-if="testing" class="border-t border-line px-3 py-3">
            <div class="flex h-14 items-center justify-center gap-1.5 rounded-lg border border-dashed border-line-2 bg-bg/50">
              <template v-if="lastKey">
                <span
                  v-for="(l, i) in comboLabels(lastKey.combo)"
                  :key="lastKey.at + '-' + i"
                  class="kbd !h-8 !min-w-8 !px-2 !text-[13px] !text-fg"
                  style="animation: hotkey-flash 0.6s ease-out"
                >{{ l }}</span>
                <span v-if="lastKey.vk" class="ml-2 font-mono text-[10.5px] text-faint">vk 0x{{ lastKey.vk.toString(16) }}</span>
              </template>
              <span v-else class="text-[12px] text-muted">Press any key…</span>
            </div>
            <div v-if="lastKey" class="mt-2 flex flex-wrap gap-1.5">
              <span
                v-for="p in [
                  { on: lastKey.hook, label: 'Global hook', tip: 'Works in any app, minimized or in the tray' },
                  { on: lastKey.hotkey, label: 'Hotkey backup', tip: 'Second path for F6/F7/F9 - also works over games run as administrator' },
                  { on: lastKey.win, label: 'This window', tip: 'Seen because LazyPhi has focus' },
                ]"
                :key="p.label"
                class="flex h-6 items-center gap-1 rounded-md border px-2 text-[11px] font-medium"
                :class="p.on ? 'border-ok/30 bg-ok/10 text-ok' : 'border-line text-faint'"
                :title="p.tip"
              >
                <Check v-if="p.on" :size="11" :stroke-width="3" /><span v-else class="size-1.5 rounded-full bg-current opacity-50" />{{ p.label }}
              </span>
            </div>
            <div v-if="hookMissed" class="mt-2 flex items-start gap-1.5 rounded-lg border border-warn/30 bg-warn/10 px-2.5 py-2 text-[11px] leading-snug text-warn">
              <AlertTriangle :size="13" class="mt-px shrink-0" />
              The global hook missed that key, so it was reconnected. Press it again. If this keeps happening,
              another program (often anti-cheat or a macro tool) may be blocking keyboard hooks.
            </div>
            <p class="mt-2 text-[11px] leading-relaxed text-faint">
              Hotkeys are only shown here, not run. If pressing F6 shows something else (e.g. a volume or brightness
              key), your keyboard needs <span class="kbd">Fn</span> for F-keys - or pick another hotkey above.
            </p>
          </div>
        </Transition>
      </div>

      <!-- games -->
      <div class="section-title mb-2">Games</div>
      <div class="card mb-5 divide-y divide-line">
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Game-friendly input</div><div class="text-[11px] text-faint">Presses last at least 60 ms, so games never miss one. Turn off for the fastest possible clicking.</div></div>
          <Switch :model-value="s.game_input" @update:model-value="set('game_input', $event)" />
        </label>
        <div class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Delay after clicking Play</div><div class="text-[11px] text-faint">Time to switch to the game. Hotkeys start at once.</div></div>
          <NumberField class="w-24" :model-value="s.play_delay_s" :max="60" suffix="s" @update:model-value="set('play_delay_s', $event)" />
        </div>
        <div class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1">
            <div class="text-[12.5px] font-medium">Administrator rights</div>
            <div class="text-[11px] text-faint">Needed only for games that run as administrator themselves</div>
          </div>
          <span v-if="store.admin" class="flex items-center gap-1 text-[11.5px] text-ok"><Check :size="13" />Active</span>
          <button v-else class="btn h-7 !px-2.5 text-[12px]" @click="restartAsAdmin()">Restart as admin</button>
        </div>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Always start as administrator</div><div class="text-[11px] text-faint">Windows asks for permission at every start</div></div>
          <Switch :model-value="s.run_as_admin" @update:model-value="set('run_as_admin', $event)" />
        </label>
      </div>

      <!-- window -->
      <div class="section-title mb-2">Window</div>
      <div class="card mb-5 divide-y divide-line">
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Minimize to tray</div><div class="text-[11px] text-faint">Hide in the notification area instead of the taskbar</div></div>
          <Switch :model-value="s.minimize_to_tray" @update:model-value="set('minimize_to_tray', $event)" />
        </label>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Close button keeps running</div><div class="text-[11px] text-faint">✕ hides to the tray; quit from the tray menu</div></div>
          <Switch :model-value="s.close_to_tray" @update:model-value="set('close_to_tray', $event)" />
        </label>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Always on top</div></div>
          <Switch :model-value="s.always_on_top" @update:model-value="set('always_on_top', $event)" />
        </label>
      </div>

      <!-- playback -->
      <div class="section-title mb-2">Playback</div>
      <div class="card mb-5 divide-y divide-line">
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Minimize when playing</div><div class="text-[11px] text-faint">Gets LazyPhi out of the way instantly</div></div>
          <Switch :model-value="s.hide_on_play" @update:model-value="set('hide_on_play', $event)" />
        </label>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Come back when finished</div></div>
          <Switch :model-value="s.restore_after_play" @update:model-value="set('restore_after_play', $event)" />
        </label>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Floating status pill</div><div class="text-[11px] text-faint">Small click-through indicator at the top of the screen</div></div>
          <Switch :model-value="s.show_indicator" @update:model-value="set('show_indicator', $event)" />
        </label>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Corner fail-safe</div><div class="text-[11px] text-faint">Push the mouse into the top-left corner to stop</div></div>
          <Switch :model-value="s.failsafe" @update:model-value="set('failsafe', $event)" />
        </label>
      </div>

      <!-- recording -->
      <div class="section-title mb-2">Recording</div>
      <div class="card mb-5 divide-y divide-line">
        <div class="px-3 py-2.5">
          <div class="mb-2 text-[12.5px] font-medium">Record</div>
          <div class="flex flex-wrap gap-1.5">
            <button
              v-for="r in recWhat"
              :key="r.k"
              class="flex h-7 items-center gap-1.5 rounded-lg border px-2.5 text-[11.5px] font-medium transition-all active:scale-95"
              :class="s[r.k] ? 'border-accent/50 bg-accent-soft text-fg' : 'border-line text-faint hover:text-muted'"
              @click="set(r.k, !s[r.k] as any)"
            >
              <Check v-if="s[r.k]" :size="12" />{{ r.label }}
            </button>
          </div>
        </div>
        <div class="px-3 py-2.5">
          <div class="mb-2 text-[12.5px] font-medium">New recordings replay as</div>
          <Segmented :model-value="s.rec_default_mode" :options="[['auto', 'Auto'], ['absolute', 'Positions'], ['relative', 'Raw'], ['none', 'Clicks only']]" @update:model-value="set('rec_default_mode', $event)" />
          <div class="mt-1.5 text-[11px] leading-snug text-faint">{{ modeHint[s.rec_default_mode] }}</div>
        </div>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Minimize while recording</div></div>
          <Switch :model-value="s.hide_on_record" @update:model-value="set('hide_on_record', $event)" />
        </label>
        <div class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Countdown</div></div>
          <NumberField class="w-24" :model-value="s.countdown_s" :max="30" suffix="s" @update:model-value="set('countdown_s', $event)" />
        </div>
        <div class="px-3 py-2.5">
          <div class="mb-2 text-[12.5px] font-medium">Motion precision</div>
          <Segmented
            :model-value="s.rec_precision"
            :options="[['high', 'High'], ['balanced', 'Balanced'], ['smooth', 'Smooth']]"
            @update:model-value="set('rec_precision', $event as Settings['rec_precision'])"
          />
          <div class="mt-1.5 text-[11px] leading-snug text-faint">{{ precisionHint[s.rec_precision] }}</div>
        </div>
      </div>

      <!-- updates -->
      <div class="section-title mb-2">Updates</div>
      <div class="card mb-5 divide-y divide-line">
        <div class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">LazyPhi {{ store.version }}</div><div class="text-[11px] text-faint">Updates come from GitHub and keep your settings</div></div>
          <button class="btn h-7 !px-2.5 text-[12px]" :disabled="store.update.state === 'checking' || store.update.state === 'loading'" @click="checkForUpdate(true)">
            {{ store.update.state === "checking" ? "Checking…" : "Check now" }}
          </button>
        </div>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Check at start</div></div>
          <Switch :model-value="s.check_updates" @update:model-value="set('check_updates', $event)" />
        </label>
      </div>

      <!-- help -->
      <div class="section-title mb-2">Help</div>
      <div class="card mb-6">
        <button class="flex w-full items-center gap-3 px-3 py-2.5 text-left" @click="store.onboarding = true">
          <div class="grid size-8 place-items-center rounded-lg bg-accent-soft text-accent"><GraduationCap :size="16" /></div>
          <div class="min-w-0 flex-1">
            <div class="text-[12.5px] font-medium">Quick tour</div>
            <div class="text-[11px] text-faint">The one-minute introduction from the first start</div>
          </div>
        </button>
      </div>

      <!-- about -->
      <div class="flex flex-col items-center gap-1.5 pb-3">
        <div class="flex items-center gap-1.5 text-[10.5px] text-faint">
          <Keyboard :size="11" />LazyPhi {{ store.version }} · {{ Math.round(store.cursor.scale * 100) }}% display
        </div>
        <div class="flex items-center gap-1 text-[10.5px] text-faint">
          <button class="about-link" title="github.com/Phoenix15049" @click="api.openUrl('https://github.com/Phoenix15049')">
            <Github :size="11" />Phoenix15049
          </button>
          <span class="opacity-40">·</span>
          <button class="about-link" title="inosila.com" @click="api.openUrl('https://inosila.com')">
            <Globe :size="11" />inosila.com
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
<style scoped>
@reference "../style.css";
.about-link {
  @apply flex items-center gap-1 rounded px-1.5 py-0.5 transition-colors hover:bg-white/[0.05] hover:text-fg;
}
</style>
