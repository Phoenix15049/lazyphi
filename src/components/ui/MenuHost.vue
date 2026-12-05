<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { closeMenu, menu, type MenuItem } from "../../lib/menu";

const el = ref<HTMLElement>();
const pos = ref({ x: 0, y: 0 });

watch(
  () => [menu.open, menu.x, menu.y],
  async () => {
    if (!menu.open) return;
    pos.value = { x: menu.x, y: menu.y };
    await nextTick();
    const r = el.value?.getBoundingClientRect();
    if (!r) return;
    let x = (menu as any).alignRight ? menu.x - r.width : menu.x;
    let y = menu.y;
    x = Math.min(Math.max(6, x), window.innerWidth - r.width - 6);
    if (y + r.height > window.innerHeight - 6) y = Math.max(6, window.innerHeight - r.height - 6);
    pos.value = { x, y };
  },
);

function run(item: MenuItem) {
  if (item.disabled) return;
  closeMenu();
  (menu as any).alignRight = false;
  item.action();
}
</script>

<template>
  <Teleport to="body">
    <div v-if="menu.open" class="fixed inset-0 z-[90]" @mousedown="closeMenu" @contextmenu.prevent="closeMenu" />
    <Transition name="pop">
      <div
        v-if="menu.open"
        ref="el"
        class="fixed z-[91] min-w-[190px] max-w-[260px] rounded-xl border border-line-2 bg-card/95 p-1 shadow-[var(--shadow-pop)] backdrop-blur-xl"
        :style="{ left: pos.x + 'px', top: pos.y + 'px' }"
        @keydown.esc="closeMenu"
      >
        <template v-for="(it, i) in menu.items" :key="i">
          <div v-if="it === 'sep'" class="my-1 h-px bg-line" />
          <div v-else-if="'header' in it" class="truncate px-2.5 pt-1.5 pb-1 text-[10.5px] font-semibold uppercase tracking-wider text-faint">
            {{ it.header }}
          </div>
          <button
            v-else
            class="flex h-8 w-full items-center gap-2.5 rounded-lg px-2.5 text-left text-[12.5px] transition-colors"
            :class="[
              it.disabled ? 'cursor-default text-faint' : it.danger ? 'text-rec hover:bg-rec/10' : 'text-fg hover:bg-white/[0.06]',
            ]"
            @click="run(it)"
          >
            <component :is="it.icon" v-if="it.icon" :size="15" class="shrink-0 opacity-80" />
            <span class="flex-1 truncate">{{ it.label }}</span>
            <span v-if="it.kbd" class="pl-3 font-mono text-[10.5px] text-faint">{{ it.kbd }}</span>
          </button>
        </template>
      </div>
    </Transition>
  </Teleport>
</template>
