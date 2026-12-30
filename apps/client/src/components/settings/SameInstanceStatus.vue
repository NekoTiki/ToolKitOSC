<script setup lang="ts">
import { useSameInstanceProblem } from '@renderer/composables/useSameInstanceProblem'

defineProps<{ on: boolean }>()

const { problem } = useSameInstanceProblem()
</script>

<template>
  <UAlert
    v-if="problem"
    :color="on ? 'warning' : 'neutral'"
    variant="subtle"
    icon="i-lucide-map-pin-off"
    :title="problem.title"
    :description="problem.description"
    :actions="problem.account ? [{ label: 'Open account settings', to: '/settings/account', color: 'neutral', variant: 'subtle' }] : []"
  />
</template>
