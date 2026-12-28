import type { VoiceCommandsCategory, VoiceCommandsControl, VoiceCommandsLanguage } from '@renderer/lib/tauri-bridge'

const CATEGORIES: { category: VoiceCommandsCategory; label: string }[] = [
  { category: 'accessory', label: 'Accessories' },
  { category: 'clothing', label: 'Clothing' },
  { category: 'intimate', label: 'Underwear and intimate' },
  { category: 'body', label: 'Body' },
  { category: 'other', label: 'Everything else' }
]

const VERBS: Record<VoiceCommandsLanguage, string[]> = {
  english: ['turn on {}', '{} off', 'toggle {}', 'turn off {}'],
  french: ['active {}', 'enlève {}', 'bascule {}', 'désactive {}']
}

export interface VoiceCommandsGroup {
  category: VoiceCommandsCategory
  label: string
  controls: VoiceCommandsControl[]
}

export const groupByCategory = (controls: VoiceCommandsControl[], search: string): VoiceCommandsGroup[] => {
  const wanted = search.trim().toLowerCase()
  const found = controls.filter((control) => [control.name, ...control.phrases].some((text) => text.toLowerCase().includes(wanted)))

  return CATEGORIES.map((entry) => ({ ...entry, controls: found.filter((control) => control.category === entry.category) })).filter(
    (group) => group.controls.length
  )
}

export const examples = (controls: VoiceCommandsControl[], language: VoiceCommandsLanguage): string[] => {
  const uses = new Map<string, number>()
  controls.forEach((control) => control.phrases.forEach((phrase) => uses.set(phrase, (uses.get(phrase) ?? 0) + 1)))

  const safe = controls.filter((control) => control.category !== 'clothing' && control.category !== 'intimate' && control.clue === 'name')
  const known = [...safe.filter((control) => control.category !== 'other'), ...safe.filter((control) => control.category === 'other')]
  const names = known.flatMap((control) => control.phrases.filter((phrase) => uses.get(phrase) === 1).slice(0, 1))

  return VERBS[language].flatMap((verb, index) => (names[index] ? [verb.replace('{}', names[index])] : []))
}
