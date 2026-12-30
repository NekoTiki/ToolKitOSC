import type { OpenShockTotals } from '@renderer/lib/tauri-bridge'
import { describe, expect, it } from 'vitest'

import { byMode, countOf, firstDay } from './openShockStats'

const row = (type: OpenShockTotals['type'], count: number, durationMs: number, averageIntensity: number, live = false): OpenShockTotals => ({
  type,
  live,
  count,
  durationMs,
  averageIntensity,
  maxIntensity: averageIntensity + 10
})

describe('byMode', () => {
  it('joins live and normal activity, weighted by how long each lasted', () => {
    expect(byMode([row('Shock', 2, 1000, 10), row('Shock', 1, 3000, 30, true)])).toEqual([{ mode: 'Shock', count: 3, seconds: 4, average: 25, strongest: 40 }])
  })

  it('leaves stops out', () => {
    const totals = [row('Stop', 9, 2700, 0), row('Sound', 2, 600, 100)]

    expect(byMode(totals).map((total) => total.mode)).toEqual(['Sound'])
    expect(countOf(totals)).toBe(2)
  })
})

it('counts the days back from today, across months', () => {
  const now = new Date(2026, 2, 3, 23, 30)

  expect(firstDay('today', now)).toBe('2026-03-03')
  expect(firstDay('week', now)).toBe('2026-02-25')
  expect(firstDay('all', now)).toBeNull()
})
