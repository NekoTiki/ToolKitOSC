import type { MicrophonesSettings, MicrophonesState, MixerKey } from '@renderer/lib/tauri-bridge'
import _ from 'lodash'

export type MicrophoneWanted = 'leave' | 'on' | 'muted'

export interface MicrophoneRow {
  id: string
  name: string
  muted: boolean | null
}

export interface MicrophonePlace {
  key: string
  label: string
  icon: string
}

export const MIXERS: { value: MixerKey; label: string }[] = [
  { value: 'wavelink', label: 'Wave Link' },
  { value: 'voicemeeter', label: 'Voicemeeter' }
]

const mixerOf = (id: string): MixerKey => (id.startsWith('voicemeeter:') ? 'voicemeeter' : 'wavelink')

export const DESKTOP: MicrophonePlace = { key: 'desktop', label: 'Desktop', icon: 'i-lucide-monitor' }
export const VR: MicrophonePlace = { key: 'vr', label: 'VR', icon: 'i-lucide-glasses' }

const SOURCES: Record<string, string> = {
  virtualdesktop: 'Virtual Desktop',
  vrlink: 'Steam Link',
  oculus: 'Meta Link',
  lighthouse: 'Index or Vive'
}

export const sourcePlace = (key: string): MicrophonePlace => ({ key, label: SOURCES[key] ?? key, icon: 'i-lucide-cast' })

export const placesOf = (settings: MicrophonesSettings): MicrophonePlace[] => [
  DESKTOP,
  ..._.without(Object.keys(settings.places), DESKTOP.key, VR.key).map(sourcePlace),
  VR
]

export const sourcesToAdd = (settings: MicrophonesSettings, current: string | null): MicrophonePlace[] =>
  _.uniq([...Object.keys(SOURCES), ...(current ? [current] : [])])
    .filter((key) => !settings.places[key])
    .map(sourcePlace)

export const currentPlace = (settings: MicrophonesSettings, state: MicrophonesState): string | null => {
  if (state.vr === null) return null
  if (!state.vr) return DESKTOP.key

  return state.source && settings.places[state.source] ? state.source : VR.key
}

export const microphoneRows = (settings: MicrophonesSettings, state: MicrophonesState, mixer: MixerKey): MicrophoneRow[] => {
  const { microphones } = state[mixer]
  const connected = new Set(microphones.map((mic) => mic.id))
  const used = new Set(Object.values(settings.places).flatMap((place) => Object.keys(place)))

  return [
    ...microphones,
    ...[...used].filter((id) => mixerOf(id) === mixer && !connected.has(id)).map((id) => ({ id, name: settings.microphones[id] ?? id, muted: null }))
  ]
}

export const wantedIn = (settings: MicrophonesSettings, place: string, id: string): MicrophoneWanted => {
  const muted = settings.places[place]?.[id]

  return muted === undefined ? 'leave' : muted ? 'muted' : 'on'
}

export const shortName = (name: string): string => /^Microphone \((.+?)\)?$/.exec(name)?.[1] ?? name

const ORDER: MicrophoneWanted[] = ['leave', 'muted', 'on']

export const nextWanted = (wanted: MicrophoneWanted): MicrophoneWanted => ORDER[(ORDER.indexOf(wanted) + 1) % ORDER.length]!

export const withWanted = (settings: MicrophonesSettings, place: string, mic: MicrophoneRow, wanted: MicrophoneWanted): MicrophonesSettings => {
  const others = _.omit(settings.places[place] ?? {}, mic.id)

  return {
    microphones: { ...settings.microphones, [mic.id]: mic.name },
    places: { ...settings.places, [place]: wanted === 'leave' ? others : { ...others, [mic.id]: wanted === 'muted' } }
  }
}

export const withSource = (settings: MicrophonesSettings, source: string): MicrophonesSettings => ({
  ...settings,
  places: { ...settings.places, [source]: { ...settings.places[VR.key] } }
})

export const withoutSource = (settings: MicrophonesSettings, source: string): MicrophonesSettings => ({ ...settings, places: _.omit(settings.places, source) })
