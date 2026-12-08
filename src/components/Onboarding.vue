<script setup lang="ts">
// First-start tour: five short slides, each with a small looping animation.
// Shown once (settings.onboarded) and again from Settings → Help.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { ArrowLeft, ArrowRight, MousePointer2 } from "lucide-vue-next";
import { finishOnboarding, store } from "../lib/store";

const hk = computed(() => ({
  play: (store.settings?.hotkey_play ?? "f6").toUpperCase(),
  pause: (store.settings?.hotkey_pause ?? "f7").toUpperCase(),
  record: (store.settings?.hotkey_record ?? "f9").toUpperCase(),
}));

const slides = computed(() => [
  {
    scene: "welcome",
    kicker: "Welcome",
    title: "Meet LazyPhi",
    text: "Automate clicks, keys and whole workflows, for games, apps and everyday office work. Here's the one-minute tour.",
  },
  {
    scene: "points",
    kicker: "Build",
    title: "Point, click, repeat",
    text: "Pick points right on the screen, or add steps: clicks, holds, drags, keys, text, waits and loops.",
  },
  {
    scene: "record",
    kicker: "Record",
    title: "Or just show it once",
    text: `Press ${hk.value.record}, do the task, press ${hk.value.record} again. Every move, click and key is kept with its exact timing.`,
  },
  {
    scene: "keys",
    kicker: "Play",
    title: "Hotkeys work everywhere",
    text: `${hk.value.play} plays and stops, ${hk.value.pause} pauses. They work even when LazyPhi is minimized to the tray.`,
  },
  {
    scene: "safe",
    kicker: "Stay in control",
    title: "An emergency exit",
    text: "Shove the mouse into the top-left corner of the screen and playback stops instantly. Pausing releases any held keys.",
  },
]);

const i = ref(Number((window as any).__lzTourSlide ?? 0)); // dev screenshots can open a given slide
const dir = ref(1);
const last = computed(() => i.value === slides.value.length - 1);

function go(n: number) {
  if (n < 0 || n >= slides.value.length || n === i.value) return;
  dir.value = n > i.value ? 1 : -1;
  i.value = n;
}
const next = () => (last.value ? finishOnboarding() : go(i.value + 1));
const back = () => go(i.value - 1);

