<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ modelValue: number | number[]; from: number; to: number; min: number; max: number; step: number; label: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: number | number[] | undefined] }>()

const THUMB = '1.125rem'
const width = (share: number): string => `calc((100% - ${THUMB}) * ${share})`
const blockedBelow = computed(() => (props.min - props.from) / (props.to - props.from))
const blockedAbove = computed(() => (props.to - props.max) / (props.to - props.from))
</script>

<template>
  <div class="relative">
    <USlider
      :model-value="modelValue"
      :min="from"
      :max="to"
      :step="step"
      :disabled="max <= min"
      size="lg"
      :aria-label="label"
      @update:model-value="emit('update:modelValue', $event)"
    />
    <div
      v-if="blockedBelow > 0"
      class="blocked left-0"
      :style="{ width: width(blockedBelow) }"
    />
    <div
      v-if="blockedAbove > 0"
      class="blocked right-0"
      :style="{ width: width(blockedAbove) }"
    />
  </div>
</template>

<style scoped>
.blocked {
  position: absolute;
  top: 50%;
  height: 9px;
  translate: 0 -50%;
  border-radius: 9999px;
  pointer-events: none;
  background: repeating-linear-gradient(135deg, rgb(0 0 0 / 0.45) 0 5px, rgb(255 255 255 / 0.16) 5px 10px);
}
</style>
