import type { AiMark, ControlType } from '@toolkitosc/shared-ui'

export const aiMarkOf = (control: Pick<ControlType, 'ai' | 'createdBy'>): AiMark | undefined => control.ai ?? (control.createdBy ? { ...control.createdBy, action: 'created' } : undefined)

export const keptControl = <T extends Pick<ControlType, 'ai' | 'createdBy'>>(control: T): T => ({ ...control, ai: aiMarkOf(control), createdBy: undefined })
