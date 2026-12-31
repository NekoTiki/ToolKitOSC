import type { SyncView } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { computed, ref } from 'vue'

export const toySync = ref<SyncView | null>(null)

api.onToySync((view) => (toySync.value = view))
void api.syncView().then((view) => (toySync.value ??= view))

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
