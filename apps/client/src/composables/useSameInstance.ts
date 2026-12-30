import type { VrchatIdentity } from '@toolkitosc/shared-ui'
import { ref } from 'vue'

const STORAGE_KEY = 'sameInstance'

const sameInstance = ref(localStorage.getItem(STORAGE_KEY) === 'true')

export const hostVrchat = ref<VrchatIdentity | null>()

const setSameInstance = (value: boolean): void => {
  sameInstance.value = value
  localStorage.setItem(STORAGE_KEY, String(value))
}

export function useSameInstance(): {
  sameInstance: typeof sameInstance
  setSameInstance: typeof setSameInstance
} {
  return { sameInstance, setSameInstance }
}
