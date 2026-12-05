<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import Sortable from "sortablejs";
import {
  CirclePlay, Copy, CopyPlus, Crosshair, EllipsisVertical, Eye, EyeOff, GripVertical, MousePointerClick, Pencil, Play,
  Redo2, Repeat, Trash2, Undo2,
} from "lucide-vue-next";
import { blockDepths, describe, SPECS, title, type Action } from "../lib/specs";
import { openMenu, type MenuEntry } from "../lib/menu";
import {
  addStep, clickRow, copy, duplicate, moveRows, paste, playFrom, redo, remove, setSelection, store,
  testRows, toggleEnabled, undo, update,
} from "../lib/store";
import { api } from "../lib/api";
import Switch from "./ui/Switch.vue";

const listEl = ref<HTMLElement>();
const scroller = ref<HTMLElement>();
const depths = computed(() => blockDepths(store.actions));

onMounted(() => {
  Sortable.create(listEl.value!, {
    handle: ".drag-handle",
    animation: 180,
    easing: "cubic-bezier(0.22, 1, 0.36, 1)",
    ghostClass: "sortable-ghost",
    chosenClass: "sortable-chosen",
    onEnd(evt) {
      const { oldIndex, newIndex, item, from } = evt;
      // put the DOM back and let Vue re-render from state
      from.removeChild(item);
      from.insertBefore(item, from.children[oldIndex!] ?? null);
      if (oldIndex === undefined || newIndex === undefined || oldIndex === newIndex) return;
      const rows = store.selected.includes(oldIndex) && store.selected.length > 1 ? store.selected : [oldIndex];
      moveRows(rows, newIndex > oldIndex ? newIndex + 1 : newIndex);
    },
  });
});

// keep the running step visible
watch(
  () => store.current,
  async (i) => {
    if (i < 0) return;
    await nextTick();
    const el = listEl.value?.children[i] as HTMLElement | undefined;
    el?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  },
);
watch(
  () => store.selected,
  async (s) => {
    if (s.length !== 1) return;
    await nextTick();
    (listEl.value?.children[s[0]] as HTMLElement | undefined)?.scrollIntoView({ block: "nearest" });
  },
);

function open(i: number) {
  setSelection([i]);
  store.editing = i;
}

function contextMenu(e: MouseEvent, i: number) {
  if (!store.selected.includes(i)) setSelection([i]);
  const n = store.selected.length;
  const a = store.actions[i];
  const items: MenuEntry[] = [
    { label: "Edit", icon: Pencil, kbd: "Enter", action: () => open(i), disabled: n > 1 },
    { label: n > 1 ? `Test ${n} steps` : "Test step", icon: Play, kbd: "Ctrl+T", action: () => testRows() },
    { label: "Play from here", icon: CirclePlay, action: () => playFrom(i) },
    "sep",
    { label: "Duplicate", icon: CopyPlus, kbd: "Ctrl+D", action: () => duplicate() },
    { label: "Copy", icon: Copy, kbd: "Ctrl+C", action: () => copy() },
    { label: "Paste below", icon: Copy, kbd: "Ctrl+V", action: () => paste() },
    { label: "Wrap in repeat", icon: Repeat, action: () => addStep("repeat_start") },
    {
      label: store.selected.every((r) => store.actions[r].enabled) ? "Disable" : "Enable",
      icon: store.selected.every((r) => store.actions[r].enabled) ? EyeOff : Eye,
      kbd: "Ctrl+E",
      action: () => toggleEnabled(),
    },
    "sep",
    { label: n > 1 ? `Delete ${n} steps` : "Delete", icon: Trash2, kbd: "Del", danger: true, action: () => remove(store.selected) },
  ];
  if (n === 1 && SPECS[a.type].fields.some((f) => f.kind === "point") && a.x !== undefined) {
    items.splice(3, 0, { label: `Show position (${a.x}, ${a.y})`, icon: Crosshair, action: () => api.moveCursor(a.x, a.y) });
  }
  openMenu(e.clientX, e.clientY, items);
}

function rowMenu(e: MouseEvent, i: number) {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  contextMenu({ clientX: r.right - 190, clientY: r.bottom + 4 } as MouseEvent, i);
}

