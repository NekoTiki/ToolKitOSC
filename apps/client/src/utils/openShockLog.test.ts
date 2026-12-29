import type { OpenShockLogEntry } from '@renderer/lib/tauri-bridge'
import { describe, expect, it } from 'vitest'

import { LOG_LIMIT, mergeLogs } from './openShockLog'

const entry = (at: string, shockerId = 'leg'): OpenShockLogEntry => ({ shockerId, shocker: 'Leg', at, mode: 'Shock', intensity: 20, duration: 500, live: false, by: 'Sam', ours: true, via: null })

describe('mergeLogs', () => {
  it('keeps one entry when history and the live log both have it', () => {
    expect(mergeLogs([entry('2026-12-29T21:43:00.1234567Z')], [entry('2026-12-29T21:43:00.123456Z')])).toHaveLength(1)
    expect(mergeLogs([entry('2026-12-29T21:43:00.1234567Z')], [entry('2026-12-29T21:43:00.123456Z', 'arm')])).toHaveLength(2)
  })

  it('puts the newest first and stops at the limit', () => {
    const many = Array.from({ length: LOG_LIMIT + 5 }, (_, i) => entry(new Date(Date.UTC(2026, 0, 1, 0, i)).toISOString()))
    const merged = mergeLogs(many, [])

    expect(merged).toHaveLength(LOG_LIMIT)
    expect(merged[0]).toEqual(many.at(-1))
  })
})
