<script setup lang="ts">
import { tryToySync } from '@renderer/composables/useToySync'
import { api } from '@renderer/lib/tauri-bridge'
import { ref, watch } from 'vue'

const { toy, name, max } = defineProps<{ toy: string; name: string; max: number }>()

const level = ref(Math.round(max * 100))

watch(
  () => max,
  (value) => (level.value = Math.round(value * 100))
)
</script>

<template>
  <div class="flex items-center gap-3">
    <span class="text-[13px] text-muted">Highest power</span>
    <USlider
      v-model="level"
      :min="5"
      :max="100"
      :step="5"
      :aria-label="`Highest power the group can give ${name}`"
      class="min-w-24 flex-1"
      @change="tryToySync(api.syncMax(toy, level / 100))"
    />
    <span class="w-11 text-right text-[13px] text-highlighted tabular-nums">{{ level }}%</span>
  </div>
</template>
