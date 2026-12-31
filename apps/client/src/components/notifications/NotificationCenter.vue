<script setup lang="ts">
import AssistantRequest from '@renderer/components/notifications/AssistantRequest.vue'
import JoinRequest from '@renderer/components/notifications/JoinRequest.vue'
import NoticeRow from '@renderer/components/notifications/NoticeRow.vue'
import SyncRequest from '@renderer/components/notifications/SyncRequest.vue'
import ToyRequest from '@renderer/components/notifications/ToyRequest.vue'
import { useMcpApprovals } from '@renderer/composables/useMcpBridge'
import { centerOpen, notices, unread } from '@renderer/composables/useNotifications'
import { toyAsks } from '@renderer/composables/useToyAsks'
import { syncRequests, tryToySync } from '@renderer/composables/useToySync'
import { waitingViewers } from '@renderer/composables/useWebsocketHost'
import type { RequestAnswer } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { useNow } from '@vueuse/core'
import { computed, watch } from 'vue'
import { useRouter } from 'vue-router'

const POPUP_MS = 15_000

const { approvals, answerApproval } = useMcpApprovals()
const router = useRouter()
const toast = useToast()
const now = useNow({ interval: 30_000 })

const pending = computed(() => approvals.value.length + waitingViewers.value.length + toyAsks.value.length + syncRequests.value.length)

const title = computed(() => (pending.value ? `Notifications, ${pending.value} waiting for you` : 'Notifications'))

const popupId = (peerId: string): string => `ask-${peerId}`

const answer = async (peerId: string, value: RequestAnswer): Promise<void> => {
  try {
    await api.serverAnswerRequest(peerId, value)
  } catch (error) {
    toast.add({ title: 'Could not answer them', description: String(error), color: 'error' })
  }
}

watch(
  waitingViewers,
  (list, before) => {
    const old = new Set(before?.map((viewer) => viewer.peerId))
    const current = new Set(list.map((viewer) => viewer.peerId))

    old.forEach((peerId) => !current.has(peerId) && toast.remove(popupId(peerId)))
    if (centerOpen.value) return

    for (const viewer of list.filter((viewer) => !old.has(viewer.peerId))) {
      toast.add({
        id: popupId(viewer.peerId),
        title: viewer.via === 'app' ? `${viewer.name} wants to control you` : `${viewer.name} wants to join`,
        description: viewer.via === 'app' ? 'From their ToolKitOSC app.' : 'On your share page.',
        avatar: viewer.avatar ? { src: viewer.avatar } : undefined,
        icon: viewer.avatar ? undefined : 'i-lucide-hand',
        duration: POPUP_MS,
        ui: { title: 'wrap-anywhere pr-6' },
        actions: [
          { label: 'Let in', icon: 'i-lucide-check', onClick: () => void answer(viewer.peerId, 'always') },
          { label: 'Just this time', color: 'neutral', variant: 'subtle', onClick: () => void answer(viewer.peerId, 'once') },
          { label: 'No', color: 'neutral', variant: 'subtle', onClick: () => void answer(viewer.peerId, 'no') }
        ]
      })
    }
  },
  { immediate: true }
)

const toyPopupId = (id: number): string => `toy-ask-${id}`

const answerToy = async (id: number, yes: boolean): Promise<void> => {
  try {
    await api.toyAskAnswer(id, yes)
  } catch (error) {
    toast.add({ title: 'Could not answer them', description: String(error), color: 'error' })
  }
}

watch(
  toyAsks,
  (list, before) => {
    const old = new Set(before?.map((ask) => ask.id))
    const current = new Set(list.map((ask) => ask.id))

    old.forEach((id) => !current.has(id) && toast.remove(toyPopupId(id)))
    if (centerOpen.value) return

    for (const ask of list.filter((ask) => !old.has(ask.id))) {
      toast.add({
        id: toyPopupId(ask.id),
        title: `${ask.name} wants a turn on ${ask.control}`,
        avatar: ask.avatar ? { src: ask.avatar } : undefined,
        icon: ask.avatar ? undefined : 'i-lucide-hand',
        duration: POPUP_MS,
        ui: { title: 'wrap-anywhere pr-6' },
        actions: [
          { label: 'Let them', icon: 'i-lucide-check', onClick: () => void answerToy(ask.id, true) },
          { label: 'Not this time', color: 'neutral', variant: 'subtle', onClick: () => void answerToy(ask.id, false) }
        ]
      })
    }
  },
  { immediate: true }
)

