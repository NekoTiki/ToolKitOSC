import type { ControlEditor } from '@renderer/composables/useControlEditor'
import type { ControlType } from '@toolkitosc/shared-ui'
import { isOpenShockType } from '@toolkitosc/shared-ui'

type Draft = ControlEditor['model']['value']

const TRYABLE: ControlType['type'][] = ['boolean', 'button', 'slider', 'boolean-group', 'boolean-enum', 'preset', 'open-shock-hold', 'bhaptics', 'owo', 'voice-fx']

export const canTry = (type?: ControlType['type']): boolean => !!type && (TRYABLE.includes(type) || isOpenShockType(type))

export const tryNote = (type?: ControlType['type']): string => {
  if (type === 'voice-fx') return 'This is real: it plays on your voice.'
  if (type === 'bhaptics' || type === 'owo') return "This is real: you'll feel it."
  if (type === 'open-shock-hold') return 'This is real: it vibrates your shocker while you hold it.'
  if (isOpenShockType(type)) return 'This is real: it runs your shocker with the settings below.'

  return 'This is real: it changes your avatar in VRChat, and it stays that way.'
}

export const triedControl = (draft: Draft): ControlType => {
  const control = { ...draft, name: draft.name?.trim() || 'Untitled control' } as ControlType

  if (control.type === 'boolean-group') return { ...control, inputs: control.inputs.filter((input) => input.inputAddress) }
  if (control.type === 'boolean-enum') return { ...control, inputs: control.inputs.map((input, index) => ({ ...input, name: input.name.trim() || `Option ${index + 1}` })) }

  return control
}