function onKey(e: KeyboardEvent) {
  if (e.key === "ArrowRight" || e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    next();
  } else if (e.key === "ArrowLeft") {
    e.preventDefault();
    back();
  } else if (e.key === "Escape") {
    e.preventDefault();
    finishOnboarding();
  }
}
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div class="ob-root absolute inset-0 z-[90] flex flex-col overflow-hidden bg-bg">
    <!-- slowly drifting aurora -->
    <div class="aurora a1" />
    <div class="aurora a2" />
    <div class="pointer-events-none absolute inset-0 bg-[radial-gradient(rgb(255_255_255/0.035)_1px,transparent_1px)] [background-size:18px_18px] [mask-image:radial-gradient(ellipse_at_50%_35%,black,transparent_70%)]" />

    <!-- top bar -->
    <div data-tauri-drag-region class="relative flex h-11 shrink-0 items-center justify-between px-4">
      <div data-tauri-drag-region class="font-mono text-[11px] tracking-wider text-faint tabular-nums">{{ i + 1 }} / {{ slides.length }}</div>
      <button v-if="!last" class="rounded-md px-2 py-1 text-[12px] font-medium text-muted transition-colors hover:bg-white/[0.05] hover:text-fg" @click="finishOnboarding">
        Skip
      </button>
    </div>

    <!-- slide -->
    <div class="relative min-h-0 flex-1">
      <Transition :name="dir > 0 ? 'ob-next' : 'ob-prev'">
        <div :key="i" class="absolute inset-0 flex flex-col items-center justify-center px-7 pb-10">
          <!-- scene -->
          <div class="stage-wrap ob-in" style="--d: 0ms">
            <div class="stage">
              <!-- 1 · welcome -->
              <template v-if="slides[i].scene === 'welcome'">
                <div class="ring r1" />
                <div class="ring r2" />
                <div class="ring r3" />
                <span v-for="n in 7" :key="n" class="spark" :class="'s' + n" />
                <div class="logo">
                  <MousePointer2 :size="34" :stroke-width="2.2" class="text-white drop-shadow" fill="white" />
                </div>
              </template>

              <!-- 2 · points -->
              <template v-else-if="slides[i].scene === 'points'">
                <div class="screen">
                  <svg class="absolute inset-0" viewBox="0 0 280 160">
                    <polyline points="56,104 140,48 218,99" class="trail" pathLength="1" />
                  </svg>
                  <div v-for="(p, k) in [[56, 104], [140, 48], [218, 99]]" :key="k" class="pt" :style="{ left: p[0] + 'px', top: p[1] + 'px' }">
                    <span class="ripple" :style="{ animationDelay: [0, 1.44, 2.7][k] + 's' }" />
                    <span class="dot">{{ k + 1 }}</span>
                  </div>
                  <MousePointer2 class="cursor c-points" :size="20" fill="white" :stroke-width="1.6" />
                </div>
              </template>

              <!-- 3 · record -->
              <template v-else-if="slides[i].scene === 'record'">
                <div class="screen">
                  <div class="rec-pill"><span class="rec-dot" />REC</div>
                  <svg class="absolute inset-0" viewBox="0 0 280 160">
                    <path d="M 26 128 C 70 30, 120 30, 140 84 S 214 150, 252 40" class="draw" pathLength="1" />
                  </svg>
                  <MousePointer2 class="cursor c-record" :size="20" fill="white" :stroke-width="1.6" />
                </div>
              </template>

              <!-- 4 · hotkeys -->
              <template v-else-if="slides[i].scene === 'keys'">
                <div class="flex items-end gap-3.5">
                  <div v-for="(k, n) in [[hk.play, 'Play / Stop', 'ok'], [hk.pause, 'Pause', 'warn'], [hk.record, 'Record', 'rec']]" :key="n" class="flex flex-col items-center gap-2.5">
                    <div class="keycap" :class="'tone-' + k[2]" :style="{ animationDelay: n * 0.7 + 's' }">{{ k[0] }}</div>
                    <div class="text-[10.5px] font-medium text-muted">{{ k[1] }}</div>
                  </div>
                </div>
                <div class="tray">
                  <span class="tray-dot" />
                  <span class="tray-dot" />
                  <span class="tray-app"><MousePointer2 :size="9" fill="white" class="text-white" /></span>
                  <span class="ml-auto font-mono text-[9px] text-faint">12:00</span>
                </div>
              </template>

              <!-- 5 · fail-safe -->
              <template v-else>
                <div class="screen">
                  <div class="corner" />
                  <div class="stop-badge">STOP</div>
                  <div class="steps-ghost">
                    <span v-for="n in 4" :key="n" />
                  </div>
                  <MousePointer2 class="cursor c-safe" :size="20" fill="white" :stroke-width="1.6" />
                </div>
              </template>
            </div>
          </div>

          <!-- copy -->
          <div class="ob-in mt-7 text-[11px] font-semibold tracking-[0.14em] text-accent uppercase" style="--d: 60ms">{{ slides[i].kicker }}</div>
          <h2 class="ob-in mt-2 text-center text-[22px] leading-tight font-semibold tracking-tight text-fg" style="--d: 110ms">{{ slides[i].title }}</h2>
          <p class="ob-in mt-2.5 max-w-[320px] text-center text-[13px] leading-relaxed text-muted" style="--d: 160ms">{{ slides[i].text }}</p>
        </div>
      </Transition>
    </div>

    <!-- footer -->
    <div class="relative flex shrink-0 items-center gap-3 px-5 pt-2 pb-6">
      <button class="icon-btn !size-10 disabled:opacity-0" :disabled="i === 0" title="Back" @click="back">
        <ArrowLeft :size="18" />
      </button>
      <div class="flex flex-1 items-center justify-center gap-1.5">
        <button
          v-for="(_, n) in slides"
          :key="n"
          class="h-1.5 rounded-full transition-all duration-500 ease-[cubic-bezier(0.22,1,0.36,1)]"
          :class="n === i ? 'w-6 bg-gradient-to-r from-accent to-accent-2' : 'w-1.5 bg-white/15 hover:bg-white/30'"
          :title="slides[n].kicker"
          @click="go(n)"
        />
      </div>
      <button class="btn-primary h-10 min-w-[118px] justify-center !px-4" @click="next">
        {{ last ? "Get started" : "Next" }}
        <ArrowRight :size="16" />
      </button>
    </div>
  </div>
</template>

