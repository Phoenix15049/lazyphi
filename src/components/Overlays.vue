<script setup lang="ts">
import { AlertTriangle, CheckCircle2, Info } from "lucide-vue-next";
import { store } from "../lib/store";

function answer(v: "yes" | "no" | "cancel") {
  const c = store.confirm;
  store.confirm = null;
  c?.resolve(v);
}
</script>

<template>
  <!-- toasts -->
  <div class="pointer-events-none absolute inset-x-3 bottom-[88px] z-[80] flex flex-col items-center gap-1.5">
    <TransitionGroup name="sheet">
      <div
        v-for="t in store.toasts"
        :key="t.id"
        class="pointer-events-auto flex max-w-full items-start gap-2 rounded-xl border bg-card-2/95 px-3 py-2 text-[12px] shadow-[var(--shadow-pop)] backdrop-blur-xl"
        :class="t.kind === 'error' ? 'border-rec/40' : 'border-line-2'"
      >
        <AlertTriangle v-if="t.kind === 'error'" :size="15" class="mt-px shrink-0 text-rec" />
        <CheckCircle2 v-else-if="t.kind === 'ok'" :size="15" class="mt-px shrink-0 text-ok" />
        <Info v-else :size="15" class="mt-px shrink-0 text-accent" />
        <span class="leading-snug">{{ t.text }}</span>
      </div>
    </TransitionGroup>
  </div>

  <!-- confirm -->
  <Transition name="fade">
    <div v-if="store.confirm" class="absolute inset-0 z-[95] grid place-items-center bg-black/55 p-6 backdrop-blur-[2px]" @mousedown.self="answer('cancel')">
      <div class="w-full max-w-[320px] rounded-2xl border border-line-2 bg-card p-4 shadow-[var(--shadow-pop)]" @keydown.esc="answer('cancel')">
        <div class="text-[14px] font-semibold">{{ store.confirm.title }}</div>
        <p class="mt-1.5 text-[12.5px] leading-relaxed text-muted">{{ store.confirm.text }}</p>
        <div class="mt-4 flex justify-end gap-2">
          <button class="btn-ghost" @click="answer('cancel')">Cancel</button>
          <button v-if="store.confirm.no" class="btn" @click="answer('no')">{{ store.confirm.no }}</button>
          <button class="btn-primary" :class="store.confirm.danger ? '!from-[#ff6b81] !to-[#e5395a]' : ''" autofocus @click="answer('yes')">
            {{ store.confirm.yes }}
          </button>
        </div>
      </div>
    </div>
  </Transition>
</template>
