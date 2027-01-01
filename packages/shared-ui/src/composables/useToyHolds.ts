import { ref } from 'vue'

import type { ToyHoldsMessage, ToyHoldState } from '../types/protocol'
import { formatCountdown } from '../utils/duration'
import { scoped } from './controlScope'

export type ToyHold = Omit<ToyHoldState, 'leftMs'> & { endsAt?: number; canFree?: boolean }

export const toyHoldLabel = ({ by, barred, endsAt }: ToyHold, now: number): string => {
  const label = barred ? 'Others first' : by ? `${by} is using this` : 'In use'

  return endsAt ? `${label} · ${formatCountdown(endsAt - now)}` : label
}

export interface ToyAsking {
  allowed: boolean
  asked?: string
  refused: boolean
}

const make = () => ({ holds: ref<Record<string, ToyHold>>({}), asking: ref<ToyAsking>({ allowed: false, refused: false }) })

const globalState = make()

type State = ReturnType<typeof make>

export function useToyHolds(): {
  holds: State['holds']
  asking: State['asking']
  setMessage: (message: ToyHoldsMessage) => void
  setHolds: (value: Record<string, ToyHoldState & { canFree?: boolean }>) => void
} {
  const { holds, asking } = scoped('toyHolds', globalState, make)

  const setHolds = (value: Record<string, ToyHoldState & { canFree?: boolean }>): void => {
    holds.value = Object.fromEntries(Object.entries(value).map(([id, { leftMs, ...hold }]) => [id, { ...hold, ...(leftMs !== undefined && { endsAt: Date.now() + leftMs }) }]))
  }

  const setMessage = ({ controls, canAsk, asked, refusedMs }: ToyHoldsMessage): void => {
    setHolds(controls ?? {})
    asking.value = { allowed: canAsk === true, asked, refused: refusedMs !== undefined }
  }

  return { holds, asking, setHolds, setMessage }
}
