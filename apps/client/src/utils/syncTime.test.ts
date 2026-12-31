import { describe, expect, it } from 'vitest'

import { timeLeft } from './syncTime'

describe('timeLeft', () => {
  it('counts seconds only in the last minute', () => {
    expect([-5, 45_000, 60_000, 61_000, 3_600_000, 5_400_000].map(timeLeft)).toEqual(['0 s', '45 s', '1 min', '2 min', '1 h', '1 h 30 min'])
  })
})
