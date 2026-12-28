import { useAddons } from '@renderer/composables/useAddons'
import { useStopEverything } from '@renderer/composables/useStopEverything'
import type { VoiceCommandsChoice, VoiceCommandsControl, VoiceCommandsSettings, VoiceCommandsState } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { register, unregister } from '@tauri-apps/plugin-global-shortcut'
import type { Ref } from 'vue'
import { ref, toRaw, watch } from 'vue'

const EMPTY_STATE: VoiceCommandsState = {
  phase: 'off',
  progress: 0,
  error: null,
  unknownWakeWords: [],
  listening: false,
  mic: '',
  silent: false,
  heard: '',
  last: null,
  recent: [],
  instance: null
}

export const AUTOMATIC: VoiceCommandsChoice = { names: [], category: null, reversed: null, ignored: false, everywhere: true }

const settings = ref<VoiceCommandsSettings | null>(null)
const state = ref<VoiceCommandsState>(EMPTY_STATE)
const controls = ref<VoiceCommandsControl[]>([])
const hotkeyError = ref<string | null>(null)

api.onVoiceCommandsSettings((value) => (settings.value = value))
api.onVoiceCommandsState((value) => (state.value = value))
api.onVoiceCommandsControls((value) => (controls.value = value))

const { isOn } = useAddons()

watch(
  () => isOn('voicecommands'),
  (on) => {
    if (!on) {
      state.value = EMPTY_STATE
      controls.value = []
      return
    }
    const failed = (error: unknown): void => console.error('Could not read Voice commands:', error)
    void api.voiceCommandsSettings().then((value) => (settings.value = value)).catch(failed)
    void api.voiceCommandsState().then((value) => (state.value = value)).catch(failed)
    void api.voiceCommandsControls().then((value) => (controls.value = value)).catch(failed)
  },
  { immediate: true }
)

const talk = (on: boolean): void => {
  void api.voiceCommandsTalk(on).catch((error) => console.error('Could not push to talk:', error))
}

export function useVoiceCommands(): {
  settings: Ref<VoiceCommandsSettings | null>
  state: Ref<VoiceCommandsState>
  controls: Ref<VoiceCommandsControl[]>
  hotkeyError: Ref<string | null>
  change: (changes: Partial<VoiceCommandsSettings>) => Promise<void>
  correct: (control: VoiceCommandsControl, changes: Partial<VoiceCommandsChoice>) => void
  talk: (on: boolean) => void
} {
  const toast = useToast()
  const correct = (control: VoiceCommandsControl, changes: Partial<VoiceCommandsChoice>): void => {
    const choice = { ...(control.choice ?? AUTOMATIC), ...changes }
    controls.value = controls.value.map((other) =>
      other.groupId === control.groupId && other.controlId === control.controlId
        ? { ...other, choice, ask: null, category: choice.category ?? other.category, reversed: choice.reversed ?? other.reversed }
        : other
    )
    void api.voiceCommandsCorrect(control.groupId, control.controlId, choice).catch(async (error) => {
      toast.add({ title: 'Could not save', description: String(error), color: 'error', icon: 'i-lucide-circle-x' })
      controls.value = await api.voiceCommandsControls()
    })
  }

  const change = async (changes: Partial<VoiceCommandsSettings>): Promise<void> => {
    if (!settings.value) return

    const before = settings.value
    settings.value = { ...toRaw(before), ...changes }
    try {
      await api.voiceCommandsSave(toRaw(settings.value))
    } catch (error) {
      settings.value = before
      throw error
    }
  }

  return { settings, state, controls, hotkeyError, change, correct, talk }
}

export function useVoiceCommandsHotkey(): void {
  const { hotkey: stopHotkey } = useStopEverything()
  let registered: string | null = null
  let queue = Promise.resolve()

  const follow = async (wanted: string, taken: string): Promise<void> => {
    if (registered) {
      await unregister(registered).catch(() => undefined)
      registered = null
      talk(false)
    }
    hotkeyError.value = null
    if (!wanted) return

    if (wanted === taken) {
      hotkeyError.value = 'Stop everything already uses this hotkey. Pick a different one.'
      return
    }
    try {
      await register(wanted, (event) => talk(event.state === 'Pressed'))
      registered = wanted
    } catch (error) {
      console.error('Failed to register the push to talk hotkey:', error)
      hotkeyError.value = "Couldn't register this hotkey. Another app may already use it, so pick a different one."
    }
  }

  watch(
    [() => (isOn('voicecommands') && settings.value?.talk ? settings.value.hotkey : ''), stopHotkey],
    ([wanted, taken]) => (queue = queue.then(() => follow(wanted, taken))),
    { immediate: true }
  )
}
