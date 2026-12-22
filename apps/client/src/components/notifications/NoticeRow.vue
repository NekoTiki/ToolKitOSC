<script setup lang="ts">
import { useRemoteAccess } from '@renderer/composables/useRemoteAccess'
import { viewersSetup } from '@renderer/composables/useSetup'
import { api } from '@renderer/lib/tauri-bridge'
import type { Notice } from '@renderer/utils/notices'
import { timeAgo } from '@renderer/utils/time'
import { computed } from 'vue'

const props = defineProps<{ notice: Notice; now: Date }>()

const emit = defineEmits<{ open: [to: string] }>()

const { remoteMembers, letIn, forget } = useRemoteAccess()
const toast = useToast()

const COLORS: Record<Notice['color'], string> = { info: 'text-info', success: 'text-success', warning: 'text-warning', error: 'text-error' }

const isIn = computed(() => {
  const request = props.notice.request

  return !!request && (request.app ? remoteMembers.value : viewersSetup.value.approved).includes(request.discordId)
})

const change = async (): Promise<void> => {
  const { app, discordId } = props.notice.request!

  try {
    if (app) await (isIn.value ? forget(discordId) : letIn(discordId))
    else await api.setupSetApproved(discordId, !isIn.value)
  } catch (error) {
    toast.add({ title: 'Could not change that', description: String(error), color: 'error' })
  }
}
</script>

<template>
  <div class="grid min-h-13 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 rounded-field well px-3 py-2">
    <UAvatar
      v-if="notice.request"
      :src="notice.request.avatar || undefined"
      :alt="notice.title"
      size="sm"
    />
    <UIcon
      v-else
      :name="notice.icon"
      class="size-5"
      :class="COLORS[notice.color]"
    />
    <div class="grid min-w-0">
      <b
        class="truncate text-sm font-semibold text-highlighted"
        :title="notice.title"
      >{{ notice.title }}{{ notice.count ? ` (${notice.count})` : '' }}</b>
      <span
        v-if="notice.description"
        class="line-clamp-3 text-[13px] wrap-anywhere text-muted"
        :title="notice.description"
      >{{ notice.description }}</span>
      <span class="text-xs text-dimmed">{{ timeAgo(notice.at, Math.max(notice.at, now.getTime())) }}</span>
    </div>
    <UButton
      v-if="notice.request"
      size="sm"
      color="neutral"
      variant="subtle"
      @click="change"
    >
      {{ isIn ? 'Remove' : 'Let in' }}
    </UButton>
    <UButton
      v-else-if="notice.to"
      size="sm"
      color="neutral"
      variant="subtle"
      @click="emit('open', notice.to)"
    >
      Open
    </UButton>
  </div>
</template>
