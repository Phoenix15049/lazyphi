<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{ modelValue: string; options: [string, string][]; size?: "sm" | "md" }>();
const emit = defineEmits<{ "update:modelValue": [string] }>();
const idx = computed(() => Math.max(0, props.options.findIndex((o) => o[0] === props.modelValue)));
</script>

<template>
  <div
    class="relative grid rounded-lg border border-line bg-bg/60 p-[3px]"
    :class="size === 'sm' ? 'h-7' : 'h-8'"
    :style="{ gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }"
  >
    <div
      class="absolute top-[3px] bottom-[3px] left-[3px] rounded-[6px] bg-card-3 shadow-[0_1px_2px_rgb(0_0_0/0.4),inset_0_1px_0_rgb(255_255_255/0.06)] transition-transform duration-300 ease-[var(--ease-out-quint)]"
      :style="{ width: `calc((100% - 6px) / ${options.length})`, transform: `translateX(${idx * 100}%)` }"
    />
    <button
      v-for="o in options"
      :key="o[0]"
      class="relative z-10 truncate px-1.5 text-[11.5px] font-medium transition-colors"
      :class="o[0] === modelValue ? 'text-fg' : 'text-muted hover:text-fg'"
      @click="emit('update:modelValue', o[0])"
    >
      {{ o[1] }}
    </button>
  </div>
</template>