<style scoped>
/* ---------------------------------------------------------------- shell */
.aurora {
  position: absolute;
  width: 360px;
  height: 360px;
  border-radius: 9999px;
  filter: blur(70px);
  opacity: 0.32;
  pointer-events: none;
}
.a1 {
  background: #7c5cff;
  top: -150px;
  left: -90px;
  animation: drift1 14s ease-in-out infinite alternate;
}
.a2 {
  background: #3f86ff;
  top: -110px;
  right: -140px;
  opacity: 0.22;
  animation: drift2 17s ease-in-out infinite alternate;
}
@keyframes drift1 {
  to {
    transform: translate(70px, 50px) scale(1.15);
  }
}
@keyframes drift2 {
  to {
    transform: translate(-60px, 70px) scale(0.9);
  }
}

/* staggered entrance of each slide's parts */
.ob-in {
  animation: rise 0.6s cubic-bezier(0.22, 1, 0.36, 1) both;
  animation-delay: var(--d);
}
@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(14px);
    filter: blur(4px);
  }
}

/* slide change */
.ob-next-enter-active,
.ob-next-leave-active,
.ob-prev-enter-active,
.ob-prev-leave-active {
  transition:
    opacity 0.35s cubic-bezier(0.22, 1, 0.36, 1),
    transform 0.45s cubic-bezier(0.22, 1, 0.36, 1);
}
.ob-next-enter-from,
.ob-prev-leave-to {
  opacity: 0;
  transform: translateX(40px);
}
.ob-next-leave-to,
.ob-prev-enter-from {
  opacity: 0;
  transform: translateX(-40px);
}