const tint = (a: Action) => SPECS[a.type]?.color ?? "var(--color-muted)";
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <!-- header -->
    <div class="flex h-9 shrink-0 items-center gap-1 px-4">
      <span class="section-title !px-0">Steps</span>
      <span v-if="store.actions.length" class="rounded-md bg-white/[0.05] px-1.5 py-px font-mono text-[10.5px] text-muted">
        {{ store.actions.length }}
      </span>
      <div class="flex-1" />
      <button class="icon-btn !size-7" :disabled="!store.canUndo" title="Undo (Ctrl+Z)" @click="undo"><Undo2 :size="15" /></button>
      <button class="icon-btn !size-7" :disabled="!store.canRedo" title="Redo (Ctrl+Y)" @click="redo"><Redo2 :size="15" /></button>
    </div>

    <div ref="scroller" class="relative min-h-0 flex-1 overflow-y-auto px-2 pb-2" @click.self="setSelection([])">
      <!-- empty state -->
      <div v-if="!store.actions.length" class="flex h-full flex-col items-center justify-center px-8 pb-6 text-center">
        <div class="relative mb-4">
          <div class="absolute inset-0 rounded-full bg-accent/30 blur-2xl" />
          <div class="relative grid size-16 place-items-center rounded-2xl border border-line-2 bg-gradient-to-b from-card-3 to-card-2 shadow-[inset_0_1px_0_rgb(255_255_255/0.08)]">
            <MousePointerClick :size="28" class="text-accent" />
          </div>
        </div>
        <div class="text-[14px] font-semibold text-fg">Build your first macro</div>
        <p class="mt-1.5 text-[12px] leading-relaxed text-muted">
          Add steps one by one, pick a sequence of points on screen, or press
          <span class="kbd mx-0.5">{{ (store.settings?.hotkey_record ?? "f9").toUpperCase() }}</span> to record what you do.
        </p>
        <div class="mt-5 flex gap-2">
          <button class="btn hover:!border-rec/50" @click="api.toggleRecord()">
            <span class="size-2.5 rounded-full bg-rec shadow-[0_0_8px_rgb(255_77_109/0.7)]" />Record
          </button>
        </div>
      </div>

      <div ref="listEl" class="flex flex-col gap-[3px]">
        <div
          v-for="(a, i) in store.actions"
          :key="i"
          class="step-row group relative flex items-center rounded-xl border transition-[background-color,border-color,box-shadow,opacity] duration-150"
          :class="[
            store.current === i
              ? 'border-ok/50 bg-ok/[0.08] shadow-[0_0_0_3px_rgb(47_210_127/0.12)]'
              : store.selected.includes(i)
                ? 'border-accent/40 bg-accent-soft'
                : 'border-transparent hover:bg-white/[0.035]',
            a.type === 'repeat_end' ? 'h-8' : a.type === 'comment' ? 'h-9' : 'h-[50px]',
            a.enabled ? '' : 'opacity-45',
          ]"
          :style="{ marginLeft: depths[i] * 16 + 'px' }"
          @click="clickRow(i, $event)"
          @dblclick="a.type !== 'repeat_end' && open(i)"
          @contextmenu.prevent="contextMenu($event, i)"
        >
          <!-- block guide line -->
          <span
            v-for="d in depths[i]"
            :key="d"
            class="pointer-events-none absolute top-0 bottom-0 w-px bg-c-flow/25"
            :style="{ left: -16 * (depths[i] - d) - 9 + 'px' }"
          />
          <!-- handle + number -->
          <div class="drag-handle relative flex h-full w-7 shrink-0 cursor-grab items-center justify-center active:cursor-grabbing">
            <span class="font-mono text-[10.5px] text-faint tabular-nums transition-opacity group-hover:opacity-0">{{ i + 1 }}</span>
            <GripVertical :size="14" class="absolute text-muted opacity-0 transition-opacity group-hover:opacity-100" />
          </div>

          <!-- end of repeat block -->
          <template v-if="a.type === 'repeat_end'">
            <div class="flex items-center gap-2 text-[11.5px] font-medium text-c-flow/80">
              <span class="h-px w-4 bg-c-flow/40" />
              End repeat
            </div>
            <div class="flex-1" />
          </template>

          <!-- comment -->
          <template v-else-if="a.type === 'comment'">
            <div class="flex min-w-0 flex-1 items-center gap-2 pr-2">
              <span class="h-px w-3 shrink-0 bg-line-2" />
              <span class="truncate text-[11.5px] font-semibold tracking-wide text-muted uppercase">{{ a.text || "Note" }}</span>
              <span class="h-px flex-1 bg-line" />
            </div>
          </template>

          <!-- regular step -->
          <template v-else>
            <div
              class="mr-2.5 grid size-8 shrink-0 place-items-center rounded-[9px] ring-1"
              :style="{
                color: tint(a),
                background: `color-mix(in srgb, ${tint(a)} 13%, transparent)`,
                '--tw-ring-color': `color-mix(in srgb, ${tint(a)} 22%, transparent)`,
              }"
            >
              <component :is="SPECS[a.type].icon" :size="16" :stroke-width="2" />
            </div>
            <div class="min-w-0 flex-1 pr-1">
              <div class="flex items-center gap-1.5">
                <span class="truncate text-[12.5px] font-semibold text-fg" :class="a.enabled ? '' : 'line-through decoration-faint'">{{ title(a) }}</span>
                <span v-if="a.note" class="truncate rounded bg-white/[0.06] px-1.5 py-px text-[10px] text-muted">{{ a.note }}</span>
              </div>
              <div class="truncate text-[11.5px] text-muted tabular-nums">{{ describe(a) }}</div>
            </div>
          </template>

          <!-- trailing controls -->
          <div class="flex shrink-0 items-center gap-0.5 pr-2" @click.stop>
            <button
              class="icon-btn !size-7 opacity-0 transition-opacity group-hover:opacity-100"
              title="Test this step (Ctrl+T)"
              :disabled="store.engine !== 'idle'"
              @click="setSelection([i]); testRows([i])"
            >
              <Play :size="13" fill="currentColor" />
            </button>
            <button class="icon-btn !size-7 opacity-0 transition-opacity group-hover:opacity-100" @click="setSelection([i]); rowMenu($event, i)">
              <EllipsisVertical :size="15" />
            </button>
            <Switch small :model-value="a.enabled" class="ml-1" @update:model-value="update(i, 'enabled', $event, false)" />
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
:deep(.sortable-ghost) {
  opacity: 0.35;
  background: rgb(124 92 255 / 0.12);
  border-color: rgb(124 92 255 / 0.5);
}
:deep(.sortable-chosen) {
  box-shadow: 0 12px 30px -10px rgb(0 0 0 / 0.7);
}
</style>
