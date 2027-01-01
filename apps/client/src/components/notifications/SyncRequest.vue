<script setup lang="ts">
import ToySyncMax from '@renderer/components/settings/ToySyncMax.vue'
import { toySync } from '@renderer/composables/useToySync'
import type { SyncRequest } from '@renderer/lib/tauri-bridge'
import { computed } from 'vue'

const { request } = defineProps<{ request: SyncRequest }>()

const emit = defineEmits<{ answer: [yes: boolean] }>()

const toy = computed(() => toySync.value?.toys.find(({ key }) => key === request.toy))
</script>

<template>
  <div class="grid gap-3 rounded-field border border-primary/30 bg-primary/8 p-3">
    <div class="flex items-center gap-3">
      <UAvatar
        :src="request.avatar ?? undefined"
        :alt="request.name"
        size="lg"
      />
      <div class="grid min-w-0 flex-1">
        <b
          class="truncate text-[14.5px] font-semibold text-highlighted"
          :title="request.name"
        >{{ request.name }}</b>
        <span class="text-[13px] wrap-anywhere text-muted">{{ request.wants }}</span>
      </div>
      <UIcon
        name="i-lucide-link-2"
        class="size-5 shrink-0 text-primary"
      />
    </div>
    <ToySyncMax
      v-if="toy"
      :toy="toy.key"
      :name="toy.name"
      :max="toy.max"
    />
    <div class="flex gap-2">
      <UButton
        icon="i-lucide-check"
        class="flex-1 justify-center"
        @click="emit('answer', true)"
      >
        {{ request.yes }}
      </UButton>
      <UButton
        color="neutral"
        variant="subtle"
        class="flex-1 justify-center"
        @click="emit('answer', false)"
      >
        {{ request.no }}
      </UButton>
    </div>
  </div>
</template>
