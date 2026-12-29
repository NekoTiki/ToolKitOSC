import type { MicrophonesSettings, MicrophonesState } from '@renderer/lib/tauri-bridge'
import { describe, expect, it } from 'vitest'

import { currentPlace, microphoneRows, nextWanted, placesOf, shortName, sourcesToAdd, wantedIn, withoutSource, withSource, withWanted } from './microphones'

const settings: MicrophonesSettings = {
  microphones: { desk: 'Old name', gone: 'Unplugged' },
  places: { desktop: { desk: false, gone: true }, vr: { desk: true } }
}
const state: MicrophonesState = {
  vr: true,
  source: 'virtualdesktop',
  wavelink: {
    connected: true,
    error: null,
    microphones: [
      { id: 'desk', name: 'Desk', muted: false },
      { id: 'headset', name: 'Headset', muted: true }
    ]
  },
  voicemeeter: { connected: true, error: null, microphones: [{ id: 'voicemeeter:potato:1:Desk', name: 'Rod Mic', muted: false }] }
}
const [desk, headset] = microphoneRows(settings, state, 'wavelink')

describe('microphones', () => {
  it('lists what Wave Link has, then the ones you set up that are missing', () => {
    expect(microphoneRows(settings, state, 'wavelink')).toEqual([...state.wavelink.microphones, { id: 'gone', name: 'Unplugged', muted: null }])
  })

  it('keeps the microphones of each app apart', () => {
    const saved = withWanted(settings, 'vr', { id: 'voicemeeter:banana:0:Old', name: 'Old', muted: null }, 'muted')

    expect(microphoneRows(saved, state, 'voicemeeter').map((mic) => mic.id)).toEqual(['voicemeeter:potato:1:Desk', 'voicemeeter:banana:0:Old'])
    expect(microphoneRows(saved, state, 'wavelink')).toEqual(microphoneRows(settings, state, 'wavelink'))
  })

  it('changes one microphone in one place', () => {
    const changed = withWanted(settings, 'vr', headset!, 'on')

    expect(changed.places).toEqual({ desktop: { desk: false, gone: true }, vr: { desk: true, headset: false } })
    expect(wantedIn(changed, 'vr', 'headset')).toBe('on')
    expect(wantedIn(changed, 'desktop', 'headset')).toBe('leave')
    expect(withWanted(changed, 'vr', desk!, 'leave').places.vr).toEqual({ headset: false })
  })

  it('never passes through On on the way from Leave to Muted', () => {
    expect(nextWanted('leave')).toBe('muted')
    expect(nextWanted('muted')).toBe('on')
    expect(nextWanted('on')).toBe('leave')
  })

  it('drops the Microphone ( ) Windows puts around a name', () => {
    expect(shortName('Microphone (Virtual Desktop Audio)')).toBe('Virtual Desktop Audio')
    expect(shortName('Microphone (Steam Streaming Mic')).toBe('Steam Streaming Mic')
    expect(shortName('3- RODE NT-USB')).toBe('3- RODE NT-USB')
  })

  it('starts a source from the VR settings and goes back to them once removed', () => {
    const added = withSource(settings, 'virtualdesktop')

    expect(currentPlace(settings, state)).toBe('vr')
    expect(added.places.virtualdesktop).toEqual({ desk: true })
    expect(currentPlace(added, state)).toBe('virtualdesktop')
    expect(currentPlace(added, { ...state, vr: false })).toBe('desktop')
    expect(currentPlace(added, { ...state, vr: null })).toBeNull()
    expect(withoutSource(added, 'virtualdesktop')).toEqual(settings)
  })

  it('offers the known sources and one it has never heard of while you use it', () => {
    const added = withSource(settings, 'vrlink')

    expect(placesOf(added).map((place) => place.label)).toEqual(['Desktop', 'Steam Link', 'VR'])
    expect(sourcesToAdd(added, 'alvr_server').map((place) => place.label)).toEqual(['Virtual Desktop', 'Meta Link', 'Index or Vive', 'alvr_server'])
  })
})
