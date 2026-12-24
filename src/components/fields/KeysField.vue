<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { Keyboard } from "lucide-vue-next";
import { api } from "../../lib/api";
import { captureCombo, captured } from "../../lib/capture";
import { comboError, comboLabels } from "../../lib/keys";

const props = defineProps<{ modelValue: string; placeholder?: string }>();
const emit = defineEmits<{ "update:modelValue": [string] }>();

const text = ref(props.modelValue);
watch(() => props.modelValue, (v) => (text.value = v));
const error = computed(() => comboError(text.value));
const labels = computed(() => (error.value ? [] : comboLabels(text.value)));
const capturing = ref(false);

function onInput(e: Event) {
  text.value = (e.target as HTMLInputElement).value;
  if (!comboError(text.value)) emit("update:modelValue", text.value.trim().toLowerCase());
}

async function record() {
  if (capturing.value) {
    capturing.value = false;
    await api.cancelCapture();
    return;
  }
  capturing.value = true;
  try {
    const combo = await captureCombo();
    if (combo && capturing.value) {
      text.value = combo;
      emit("update:modelValue", combo);
    }
  } finally {
    capturing.value = false;
  }
}

onBeforeUnmount(() => {
  if (capturing.value) api.cancelCapture();
});
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="flex gap-1.5">
      <div
        class="relative flex h-8 min-w-0 flex-1 items-center rounded-lg border bg-bg/60 transition-[border-color,box-shadow]"
        :class="
          capturing
            ? 'border-accent shadow-[0_0_0_3px_rgb(124_92_255/0.2)]'
            : error
              ? 'border-rec/60'
              : 'border-line hover:border-line-2 focus-within:border-accent/70 focus-within:shadow-[0_0_0_3px_rgb(124_92_255/0.15)]'
        "
      >
        <div v-if="capturing" class="flex items-center gap-2 px-2.5 text-[12px] text-accent">
          <span class="size-1.5 animate-pulse rounded-full bg-accent" />
          <template v-if="captured">
            <span v-for="(l, i) in comboLabels(captured)" :key="i" class="kbd !h-5 !text-fg">{{ l }}</span>
          </template>
          <template v-else>Hold the keys together, then release…</template>
        </div>
        <template v-else>
          <input
            :value="text"
            :placeholder="placeholder ?? 'e.g. ctrl+s'"
            class="h-full w-full min-w-0 bg-transparent px-2.5 font-mono text-[12.5px] text-fg outline-none placeholder:text-faint"
            spellcheck="false"
            @input="onInput"
          />
          <div v-if="labels.length" class="pointer-events-none absolute right-1.5 flex gap-1 bg-gradient-to-l from-bg via-bg/90 to-transparent pl-4">
            <span v-for="(l, i) in labels" :key="i" class="kbd !h-5 !text-fg">{{ l }}</span>
          </div>
        </template>
      </div>
      <button class="btn shrink-0" :class="capturing ? '!border-accent/60 !bg-accent-soft' : ''" @click="record">
        <Keyboard :size="14" />
        {{ capturing ? "Cancel" : "Record" }}
      </button>
    </div>
    <div v-if="error && !capturing" class="text-[11px] text-rec">{{ error }}</div>
  </div>
</template>
