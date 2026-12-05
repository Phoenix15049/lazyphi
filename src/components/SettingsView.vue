<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { AlertTriangle, ArrowLeft, Check, Keyboard, Radar } from "lucide-vue-next";
import { api, type Settings } from "../lib/api";
import { comboLabels } from "../lib/keys";
import { saveSettings, store, toast } from "../lib/store";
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
    const combo = await api.captureKey();
    if (combo && capturing.value === key) {
      const clash = hotkeys.find((h) => h.key !== key && s[h.key] === combo);
      if (clash) toast("error", `${combo.toUpperCase()} is already used for ${clash.label}`);
      else set(key, combo);
    }
  } finally {
    capturing.value = "";
  }
}

const status = (action: string) => store.hotkeys.find((h) => h.action === action);

// --------------------------------------------------------- key tester
const testing = ref(false);
const lastKey = ref<{ combo: string; vk: number; at: number } | null>(null);
let unlisten: UnlistenFn | null = null;

async function toggleTester() {
  testing.value = !testing.value;
  await api.setKeyMonitor(testing.value);
  if (testing.value) {
    unlisten = await listen<{ combo: string; vk: number }>("key-monitor", (e) => (lastKey.value = { ...e.payload, at: Date.now() }));
  } else {
    unlisten?.();
    lastKey.value = null;
  }
}

onBeforeUnmount(() => {
  if (testing.value) api.setKeyMonitor(false);
  unlisten?.();
  if (capturing.value) api.cancelCapture();
});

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
              <span class="flex items-center gap-1.5 text-[11.5px] text-accent"><span class="size-1.5 animate-pulse rounded-full bg-accent" />Press keys…</span>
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
                <span class="ml-2 font-mono text-[10.5px] text-faint">vk 0x{{ lastKey.vk.toString(16) }}</span>
              </template>
              <span v-else class="text-[12px] text-muted">Press any key…</span>
            </div>
            <p class="mt-2 text-[11px] leading-relaxed text-faint">
              If pressing F6 shows something else (e.g. a volume or brightness key), your keyboard needs
              <span class="kbd">Fn</span> for F-keys - or pick another hotkey above.
            </p>
          </div>
        </Transition>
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
          <Segmented :model-value="s.rec_default_mode" :options="[['absolute', 'Positions'], ['relative', 'Raw (games)'], ['none', 'Clicks only']]" @update:model-value="set('rec_default_mode', $event)" />
        </div>
        <label class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Minimize while recording</div></div>
          <Switch :model-value="s.hide_on_record" @update:model-value="set('hide_on_record', $event)" />
        </label>
        <div class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Countdown</div></div>
          <NumberField class="w-24" :model-value="s.countdown_s" :max="30" suffix="s" @update:model-value="set('countdown_s', $event)" />
        </div>
        <div class="flex items-center gap-3 px-3 py-2.5">
          <div class="flex-1"><div class="text-[12.5px] font-medium">Cursor sampling</div><div class="text-[11px] text-faint">0 = every event (max precision)</div></div>
          <NumberField class="w-24" :model-value="s.rec_move_interval_ms" :max="1000" suffix="ms" @update:model-value="set('rec_move_interval_ms', $event)" />
        </div>
      </div>

      <div class="flex items-center justify-center gap-2 pb-2 text-[11px] text-faint">
        <Keyboard :size="12" />LazyPhi 2.0 · physical-pixel precision · {{ Math.round(store.cursor.scale * 100) }}% display
      </div>
    </div>
  </div>
</template>
