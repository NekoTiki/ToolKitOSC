import type { OpenShockHub, OpenShockShocker } from '@renderer/lib/tauri-bridge'
import type { OpenShockControl } from '@toolkitosc/shared-ui'
import { formatDuration } from '@toolkitosc/shared-ui'

type Wanted = Pick<OpenShockControl, 'mode' | 'warn' | 'shockers'> & { intensity: number; duration: number; live?: boolean }

const MODE: Record<OpenShockControl['mode'], { key: 'shock' | 'vibrate' | 'sound'; plural: string }> = {
  Shock: { key: 'shock', plural: 'shocks' },
  Vibrate: { key: 'vibrate', plural: 'vibrations' },
  Sound: { key: 'sound', plural: 'beeps' }
}

const note = (wanted: Wanted, { name, isPaused, permissions, limits }: OpenShockShocker): string[] => {
  const { key, plural } = MODE[wanted.mode]
  const notes: string[] = []

  if (isPaused) notes.push(`${name} is paused on OpenShock.`)
  if (!permissions[key]) return [...notes, `${name} doesn't allow ${plural} on OpenShock.`]
  if (wanted.live && !permissions.live) return [...notes, `${name} doesn't allow live control on OpenShock.`]
  if (wanted.warn && wanted.mode !== 'Sound' && !permissions.sound) notes.push(`${name} doesn't allow beeps on OpenShock, so it fires without a warning.`)

  const over = [
    wanted.mode !== 'Sound' && limits.intensity !== null && wanted.intensity > limits.intensity ? `${limits.intensity}%` : '',
    limits.duration !== null && wanted.duration > limits.duration ? formatDuration(limits.duration) : ''
  ].filter(Boolean)

  if (over.length) notes.push(`${name} is limited to ${over.join(' and ')} on OpenShock. Anything above is lowered.`)

  return notes
}

export const shockerNotes = (wanted: Wanted, hubs: OpenShockHub[]): string[] =>
  hubs
    .flatMap((hub) => hub.shockers)
    .filter((shocker) => wanted.shockers.includes(shocker.id))
    .flatMap((shocker) => note(wanted, shocker))
