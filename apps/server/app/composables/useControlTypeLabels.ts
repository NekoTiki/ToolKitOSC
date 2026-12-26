import type { ControlTypes } from '@toolkitosc/shared-ui'
import { CONTROL_TYPE_LABELS } from '@toolkitosc/shared-ui'

export function useControlTypeLabels(): { labelFor: (type: string) => string } {
  function labelFor(type: string): string {
    return CONTROL_TYPE_LABELS[type as ControlTypes] ?? type
  }

  return { labelFor }
}
