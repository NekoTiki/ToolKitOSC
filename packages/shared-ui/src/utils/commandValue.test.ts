import { describe, expect, it } from 'vitest'

import { describeCommand, formatCommandValue } from './commandValue'

describe('shocker commands', () => {
  const sent = (mode?: 'Shock' | 'Vibrate' | 'Sound') => ({ intensity: 100, duration: 500, shockers: ['Leg'], mode })

  it('leaves the strength out of a beep', () => {
    expect(formatCommandValue(sent('Sound'))).toBe('0.5s')
    expect(formatCommandValue(sent('Shock'))).toBe('100% • 0.5s')
  })

  it('names what was sent', () => {
    expect(describeCommand(undefined, 'open-shock-fixed', sent('Sound'))).toBe('sent a beep · 0.5s')
    expect(describeCommand(undefined, 'open-shock-fixed', sent('Vibrate'))).toBe('sent a vibration · 100% • 0.5s')
    expect(describeCommand(undefined, 'open-shock-fixed', sent())).toBe('sent a shock · 100% • 0.5s')
  })
})
