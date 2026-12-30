import { describe, expect, it } from 'vitest'

import { formatActivityValue } from './activityValue'

describe('formatActivityValue', () => {
  const toy = { type: 'intiface-toy', createdAt: 1000 }

  it('says how high a toy drag went, how long it took and where it ended', () => {
    expect(formatActivityValue({ ...toy, value: 0, peak: 0.8, endedAt: 13_000 })).toBe('up to 80% · 12s · ended at 0%')
    expect(formatActivityValue({ ...toy, value: 0.8, peak: 0.8, endedAt: 13_000 })).toBe('80% · 12s')
  })

  it('leaves out what a tap or an older row has nothing to say about', () => {
    expect(formatActivityValue({ ...toy, value: 0.5, peak: 0.5 })).toBe('50%')
    expect(formatActivityValue({ ...toy, value: 0.5 })).toBe('50%')
    expect(formatActivityValue({ ...toy, value: 0.5, peak: 0.5, endedAt: 1400 })).toBe('50%')
  })

  it('keeps other controls as they were', () => {
    expect(formatActivityValue({ type: 'slider', createdAt: 0, value: 0.64, peak: 0.9, endedAt: 5000 })).toBe('0.64')
    expect(formatActivityValue({ type: 'boolean', createdAt: 0, value: true })).toBe('On')
  })
})
