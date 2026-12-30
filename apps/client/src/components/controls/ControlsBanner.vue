<script setup lang="ts">
import { useCompact } from '@renderer/composables/useCompact'

defineProps<{
  icon: string
  title: string
  description: string
  action: string
  actionIcon: string
  loading?: boolean
}>()
defineEmits<{
  (e: 'action' | 'close'): void
}>()

const { compact } = useCompact()
</script>

<template>
  <div
    role="status"
    class="mb-3 flex flex-wrap items-center gap-x-3 gap-y-1.5 rounded-field border border-warning/40 bg-warning/10 px-3.5 text-sm"
    :class="compact ? 'py-1.5' : 'py-3'"
  >
    <div class="flex min-w-56 flex-1 items-center gap-3">
      <UIcon
        :name="icon"
        class="size-5 shrink-0 text-warning"
      />
      <div class="min-w-0 flex-1">
        {{ title }}
        <small class="block text-muted">{{ description }}</small>
      </div>
    </div>
    <div class="ml-auto flex shrink-0 items-center gap-2">
      <UButton
        :icon="actionIcon"
        size="md"
        color="warning"
        variant="subtle"
        :class="{ 'min-h-11 px-4': !compact }"
        :loading="loading"
        @click="$emit('action')"
      >
        {{ action }}
      </UButton>
      <UButton
        icon="i-lucide-x"
        size="md"
        color="neutral"
        variant="ghost"
        class="justify-center"
        :class="{ 'size-11': !compact }"
        aria-label="Hide this message"
        @click="$emit('close')"
      />
    </div>
  </div>
</template>
