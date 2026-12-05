<script setup lang="ts">
import { computed } from "vue";
import { CopyPlus, Crosshair, Eye, Play, Plus, Repeat, Trash2, X } from "lucide-vue-next";
import { addStep, duplicate, pickPointsFlow, remove, setSelection, store, testRows, toggleEnabled } from "../lib/store";

const multi = computed(() => store.selected.length > 1);
</script>

<template>
  <div class="relative shrink-0 border-t border-line bg-panel/80 px-3 py-2.5 backdrop-blur">
    <Transition name="fade" mode="out-in">
      <div v-if="multi" key="multi" class="flex items-center gap-1.5">
        <button class="icon-btn" title="Clear selection" @click="setSelection([])"><X :size="16" /></button>
        <span class="mr-auto text-[12.5px] font-medium text-fg">{{ store.selected.length }} selected</span>
        <button class="icon-btn" title="Test selected (Ctrl+T)" :disabled="store.engine !== 'idle'" @click="testRows()"><Play :size="15" /></button>
        <button class="icon-btn" title="Duplicate (Ctrl+D)" @click="duplicate()"><CopyPlus :size="16" /></button>
        <button class="icon-btn" title="Wrap in repeat block" @click="addStep('repeat_start')"><Repeat :size="16" /></button>
        <button class="icon-btn" title="Enable / disable (Ctrl+E)" @click="toggleEnabled()"><Eye :size="16" /></button>
        <button class="icon-btn hover:!text-rec" title="Delete (Del)" @click="remove(store.selected)"><Trash2 :size="16" /></button>
      </div>
      <div v-else key="single" class="flex items-center gap-2">
        <button class="btn-primary h-9 flex-1" @click="store.sheet = 'add'">
          <Plus :size="16" :stroke-width="2.5" />
          Add step
        </button>
        <button class="btn h-9" :disabled="store.picking || store.engine !== 'idle'" title="Click a sequence of points on screen" @click="pickPointsFlow">
          <Crosshair :size="15" />
          Pick points
        </button>
      </div>
    </Transition>
  </div>
</template>
