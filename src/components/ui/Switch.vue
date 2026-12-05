<script setup lang="ts">
defineProps<{ modelValue: boolean; small?: boolean }>();
const emit = defineEmits<{ "update:modelValue": [boolean] }>();
</script>

<template>
  <button
    role="switch"
    :aria-checked="modelValue"
    class="relative inline-flex shrink-0 items-center rounded-full border transition-all duration-200"
    :class="[
      small ? 'h-4 w-7' : 'h-5 w-9',
      modelValue ? 'border-accent/60 bg-accent shadow-[0_0_12px_-2px_rgb(124_92_255/0.6)]' : 'border-line-2 bg-card-3',
    ]"
    @click.stop="emit('update:modelValue', !modelValue)"
  >
    <span
      class="absolute rounded-full bg-white shadow transition-transform duration-200 ease-[var(--ease-out-quint)]"
      :class="[small ? 'left-[2px] size-2.5' : 'left-[2px] size-3.5', modelValue ? (small ? 'translate-x-3' : 'translate-x-4') : '']"
    />
  </button>
</template>
