import { useAddons } from '@renderer/composables/useAddons'
import type { MicrophonesSettings, MicrophonesState } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { Ref } from 'vue'
import { ref, watch } from 'vue'

const settings = ref<MicrophonesSettings | null>(null)
const state = ref<MicrophonesState>({
  vr: null,
  source: null,
  wavelink: { connected: false, error: null, microphones: [] },
  voicemeeter: { connected: false, error: null, microphones: [] }
})

api.onMicrophonesSettings((value) => (settings.value = value))
api.onMicrophonesState((value) => (state.value = value))

const { isOn } = useAddons()

watch(
  () => isOn('microphones'),
  (on) => {
    if (!on) return
    void api.microphonesSettings().then((value) => (settings.value = value)).catch(() => {})
    void api.microphonesState().then((value) => (state.value = value)).catch(() => {})
  },
  { immediate: true }
)

export function useMicrophones(): {
  settings: Ref<MicrophonesSettings | null>
  state: Ref<MicrophonesState>
  save: (next: MicrophonesSettings) => Promise<void>
} {
  const save = async (next: MicrophonesSettings): Promise<void> => {
    const previous = settings.value
    settings.value = next
    try {
      await api.microphonesSave(next)
    } catch (error) {
      settings.value = previous
      throw error
    }
  }

  return { settings, state, save }
}
