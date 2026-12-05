<script setup lang="ts">
import { computed } from "vue";
import { ArrowLeft, ChevronDown, CopyPlus, Info, ListTree, Play, Trash2, Wand2 } from "lucide-vue-next";
import { SPECS, title, type Field } from "../lib/specs";
import { convertRecording, duplicate, pickFor, remove, store, testRows, update } from "../lib/store";
import NumberField from "./ui/NumberField.vue";
import Segmented from "./ui/Segmented.vue";
import Switch from "./ui/Switch.vue";
import PointField from "./fields/PointField.vue";
import KeysField from "./fields/KeysField.vue";
import ColorField from "./fields/ColorField.vue";

const row = computed(() => store.editing ?? -1);
const a = computed(() => store.actions[row.value]);
const spec = computed(() => (a.value ? SPECS[a.value.type] : null));
const fields = computed(() => (spec.value && a.value ? spec.value.fields.filter((f) => !f.visible || f.visible(a.value!)) : []));

const set = (key: string, v: any) => update(row.value, key, v);

const recStats = computed(() => {
  if (a.value?.type !== "recording") return null;
  const ev: any[] = a.value.events ?? [];
  const count = (k: string) => ev.filter((e) => e[0] === k).length;
  return {
    duration: ev.length ? ev[ev.length - 1][1] : 0,
    total: ev.length,
    rows: [
      { label: "Clicks", n: count("d"), color: "var(--color-c-mouse)" },
      { label: "Keys", n: count("kd"), color: "var(--color-c-key)" },
      { label: "Moves", n: count("m"), color: "var(--color-c-move)" },
      { label: "Raw", n: count("r"), color: "var(--color-c-flow)" },
      { label: "Wheel", n: count("w"), color: "var(--color-c-wait)" },
    ],
  };
});

function close() {
  store.editing = null;
}

function del() {
  const r = row.value;
  close();
  remove([r]);
}

const help: Record<string, string> = {
  move_rel: "Moves like a real mouse would (relative). This is what turns the camera in 3D games; absolute positions don't.",
  key_press: "Sent as hardware scan codes, so games see it. Note: letters follow your active keyboard layout (A on Persian = ش). Use “Type text” for exact characters.",
  type_text: "Types the exact characters in any language. Enter and Tab become real key presses.",
  recording: "Replays everything with the original timing. Positions = desktop & apps, Raw = 3D game camera.",
  wait_pixel: "Useful to wait for a button or loading screen. Pick the pixel - its current colour is captured too.",
  repeat_start: "Every step between this and its “End repeat” runs again. 0 = forever.",
};
</script>

