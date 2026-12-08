<script setup lang="ts">
import { computed, ref, shallowRef, toRaw } from "vue";
import { Eraser, Scissors, Timer, Trash2, X } from "lucide-vue-next";
import { vkName } from "../lib/keys";
import { patch, store } from "../lib/store";
import NumberField from "./ui/NumberField.vue";
import Switch from "./ui/Switch.vue";

const row = store.recordingRow;
// shallow: the list is always replaced as a whole, never mutated in place
const events = shallowRef<any[][]>(structuredClone(toRaw(store.actions[row]?.events ?? [])));
const showMoves = ref(false);
const selected = ref<Set<number>>(new Set());
const anchor = ref(-1);
const maxGap = ref(1);

const visible = computed(() => {
  const out: number[] = [];
  events.value.forEach((e, i) => {
    if (showMoves.value || (e[0] !== "m" && e[0] !== "r")) out.push(i);
  });
  return out;
});

// ---- virtual scrolling
const ROW = 30;
const scrollTop = ref(0);
const viewH = ref(400);
const viewport = ref<HTMLElement>();
const start = computed(() => Math.max(0, Math.floor(scrollTop.value / ROW) - 8));
const end = computed(() => Math.min(visible.value.length, Math.ceil((scrollTop.value + viewH.value) / ROW) + 8));
function onScroll(e: Event) {
  const el = e.target as HTMLElement;
  scrollTop.value = el.scrollTop;
  viewH.value = el.clientHeight;
}

const NAMES: Record<string, [string, string]> = {
  m: ["Move", "var(--color-c-move)"],
  r: ["Raw move", "var(--color-c-flow)"],
  d: ["Down", "var(--color-c-mouse)"],
  u: ["Up", "var(--color-c-mouse)"],
  w: ["Wheel", "var(--color-c-wait)"],
  kd: ["Key down", "var(--color-c-key)"],
  ku: ["Key up", "var(--color-c-key)"],
};

function detail(e: any[]) {
  switch (e[0]) {
    case "m":
      return `${e[2]}, ${e[3]}`;
    case "r":
      return `Δ ${e[2] >= 0 ? "+" : ""}${e[2]}, ${e[3] >= 0 ? "+" : ""}${e[3]}`;
    case "d":
    case "u":
      return `${e[2]} · ${e[3]}, ${e[4]}`;
    case "w":
      return `${e[3] ? "horizontal " : ""}${e[2] > 0 ? "+" : ""}${e[2] / 120} · ${e[4]}, ${e[5]}`;
    default:
      return vkName(e[2]);
  }
}

function click(i: number, ev: MouseEvent) {
  const s = new Set(ev.ctrlKey ? selected.value : []);
  if (ev.shiftKey && anchor.value >= 0) {
    const vi = visible.value;
    const [a, b] = [vi.indexOf(anchor.value), vi.indexOf(i)].sort((x, y) => x - y);
    for (let k = a; k <= b; k++) s.add(vi[k]);
  } else if (ev.ctrlKey && selected.value.has(i)) s.delete(i);
  else s.add(i);
  selected.value = s;
  anchor.value = i;
}

const sorted = () => [...selected.value].sort((a, b) => a - b);

function del() {
  const sel = new Set(selected.value);
  // removing a down also removes its matching up (and vice versa)
  for (const i of [...sel]) {
    const e = events.value[i];
    const pair = ({ d: "u", u: "d", kd: "ku", ku: "kd" } as Record<string, string>)[e[0]];
    if (!pair) continue;
    const fwd = e[0] === "d" || e[0] === "kd";
    for (let j = fwd ? i + 1 : i - 1; fwd ? j < events.value.length : j >= 0; j += fwd ? 1 : -1) {
      if (events.value[j][0] === pair && events.value[j][2] === e[2]) {
        sel.add(j);
        break;
      }
    }
  }
  events.value = events.value.filter((_, i) => !sel.has(i));
  selected.value = new Set();
}

function cutBefore() {
  const s = sorted();
  if (!s.length) return;
  const t0 = events.value[s[0]][1];
  events.value = events.value.slice(s[0]).map((e) => [e[0], +(e[1] - t0).toFixed(5), ...e.slice(2)]);
  selected.value = new Set();
}

function cutAfter() {
  const s = sorted();
  if (!s.length) return;
  events.value = events.value.slice(0, s[s.length - 1] + 1);
  selected.value = new Set();
}

