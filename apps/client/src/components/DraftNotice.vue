<script setup lang="ts">
import type { CreatedBy } from '@toolkitosc/shared-ui'

// Shown in an editor while what it edits is an AI assistant's draft (src-tauri/src/mcp): Keep
// makes it yours, as does saving a change; Discard deletes it.
defineProps<{ createdBy: CreatedBy }>()

const emit = defineEmits<{ keep: []; discard: [] }>()
</script>

<template>
  <div class="flex w-full basis-full flex-wrap items-center gap-3 rounded-2xl border border-primary/40 bg-primary/10 px-4 py-3">
    <div class="flex min-w-0 grow-999 basis-64 items-center gap-3">
      <UIcon
        name="i-lucide-bot"
        class="size-5 shrink-0 text-primary"
      />
      <p class="min-w-0 flex-1 text-sm text-default">
        A draft from <b class="text-highlighted">{{ createdBy.assistant }}</b>. Look it over, then keep it or throw it away.
      </p>
    </div>
    <div class="flex grow gap-2">
      <UButton
        label="Keep"
        icon="i-lucide-check"
        class="min-h-11 flex-1 justify-center"
        @click="emit('keep')"
      />
      <UButton
        label="Discard"
        icon="i-lucide-trash-2"
        color="error"
        variant="soft"
        class="min-h-11 flex-1 justify-center"
        @click="emit('discard')"
      />
    </div>
  </div>
</template>
