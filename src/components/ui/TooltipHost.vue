<script setup lang="ts">
// One app-wide tooltip. Any element with a `title` gets a dark, animated tip
// instead of the native (white, slow) one: the title is moved to data-tip on
// first hover so the browser never shows its own.
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";

const tip = ref<{ text: string; x: number; y: number; below: boolean } | null>(null);
const box = ref<HTMLElement | null>(null);
let timer = 0;
let target: HTMLElement | null = null;
let warm = 0; // after one tip was shown, the next appears without delay

function find(el: EventTarget | null): HTMLElement | null {
  let n = el as HTMLElement | null;
  while (n && n !== document.body) {
    if (n.nodeType === 1) {
      if (n.hasAttribute("title")) {
        const t = n.getAttribute("title") || "";
        n.removeAttribute("title");
        if (t) n.dataset.tip = t;
      }
      if (n.dataset?.tip) return n;
    }
    n = n.parentElement;
  }
  return null;
}

function hide() {
  clearTimeout(timer);
  if (tip.value) warm = Date.now();
  tip.value = null;
  target = null;
}

async function show(el: HTMLElement) {
  const r = el.getBoundingClientRect();
  if (!r.width && !r.height) return;
  const below = r.top < 44;
  tip.value = { text: el.dataset.tip!, x: r.left + r.width / 2, y: below ? r.bottom + 6 : r.top - 6, below };
  await nextTick();
  const b = box.value?.getBoundingClientRect();
  if (b && tip.value) {
    const half = b.width / 2;
    tip.value.x = Math.min(window.innerWidth - half - 6, Math.max(half + 6, tip.value.x));
  }
}

function over(e: MouseEvent) {
  const el = find(e.target);
  if (el === target) return;
  hide();
  if (!el) return;
  target = el;
  const delay = Date.now() - warm < 600 ? 60 : 450;
  timer = window.setTimeout(() => target === el && el.isConnected && show(el), delay);
}

onMounted(() => {
  document.addEventListener("mouseover", over, true);
  document.addEventListener("mousedown", hide, true);
  document.addEventListener("wheel", hide, { capture: true, passive: true });
  document.addEventListener("keydown", hide, true);
  document.documentElement.addEventListener("mouseleave", hide);
});
onBeforeUnmount(() => {
  document.removeEventListener("mouseover", over, true);
  document.removeEventListener("mousedown", hide, true);
  document.removeEventListener("wheel", hide, true);
  document.removeEventListener("keydown", hide, true);
});
</script>

<template>
  <Transition name="tip">
    <div
      v-if="tip"
      ref="box"
      class="pointer-events-none fixed z-[200] max-w-[260px] rounded-md border border-white/10 bg-[#1b1e29]/95 px-2 py-1 text-[11.5px] leading-snug font-medium text-fg/90 shadow-[0_8px_24px_-6px_rgb(0_0_0/0.7)] backdrop-blur-md"
      :style="{ left: tip.x + 'px', top: tip.y + 'px', transform: `translate(-50%, ${tip.below ? '0' : '-100%'})` }"
    >
      {{ tip.text }}
    </div>
  </Transition>
</template>

<style scoped>
.tip-enter-active {
  transition: opacity 0.12s ease, translate 0.12s ease;
}
.tip-leave-active {
  transition: opacity 0.08s ease;
}
.tip-enter-from {
  opacity: 0;
  translate: 0 3px;
}
.tip-leave-to {
  opacity: 0;
}
</style>
