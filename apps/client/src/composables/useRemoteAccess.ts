import { viewersSetup } from '@renderer/composables/useSetup'
import { api } from '@renderer/lib/tauri-bridge'
import type { RemoteAccess } from '@toolkitosc/shared-ui'
import { computed, ref } from 'vue'

const STORAGE_KEY = 'remoteAccess'

export const REMOTE_GROUP_ID = 'remote'

const remoteAccess = ref<RemoteAccess>((localStorage.getItem(STORAGE_KEY) as RemoteAccess | null) ?? 'off')

const remoteMembers = computed<string[]>(() =>
  Object.entries(viewersSetup.value.memberships).flatMap(([key, list]) =>
    key.startsWith('discord:') && list.some((membership) => membership.id === REMOTE_GROUP_ID && (!membership.until || membership.until > Date.now()))
      ? [key.slice('discord:'.length)]
      : []
  )
)

const setRemoteAccess = (value: RemoteAccess): void => {
  remoteAccess.value = value
  localStorage.setItem(STORAGE_KEY, value)
}

const letIn = (discordId: string): Promise<void> => api.setupAddToGroup(`discord:${discordId}`, REMOTE_GROUP_ID, null)

const forget = (discordId: string): Promise<void> => api.setupRemoveFromGroup(`discord:${discordId}`, REMOTE_GROUP_ID)

export function useRemoteAccess(): {
  remoteAccess: typeof remoteAccess
  remoteMembers: typeof remoteMembers
  setRemoteAccess: typeof setRemoteAccess
  letIn: typeof letIn
  forget: typeof forget
} {
  return { remoteAccess, remoteMembers, setRemoteAccess, letIn, forget }
}
