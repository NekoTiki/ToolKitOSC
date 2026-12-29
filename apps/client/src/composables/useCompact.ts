import { useLocalStorage } from '@vueuse/core'
import type { Ref } from 'vue'

const compact = useLocalStorage('appearanceCompact', false)

export function useCompact(): { compact: Ref<boolean> } {
  return { compact }
}
