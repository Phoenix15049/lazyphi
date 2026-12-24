<script setup lang="ts">
import { computed, ref } from "vue";
import { Download, X } from "lucide-vue-next";
import { api } from "../lib/api";
import { installUpdate, store } from "../lib/store";

const later = ref("");
const loading = computed(() => store.update.state === "loading");
const visible = computed(() => loading.value || (store.update.state === "available" && later.value !== store.update.version));
const notes = () => api.openUrl(`https://github.com/Phoenix15049/lazyphi/releases/tag/v${store.update.version}`);
</script>

<template>
  <Transition name="fade">
    <div v-if="visible" class="relative mx-3 mb-2 flex shrink-0 items-center gap-2.5 overflow-hidden rounded-xl border border-accent/40 bg-accent-soft px-3 py-2">
      <Download :size="16" class="shrink-0 text-accent" />
      <div class="min-w-0 flex-1 leading-tight">
        <div class="text-[12.5px] font-semibold">{{ loading ? "Updating" : "Update available" }} · {{ store.update.version }}</div>
        <div v-if="loading" class="text-[11px] text-muted tabular-nums">{{ store.update.percent < 100 ? `Downloading… ${store.update.percent}%` : "Restarting…" }}</div>
        <button v-else class="text-[11px] text-muted underline-offset-2 hover:text-fg hover:underline" @click="notes">What's new</button>
      </div>
      <template v-if="!loading">
        <button class="btn-primary h-7 !px-3 text-[12px]" :disabled="store.engine !== 'idle' || store.rec.state !== 'idle'" @click="installUpdate">Update</button>
        <button class="icon-btn !size-7" title="Later" @click="later = store.update.version"><X :size="15" /></button>
      </template>
      <div v-else class="absolute bottom-0 left-0 h-0.5 bg-accent transition-[width]" :style="{ width: store.update.percent + '%' }" />
    </div>
  </Transition>
</template>
