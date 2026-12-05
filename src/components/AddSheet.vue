<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { Search, X } from "lucide-vue-next";
import { PALETTE } from "../lib/specs";
import { addStep, store } from "../lib/store";

const q = ref("");
const input = ref<HTMLInputElement>();
onMounted(async () => {
  await nextTick();
  input.value?.focus();
});

const groups = computed(() => {
  const s = q.value.trim().toLowerCase();
  return PALETTE.map((g) => ({
    ...g,
    items: g.items.filter((i) => !s || i.label.toLowerCase().includes(s) || i.blurb.toLowerCase().includes(s) || i.type.includes(s)),
  })).filter((g) => g.items.length);
});

function enter() {
  const first = groups.value[0]?.items[0];
  if (first) addStep(first.type);
}

const wraps = computed(() => store.selected.length > 0);
</script>

<template>
  <div class="flex max-h-[78vh] flex-col">
    <div class="flex items-center gap-2 px-4 pt-4 pb-3">
      <div class="relative flex-1">
        <Search :size="15" class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-faint" />
        <input ref="input" v-model="q" class="field h-9 pl-9" placeholder="Search steps…" @keydown.enter="enter" @keydown.esc="store.sheet = null" />
      </div>
      <button class="icon-btn" @click="store.sheet = null"><X :size="17" /></button>
    </div>
    <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4">
      <div v-for="g in groups" :key="g.category" class="mb-4 last:mb-0">
        <div class="section-title mb-2">{{ g.category }}</div>
        <div class="grid grid-cols-2 gap-1.5">
          <button
            v-for="s in g.items"
            :key="s.type"
            class="group flex items-start gap-2.5 rounded-xl border border-line bg-card/70 p-2.5 text-left transition-all duration-150 hover:-translate-y-px hover:border-line-2 hover:bg-card-2 active:translate-y-0 active:scale-[0.98]"
            @click="addStep(s.type)"
          >
            <div
              class="grid size-8 shrink-0 place-items-center rounded-[9px] transition-transform group-hover:scale-105"
              :style="{ color: s.color, background: `color-mix(in srgb, ${s.color} 14%, transparent)` }"
            >
              <component :is="s.icon" :size="16" />
            </div>
            <div class="min-w-0">
              <div class="text-[12.5px] font-semibold text-fg">
                {{ s.type === "repeat_start" && wraps ? "Repeat selection" : s.label }}
              </div>
              <div class="mt-0.5 line-clamp-2 text-[11px] leading-snug text-muted">{{ s.blurb }}</div>
            </div>
          </button>
        </div>
      </div>
      <div v-if="!groups.length" class="py-10 text-center text-[12px] text-muted">No step matches “{{ q }}”</div>
    </div>
  </div>
</template>
