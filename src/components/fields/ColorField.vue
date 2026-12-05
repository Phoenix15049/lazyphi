<script setup lang="ts">
import { ref, watch } from "vue";
import { Pipette } from "lucide-vue-next";

const props = defineProps<{ modelValue: string }>();
const emit = defineEmits<{ "update:modelValue": [string]; pick: [] }>();
const text = ref(props.modelValue);
watch(() => props.modelValue, (v) => (text.value = v));

function onInput(e: Event) {
  text.value = (e.target as HTMLInputElement).value;
  const v = text.value.startsWith("#") ? text.value : "#" + text.value;
  if (/^#[0-9a-fA-F]{6}$/.test(v)) emit("update:modelValue", v.toLowerCase());
}
</script>

<template>
  <div class="flex gap-1.5">
    <label class="relative size-8 shrink-0 cursor-pointer overflow-hidden rounded-lg ring-1 ring-white/15" :style="{ background: modelValue }">
      <input type="color" :value="modelValue" class="absolute inset-0 cursor-pointer opacity-0" @input="emit('update:modelValue', ($event.target as HTMLInputElement).value)" />
    </label>
    <input :value="text" maxlength="7" class="field font-mono uppercase" spellcheck="false" @input="onInput" />
    <button class="btn shrink-0" title="Pick the pixel and its colour from the screen" @click="emit('pick')">
      <Pipette :size="14" />
      Pick
    </button>
  </div>
</template>
