import { describe, expect, it } from 'vitest'

import { formatCountdown, formatDuration } from './duration'

describe('formatDuration', () => {
  it('shows seconds below a minute, then minutes and hours', () => {
    expect([0, 250, 1500, 45_000, 59_994, 59_996, 60_000, 90_000, 300_000, 3_600_000, 3_900_000].map((ms) => formatDuration(ms))).toEqual([
      '0s', '0.25s', '1.5s', '45s', '59.99s', '1m', '1m', '1m 30s', '5m', '1h', '1h 5m'
    ])
  })

  it('keeps its decimals for a running timer, below a minute only', () => {
    expect([3000, 59_940, 59_960, 90_400].map((ms) => formatDuration(ms, 1))).toEqual(['3.0s', '59.9s', '1m', '1m 30s'])
  })

  it('counts down in whole seconds and stops at 0', () => {
    expect([-5, 1, 1000, 60_001].map(formatCountdown)).toEqual(['0s', '1s', '1s', '1m 1s'])
  })
})
