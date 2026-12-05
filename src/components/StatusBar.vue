<script setup lang="ts">
import { computed } from "vue";
import { Keyboard, MousePointer2 } from "lucide-vue-next";
import { store } from "../lib/store";

const hotkeysOk = computed(() => store.hotkeys.every((h) => h.ok));
</script>

<template>
  <footer class="flex h-7 shrink-0 items-center gap-3 border-t border-line bg-panel px-3 text-[11px] text-faint">
    <div class="flex items-center gap-1.5" title="Cursor position in physical screen pixels">
      <MousePointer2 :size="12" />
      <span class="font-mono tabular-nums text-muted">{{ store.cursor.x }}, {{ store.cursor.y }}</span>
    </div>
    <div class="flex items-center gap-1.5" title="Colour under the cursor">
      <span class="size-2.5 rounded-[3px] ring-1 ring-white/20" :style="{ background: store.cursor.color }" />
      <span class="font-mono uppercase text-muted">{{ store.cursor.color }}</span>
    </div>
    <div class="flex-1" />
    <span title="Display scaling of the monitor under the cursor">{{ Math.round(store.cursor.scale * 100) }}%</span>
    <button
      class="flex items-center gap-1 rounded px-1 transition-colors hover:text-fg"
      :class="hotkeysOk ? '' : 'text-warn'"
      :title="hotkeysOk ? 'Global hotkeys active' : 'A hotkey is invalid - check Settings'"
      @click="store.view = 'settings'"
    >
      <Keyboard :size="12" />
      <span class="size-1.5 rounded-full" :class="hotkeysOk ? 'bg-ok' : 'bg-warn'" />
    </button>
  </footer>
</template>
