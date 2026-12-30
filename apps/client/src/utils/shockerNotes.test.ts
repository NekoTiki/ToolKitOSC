import type { OpenShockShocker } from '@renderer/lib/tauri-bridge'
import { describe, expect, it } from 'vitest'

import { shockerNotes } from './shockerNotes'

const all = { shock: true, vibrate: true, sound: true, live: true }
const none = { intensity: null, duration: null }
const notes = (shocker: Partial<OpenShockShocker>, wanted: Partial<Parameters<typeof shockerNotes>[0]> = {}): string[] =>
  shockerNotes({ mode: 'Shock', shockers: ['leg'], intensity: 80, duration: 5000, ...wanted }, [
    { id: 'hub', name: 'Hub', shockers: [{ id: 'leg', name: 'Leg', isPaused: false, permissions: all, limits: none, ...shocker }] }
  ])

describe('shockerNotes', () => {
  it('says nothing when OpenShock allows it all', () => {
    expect(notes({})).toEqual([])
    expect(notes({ isPaused: true }, { shockers: ['arm'] })).toEqual([])
  })

  it('names limits that will lower a control', () => {
    expect(notes({ limits: { intensity: 60, duration: 2000 } })).toEqual(['Leg is limited to 60% and 2.0 s on OpenShock. Anything above is lowered.'])
    expect(notes({ limits: { intensity: 60, duration: null } }, { mode: 'Sound' })).toEqual([])
  })

  it('names modes the shocker refuses', () => {
    expect(notes({ permissions: { ...all, shock: false } })).toEqual(["Leg doesn't allow shocks on OpenShock."])
    expect(notes({ permissions: { ...all, sound: false } }, { warn: true })).toEqual(["Leg doesn't allow beeps on OpenShock, so it fires without a warning."])
    expect(notes({ permissions: { ...all, live: false } }, { mode: 'Vibrate', live: true })).toEqual(["Leg doesn't allow live control on OpenShock."])
  })
})
