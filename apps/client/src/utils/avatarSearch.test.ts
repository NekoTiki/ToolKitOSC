import { describe, expect, it } from 'vitest'

import { descriptionOf, searchAvatars, suggestSearches } from './avatarSearch'

const avatar = (name: string, description: string | null = null) => ({ id: name, name, description, mine: true, picture: false, controls: 0 })

const AVATARS = [
  avatar('TikYria - Comfy', 'Flexuh - Lyria'),
  avatar('TikYria - Wrapped', 'Flexuh - Lyria'),
  avatar('TikVyn - Comfy', 'Flexuh - Havyn'),
  avatar('TikVyn', 'TikVyn'),
  avatar('FearKi （Green）', 'Loading...'),
  avatar('FeliTiky V2 - Green', 'SOLDI3R - Felicity V2'),
  avatar('FeliTiky V2 - FT', 'SOLDI3R - Felicity V2'),
  avatar('Hari')
]

const labels = (query: string): string[] => suggestSearches(AVATARS, query).map((item) => item.label)
const names = (query: string): string[] => searchAvatars(AVATARS, query).map((item) => item.name)

describe('avatar search', () => {
  it('finds every word in the name or the description, in any order', () => {
    expect(names('comfy flexuh')).toEqual(['TikYria - Comfy', 'TikVyn - Comfy'])
    expect(names('(green)')).toEqual(['FearKi （Green）'])
    expect(names('loading')).toEqual([])
    expect(names(' ')).toHaveLength(AVATARS.length)
  })

  it('leaves out descriptions that only repeat the name or never loaded', () => {
    expect(AVATARS.map(descriptionOf)).toEqual(['Flexuh - Lyria', 'Flexuh - Lyria', 'Flexuh - Havyn', undefined, undefined, 'SOLDI3R - Felicity V2', 'SOLDI3R - Felicity V2', undefined])
  })

  it('suggests what several avatars share, most common first', () => {
    expect(suggestSearches(AVATARS, '')[0]).toEqual({ label: 'Flexuh', value: 'Flexuh', count: 3 })
    expect(labels('tik')).toEqual(['TikVyn', 'TikYria'])
    expect(labels('gr')).toEqual(['Green'])
    expect(labels('har')).toEqual([])
  })

  it('completes the last words and keeps the ones before', () => {
    expect(suggestSearches(AVATARS, 'flexuh com')).toEqual([{ label: 'Comfy', value: 'flexuh Comfy', count: 2 }])
    expect(suggestSearches(AVATARS, 'felitiky v')[0]).toEqual({ label: 'FeliTiky V2', value: 'FeliTiky V2', count: 2 })
    expect(labels('v2')).toEqual(['Felicity V2', 'FeliTiky V2'])
    expect(labels('tikyria ')).toEqual(['Flexuh', 'Lyria'])
  })

  it('stops suggesting what is already typed', () => {
    expect(labels('comfy')).toEqual([])
    expect(labels('Flexuh Lyria ')).toEqual(['TikYria'])
  })
})
