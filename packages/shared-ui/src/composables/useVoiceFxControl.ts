import { ref } from 'vue'

import type { VoiceFxControlState } from '../types/protocol'
import { scoped } from './controlScope'

// Which Voice effects controls are on or cooling down, by control id. The host fills it from the
// app and sends it on as 'voicefx-value-update'; viewers fill it from that.
// Module-scope singleton, like useOwoControl.ts: one voice, whatever tile shows it.

const make = () => ({ controls: ref<Record<string, VoiceFxControlState>>({}) })

const globalState = make()

type State = ReturnType<typeof make>

export function useVoiceFxControl(): {
  controls: State['controls']
  setControls: (value: Record<string, VoiceFxControlState>) => void
} {
  const { controls } = scoped('voiceFx', globalState, make)

  const setControls = (value: Record<string, VoiceFxControlState>): void => {
    if (JSON.stringify(value) === JSON.stringify(controls.value)) return

    controls.value = value
  }

  return { controls, setControls }
}
