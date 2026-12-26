import { noteChange } from '@renderer/utils/changedParameters'
import type { PickableParameter } from '@renderer/utils/pickableParameters'
import { expect, it } from 'vitest'

const param = (address: string, setting: boolean, kind: PickableParameter['kind'] = 'Bool'): PickableParameter => ({ name: address, address, label: address, kind, setting })

it('puts a new change first and keeps rows in place after that', () => {
  const changes = new Map<string, number>()
  const shown = ['a', 'b', 'a'].reduce((list, name) => noteChange(list, changes, param(name, true)), [] as string[])

  expect(shown).toEqual(['b', 'a'])
})

it('drops an unsaved parameter that keeps changing on its own', () => {
  const changes = new Map<string, number>()
  let shown: string[] = []

  for (let i = 0; i < 4; i++) shown = noteChange(shown, changes, param('PAT', false))
  expect(shown).toEqual(['PAT'])
  expect(noteChange(shown, changes, param('PAT', false))).toEqual([])
})

it('ignores unsaved floats, like face tracking', () => {
  expect(noteChange([], new Map(), param('JawOpen', false, 'Float'))).toEqual([])
})
