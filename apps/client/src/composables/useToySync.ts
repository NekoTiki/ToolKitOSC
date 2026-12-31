import { notify } from '@renderer/composables/useNotifications'
import type { SyncRefusal, SyncView } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { computed, ref } from 'vue'

export const toySync = ref<SyncView | null>(null)

api.onToySync((view) => (toySync.value = view))
void api.syncView().then((view) => (toySync.value ??= view))

const REFUSED: Record<SyncRefusal['reason'], (name: string) => string> = {
  link: (name) => `${name} said no to the link`,
  wait: (name) => `${name} said no a moment ago. Try again in a minute`,
  limit: () => 'This group has as many links as it can hold'
}

api.onToySyncRefused(({ reason, name }) => notify({ title: REFUSED[reason](name ?? 'They'), icon: 'i-lucide-link-2-off', color: 'warning' }))

export const syncRequests = computed(() => toySync.value?.requests ?? [])

export const tryToySync = async (action: Promise<void>): Promise<boolean> => {
  try {
    await action
    return true
  } catch (error) {
    useToast().add({ title: 'Toy sync', description: String(error), color: 'error' })
    return false
  }
}