function compress() {
  let shift = 0;
  let prev: number | null = null;
  events.value = events.value.map((e) => {
    if (prev !== null && e[1] - prev > maxGap.value) shift += e[1] - prev - maxGap.value;
    prev = e[1];
    return [e[0], +(e[1] - shift).toFixed(5), ...e.slice(2)];
  });
}

function noMoves() {
  events.value = events.value.filter((e) => e[0] !== "m" && e[0] !== "r");
  selected.value = new Set();
}

const duration = computed(() => (events.value.length ? events.value[events.value.length - 1][1] : 0));

function apply() {
  patch(row, { events: events.value });
  store.sheet = null;
}
</script>

<template>
  <div class="flex h-[86vh] flex-col">
    <div class="flex items-center gap-2 px-4 pt-4 pb-2">
      <div class="flex-1">
        <div class="text-[14px] font-semibold">Edit recording</div>
        <div class="text-[11.5px] text-muted tabular-nums">{{ events.length }} events · {{ duration.toFixed(2) }} s</div>
      </div>
      <button class="icon-btn" @click="store.sheet = null"><X :size="17" /></button>
    </div>

    <div class="flex items-center justify-between px-4 pb-2">
      <label class="flex items-center gap-2 text-[12px] text-muted"><Switch v-model="showMoves" small />Show mouse movement</label>
      <span v-if="selected.size" class="text-[11.5px] text-accent">{{ selected.size }} selected</span>
    </div>

    <div class="mx-3 min-h-0 flex-1 overflow-hidden rounded-xl border border-line bg-bg/60">
      <div class="grid grid-cols-[72px_86px_1fr] border-b border-line px-3 py-1.5 text-[10.5px] font-semibold uppercase tracking-wider text-faint">
        <span>Time</span><span>Event</span><span>Details</span>
      </div>
      <div ref="viewport" class="h-[calc(100%-29px)] overflow-y-auto" @scroll="onScroll">
        <div :style="{ height: visible.length * ROW + 'px', position: 'relative' }">
          <div
            v-for="k in end - start"
            :key="visible[start + k - 1]"
            class="absolute inset-x-0 grid cursor-default grid-cols-[72px_86px_1fr] items-center px-3 text-[12px] transition-colors"
            :class="selected.has(visible[start + k - 1]) ? 'bg-accent-soft' : 'hover:bg-white/[0.03]'"
            :style="{ top: (start + k - 1) * ROW + 'px', height: ROW + 'px' }"
            @click="click(visible[start + k - 1], $event)"
          >
            <span class="font-mono text-[11.5px] text-faint tabular-nums">{{ events[visible[start + k - 1]][1].toFixed(3) }}</span>
            <span class="font-medium" :style="{ color: NAMES[events[visible[start + k - 1]][0]]?.[1] }">{{ NAMES[events[visible[start + k - 1]][0]]?.[0] }}</span>
            <span class="truncate font-mono text-[11.5px] text-muted">{{ detail(events[visible[start + k - 1]]) }}</span>
          </div>
        </div>
        <div v-if="!visible.length" class="py-10 text-center text-[12px] text-muted">No events{{ showMoves ? "" : " (movement hidden)" }}</div>
      </div>
    </div>

    <div class="grid grid-cols-3 gap-1.5 px-3 pt-2.5">
      <button class="btn" :disabled="!selected.size" @click="del"><Trash2 :size="14" />Delete</button>
      <button class="btn" :disabled="!selected.size" title="Remove everything before the first selected event" @click="cutBefore"><Scissors :size="14" />Cut before</button>
      <button class="btn" :disabled="!selected.size" title="Remove everything after the last selected event" @click="cutAfter"><Scissors :size="14" class="-scale-x-100" />Cut after</button>
    </div>
    <div class="flex items-center gap-1.5 px-3 pt-1.5">
      <button class="btn shrink-0" @click="compress"><Timer :size="14" />Shorten pauses over</button>
      <NumberField v-model="maxGap" :min="0.05" :step="0.25" float suffix="s" class="w-24" />
      <button class="btn ml-auto shrink-0" title="Remove cursor & raw movement; clicks keep their positions" @click="noMoves"><Eraser :size="14" />No movement</button>
    </div>
    <div class="mt-2.5 flex gap-2 border-t border-line px-4 py-3">
      <button class="btn h-9 flex-1" @click="store.sheet = null">Cancel</button>
      <button class="btn-primary h-9 flex-[2]" @click="apply">Apply changes</button>
    </div>
  </div>
</template>
