<script setup lang="ts">
// The floating, click-through status pill (its own transparent window).
import { onMounted, ref } from "vue";
import { listen } from "@tauri-apps/api/event";

const s = ref({ kind: "play", title: "", detail: "", hint: "" });
const bump = ref(0);

onMounted(async () => {
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
  (document.getElementById("app") as HTMLElement).style.background = "transparent";
  await listen<typeof s.value>("indicator", (e) => {
    if (e.payload.kind !== s.value.kind) bump.value++;
    s.value = e.payload;
  });
});

const tone: Record<string, { dot: string; glow: string }> = {
  play: { dot: "bg-ok", glow: "rgb(47 210 127 / 0.55)" },
  pause: { dot: "bg-warn", glow: "rgb(255 181 71 / 0.5)" },
  rec: { dot: "bg-rec", glow: "rgb(255 77 109 / 0.6)" },
  countdown: { dot: "bg-warn", glow: "rgb(255 181 71 / 0.5)" },
  ok: { dot: "bg-ok", glow: "rgb(47 210 127 / 0.55)" },
  error: { dot: "bg-rec", glow: "rgb(255 77 109 / 0.5)" },
};
</script>

<template>
  <div class="flex h-full w-full items-start justify-center pt-1">
    <div
      :key="bump"
      class="pill flex h-11 items-center gap-3 rounded-full border border-white/10 bg-[#12141c]/92 pl-4 text-white shadow-[0_10px_30px_-8px_rgb(0_0_0/0.8)] backdrop-blur-xl"
      :class="s.hint ? 'pr-2' : 'pr-4'"
    >
      <span class="relative grid size-3 place-items-center">
        <span class="absolute size-3 rounded-full opacity-60 blur-[4px]" :class="tone[s.kind]?.dot" />
        <span class="relative size-2.5 rounded-full" :class="[tone[s.kind]?.dot, s.kind === 'rec' ? 'anim-rec' : '']" />
      </span>
      <span class="text-[13px] font-semibold tracking-tight tabular-nums">{{ s.title }}</span>
      <span class="text-[12px] text-white/55 tabular-nums">{{ s.detail }}</span>
      <span v-if="s.hint" class="ml-1 rounded-full bg-white/[0.07] px-2.5 py-1 font-mono text-[10.5px] font-semibold tracking-wide text-white/65">{{ s.hint }}</span>
    </div>
  </div>
</template>

<style scoped>
.pill {
  animation: drop 0.35s cubic-bezier(0.22, 1, 0.36, 1);
}
@keyframes drop {
  from {
    transform: translateY(-10px) scale(0.96);
    opacity: 0;
  }
}
</style>
