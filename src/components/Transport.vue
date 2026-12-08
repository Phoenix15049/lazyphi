<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Gauge, Infinity as InfinityIcon, Pause, Play, Repeat, Square, Timer } from "lucide-vue-next";
import { api } from "../lib/api";
import { play, setPlayback, store } from "../lib/store";
import NumberField from "./ui/NumberField.vue";

const hk = computed(() => ({
  play: (store.settings?.hotkey_play ?? "f6").toUpperCase(),
  pause: (store.settings?.hotkey_pause ?? "f7").toUpperCase(),
  record: (store.settings?.hotkey_record ?? "f9").toUpperCase(),
}));

const running = computed(() => store.engine !== "idle");
const recording = computed(() => store.rec.state !== "idle");
const enabledCount = computed(() => store.actions.filter((a) => a.enabled).length);

// flash the button whose hotkey was just pressed (visual confirmation)
const flash = ref("");
watch(
  () => store.lastHotkey.at,
  () => {
    flash.value = store.lastHotkey.action;
    setTimeout(() => (flash.value = ""), 450);
  },
);

const status = computed(() => {
  if (store.rec.state === "countdown") return { tone: "warn", text: `Recording starts in ${store.rec.seconds}…` };
  if (store.rec.state === "recording") {
    const t = store.rec.seconds;
    return { tone: "rec", text: `Recording  ${String(Math.floor(t / 60)).padStart(2, "0")}:${(t % 60).toFixed(1).padStart(4, "0")}  ·  ${store.rec.count} events` };
  }
  if (store.engine === "paused") return { tone: "warn", text: "Paused" };
  if (store.engine === "running") {
    const run = store.iter.total ? `run ${store.iter.it}/${store.iter.total}` : `run ${store.iter.it}`;
    return { tone: "ok", text: `Playing${store.current >= 0 ? ` step ${store.current + 1}` : ""}  ·  ${run}` };
  }
  if (!store.actions.length) return { tone: "idle", text: "Add steps or record to get started" };
  return { tone: "idle", text: `Ready  ·  ${enabledCount.value} step${enabledCount.value === 1 ? "" : "s"}` };
});

const progress = computed(() => (store.engine !== "idle" && store.iter.total ? Math.min(1, store.iter.it / store.iter.total) : 0));

const modes: { v: "times" | "forever" | "duration"; icon: any; label: string }[] = [
  { v: "times", icon: Repeat, label: "Times" },
  { v: "forever", icon: InfinityIcon, label: "Loop" },
  { v: "duration", icon: Timer, label: "Timer" },
];
</script>

