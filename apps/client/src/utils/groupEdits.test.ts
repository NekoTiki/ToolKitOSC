import { withControlsMoved, withControlsRestored, withoutControls } from '@renderer/utils/groupEdits'
import type { ControlGroup } from '@toolkitosc/shared-ui'
import { expect, it } from 'vitest'

const group = (id: string, ...controls: string[]): ControlGroup => ({ id, name: id, controls: controls.map((c) => ({ id: c, type: 'boolean', name: c, inputAddress: c })) })
const shape = (groups: ControlGroup[]): Record<string, string> => Object.fromEntries(groups.map((g) => [g.id, g.controls.map((c) => c.id).join('')]))

const before = [group('one', 'a', 'b', 'c', 'd'), group('two', 'e')]

it('undoes a delete, keeping what changed since', () => {
  const after = withoutControls(before, ['b', 'd'])
  after[1]!.controls.push(...group('x', 'f').controls)

  expect(shape(after)).toEqual({ one: 'ac', two: 'ef' })
  expect(shape(withControlsRestored(after, before, ['b', 'd']))).toEqual({ one: 'abcd', two: 'ef' })
})

it('undoes a move', () => {
  const after = withControlsMoved(before, ['a', 'c'], 'two')

  expect(shape(after)).toEqual({ one: 'bd', two: 'eac' })
  expect(shape(withControlsRestored(after, before, ['a', 'c']))).toEqual({ one: 'abcd', two: 'e' })
})

it('keeps edits made after a move when undoing it', () => {
  const after = withControlsMoved(before, ['a'], 'two')
  after[1]!.controls = after[1]!.controls.map((c) => (c.id === 'a' ? { ...c, name: 'Renamed' } : c))

  expect(withControlsRestored(after, before, ['a'])[0]!.controls[0]!.name).toBe('Renamed')
})

it('undoes an add', () => {
  expect(shape(withControlsRestored([group('one', 'a', 'b', 'c', 'd', 'n'), before[1]!], before, ['n']))).toEqual({ one: 'abcd', two: 'e' })
})

it("leaves another avatar's groups alone", () => {
  expect(shape(withControlsRestored([group('other', 'z')], before, ['a']))).toEqual({ other: 'z' })
})
