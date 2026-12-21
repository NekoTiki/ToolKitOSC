import { ref } from 'vue'

import type { OpenShockControlValue } from '../types/openShock'
import { scoped } from './controlScope'

export type { OpenShockControlValue }



const make = () => ({ controlValue: ref<Map<string, OpenShockControlValue>>(new Map()), lastUpdate: ref<{ controlId: string; value: OpenShockControlValue } | null>(null) })

const globalState = make()

type State = ReturnType<typeof make>

export function useOpenShockControl(): {
  controlValue: State['controlValue']
  lastUpdate: State['lastUpdate']
  setValue: (controlId: string, value: OpenShockControlValue) => void
} {
  const { controlValue, lastUpdate } = scoped('openShock', globalState, make)

  const setValue = (controlId: string, value: OpenShockControlValue): void => {
    const next = new Map(controlValue.value)

    next.set(controlId, value)
    controlValue.value = next

    lastUpdate.value = { controlId, value }
  }

  return { controlValue, lastUpdate, setValue }
}