/* ---------------------------------------------------------------- stage */
.stage-wrap {
  padding: 1px;
  border-radius: 22px;
  background: linear-gradient(160deg, rgb(255 255 255 / 0.14), rgb(255 255 255 / 0.02) 45%, rgb(124 92 255 / 0.3));
  box-shadow:
    0 30px 60px -25px rgb(0 0 0 / 0.8),
    0 0 80px -30px rgb(124 92 255 / 0.55);
}
.stage {
  position: relative;
  width: 316px;
  height: 214px;
  border-radius: 21px;
  overflow: hidden;
  display: grid;
  place-items: center;
  background:
    radial-gradient(ellipse at 50% 0%, rgb(124 92 255 / 0.16), transparent 65%),
    linear-gradient(180deg, #151826, #0e1018);
}

/* mini screen used by several scenes */
.screen {
  position: relative;
  width: 280px;
  height: 160px;
  border-radius: 12px;
  border: 1px solid rgb(255 255 255 / 0.08);
  background:
    linear-gradient(rgb(255 255 255 / 0.025) 1px, transparent 1px) 0 0 / 20px 20px,
    linear-gradient(90deg, rgb(255 255 255 / 0.025) 1px, transparent 1px) 0 0 / 20px 20px,
    #0b0d14;
  overflow: hidden;
}
.cursor {
  position: absolute;
  left: 0;
  top: 0;
  color: #0b0d14;
  filter: drop-shadow(0 3px 6px rgb(0 0 0 / 0.6));
  z-index: 3;
}

/* ---------------------------------------------------------- 1 · welcome */
.logo {
  position: relative;
  z-index: 2;
  display: grid;
  place-items: center;
  width: 78px;
  height: 78px;
  border-radius: 24px;
  background: linear-gradient(135deg, #9b6dff, #3f86ff);
  box-shadow:
    0 18px 40px -10px rgb(124 92 255 / 0.85),
    inset 0 1px 0 rgb(255 255 255 / 0.35);
  animation: float 4s ease-in-out infinite;
}
@keyframes float {
  50% {
    transform: translateY(-7px) rotate(-3deg);
  }
}
.ring {
  position: absolute;
  border-radius: 9999px;
  border: 1px dashed rgb(124 92 255 / 0.35);
  left: 50%;
  top: 50%;
  translate: -50% -50%;
}
.r1 {
  width: 124px;
  height: 124px;
  animation: spin 18s linear infinite;
}
.r2 {
  width: 172px;
  height: 172px;
  border-color: rgb(91 140 255 / 0.22);
  animation: spin 26s linear infinite reverse;
}
.r3 {
  width: 204px;
  height: 204px;
  border-style: solid;
  border-color: rgb(255 255 255 / 0.04);
  animation: breathe 4s ease-in-out infinite;
}
@keyframes spin {
  to {
    rotate: 360deg;
  }
}
@keyframes breathe {
  50% {
    scale: 1.06;
    opacity: 0.5;
  }
}
.spark {
  position: absolute;
  width: 4px;
  height: 4px;
  border-radius: 9999px;
  background: white;
  box-shadow: 0 0 10px 2px rgb(155 109 255 / 0.9);
  animation: twinkle 2.6s ease-in-out infinite;
}
.s1 { left: 22%; top: 24%; animation-delay: 0s; }
.s2 { left: 76%; top: 20%; animation-delay: 0.6s; }
.s3 { left: 84%; top: 66%; animation-delay: 1.2s; }
.s4 { left: 16%; top: 72%; animation-delay: 1.7s; }
.s5 { left: 62%; top: 86%; animation-delay: 0.9s; }
.s6 { left: 36%; top: 12%; animation-delay: 2.1s; }
.s7 { left: 50%; top: 92%; animation-delay: 0.3s; }
@keyframes twinkle {
  0%,
  100% {
    opacity: 0;
    scale: 0.3;
  }
  50% {
    opacity: 1;
    scale: 1;
  }
}

/* ----------------------------------------------------------- 2 · points */
.trail {
  fill: none;
  stroke: rgb(124 92 255 / 0.55);
  stroke-width: 1.5;
  stroke-dasharray: 0.02 0.015;
  animation: march 1.2s linear infinite;
}
@keyframes march {
  to {
    stroke-dashoffset: -0.07;
  }
}
.pt {
  position: absolute;
  translate: -50% -50%;
  display: grid;
  place-items: center;
}
.dot {
  position: relative;
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: 9999px;
  font-size: 10px;
  font-weight: 700;
  color: white;
  background: linear-gradient(135deg, #7c5cff, #5b8cff);
  box-shadow:
    0 0 0 3px rgb(124 92 255 / 0.22),
    0 6px 14px -4px rgb(124 92 255 / 0.9);
}
.ripple {
  position: absolute;
  width: 20px;
  height: 20px;
  border-radius: 9999px;
  border: 2px solid #9b8cff;
  opacity: 0;
  animation: ripple 4.5s ease-out infinite;
}
@keyframes ripple {
  0% {
    scale: 0.6;
    opacity: 0.95;
  }
  16% {
    scale: 2.6;
    opacity: 0;
  }
  100% {
    opacity: 0;
  }
}
/* the cursor tip is the icon's top-left corner (2px inset) */
.c-points {
  animation: tour 4.5s cubic-bezier(0.65, 0, 0.35, 1) infinite;
}
@keyframes tour {
  0%,
  8% {
    transform: translate(54px, 102px);
  }
  28%,
  36% {
    transform: translate(138px, 46px);
  }
  56%,
  64% {
    transform: translate(216px, 97px);
  }
  84%,
  100% {
    transform: translate(54px, 102px);
  }
}

/* ----------------------------------------------------------- 3 · record */
.draw {
  fill: none;
  stroke: #ff6b86;
  stroke-width: 2.25;
  stroke-linecap: round;
  stroke-dasharray: 1;
  stroke-dashoffset: 1;
  filter: drop-shadow(0 0 6px rgb(255 77 109 / 0.7));
  animation: draw 3.6s cubic-bezier(0.45, 0, 0.55, 1) infinite;
}
@keyframes draw {
  0% {
    stroke-dashoffset: 1;
    opacity: 1;
  }
  75% {
    stroke-dashoffset: 0;
    opacity: 1;
  }
  92%,
  100% {
    stroke-dashoffset: 0;
    opacity: 0;
  }
}
.c-record {
  offset-path: path("M 26 128 C 70 30, 120 30, 140 84 S 214 150, 252 40");
  offset-rotate: 0deg;
  offset-anchor: 2px 2px;
  animation: follow 3.6s cubic-bezier(0.45, 0, 0.55, 1) infinite;
}
@keyframes follow {
  0% {
    offset-distance: 0%;
  }
  75%,
  100% {
    offset-distance: 100%;
  }
}
.rec-pill {
  position: absolute;
  top: 9px;
  left: 9px;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 3px 8px 3px 6px;
  border-radius: 9999px;
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.08em;
  color: #ff8fa3;
  background: rgb(255 77 109 / 0.12);
  border: 1px solid rgb(255 77 109 / 0.3);
}
.rec-dot {
  width: 6px;
  height: 6px;
  border-radius: 9999px;
  background: #ff4d6d;
  box-shadow: 0 0 8px #ff4d6d;
  animation: rec-blink 1s steps(2, jump-none) infinite;
}

/* ---------------------------------------------------------- 4 · hotkeys */
.keycap {
  display: grid;
  place-items: center;
  width: 62px;
  height: 58px;
  border-radius: 14px;
  font-family: "Cascadia Mono", Consolas, ui-monospace, monospace;
  font-size: 17px;
  font-weight: 700;
  color: #e9ebf3;
  background: linear-gradient(180deg, #2a3044, #1c2130);
  border: 1px solid rgb(255 255 255 / 0.1);
  box-shadow:
    0 5px 0 #0c0e15,
    0 12px 20px -6px rgb(0 0 0 / 0.7),
    inset 0 1px 0 rgb(255 255 255 / 0.12);
  animation: press 2.1s ease-in-out infinite;
}
.tone-ok {
  --glow: rgb(47 210 127 / 0.7);
}
.tone-warn {
  --glow: rgb(255 181 71 / 0.7);
}
.tone-rec {
  --glow: rgb(255 77 109 / 0.7);
}
@keyframes press {
  0%,
  22%,
  100% {
    transform: translateY(0);
  }
  6%,
  14% {
    transform: translateY(4px);
    box-shadow:
      0 1px 0 #0c0e15,
      0 0 26px -2px var(--glow),
      inset 0 1px 0 rgb(255 255 255 / 0.12);
    border-color: var(--glow);
  }
}
.tray {
  position: absolute;
  left: 18px;
  right: 18px;
  bottom: 14px;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 22px;
  padding: 0 9px;
  border-radius: 8px;
  background: rgb(255 255 255 / 0.04);
  border: 1px solid rgb(255 255 255 / 0.06);
}
.tray-dot {
  width: 9px;
  height: 9px;
  border-radius: 3px;
  background: rgb(255 255 255 / 0.12);
}
.tray-app {
  display: grid;
  place-items: center;
  width: 14px;
  height: 14px;
  border-radius: 4px;
  background: linear-gradient(135deg, #9b6dff, #3f86ff);
  animation: tray-glow 2.1s ease-in-out infinite;
}
@keyframes tray-glow {
  50% {
    box-shadow: 0 0 12px 1px rgb(124 92 255 / 0.9);
  }
}

/* -------------------------------------------------------- 5 · fail-safe */
.corner {
  position: absolute;
  top: -40px;
  left: -40px;
  width: 80px;
  height: 80px;
  border-radius: 9999px;
  background: radial-gradient(circle, rgb(255 77 109 / 0.75), transparent 65%);
  opacity: 0;
  animation: corner 3.4s ease-out infinite;
}
@keyframes corner {
  0%,
  52% {
    opacity: 0;
    scale: 0.5;
  }
  58% {
    opacity: 1;
    scale: 1.3;
  }
  100% {
    opacity: 0;
    scale: 1.6;
  }
}
.stop-badge {
  position: absolute;
  top: 12px;
  left: 30px;
  padding: 3px 8px;
  border-radius: 6px;
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.1em;
  color: white;
  background: #ff4d6d;
  box-shadow: 0 6px 16px -4px rgb(255 77 109 / 0.9);
  opacity: 0;
  animation: badge 3.4s cubic-bezier(0.22, 1, 0.36, 1) infinite;
}
@keyframes badge {
  0%,
  54% {
    opacity: 0;
    transform: translate(-6px, 4px) scale(0.8);
  }
  60%,
  86% {
    opacity: 1;
    transform: none;
  }
  100% {
    opacity: 0;
  }
}
.steps-ghost {
  position: absolute;
  right: 18px;
  top: 30px;
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.steps-ghost span {
  width: 108px;
  height: 16px;
  border-radius: 6px;
  background: rgb(255 255 255 / 0.05);
  border: 1px solid rgb(255 255 255 / 0.05);
  animation: steps 3.4s ease-in-out infinite;
}
.steps-ghost span:nth-child(2) {
  animation-delay: 0.15s;
}
.steps-ghost span:nth-child(3) {
  animation-delay: 0.3s;
}
.steps-ghost span:nth-child(4) {
  animation-delay: 0.45s;
}
@keyframes steps {
  0%,
  40% {
    background: rgb(47 210 127 / 0.14);
    border-color: rgb(47 210 127 / 0.25);
  }
  56%,
  100% {
    background: rgb(255 255 255 / 0.05);
    border-color: rgb(255 255 255 / 0.05);
  }
}
.c-safe {
  animation: flee 3.4s cubic-bezier(0.7, 0, 0.3, 1) infinite;
}
@keyframes flee {
  0%,
  20% {
    transform: translate(150px, 104px);
  }
  50%,
  86% {
    transform: translate(-2px, -2px);
  }
  100% {
    transform: translate(150px, 104px);
  }
}

@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
  }
}
</style>
