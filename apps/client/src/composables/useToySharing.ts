import type { ToySharing } from '@renderer/lib/tauri-bridge'
import { useLocalStorage } from '@vueuse/core'

const toySharing = useLocalStorage<ToySharing>('toySharing', { oneAtATime: true, idleSecs: 30, patternSecs: 120, asks: true }, { mergeDefaults: true })

export function useToySharing(): { toySharing: typeof toySharing } {
  return { toySharing }
}
