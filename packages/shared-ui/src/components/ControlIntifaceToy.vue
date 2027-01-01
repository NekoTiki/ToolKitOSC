<script setup lang="ts">
import { computed } from 'vue'

import { useIntifaceControl } from '../composables/useIntifaceControl'
import { useToyLevels } from '../composables/useToyLevels'
import type { ControlLimits } from '../types/controls'
import { limitRange } from '../utils/controlLimits'
import ControlSliderBase from './ControlSliderBase.vue'

// Same radial-dial widget as ControlSlider.vue, but its value comes from the shared Intiface
// control-value map (kept in sync across host/viewers via 'intiface-value-update') instead of the
// live OSC parameter cache - there's no avatar parameter backing an Intiface toy.
const props = defineProps<{
  controlId: string
  title: string
  icon?: string
  debounceMs?: number
  limits?: ControlLimits
  maxIntensity?: number
}>()

const emit = defineEmits<{ (e: 'update:value', value: number): void }>()

const { controlValue } = useIntifaceControl()
const { levels } = useToyLevels()

const value = computed(() => {
  const online = levels.value[props.controlId]

  return (online?.length === 1 ? online[0]! : (controlValue.value.get(props.controlId) ?? 0)) * 100
})

const lanes = computed(() => {
  const online = levels.value[props.controlId]

  return online && online.length > 1 ? online.map((level) => level * 100) : undefined
})

const range = computed(() => {
  const { min, max } = limitRange(props.limits)
  const top = Math.min(max, props.maxIntensity ?? 1)

  return { min: Math.min(min, top) * 100, max: top * 100 }
})
</script>

<template>
  <ControlSliderBase
    :title="title"
    :icon="icon"
    :model-value="value"
    :debounce-ms="debounceMs"
    :min="range.min"
    :max="range.max"
    :lanes="lanes"
    @update:model-value="emit('update:value', $event / 100)"
  />
</template>

<style scoped></style>
