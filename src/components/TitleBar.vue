<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronDown, FilePlus2, FolderOpen, History, Minus, Save, Settings2, X } from "lucide-vue-next";
import { api } from "../lib/api";
import { openMenuBelow, type MenuEntry } from "../lib/menu";
import { baseName, newFile, openFile, requestClose, save, saveAs, store } from "../lib/store";

const fileBtn = ref<HTMLElement>();
const name = computed(() => (store.path ? baseName(store.path).replace(/\.(lzm|json)$/i, "") : "Untitled"));

function fileMenu() {
  const recent = (store.settings?.recent_files ?? []).slice(0, 6);
  const items: MenuEntry[] = [
    { label: "New macro", icon: FilePlus2, kbd: "Ctrl+N", action: newFile },
    { label: "Open…", icon: FolderOpen, kbd: "Ctrl+O", action: () => openFile() },
    { label: "Save", icon: Save, kbd: "Ctrl+S", action: save },
    { label: "Save as…", icon: Save, kbd: "Ctrl+Shift+S", action: saveAs },
  ];
  if (recent.length) {
    items.push("sep", { header: "Recent" });
    for (const p of recent) items.push({ label: baseName(p), icon: History, action: () => openFile(p) });
  }
  openMenuBelow(fileBtn.value!, items);
}
</script>

<template>
  <header data-tauri-drag-region class="relative flex h-11 shrink-0 items-center gap-2 pr-1.5 pl-3">
    <!-- logo -->
    <div data-tauri-drag-region class="relative grid size-6 place-items-center rounded-[7px] bg-gradient-to-br from-[#9b6dff] to-[#3f86ff] shadow-[0_4px_14px_-4px_rgb(124_92_255/0.8),inset_0_1px_0_rgb(255_255_255/0.3)]">
      <svg viewBox="0 0 24 24" class="pointer-events-none size-3.5" fill="white"><path d="M6 3.5v15.2l3.9-3.7 2.6 5.6 2.6-1.2-2.6-5.5h5.3z" /></svg>
    </div>
    <button
      ref="fileBtn"
      class="group flex min-w-0 items-center gap-1.5 rounded-md px-1.5 py-1 transition-colors hover:bg-white/[0.05]"
      @click="fileMenu"
    >
      <span class="text-[13px] font-semibold tracking-tight text-fg">LazyPhi</span>
      <span class="text-faint">/</span>
      <span class="max-w-[130px] truncate text-[12.5px] text-muted group-hover:text-fg">{{ name }}</span>
      <span v-if="store.dirty" class="size-1.5 shrink-0 rounded-full bg-warn" title="Unsaved changes" />
      <ChevronDown :size="13" class="text-faint transition-transform group-hover:text-muted" />
    </button>
    <div data-tauri-drag-region class="h-full flex-1" />
    <button
      class="icon-btn"
      :class="store.view === 'settings' ? 'bg-accent-soft text-fg' : ''"
      title="Settings"
      @click="store.view = store.view === 'settings' ? 'main' : 'settings'"
    >
      <Settings2 :size="16" />
    </button>
    <button class="icon-btn" :title="store.settings?.minimize_to_tray ? 'Minimize to tray' : 'Minimize'" @click="api.minimize()">
      <Minus :size="16" />
    </button>
    <button class="icon-btn hover:!bg-rec/90 hover:!text-white" title="Close" @click="requestClose()">
      <X :size="16" />
    </button>
  </header>
</template>
