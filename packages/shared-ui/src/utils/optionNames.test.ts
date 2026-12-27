import { expect, it } from 'vitest'

import { shownOptions } from './optionNames'

const options = [
  { name: 'Pants', value: 3 },
  { name: ' ', value: 1 },
  { name: 'Skirt', value: 2 }
]

it('leaves out options without a name and keeps the position commands use', () => {
  expect(shownOptions(options).map(({ name, index }) => [name, index])).toEqual([
    ['Skirt', 2],
    ['Pants', 0]
  ])
})

it('shows the host the number of an option without a name', () => {
  expect(shownOptions(options, true).map(({ name, index }) => [name, index])).toEqual([
    ['1', 1],
    ['Skirt', 2],
    ['Pants', 0]
  ])
})
