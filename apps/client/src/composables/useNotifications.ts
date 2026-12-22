import type { RequestAnswer } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { Notice } from '@renderer/utils/notices'
import { withNotice } from '@renderer/utils/notices'
import { useLocalStorage } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

export const notices = useLocalStorage<Notice[]>('notifications', [])
export const centerOpen = ref(false)

const seenAt = useLocalStorage('notificationsSeenAt', 0)

export const unread = computed(() => notices.value.some((notice) => !notice.request && notice.at > seenAt.value))

watch(centerOpen, () => (seenAt.value = Date.now()))

type NewNotice = Omit<Notice, 'key' | 'at'> & { key?: string }

export const addNotice = (notice: NewNotice): void => {
  notices.value = withNotice(notices.value, { ...notice, at: Date.now() })
}

export const dropNotices = (prefix: string): void => {
  notices.value = notices.value.filter((notice) => !notice.key.startsWith(prefix))
}

export const notify = (notice: NewNotice, duration?: number): void => {
  const { title, description, icon, color } = notice

  if (!centerOpen.value) useToast().add({ title, description, icon, color, ...(duration !== undefined && { duration }) })
  addNotice(notice)
}

const ANSWERS: Record<RequestAnswer, string> = { always: 'Let in', once: 'Let in just this time', no: 'You said no' }

api.onRequestAnswered(({ ask, answer }) =>
  addNotice({
    title: ask.name,
    description: `${ANSWERS[answer]} · ${ask.app ? 'control from their app' : 'share page'}`,
    icon: 'i-lucide-user',
    color: answer === 'no' ? 'warning' : 'success',
    request: { discordId: ask.discordId, avatar: ask.avatar, app: ask.app }
  })
)