const syncPopupId = (id: string): string => `sync-${id}`

const answerSync = (id: string, yes: boolean): Promise<boolean> => tryToySync(api.syncAnswer(id, yes))

watch(
  syncRequests,
  (list, before) => {
    const old = new Set(before?.map((request) => request.id))
    const current = new Set(list.map((request) => request.id))

    old.forEach((id) => !current.has(id) && toast.remove(syncPopupId(id)))
    if (centerOpen.value) return

    for (const request of list.filter((request) => !old.has(request.id))) {
      toast.add({
        id: syncPopupId(request.id),
        title: request.name,
        description: request.wants,
        avatar: request.avatar ? { src: request.avatar } : undefined,
        icon: request.avatar ? undefined : 'i-lucide-link-2',
        duration: POPUP_MS,
        ui: { title: 'wrap-anywhere pr-6' },
        actions: [
          { label: request.yes, icon: 'i-lucide-check', onClick: () => void answerSync(request.id, true) },
          { label: request.no, color: 'neutral', variant: 'subtle', onClick: () => void answerSync(request.id, false) }
        ]
      })
    }
  },
  { immediate: true }
)

watch(centerOpen, (open) => open && syncRequests.value.forEach((request) => toast.remove(syncPopupId(request.id))))
watch(centerOpen, (open) => open && toyAsks.value.forEach((ask) => toast.remove(toyPopupId(ask.id))))
watch(centerOpen, (open) => open && waitingViewers.value.forEach((viewer) => toast.remove(popupId(viewer.peerId))))

watch(
  () => approvals.value.length,
  (count, before) => {
    if (count > before) centerOpen.value = true
  }
)

const go = (to: string): void => {
  centerOpen.value = false
  void router.push(to)
}
</script>

<template>
  <UPopover
    v-model:open="centerOpen"
    :content="{ align: 'end', onOpenAutoFocus: (event: Event) => event.preventDefault() }"
  >
    <StatusChip
      icon="i-lucide-bell"
      :tone="pending ? 'warning' : 'muted'"
      :title="title"
      :aria-label="title"
      :warning="unread && !pending"
    >
      <span
        v-if="pending"
        class="grid h-5 min-w-5 place-items-center rounded-full bg-primary px-1.5 font-mono text-xs font-semibold text-inverted"
      >{{ pending }}</span>
    </StatusChip>

    <template #content>
      <div class="grid max-h-[min(40rem,calc(100dvh-8rem))] w-104 max-w-[calc(100vw-2rem)] gap-3 overflow-y-auto p-3">
        <template v-if="pending">
          <h2 class="px-1 text-sm font-semibold text-highlighted">
            Waiting for you
          </h2>
          <AssistantRequest
            v-for="approval in approvals"
            :key="approval.id"
            :approval="approval"
            @answer="answerApproval(approval.id, $event)"
          />
          <ToyRequest
            v-for="ask in toyAsks"
            :key="ask.id"
            :ask="ask"
            @answer="answerToy(ask.id, $event)"
          />
          <SyncRequest
            v-for="request in syncRequests"
            :key="request.id"
            :request="request"
            @answer="answerSync(request.id, $event)"
          />
          <JoinRequest
            v-for="viewer in waitingViewers"
            :key="viewer.peerId"
            :viewer="viewer"
            @answer="answer(viewer.peerId, $event)"
          />
        </template>

        <div class="flex min-h-8 items-center justify-between px-1">
          <h2 class="text-sm font-semibold text-highlighted">
            Earlier
          </h2>
          <UButton
            v-if="notices.length"
            size="sm"
            color="neutral"
            variant="ghost"
            icon="i-lucide-trash-2"
            @click="notices = []"
          >
            Clear
          </UButton>
        </div>
        <NoticeRow
          v-for="notice in notices"
          :key="notice.key"
          :notice="notice"
          :now="now"
          @open="go"
        />
        <p
          v-if="!notices.length"
          class="px-1 pb-1 text-[13px] text-muted"
        >
          Nothing yet. Answered requests, messages from the server and problems show up here.
        </p>
      </div>
    </template>
  </UPopover>
</template>
