import type { ParameterKind, PickableParameter } from '@renderer/utils/pickableParameters'
import { getUUID } from '@renderer/utils/uuid'
import { unnamedOptions } from '@renderer/utils/valueNames'
import type { ControlType } from '@toolkitosc/shared-ui'

export type ParameterControlType = 'boolean' | 'button' | 'enum' | 'step-enum' | 'slider'

export const PARAMETER_CONTROL_TYPES: Record<ParameterKind, { value: ParameterControlType; label: string }[]> = {
  Bool: [
    { value: 'boolean', label: 'Toggle' },
    { value: 'button', label: 'Button' }
  ],
  Int: [
    { value: 'enum', label: 'Options' },
    { value: 'step-enum', label: 'Previous / next' }
  ],
  Float: [{ value: 'slider', label: 'Slider' }]
}

export const controlForParameter = (param: PickableParameter, type: ParameterControlType, name: string, current: number): ControlType => {
  const base = { id: getUUID(), name: name.trim() || param.label, inputAddress: param.address }

  if (type !== 'enum' && type !== 'step-enum') return { ...base, type }

  return { ...base, type, options: unnamedOptions(current) }
}

export const withRealOptions = (control: ControlType, kindOf: (address: string) => ParameterKind | undefined, currentOf: (address: string) => number): ControlType => {
  if ((control.type !== 'slider' && control.type !== 'step-enum' && control.type !== 'enum') || kindOf(control.inputAddress) !== 'Int') return control

  const { id, name, icon, inputAddress } = control

  return { id, name, icon, inputAddress, type: 'enum', options: unnamedOptions(currentOf(inputAddress)) }
}
