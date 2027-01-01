<script setup lang="ts">
import type { ToyAsk } from '@renderer/lib/tauri-bridge'

defineProps<{ ask: ToyAsk }>()

const emit = defineEmits<{ answer: [yes: boolean] }>()
</script>

<template>
  <div class="grid gap-3 rounded-field border border-primary/30 bg-primary/8 p-3">
    <div class="flex items-center gap-3">
      <UAvatar
        :src="ask.avatar"
        :alt="ask.name"
        size="lg"
      />
      <div class="grid min-w-0 flex-1">
        <b
          class="truncate text-[14.5px] font-semibold text-highlighted"
          :title="ask.name"
        >{{ ask.name }}</b>
        <span class="text-[13px] wrap-anywhere text-muted">Wants a turn on {{ ask.control }}</span>
      </div>
      <UIcon
        name="i-lucide-hand"
        class="size-5 shrink-0 text-primary"
      />
    </div>
    <div class="flex gap-2">
      <UButton
        icon="i-lucide-check"
        class="flex-1 justify-center"
        @click="emit('answer', true)"
      >
        Let them
      </UButton>
      <UButton
        color="neutral"
        variant="subtle"
        class="flex-1 justify-center"
        @click="emit('answer', false)"
      >
        Not this time
      </UButton>
    </div>
  </div>
</template>
