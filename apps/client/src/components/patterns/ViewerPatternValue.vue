<script setup lang="ts">
import PatternSparkline from '@renderer/components/patterns/PatternSparkline.vue'
import { PATTERN_SAMPLE_MS } from '@renderer/composables/useSavedPatterns'
import type { PatternCommand } from '@renderer/composables/useViewerPattern'
import { useViewerPattern } from '@renderer/composables/useViewerPattern'
import { formatDuration } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

// A viewer's own pattern in Activity (and a viewer's history): its line, how long it is and ran,
// and Try it / Save to my patterns, so a good one can become one of yours.
const props = defineProps<{
  command: PatternCommand
  viewerName?: string
}>()

defineEmits<{ open: [] }>()

const { pattern, playing, canTry, tryIt, tryTitle, save } = useViewerPattern(
  () => props.command,
  () => props.viewerName
)

const details = computed(() => {
  const { samples, createdAt, endedAt } = props.command
  const parts = [`${formatDuration(samples.length * PATTERN_SAMPLE_MS)} per loop`, `up to ${Math.max(...samples)}%`]

  if (endedAt) parts.push(`ran ${formatDuration(endedAt - createdAt, 0)}`)

  return parts.join(' · ')
})
</script>

<template>
  <div class="flex min-w-0 items-center gap-2">
    <button
      type="button"
      class="group flex min-h-10 min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
      title="See the pattern"
      :aria-label="`See the pattern, ${details}`"
      @click="$emit('open')"
    >
      <span class="grid h-8.5 w-18 shrink-0 place-items-center rounded-xl border border-secondary/30 bg-(--aurora-well) transition-colors group-hover:border-secondary group-hover:bg-secondary/15">
        <PatternSparkline
          :pattern="pattern"
          mine
        />
      </span>
      <small class="min-w-0 flex-1 truncate text-xs text-muted group-hover:text-default">{{ details }}</small>
    </button>
    <UTooltip :text="tryTitle">
      <UButton
        :icon="playing ? 'i-lucide-square' : 'i-lucide-play'"
        color="neutral"
        variant="subtle"
        size="md"
        :aria-label="tryTitle"
        :disabled="!canTry"
        @click="tryIt"
      />
    </UTooltip>
    <UTooltip text="Save to my patterns">
      <UButton
        icon="i-lucide-save"
        size="md"
        aria-label="Save to my patterns"
        @click="save"
      />
    </UTooltip>
  </div>
</template>
