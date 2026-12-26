import { getUUID } from '@renderer/utils/uuid'
import type { BooleanEnumControl } from '@toolkitosc/shared-ui'

type Option = BooleanEnumControl['inputs'][number]
export type ToggleState = 'on' | 'off' | 'leave'

export const togglesOf = (options: Option[]): string[] => [
  ...new Set(options.flatMap(({ inputAddress }) => [...inputAddress.true, ...inputAddress.false]).filter((address) => address.trim()))
]

export const toggleState = ({ inputAddress }: Option, address: string): ToggleState =>
  inputAddress.true.includes(address) ? 'on' : inputAddress.false.includes(address) ? 'off' : 'leave'

export const withToggle = (option: Option, address: string, state: ToggleState): Option => {
  const on = option.inputAddress.true.filter((a) => a.trim() && a !== address)
  const off = option.inputAddress.false.filter((a) => a.trim() && a !== address)

  return { ...option, inputAddress: { true: state === 'on' ? [...on, address] : on, false: state === 'off' ? [...off, address] : off } }
}

export const newOption = (toggles: string[], index: number): Option => ({
  id: getUUID(),
  name: '',
  icon: '',
  inputAddress: { true: toggles.filter((_, i) => i === index), false: toggles.filter((_, i) => i !== index) }
})
