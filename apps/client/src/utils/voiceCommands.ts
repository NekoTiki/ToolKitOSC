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
  category: VoiceCommandsCategory | 'preset' | 'device'
  label: string
  controls: VoiceCommandsControl[]
}

export const isDevice = (control: VoiceCommandsControl): boolean => ['toy', 'pattern', 'shocker'].includes(control.kind)

export const groupByCategory = (controls: VoiceCommandsControl[], search: string): VoiceCommandsGroup[] => {
  const wanted = search.trim().toLowerCase()
  const found = controls.filter((control) => [control.name, ...control.phrases].some((text) => text.toLowerCase().includes(wanted)))

  return [
    ...CATEGORIES.map(({ category, label }) => ({ category, label, controls: found.filter((control) => control.kind !== 'preset' && !isDevice(control) && control.category === category) })),
    { category: 'device' as const, label: 'Toys and shockers', controls: found.filter(isDevice) },
    { category: 'preset' as const, label: 'Presets', controls: found.filter((control) => control.kind === 'preset') }
  ].filter((group) => group.controls.length)
}

export const sayings = (control: VoiceCommandsControl): string[] => {
  const name = control.phrases[0]
  if (!name) return []

  switch (control.kind) {
    case 'options':
      return [`set ${name} to ${control.options.find(Boolean) ?? 'one'}`, `next ${name}`]
    case 'slider':
      return [`${name} fifty percent`, `set ${name} to maximum`]
    case 'preset':
      return [`load ${name}`]
    case 'toy':
      return [`set ${name} to thirty`, `stop ${name}`]
    case 'pattern':
      return [`play ${control.options.find(Boolean) ?? 'one'} on ${name}`, `stop ${name}`]
    case 'shocker':
      return [`fire ${name}`]
    default:
      return [`${name} on`, `${name} off`]
  }
}

export const examples = (controls: VoiceCommandsControl[], language: VoiceCommandsLanguage): string[] => {
  const uses = new Map<string, number>()
  controls.forEach((control) => control.phrases.forEach((phrase) => uses.set(phrase, (uses.get(phrase) ?? 0) + 1)))

  const usable = controls.filter((control) => control.category !== 'clothing' && control.category !== 'intimate' && control.clue === 'name')
  const safe = usable.filter((control) => control.kind === 'toggle')
  const known = [...safe.filter((control) => control.category !== 'other'), ...safe.filter((control) => control.category === 'other')]
  const names = known.flatMap((control) => control.phrases.filter((phrase) => uses.get(phrase) === 1).slice(0, 1))

  const others = (['options', 'slider', 'preset'] as const).flatMap((kind) => {
    const control = usable.find((other) => other.kind === kind && uses.get(other.phrases[0] ?? '') === 1)

    return control ? sayings(control).slice(0, 1) : []
  })

  return [...VERBS[language].flatMap((verb, index) => (names[index] ? [verb.replace('{}', names[index])] : [])), ...others]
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
