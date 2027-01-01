import { ref } from 'vue'

import type { ToyHoldState } from '../types/protocol'
import { formatCountdown } from '../utils/duration'
import { scoped } from './controlScope'

export type ToyHold = Omit<ToyHoldState, 'leftMs'> & { endsAt?: number; canFree?: boolean }

export const toyHoldLabel = ({ by, barred, endsAt }: ToyHold, now: number): string => {
  const label = barred ? 'Let someone else have a go' : by ? `${by} is using this` : 'In use'

  return endsAt ? `${label} · ${formatCountdown(endsAt - now)}` : label
}

const make = () => ({ holds: ref<Record<string, ToyHold>>({}) })

const globalState = make()

type State = ReturnType<typeof make>

export function useToyHolds(): {
  holds: State['holds']
  setHolds: (value: Record<string, ToyHoldState & { canFree?: boolean }>) => void
} {
  const { holds } = scoped('toyHolds', globalState, make)

  const setHolds = (value: Record<string, ToyHoldState & { canFree?: boolean }>): void => {
    holds.value = Object.fromEntries(Object.entries(value).map(([id, { leftMs, ...hold }]) => [id, { ...hold, ...(leftMs !== undefined && { endsAt: Date.now() + leftMs }) }]))
  }

  return { holds, setHolds }
}
