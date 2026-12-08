<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, Keyboard, MousePointer2, Pipette } from "lucide-vue-next";
import { api } from "../lib/api";
import { store, toast } from "../lib/store";

const hotkeysOk = computed(() => store.hotkeys.every((h) => h.ok));

// eyedropper: pick any pixel, its hex code goes to the clipboard
const copied = ref<string | null>(null);
let copiedTimer = 0;
async function eyedropper() {
  if (store.engine !== "idle" || store.rec.state !== "idle") return;
  const r = await api.pickColor();
  if (!r) return;
  if (!r.copied) return toast("error", `Picked ${r.color}, but the clipboard is busy - try again.`);
  copied.value = r.color;
  clearTimeout(copiedTimer);
  copiedTimer = window.setTimeout(() => (copied.value = null), 2500);
  toast("ok", `${r.color} copied to clipboard`);
}
</script>

<template>
  <footer class="flex h-7 shrink-0 items-center gap-3 border-t border-line bg-panel px-3 text-[11px] text-faint">
    <div class="flex items-center gap-1.5" title="Cursor position in physical screen pixels">
      <MousePointer2 :size="12" />
      <span class="font-mono tabular-nums text-muted">{{ store.cursor.x }}, {{ store.cursor.y }}</span>
    </div>
    <div class="flex items-center gap-1.5" title="Colour under the cursor">
      <span class="size-2.5 rounded-[3px] ring-1 ring-white/20" :style="{ background: copied ?? store.cursor.color }" />
      <span class="font-mono uppercase" :class="copied ? 'text-ok' : 'text-muted'">{{ copied ?? store.cursor.color }}</span>
    </div>
    <button
      class="-ml-1.5 flex h-5 items-center gap-1 rounded px-1 transition-colors hover:bg-white/[0.06] hover:text-fg disabled:opacity-40"
      :class="copied ? 'text-ok' : ''"
      :disabled="store.engine !== 'idle' || store.rec.state !== 'idle'"
      title="Eyedropper - pick a colour from the screen and copy its hex code"
      @click="eyedropper"
    >
      <Check v-if="copied" :size="12" :stroke-width="2.5" />
      <Pipette v-else :size="12" />
    </button>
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
