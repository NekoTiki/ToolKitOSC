<script setup lang="ts">
import ViewerPatternDetails from '@renderer/components/patterns/ViewerPatternDetails.vue'
import type { PatternCommand } from '@renderer/composables/useViewerPattern'
import { computed, ref, watch } from 'vue'

defineProps<{ viewerName?: string }>()

const command = defineModel<PatternCommand | null>({ required: true })

const shown = ref<PatternCommand | null>(null)

watch(command, (value) => value && (shown.value = value))

const open = computed({
  get: () => !!command.value,
  set: (value) => !value && (command.value = null)
})
</script>

<template>
  <UModal
    v-model:open="open"
    :title="viewerName ? `${viewerName}'s pattern` : `A viewer's pattern`"
    :description="shown ? `${shown.controlName || 'Deleted control'} · ${new Date(shown.createdAt).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })}` : undefined"
    :ui="{ content: 'max-w-[min(90vw,90rem)] rounded-panel', title: 'truncate text-xl' }"
  >
    <template #body>
      <ViewerPatternDetails
        v-if="shown"
        :key="shown.id"
        :command="shown"
        :viewer-name="viewerName"
      />
    </template>
  </UModal>
</template>
