import { firstToName, unnamedOptions, upToLast, withOption } from '@renderer/utils/valueNames'
import { expect, it } from 'vitest'

const values = (options: { value: number }[]): number[] => options.map((option) => option.value)

it('names a value in place, so automations keep pointing at the same option', () => {
  const named = withOption(unnamedOptions(2), 1, { name: 'Skirt' })

  expect(named.map((option) => option.name)).toEqual(['', 'Skirt', ''])
  expect(values(withOption(named, 7))).toEqual([0, 1, 2, 7])
})

it('stops at the last value: the current one when it has a name, the one before when not', () => {
  const options = withOption(unnamedOptions(4), 2, { name: 'Pants' })

  expect(values(upToLast(options, 2))).toEqual([0, 1, 2])
  expect(values(upToLast(options, 3))).toEqual([0, 1, 2])
})

it('never drops a value that has a name', () => {
  expect(values(upToLast(withOption(unnamedOptions(2), 9, { name: 'Coat' }), 1))).toEqual([0, 9])
})

it('starts at the lowest value without a name', () => {
  expect(firstToName(withOption(unnamedOptions(2), 0, { name: 'None' }))).toBe(1)
  expect(firstToName([{ name: 'None', value: 0 }])).toBeUndefined()
})
