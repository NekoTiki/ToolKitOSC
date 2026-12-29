<script setup lang="ts">
import ShockerPicker from '@renderer/components/control-modal/ShockerPicker.vue'
import { useOpenShock } from '@renderer/composables/useOpenShock'
import { shockerNotes } from '@renderer/utils/shockerNotes'
import { formatDuration } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

defineProps<{ shockerList: { label: string; value: string }[] }>()

const shockers = defineModel<string[]>('shockers')
const maxIntensity = defineModel<number>('maxIntensity')
const maxHoldMs = defineModel<number>('maxHoldMs')

const percent = computed(() => Math.round((maxIntensity.value ?? 0) * 100))
const seconds = computed(() => Math.round((maxHoldMs.value ?? 0) / 1000))

const { state } = useOpenShock()
const notes = computed(() =>
  shockerNotes({ mode: 'Vibrate', live: true, shockers: shockers.value ?? [], intensity: percent.value, duration: 0 }, state.value?.hubs ?? [])
)
</script>

<template>
  <div class="grid gap-5">
    <ShockerPicker
      v-model="shockers"
      :shocker-list="shockerList"
      :notes="notes"
    />
    <UFormField
      :label="`Maximum strength: ${percent}%`"
      description="Further right on the tile is stronger, up to this."
    >
      <USlider
        :model-value="percent"
        :min="1"
        :max="100"
        @update:model-value="typeof $event === 'number' && (maxIntensity = $event / 100)"
      />
    </UFormField>
    <UFormField
      :label="`Longest hold: ${formatDuration(seconds * 1000)}`"
      description="It stops by itself after this, even if they keep holding."
    >
      <USlider
        :model-value="seconds"
        :min="1"
        :max="30"
        @update:model-value="typeof $event === 'number' && (maxHoldMs = $event * 1000)"
      />
    </UFormField>
  </div>
</template>