<template>
  <section class="shrink-0 px-3 pb-3">
    <div class="relative overflow-hidden rounded-2xl border border-line bg-gradient-to-b from-card-2 to-card p-3 shadow-[inset_0_1px_0_rgb(255_255_255/0.04)]">
      <!-- ambient glow while running / recording -->
      <div
        class="pointer-events-none absolute -top-16 left-1/2 h-32 w-64 -translate-x-1/2 rounded-full blur-3xl transition-opacity duration-500"
        :class="[recording ? 'bg-rec/25 opacity-100' : running ? 'bg-ok/20 opacity-100' : 'opacity-0']"
      />

      <div class="relative flex items-center gap-2">
        <!-- play / stop -->
        <button
          class="group relative flex h-11 flex-1 items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold text-white transition-all duration-200 active:scale-[0.98] disabled:opacity-40"
          :class="[
            running
              ? 'bg-gradient-to-b from-[#ff6b81] to-[#e5395a] shadow-[0_8px_24px_-8px_rgb(255_77_109/0.8),inset_0_1px_0_rgb(255_255_255/0.25)]'
              : 'bg-gradient-to-b from-[#8a6dff] to-[#6243f2] shadow-[0_8px_24px_-8px_rgb(124_92_255/0.9),inset_0_1px_0_rgb(255_255_255/0.25)] hover:brightness-110',
            flash === 'play' ? 'ring-2 ring-white/60' : '',
          ]"
          :disabled="recording || (!running && !store.actions.length)"
          @click="play()"
        >
          <component :is="running ? Square : Play" :size="16" :fill="'currentColor'" class="transition-transform group-hover:scale-110" />
          <span>{{ running ? "Stop" : "Play" }}</span>
          <span class="kbd !border-white/20 !bg-white/15 !text-white/90">{{ hk.play }}</span>
        </button>

        <!-- pause -->
        <button
          class="relative grid h-11 w-12 place-items-center rounded-xl border border-line bg-card-3/60 text-muted transition-all hover:border-line-2 hover:text-fg active:scale-95 disabled:opacity-30"
          :class="[store.engine === 'paused' ? '!border-warn/50 !text-warn' : '', flash === 'pause' ? 'ring-2 ring-white/50' : '']"
          :disabled="!running"
          :title="`Pause / resume (${hk.pause})`"
          @click="api.togglePause()"
        >
          <component :is="store.engine === 'paused' ? Play : Pause" :size="17" fill="currentColor" />
        </button>

        <!-- record -->
        <button
          class="relative flex h-11 items-center gap-2 rounded-xl border px-3.5 text-[13px] font-semibold transition-all active:scale-95 disabled:opacity-30"
          :class="[
            recording ? 'border-rec/50 bg-rec/15 text-rec' : 'border-line bg-card-3/60 text-fg hover:border-rec/40 hover:bg-rec/10',
            flash === 'record' ? 'ring-2 ring-white/50' : '',
          ]"
          :disabled="running"
          :title="`Record (${hk.record})`"
          @click="api.toggleRecord()"
        >
          <span class="relative grid size-3 place-items-center">
            <span class="size-2.5 rounded-full bg-rec" :class="recording ? 'anim-rec rounded-[3px]' : ''" />
          </span>
          <span>{{ recording ? "Stop" : "Rec" }}</span>
          <span class="kbd">{{ hk.record }}</span>
        </button>
      </div>

      <!-- status -->
      <div class="relative mt-2.5 flex h-5 items-center gap-2 px-0.5">
        <span
          class="size-1.5 shrink-0 rounded-full"
          :class="{
            'bg-ok anim-pulse-ring': status.tone === 'ok',
            'bg-rec anim-rec': status.tone === 'rec',
            'bg-warn': status.tone === 'warn',
            'bg-faint': status.tone === 'idle',
          }"
        />
        <span class="truncate text-[12px] text-muted tabular-nums">{{ status.text }}</span>
      </div>
      <div class="relative mt-1.5 h-[3px] overflow-hidden rounded-full bg-white/[0.05]">
        <div
          class="h-full rounded-full bg-gradient-to-r from-accent to-accent-2 transition-[width] duration-300"
          :style="{ width: `${progress * 100}%` }"
        />
        <div
          v-if="running && !store.iter.total"
          class="absolute inset-0 bg-[linear-gradient(90deg,transparent,rgb(124_92_255/0.7),transparent)] bg-[length:50%_100%] bg-no-repeat"
          style="animation: shimmer 1.4s linear infinite"
        />
      </div>

      <!-- run options -->
      <div class="relative mt-3 flex items-center gap-1.5">
        <div class="flex h-8 shrink-0 rounded-lg border border-line bg-bg/50 p-[3px]">
          <button
            v-for="m in modes"
            :key="m.v"
            class="flex items-center gap-1 rounded-[6px] text-[11.5px] font-medium transition-all"
            :class="store.playback.repeat_mode === m.v ? 'bg-card-3 px-2 text-fg shadow-[inset_0_1px_0_rgb(255_255_255/0.06)]' : 'px-1.5 text-muted hover:text-fg'"
            :title="store.playback.repeat_mode === m.v ? undefined : m.label"
            @click="setPlayback('repeat_mode', m.v)"
          >
            <component :is="m.icon" :size="13" class="shrink-0" />
            <span v-if="store.playback.repeat_mode === m.v">{{ m.label }}</span>
          </button>
        </div>
        <div class="min-w-0 flex-1">
          <NumberField
            v-if="store.playback.repeat_mode === 'times'"
            :model-value="store.playback.repeat_count"
            :min="1"
            suffix="×"
            title="How many times to run"
            @update:model-value="setPlayback('repeat_count', $event)"
          />
          <NumberField
            v-else-if="store.playback.repeat_mode === 'duration'"
            :model-value="store.playback.duration_s"
            :min="0.1"
            :step="5"
            float
            suffix="s"
            @update:model-value="setPlayback('duration_s', $event)"
          />
          <NumberField
            v-else
            :model-value="store.playback.loop_delay_ms"
            :step="100"
            prefix="gap"
            suffix="ms"
            @update:model-value="setPlayback('loop_delay_ms', $event)"
          />
        </div>
        <div class="flex w-[84px] shrink-0 items-center" title="Playback speed">
          <Gauge :size="14" class="mr-1 shrink-0 text-faint" />
          <NumberField
            :model-value="store.playback.speed"
            :min="0.05"
            :max="50"
            :step="0.25"
            float
            suffix="×"
            @update:model-value="setPlayback('speed', $event)"
          />
        </div>
      </div>
    </div>
  </section>
</template>
