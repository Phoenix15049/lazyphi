<script setup lang="ts">
import { Crosshair, LocateFixed } from "lucide-vue-next";
import { api } from "../../lib/api";
import { store } from "../../lib/store";
import NumberField from "../ui/NumberField.vue";

const props = defineProps<{ x: number; y: number }>();
const emit = defineEmits<{ x: [number]; y: [number]; pick: [] }>();
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="grid grid-cols-2 gap-1.5">
      <div class="relative">
        <span class="pointer-events-none absolute top-1/2 left-2.5 z-10 -translate-y-1/2 text-[10.5px] font-semibold text-faint">X</span>
        <NumberField class="[&_input]:pl-6" :model-value="props.x" :min="-100000" :max="100000" @update:model-value="emit('x', $event)" />
      </div>
      <div class="relative">
        <span class="pointer-events-none absolute top-1/2 left-2.5 z-10 -translate-y-1/2 text-[10.5px] font-semibold text-faint">Y</span>
        <NumberField class="[&_input]:pl-6" :model-value="props.y" :min="-100000" :max="100000" @update:model-value="emit('y', $event)" />
      </div>
    </div>
    <div class="grid grid-cols-[1fr_auto] gap-1.5">
      <button
        class="btn !border-accent/30 !bg-accent-soft text-fg hover:!border-accent/60"
        :disabled="store.picking || store.engine !== 'idle'"
        @click="emit('pick')"
      >
        <Crosshair :size="14" class="text-accent" />
        Pick on screen
      </button>
      <button class="btn" title="Move the cursor here to check" @click="api.moveCursor(props.x, props.y)">
        <LocateFixed :size="14" />
        Show
      </button>
    </div>
  </div>
</template>
