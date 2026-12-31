import { ref } from 'vue'

import { scoped } from './controlScope'

export type ToyLevels = Record<string, number[]>

const make = () => ({ levels: ref<ToyLevels>({}) })

const globalState = make()

type State = ReturnType<typeof make>

export function useToyLevels(): {
  levels: State['levels']
  setLevels: (value: ToyLevels) => void
} {
  const { levels } = scoped('toyLevels', globalState, make)

  const setLevels = (value: ToyLevels): void => {
    if (JSON.stringify(value) === JSON.stringify(levels.value)) return

    levels.value = value
  }

  return { levels, setLevels }
}
