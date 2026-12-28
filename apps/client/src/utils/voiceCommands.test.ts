import type { VoiceCommandsControl } from '@renderer/lib/tauri-bridge'
import { describe, expect, it } from 'vitest'

import { examples, groupByCategory } from './voiceCommands'

const control = (name: string, category: VoiceCommandsControl['category'], phrases = [name.toLowerCase()]): VoiceCommandsControl => ({
  groupId: 'g',
  controlId: name,
  name,
  phrases,
  category,
  clue: 'name',
  reversed: false
})

const controls = [control('Particles', 'other'), control('Pants', 'clothing', ['pants', 'trousers']), control('Choker', 'accessory'), control('Bra', 'intimate')]

describe('groupByCategory', () => {
  it('leaves out empty categories', () => {
    expect(groupByCategory(controls, '').map((group) => group.category)).toEqual(['accessory', 'clothing', 'intimate', 'other'])
  })

  it('searches names and phrases', () => {
    expect(groupByCategory(controls, ' Trou ').flatMap((group) => group.controls.map((found) => found.name))).toEqual(['Pants'])
  })
})

describe('examples', () => {
  it('never suggests something that is refused, and starts with what is easy to picture', () => {
    expect(examples(controls, 'english')).toEqual(['turn on choker', 'particles off'])
    expect(examples(controls, 'french')).toEqual(['active choker', 'enlève particles'])
  })

  it('skips names two controls share', () => {
    expect(examples([control('Hat 1', 'accessory', ['hat']), control('Hat 2', 'accessory', ['hat'])], 'english')).toEqual([])
  })
})
