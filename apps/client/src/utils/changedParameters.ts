import type { PickableParameter } from '@renderer/utils/pickableParameters'

const MAX_SHOWN = 6
const RESTLESS_AFTER = 4

export const noteChange = (shown: string[], changes: Map<string, number>, param: PickableParameter): string[] => {
  if (!param.setting) {
    if (param.kind === 'Float') return shown

    const count = (changes.get(param.address) ?? 0) + 1
    changes.set(param.address, count)

    if (count > RESTLESS_AFTER) return shown.filter((address) => address !== param.address)
  }

  return shown.includes(param.address) ? shown : [param.address, ...shown].slice(0, MAX_SHOWN)
}
