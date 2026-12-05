<script setup lang="ts">
import { computed, ref } from "vue";
import { Crosshair, Hand, MousePointer2, MousePointerClick, Move, X } from "lucide-vue-next";
import { BUTTONS, CURVES, newAction, type Action } from "../lib/specs";
import { insert, store } from "../lib/store";
import NumberField from "./ui/NumberField.vue";
import Segmented from "./ui/Segmented.vue";
import Switch from "./ui/Switch.vue";

const kinds = [
  { v: "click", label: "Click", icon: MousePointerClick },
  { v: "hold", label: "Hold", icon: MousePointer2 },
  { v: "move", label: "Move", icon: Move },
  { v: "path", label: "Drag path", icon: Hand },
];
const kind = ref("click");
const button = ref("left");
const clicks = ref(1);
const hold = ref(1000);
const glide = ref(0);
const curve = ref("smooth");
const wait = ref(500);
const repeat = ref(false);
const repeatCount = ref(0);

const pts = computed(() => store.pickedPoints);

function build(): Action[] {
  const out: Action[] = [];
  const common = { move_ms: glide.value, curve: curve.value };
  pts.value.forEach((p, i) => {
    const { x, y } = p;
    if (kind.value === "click") out.push(newAction("click", { button: button.value, x, y, clicks: clicks.value, ...common }));
    else if (kind.value === "hold") out.push(newAction("hold_mouse", { button: button.value, x, y, duration_ms: hold.value, ...common }));
    else if (kind.value === "move") out.push(newAction("move", { x, y, ...common }));
    else {
      if (i === 0) {
        out.push(newAction("move", { x, y }));
        out.push(newAction("mouse_down", { button: button.value, target: "current" }));
      } else out.push(newAction("move", { x, y, ...common }));
    }
    const last = i === pts.value.length - 1;
    if (wait.value > 0 && !(kind.value === "path" && last)) out.push(newAction("wait", { ms: wait.value }));
  });
  if (kind.value === "path") out.push(newAction("mouse_up", { button: button.value, target: "current" }));
  if (repeat.value) return [newAction("repeat_start", { count: repeatCount.value }), ...out, newAction("repeat_end")];
  return out;
}

function create() {
  const steps = build();
  const at = store.selected.length ? Math.max(...store.selected) + 1 : store.actions.length;
  insert(at, steps);
  store.sheet = null;
}
</script>

<template>
  <div class="flex max-h-[82vh] flex-col">
    <div class="flex items-center gap-2.5 px-4 pt-4 pb-1">
      <div class="grid size-9 place-items-center rounded-xl bg-accent-soft text-accent"><Crosshair :size="18" /></div>
      <div class="flex-1">
        <div class="text-[14px] font-semibold">{{ pts.length }} point{{ pts.length === 1 ? "" : "s" }} picked</div>
        <div class="text-[11.5px] text-muted">Choose what happens at each point</div>
      </div>
      <button class="icon-btn" @click="store.sheet = null"><X :size="17" /></button>
    </div>
    <div class="min-h-0 flex-1 overflow-y-auto px-4 py-3">
      <div class="mb-4 flex flex-wrap gap-1">
        <span v-for="(p, i) in pts" :key="i" class="rounded-md border border-line bg-card px-1.5 py-0.5 font-mono text-[10.5px] text-muted">
          <span class="text-accent">{{ i + 1 }}</span> {{ p.x }},{{ p.y }}
        </span>
      </div>

      <div class="mb-4 grid grid-cols-4 gap-1.5">
        <button
          v-for="k in kinds"
          :key="k.v"
          class="flex flex-col items-center gap-1.5 rounded-xl border py-2.5 text-[11.5px] font-medium transition-all active:scale-95"
          :class="kind === k.v ? 'border-accent/60 bg-accent-soft text-fg' : 'border-line bg-card/60 text-muted hover:border-line-2 hover:text-fg'"
          @click="kind = k.v"
        >
          <component :is="k.icon" :size="17" />
          {{ k.label }}
        </button>
      </div>

      <div class="flex flex-col gap-3.5">
        <div v-if="kind !== 'move'">
          <div class="label mb-1.5">Button</div>
          <Segmented v-model="button" :options="BUTTONS.slice(0, 3)" />
        </div>
        <div v-if="kind === 'click'">
          <div class="label mb-1.5">Clicks at each point</div>
          <NumberField v-model="clicks" :min="1" :max="100" />
        </div>
        <div v-if="kind === 'hold'">
          <div class="label mb-1.5">Hold each point for</div>
          <NumberField v-model="hold" :step="100" suffix="ms" />
        </div>
        <div class="grid grid-cols-2 gap-2">
          <div>
            <div class="label mb-1.5">Glide to point</div>
            <NumberField v-model="glide" :step="50" suffix="ms" />
          </div>
          <div>
            <div class="label mb-1.5">Then wait</div>
            <NumberField v-model="wait" :step="100" suffix="ms" />
          </div>
        </div>
        <div v-if="glide > 0">
          <div class="label mb-1.5">Curve</div>
          <Segmented v-model="curve" :options="CURVES" />
        </div>
        <div class="flex items-center justify-between rounded-xl border border-line px-3 py-2.5">
          <div>
            <div class="text-[12.5px] font-medium">Wrap in repeat block</div>
            <div class="text-[11px] text-faint">{{ repeat ? (repeatCount === 0 ? "Repeats forever" : `Repeats ${repeatCount} times`) : "Runs once per playback" }}</div>
          </div>
          <Switch v-model="repeat" />
        </div>
        <div v-if="repeat">
          <div class="label mb-1.5">Repeat count · 0 = forever</div>
          <NumberField v-model="repeatCount" suffix="×" />
        </div>
      </div>
    </div>
    <div class="flex gap-2 border-t border-line px-4 py-3">
      <button class="btn h-9 flex-1" @click="store.sheet = null">Cancel</button>
      <button class="btn-primary h-9 flex-[2]" @click="create">Create {{ build().length }} steps</button>
    </div>
  </div>
</template>
