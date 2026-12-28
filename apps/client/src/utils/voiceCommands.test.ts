import type { VoiceCommandsControl } from '@renderer/lib/tauri-bridge'
import { describe, expect, it } from 'vitest'

import { examples, groupByCategory, questionFor, sayings } from './voiceCommands'

const control = (name: string, category: VoiceCommandsControl['category'], phrases = [name.toLowerCase()]): VoiceCommandsControl => ({
  groupId: 'g',
  controlId: name,
  name,
  kind: 'toggle',
  options: [],
  phrases,
  category,
  clue: 'name',
  reversed: false,
  ask: null,
  shared: null,
  unknown: [],
  choice: null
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

describe('other kinds of controls', () => {
  const hair = { ...control('Hair Style', 'body'), kind: 'options' as const, options: ['', 'long'] }
  const tail = { ...control('Tail Size', 'other'), kind: 'slider' as const }
  const beach = { ...control('Beach', 'other'), kind: 'preset' as const }

  it('are said their own way', () => {
    expect([hair, tail, beach].map((other) => sayings(other)[0])).toEqual(['set hair style to long', 'tail size fifty percent', 'load beach'])
    expect(examples([hair, tail, beach, ...controls], 'english').slice(-3)).toEqual(['set hair style to long', 'tail size fifty percent', 'load beach'])
  })

  it('has presets in their own group', () => {
    expect(groupByCategory([tail, beach], '').map((group) => group.category)).toEqual(['other', 'preset'])
  })
})

describe('toys and shockers', () => {
  const plug = { ...control('Plug', 'intimate'), kind: 'toy' as const }
  const fun = { ...control('Fun', 'other'), kind: 'pattern' as const, options: ['', 'wave'] }
  const leg = { ...control('Leg', 'other'), kind: 'shocker' as const }

  it('have their own group and wordings, whatever their name sounds like', () => {
    expect(groupByCategory([plug, fun, leg], '').map((group) => [group.category, group.controls.length])).toEqual([['device', 3]])
    expect([plug, fun, leg].map((device) => sayings(device)[0])).toEqual(['set plug to thirty', 'play wave on fun', 'fire leg'])
  })

  it('are never suggested', () => {
    expect(examples([plug, fun, leg], 'english')).toEqual([])
  })
})

describe('questionFor', () => {
  it('asks nothing about a clear name', () => {
    expect(questionFor(control('Choker', 'accessory'))).toBeUndefined()
  })

  it('keeps the guess on yes and undoes it on no', () => {
    const braces = questionFor({ ...control('Braces', 'clothing'), ask: 'clothing', clue: 'group' })
    expect(braces).toMatchObject({ yes: { category: 'clothing', reversed: false }, no: { category: 'other' } })
    const tail = questionFor({ ...control('Tail Off', 'body', ['tail']), ask: 'reversed', reversed: true })
    expect(tail).toMatchObject({ yes: { category: 'body', reversed: true }, no: { reversed: false } })
  })

  it('has no yes when it needs a name', () => {
    expect(questionFor({ ...control('SFX', 'other', []), ask: 'name' })?.yes).toBeUndefined()
  })
})