<template>
  <div v-if="a && spec" class="absolute inset-x-0 top-11 bottom-7 z-30 flex flex-col bg-panel">
    <!-- header -->
    <div class="flex h-14 shrink-0 items-center gap-2 border-b border-line px-2">
      <button class="icon-btn" title="Back (Esc)" @click="close"><ArrowLeft :size="18" /></button>
      <div
        class="grid size-8 shrink-0 place-items-center rounded-[9px] ring-1"
        :style="{ color: spec.color, background: `color-mix(in srgb, ${spec.color} 14%, transparent)`, '--tw-ring-color': `color-mix(in srgb, ${spec.color} 25%, transparent)` }"
      >
        <component :is="spec.icon" :size="16" />
      </div>
      <div class="min-w-0 flex-1 leading-tight">
        <div class="truncate text-[13.5px] font-semibold">{{ title(a) }}</div>
        <div class="text-[11px] text-faint">Step {{ row + 1 }} of {{ store.actions.length }}</div>
      </div>
      <button class="btn h-8 !px-2.5" :disabled="store.engine !== 'idle'" title="Run just this step (Ctrl+T)" @click="testRows([row])">
        <Play :size="13" fill="currentColor" />
        Test
      </button>
      <button class="icon-btn" title="Duplicate" @click="duplicate([row])"><CopyPlus :size="16" /></button>
      <button class="icon-btn hover:!text-rec" title="Delete" @click="del"><Trash2 :size="16" /></button>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto px-4 py-4">
      <p v-if="help[a.type] || spec.blurb" class="mb-4 flex gap-2 rounded-xl border border-line bg-card/60 px-3 py-2.5 text-[11.5px] leading-relaxed text-muted">
        <Info :size="14" class="mt-0.5 shrink-0 text-accent" />
        <span>{{ help[a.type] ?? spec.blurb }}</span>
      </p>

      <!-- recording name -->
      <div v-if="a.type === 'recording'" class="mb-3.5">
        <div class="label mb-1.5">Name</div>
        <input class="field" :value="a.name ?? ''" placeholder="Recording" @input="set('name', ($event.target as HTMLInputElement).value)" />
      </div>

      <TransitionGroup tag="div" name="fade" class="flex flex-col gap-3.5">
        <div v-for="f in fields" :key="f.key">
          <div class="mb-1.5">
            <div class="label">{{ f.label }}</div>
            <div v-if="f.tip" class="mt-0.5 text-[11px] leading-snug text-faint">{{ f.tip }}</div>
          </div>
          <NumberField
            v-if="f.kind === 'int' || f.kind === 'float'"
            :model-value="a[f.key]"
            :min="f.min ?? 0"
            :max="f.max ?? 1e9"
            :step="f.step ?? 1"
            :float="f.kind === 'float'"
            :suffix="f.suffix"
            @update:model-value="set(f.key, $event)"
          />
          <Switch v-else-if="f.kind === 'bool'" :model-value="!!a[f.key]" @update:model-value="set(f.key, $event)" />
          <Segmented
            v-else-if="f.kind === 'choice' && f.segmented"
            :model-value="a[f.key]"
            :options="f.choices!"
            @update:model-value="set(f.key, $event)"
          />
          <div v-else-if="f.kind === 'choice'" class="relative">
            <select class="field appearance-none pr-8" :value="a[f.key]" @change="set(f.key, ($event.target as HTMLSelectElement).value)">
              <option v-for="c in f.choices" :key="c[0]" :value="c[0]">{{ c[1] }}</option>
            </select>
            <ChevronDown :size="14" class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-faint" />
          </div>
          <PointField
            v-else-if="f.kind === 'point'"
            :x="a[f.key]"
            :y="a[f.key2!]"
            @x="set(f.key, $event)"
            @y="set(f.key2!, $event)"
            @pick="pickFor(row, f.key, f.key2!, a.type === 'wait_pixel')"
          />
          <KeysField v-else-if="f.kind === 'keys'" :model-value="a[f.key]" @update:model-value="set(f.key, $event)" />
          <ColorField v-else-if="f.kind === 'color'" :model-value="a[f.key]" @update:model-value="set(f.key, $event)" @pick="pickFor(row, 'x', 'y', true)" />
          <input v-else-if="f.kind === 'text'" class="field" :value="a[f.key]" @input="set(f.key, ($event.target as HTMLInputElement).value)" />
          <textarea
            v-else-if="f.kind === 'multiline'"
            class="field !h-28 resize-none py-2 leading-relaxed"
            :value="a[f.key]"
            placeholder="Text to type…"
            @input="set(f.key, ($event.target as HTMLTextAreaElement).value)"
          />
        </div>
      </TransitionGroup>

      <!-- recording tools -->
      <div v-if="recStats" class="mt-5 rounded-xl border border-line bg-card/60 p-3">
        <div class="mb-2.5 flex items-baseline justify-between">
          <span class="text-[12px] font-semibold">{{ recStats.duration.toFixed(2) }} s</span>
          <span class="text-[11px] text-faint">{{ recStats.total }} events</span>
        </div>
        <div class="mb-3 flex h-1.5 overflow-hidden rounded-full bg-white/[0.04]">
          <div
            v-for="r in recStats.rows.filter((r) => r.n)"
            :key="r.label"
            :style="{ width: `${(r.n / Math.max(1, recStats.total)) * 100}%`, background: r.color }"
          />
        </div>
        <div class="mb-3 grid grid-cols-5 gap-1 text-center">
          <div v-for="r in recStats.rows" :key="r.label">
            <div class="font-mono text-[12px] text-fg tabular-nums">{{ r.n }}</div>
            <div class="text-[10px] text-faint">{{ r.label }}</div>
          </div>
        </div>
        <div class="grid grid-cols-2 gap-1.5">
          <button class="btn" @click="store.recordingRow = row; store.sheet = 'recording'"><ListTree :size="14" />Edit events</button>
          <button class="btn" @click="convertRecording(row)"><Wand2 :size="14" />To steps</button>
        </div>
      </div>

      <div class="mt-5">
        <div class="label mb-1.5">Note</div>
        <input class="field" :value="a.note" placeholder="Optional label shown in the list" @input="set('note', ($event.target as HTMLInputElement).value)" />
      </div>
      <div class="mt-4 flex items-center justify-between rounded-xl border border-line px-3 py-2.5">
        <div>
          <div class="text-[12.5px] font-medium">Enabled</div>
          <div class="text-[11px] text-faint">Disabled steps are skipped</div>
        </div>
        <Switch :model-value="a.enabled" @update:model-value="update(row, 'enabled', $event, false)" />
      </div>
    </div>
  </div>
</template>
