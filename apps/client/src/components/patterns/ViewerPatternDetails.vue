<script setup lang="ts">
import { PATTERN_SAMPLE_MS } from '@renderer/composables/useSavedPatterns'
import type { PatternCommand } from '@renderer/composables/useViewerPattern'
import { useViewerPattern } from '@renderer/composables/useViewerPattern'
import { formatDuration, PatternRecorderBase } from '@toolkitosc/shared-ui'
import { computed, useTemplateRef, watch } from 'vue'

const props = defineProps<{
  command: PatternCommand
  viewerName?: string
}>()

const recorder = useTemplateRef<InstanceType<typeof PatternRecorderBase>>('recorder')

const { playing, canTry, tryIt, tryTitle, save } = useViewerPattern(
  () => props.command,
  () => props.viewerName
)

watch(playing, (value) => value && recorder.value?.restartLoop())

const facts = computed(() => {
  const { samples, createdAt, endedAt } = props.command
  const length = samples.length * PATTERN_SAMPLE_MS

  return [
    { label: 'One loop', value: formatDuration(length, 1) },
    { label: 'Strongest', value: `${Math.max(...samples)}%` },
    { label: 'Average', value: `${Math.round(samples.reduce((sum, sample) => sum + sample, 0) / samples.length)}%` },
    ...(endedAt ? [{ label: 'Ran for', value: formatDuration(endedAt - createdAt, 0) }] : [])
  ]
})
</script>

<template>
  <div class="grid gap-4">
    <PatternRecorderBase
      ref="recorder"
      :samples="command.samples"
      readonly
      class="h-[clamp(18rem,50vh,34rem)]"
    />
    <div class="flex flex-wrap items-center gap-x-6 gap-y-3">
      <dl class="flex flex-1 flex-wrap gap-x-6 gap-y-2">
        <div
          v-for="fact in facts"
          :key="fact.label"
          class="grid"
        >
          <dt class="text-xs text-muted">
            {{ fact.label }}
          </dt>
          <dd class="font-semibold text-highlighted tabular-nums">
            {{ fact.value }}
          </dd>
        </div>
      </dl>
      <div class="flex flex-wrap gap-2.5">
        <UButton
          :icon="playing ? 'i-lucide-square' : 'i-lucide-play'"
          color="neutral"
          variant="subtle"
          size="xl"
          class="max-w-80"
          :label="tryTitle"
          :disabled="!canTry"
          @click="tryIt"
        />
        <UButton
          icon="i-lucide-save"
          size="xl"
          @click="save"
        >
          Save to my patterns
        </UButton>
      </div>
    </div>
  </div>
</template>
