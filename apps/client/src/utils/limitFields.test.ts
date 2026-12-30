import type { ControlType } from '@toolkitosc/shared-ui'
import { describe, expect, it } from 'vitest'

import { isLimitable, limitSliders, shownLimit, withLimit } from './limitFields'

const shocker = {
  id: 'c',
  name: 'Zap',
  type: 'open-shock-choice',
  mode: 'Shock',
  shockers: [],
  intensity: { min: 5, max: 60 },
  duration: { min: 300, max: 3000 },
  cooldown: 4000,
  animationDuration: 3000
} satisfies ControlType

describe('limit sliders', () => {
  const [intensity, , cooldown] = limitSliders(shocker)

  it("stop at the control's own limits", () => {
    expect(intensity).toMatchObject({ key: 'max', max: 0.6 })
    expect(cooldown).toMatchObject({ key: 'minCooldownMs', min: 4000 })
  })

  it("run to the highest any control can go, but don't pass this one", () => {
    expect(intensity).toMatchObject({ to: 1, max: 0.6 })
    expect(cooldown).toMatchObject({ from: 0, min: 4000 })
    expect(withLimit(intensity!, { max: 0.2 }, 0.9)).toEqual({})
    expect(withLimit(cooldown!, { minCooldownMs: 9000 }, 1000)).toEqual({})
  })

  it('show the control when the profile says nothing, or allows more', () => {
    expect(shownLimit(intensity!, undefined)).toBe(0.6)
    expect(shownLimit(intensity!, { max: 0.9 })).toBe(0.6)
    expect(shownLimit(cooldown!, { minCooldownMs: 1000 })).toBe(4000)
    expect(shownLimit(intensity!, { max: 0.2 })).toBe(0.2)
  })

  it("back at the control's limit leaves nothing in the profile", () => {
    expect(withLimit(intensity!, { max: 0.2, maxDurationMs: 500 }, 0.6)).toEqual({ maxDurationMs: 500 })
    expect(withLimit(cooldown!, { minCooldownMs: 9000 }, 4000)).toEqual({})
    expect(withLimit(cooldown!, {}, 9000)).toEqual({ minCooldownMs: 9000 })
  })
})

it('a beep has no intensity, and a plain toggle has no limits', () => {
  expect(limitSliders({ ...shocker, mode: 'Sound' }).map((slider) => slider.key)).toEqual(['maxDurationMs', 'minCooldownMs'])
  expect(isLimitable(shocker)).toBe(true)
  expect(isLimitable({ id: 't', name: 'T', type: 'boolean', inputAddress: '/a' })).toBe(false)
})
