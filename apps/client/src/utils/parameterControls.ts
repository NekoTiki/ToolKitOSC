import type { ParameterKind, PickableParameter } from '@renderer/utils/pickableParameters'
import { getUUID } from '@renderer/utils/uuid'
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

  const count = Math.min(16, Math.max(1, Math.trunc(current) || 0) + 1)

  return { ...base, type, options: Array.from({ length: count }, (_, value) => ({ name: String(value), value, icon: '' })) }
}
