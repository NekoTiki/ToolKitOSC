import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { startsAction } from '../server/utils/drags'

describe('startsAction', () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())

  it('counts a drag once, until 3 seconds without movement', () => {
    expect(startsAction('room', 'kim', 'toy', 'intiface-toy')).toBe(true)

    for (let step = 0; step < 5; step++) {
      vi.advanceTimersByTime(2900)
      expect(startsAction('room', 'kim', 'toy', 'intiface-toy')).toBe(false)
    }

    vi.advanceTimersByTime(3000)
    expect(startsAction('room', 'kim', 'toy', 'intiface-toy')).toBe(true)
  })

  it('keeps viewers, controls and rooms apart', () => {
    expect(startsAction('a', 'kim', 'one', 'slider')).toBe(true)
    expect(startsAction('a', 'sam', 'one', 'slider')).toBe(true)
    expect(startsAction('a', 'kim', 'two', 'slider')).toBe(true)
    expect(startsAction('b', 'kim', 'one', 'slider')).toBe(true)
  })

  it('counts every press of anything else', () => {
    expect(startsAction('room', 'kim', 'hat', 'toggle')).toBe(true)
    expect(startsAction('room', 'kim', 'hat', 'toggle')).toBe(true)
  })
})
