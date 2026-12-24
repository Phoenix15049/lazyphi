<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { api } from "./lib/api";
import { closeMenu, menu } from "./lib/menu";
import {
  copy, duplicate, init, newFile, openFile, paste, play, redo, remove, save, saveAs, setSelection, store, testRows,
  toggleEnabled, undo, moveRows,
} from "./lib/store";
import TitleBar from "./components/TitleBar.vue";
import Transport from "./components/Transport.vue";
import UpdateBar from "./components/UpdateBar.vue";
import StepList from "./components/StepList.vue";
import BottomBar from "./components/BottomBar.vue";
import StatusBar from "./components/StatusBar.vue";
import StepEditor from "./components/StepEditor.vue";
import SettingsView from "./components/SettingsView.vue";
import AddSheet from "./components/AddSheet.vue";
import PointsSheet from "./components/PointsSheet.vue";
import RecordingSheet from "./components/RecordingSheet.vue";
import Overlays from "./components/Overlays.vue";
import MenuHost from "./components/ui/MenuHost.vue";
import TooltipHost from "./components/ui/TooltipHost.vue";
import Onboarding from "./components/Onboarding.vue";

const ready = ref(false);

onMounted(async () => {
  await init();
  ready.value = true;
  requestAnimationFrame(() => api.ready());
  window.addEventListener("keydown", onKey);
  window.addEventListener("contextmenu", (e) => e.preventDefault());
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));

function typing(e: KeyboardEvent) {
  const t = e.target as HTMLElement;
  return t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

function onKey(e: KeyboardEvent) {
  if (store.onboarding) return; // the tour handles its own keys
  const ctrl = e.ctrlKey || e.metaKey;
  const k = e.key.toLowerCase();
  // file shortcuts work everywhere
  if (ctrl && k === "s") {
    e.preventDefault();
    return e.shiftKey ? saveAs() : save();
  }
  if (ctrl && k === "o") return e.preventDefault(), openFile();
  if (ctrl && k === "n") return e.preventDefault(), newFile();

  if (e.key === "Escape") {
    if (menu.open) return closeMenu();
    if (store.confirm) return;
    if (store.sheet) return (store.sheet = null);
    if (store.editing !== null) return (store.editing = null);
    if (store.view === "settings") return (store.view = "main");
    return setSelection([]);
  }
  if (typing(e) || store.sheet || store.confirm) return;

  if (ctrl && k === "z") return e.preventDefault(), e.shiftKey ? redo() : undo();
  if (ctrl && k === "y") return e.preventDefault(), redo();
  if (store.view !== "main" || store.editing !== null) {
    if (ctrl && k === "t" && store.editing !== null) return e.preventDefault(), testRows([store.editing]);
    return;
  }
  const sel = store.selected;
  const n = store.actions.length;
  if (ctrl && k === "a") return e.preventDefault(), setSelection(store.actions.map((_, i) => i));
  if (ctrl && k === "c") return copy();
  if (ctrl && k === "x") return copy().then(() => remove(sel));
  if (ctrl && k === "v") return paste();
  if (ctrl && k === "d") return e.preventDefault(), duplicate();
  if (ctrl && k === "e") return e.preventDefault(), toggleEnabled();
  if (ctrl && k === "t") return e.preventDefault(), testRows();
  if (e.key === "Delete" || e.key === "Backspace") return remove(sel);
  if (e.key === "Enter" && sel.length === 1 && store.actions[sel[0]].type !== "repeat_end") return (store.editing = sel[0]);
  if (e.key === " " && !e.repeat) return e.preventDefault(), play();
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    const d = e.key === "ArrowDown" ? 1 : -1;
    if (ctrl && sel.length) {
      const sorted = [...sel].sort((a, b) => a - b);
      if (d < 0 && sorted[0] > 0) moveRows(sorted, sorted[0] - 1);
      if (d > 0 && sorted[sorted.length - 1] < n - 1) moveRows(sorted, sorted[sorted.length - 1] + 2);
      return;
    }
    const cur = sel.length ? (d > 0 ? Math.max(...sel) : Math.min(...sel)) : d > 0 ? -1 : n;
    const next = Math.min(n - 1, Math.max(0, cur + d));
    if (n) setSelection([next]);
  }
}
</script>

<template>
  <div class="relative flex h-full flex-col overflow-hidden bg-bg">
    <!-- subtle top glow -->
    <div class="pointer-events-none absolute -top-24 left-1/2 h-48 w-[480px] -translate-x-1/2 rounded-full bg-accent/10 blur-3xl" />
    <TitleBar />
    <template v-if="ready">
      <Transport />
      <UpdateBar />
      <StepList />
      <BottomBar />
    </template>
    <StatusBar />

    <Transition name="slide">
      <StepEditor v-if="store.editing !== null && store.view === 'main'" :key="store.editing" />
    </Transition>
    <Transition name="slide">
      <SettingsView v-if="store.view === 'settings' && store.settings" />
    </Transition>

    <!-- bottom sheets -->
    <Transition name="fade">
      <div v-if="store.sheet" class="absolute inset-0 top-11 z-40 bg-black/50 backdrop-blur-[2px]" @mousedown.self="store.sheet = null" />
    </Transition>
    <Transition name="sheet">
      <div v-if="store.sheet" class="absolute inset-x-0 bottom-0 z-50 rounded-t-2xl border-t border-line-2 bg-card shadow-[0_-20px_50px_-10px_rgb(0_0_0/0.6)]">
        <div class="mx-auto mt-2 h-1 w-10 rounded-full bg-white/15" />
        <AddSheet v-if="store.sheet === 'add'" />
        <PointsSheet v-else-if="store.sheet === 'points'" />
        <RecordingSheet v-else-if="store.sheet === 'recording'" />
      </div>
    </Transition>

    <Overlays />
    <Transition name="ob">
      <Onboarding v-if="store.onboarding && ready" />
    </Transition>
    <MenuHost />
    <TooltipHost />
  </div>
</template>
