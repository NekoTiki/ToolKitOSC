import type { VoiceCommandsCategory, VoiceCommandsChoice, VoiceCommandsControl, VoiceCommandsLanguage } from '@renderer/lib/tauri-bridge'

export const CATEGORIES: { category: VoiceCommandsCategory; label: string; one: string; description: string }[] = [
  { category: 'accessory', label: 'Accessories', one: 'Accessory', description: 'Collars, glasses, jewelry' },
  { category: 'clothing', label: 'Clothing', one: 'Clothing', description: 'Clothes, shoes, underwear' },
  { category: 'intimate', label: 'Intimate', one: 'Intimate', description: 'What clothes cover' },
  { category: 'body', label: 'Body', one: 'Body', description: 'Ears, tail, hair, tattoos' },
  { category: 'other', label: 'Everything else', one: 'Something else', description: 'Effects, props, settings' }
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

export interface VoiceCommandsQuestion {
  title: string
  why: string
  yes?: Partial<VoiceCommandsChoice>
  no?: Partial<VoiceCommandsChoice>
}

const CLOTHING_CLUES: Record<VoiceCommandsControl['clue'], string> = {
  name: '',
  parameter: 'Its parameter sounds like clothes.',
  icon: 'Its icon looks like clothes.',
  group: "It's in a group of clothes.",
  nothing: ''
}

export const questionFor = (control: VoiceCommandsControl): VoiceCommandsQuestion | undefined => {
  const yes = { category: control.category, reversed: control.reversed }

  switch (control.ask) {
    case 'name':
      return { title: 'What do you call it?', why: "It can't recognize any word of this name." }
    case 'shared':
      return { title: 'What do you call this one?', why: `“${control.shared}” is also another control's name.` }
    case 'clothing':
      return { title: 'Is it clothing?', why: CLOTHING_CLUES[control.clue], yes, no: { category: 'other' } }
    case 'reversed':
      return { title: 'Does it work backwards?', why: `Its name says so: “${control.phrases[0]} on” would turn this toggle off.`, yes, no: { reversed: false } }
    default:
      return undefined
  }
}
