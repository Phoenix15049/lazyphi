<script setup lang="ts">
import { ref, watch } from "vue";
import { ChevronDown, ChevronUp } from "lucide-vue-next";

const props = withDefaults(
  defineProps<{ modelValue: number; min?: number; max?: number; step?: number; suffix?: string; prefix?: string; float?: boolean; compact?: boolean }>(),
  { min: 0, max: 1_000_000_000, step: 1, suffix: "", prefix: "", float: false, compact: false },
);
const emit = defineEmits<{ "update:modelValue": [number] }>();

const text = ref(fmt(props.modelValue));
const focused = ref(false);
watch(
  () => props.modelValue,
  (v) => {
    if (!focused.value) text.value = fmt(v);
  },
);

function fmt(v: number) {
  if (v === undefined || v === null || Number.isNaN(+v)) return "0";
  return props.float ? String(+(+v).toFixed(3)) : String(Math.round(+v));
}

function clamp(v: number) {
  v = Math.min(props.max, Math.max(props.min, v));
  return props.float ? +v.toFixed(3) : Math.round(v);
}

function commit(raw: string) {
  const v = parseFloat(raw.replace(",", "."));
  if (!Number.isNaN(v)) emit("update:modelValue", clamp(v));
}

function onInput(e: Event) {
  text.value = (e.target as HTMLInputElement).value;
  commit(text.value);
}

function bump(dir: number, e?: { shiftKey?: boolean }) {
  const mult = e?.shiftKey ? 10 : 1;
  const v = clamp((+props.modelValue || 0) + dir * props.step * mult);
  emit("update:modelValue", v);
  text.value = fmt(v);
}

function onKey(e: KeyboardEvent) {
  if (e.key === "ArrowUp") {
    e.preventDefault();
    bump(1, e);
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    bump(-1, e);
  } else if (e.key === "Enter") (e.target as HTMLInputElement).blur();
}

function onWheel(e: WheelEvent) {
  if (!focused.value) return;
  e.preventDefault();
  bump(e.deltaY < 0 ? 1 : -1, e);
}

function onBlur() {
  focused.value = false;
  text.value = fmt(props.modelValue);
}
</script>

<template>
  <div
    class="group relative flex min-w-0 items-center overflow-hidden rounded-lg border border-line bg-bg/60 transition-[border-color,box-shadow] duration-150 hover:border-line-2 focus-within:border-accent/70 focus-within:shadow-[0_0_0_3px_rgb(124_92_255/0.15)]"
    :class="compact ? 'h-7' : 'h-8'"
  >
    <span v-if="prefix" class="pointer-events-none shrink-0 pl-2 text-[11px] whitespace-nowrap text-faint">{{ prefix }}</span>
    <input
      :value="text"
      inputmode="decimal"
      size="1"
      class="h-full min-w-0 flex-1 bg-transparent font-mono text-[12.5px] tabular-nums text-fg outline-none"
      :class="[prefix ? 'pl-1.5' : 'pl-2.5', suffix ? 'pr-1' : 'pr-2']"
      @input="onInput"
      @focus="focused = true; ($event.target as HTMLInputElement).select()"
      @blur="onBlur"
      @keydown="onKey"
      @wheel="onWheel"
    />
    <span v-if="suffix" class="pointer-events-none shrink-0 pr-2 text-[11px] whitespace-nowrap text-faint">{{ suffix }}</span>
    <!-- stepper: overlays the right edge on hover, takes no layout space -->
    <div
      class="absolute inset-y-0 right-0 flex w-4 flex-col border-l border-line bg-card-2 opacity-0 transition-opacity duration-100 group-hover:opacity-100"
    >
      <button tabindex="-1" class="flex flex-1 items-center justify-center text-faint hover:bg-white/[0.06] hover:text-fg" @click="bump(1, $event)">
        <ChevronUp :size="10" :stroke-width="2.75" />
      </button>
      <button tabindex="-1" class="flex flex-1 items-center justify-center text-faint hover:bg-white/[0.06] hover:text-fg" @click="bump(-1, $event)">
        <ChevronDown :size="10" :stroke-width="2.75" />
      </button>
    </div>
  </div>
</template>
