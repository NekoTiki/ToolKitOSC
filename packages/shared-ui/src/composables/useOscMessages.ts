import { ref } from 'vue'

import type { OSCArg } from '../types/osc'
import { scoped } from './controlScope'

// Read-only OSC-state singleton. Both apps' control-rendering components read through `get()`
// regardless of who populates `args` — the desktop client's populate-side composable mutates it
// from window.api/Tauri events, the server's viewer populates it from `args-initial`/`args-update`
// WS messages. Each app's own useOscMessages.ts wraps this with its populate-side logic.

const make = () => ({ args: ref<Record<string, OSCArg[]>>({}) })

const globalState = make()

type State = ReturnType<typeof make>

export const args = globalState.args

export function useOscMessages(): {
  args: State['args']
  get: <T>(address: string, defaultValue: T) => T
} {
  const { args } = scoped('osc', globalState, make)

  function get<T>(address: string, defaultValue: T): T {
    return (args.value?.[address]?.[0] as T) ?? defaultValue
  }

  return { args, get }
}
