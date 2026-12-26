import { describe, expect, it } from 'vitest'

import { stackedRows } from '../app/utils/stackedRows'

const rows = (count: number) => Array.from({ length: count }, (_, i) => ({ label: `T${i}`, value: i + 1 }))

describe('stackedRows', () => {
  it('gives every row its own color up to eight', () => {
    const stacked = stackedRows(rows(8))

    expect(stacked.map((row) => row.label)).toEqual(rows(8).map((row) => row.label))
    expect(new Set(stacked.map((row) => row.color)).size).toBe(8)
  })

  it('folds the rest into Other without losing any', () => {
    const stacked = stackedRows(rows(16))

    expect(stacked).toHaveLength(8)
    expect(stacked.at(-1)).toMatchObject({ label: 'Other (9)', value: 108 })
    expect(stacked.reduce((sum, row) => sum + row.value, 0)).toBe(136)
    expect(stacked.at(-1)!.parts.at(-1)).toMatchObject({ label: 'T15', value: 16 })
  })
})
