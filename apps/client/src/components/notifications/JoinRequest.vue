<script setup lang="ts">
import type { RequestAnswer } from '@renderer/lib/tauri-bridge'
import type { WaitingViewer } from '@toolkitosc/shared-ui'

defineProps<{ viewer: WaitingViewer }>()

const emit = defineEmits<{ answer: [answer: RequestAnswer] }>()
</script>

<template>
  <div class="grid gap-3 rounded-field border border-primary/30 bg-primary/8 p-3">
    <div class="flex items-center gap-3">
      <UAvatar
        :src="viewer.avatar"
        :alt="viewer.name"
        size="lg"
      />
      <div class="grid min-w-0 flex-1">
        <b
          class="truncate text-[14.5px] font-semibold text-highlighted"
          :title="viewer.name"
        >{{ viewer.name }}</b>
        <span class="text-[13px] text-muted">{{ viewer.via === 'app' ? 'Wants to control you from their app' : 'Wants to join your share page' }}</span>
      </div>
      <UIcon
        :name="viewer.via === 'app' ? 'i-lucide-gamepad-2' : 'i-lucide-door-open'"
        class="size-5 shrink-0 text-primary"
      />
    </div>
    <div class="flex gap-2">
      <UButton
        icon="i-lucide-check"
        class="flex-1 justify-center"
        @click="emit('answer', 'always')"
      >
        Let in
      </UButton>
      <UButton
        color="neutral"
        variant="subtle"
        title="Lets them in for 4 hours, then they have to ask again"
        @click="emit('answer', 'once')"
      >
        Just this time
      </UButton>
      <UButton
        color="neutral"
        variant="subtle"
        @click="emit('answer', 'no')"
      >
        No
      </UButton>
    </div>
  </div>
</template>
