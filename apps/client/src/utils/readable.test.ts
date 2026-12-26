import { isFlat, labelOf, parseAnswer, textOf, titleKeyOf } from '@renderer/utils/readable'
import { expect, it } from 'vitest'

const names = new Map([['a1b2', 'Elf Ears']])

it('turns keys into labels', () => {
  expect(labelOf('inputAddress', names)).toBe('Input address')
  expect(labelOf('control_ids', names)).toBe('Controls')
  expect(labelOf('groupId', names)).toBe('Group')
  expect(labelOf('id', names)).toBe('ID')
  expect(labelOf('untrustedName', names)).toBe('Name')
  expect(labelOf('a1b2', names)).toBe('Elf Ears')
  expect(labelOf('VRCFury/Ears', names)).toBe('VRCFury/Ears')
})

it('turns values into text', () => {
  expect(textOf(true, names)).toBe('Yes')
  expect(textOf(null, names)).toBe('Nothing')
  expect(textOf(0, names)).toBe('0')
  expect(textOf('a1b2', names)).toBe('Elf Ears')
  expect(textOf('/avatar/parameters/Ears', names)).toBe('Ears')
  expect(textOf('Hello', names)).toBe('Hello')
})

it('reads answers, plain or JSON', () => {
  expect(parseAnswer('Set')).toEqual({ value: 'Set', cut: false })
  expect(parseAnswer('{"id":"x"}')).toEqual({ value: { id: 'x' }, cut: false })
})

it('keeps what is complete in a cut answer', () => {
  expect(parseAnswer('{"a":[{"n":"x, ]}"},{"n":"y","v":1},{"n":"z…')).toEqual({ value: { a: [{ n: 'x, ]}' }, { n: 'y', v: 1 }, {}] }, cut: true })
  expect(parseAnswer('{"a":1,"b":{"c":"\\"q…')).toEqual({ value: { a: 1, b: {} }, cut: true })
  expect(parseAnswer('Long text…')).toEqual({ value: 'Long text…', cut: true })
})

it('spots flat values and titles', () => {
  expect(isFlat({ a: 1, b: 'x' })).toBe(true)
  expect(isFlat({ a: [1] })).toBe(false)
  expect(titleKeyOf({ id: 1, name: 'Ears' })).toBe('name')
  expect(titleKeyOf({ name: '' })).toBeUndefined()
})
