import { parameterLabel, pickableParameters } from '@renderer/utils/pickableParameters'
import { expect, it } from 'vitest'

const param = (name: string, type: 'Bool' | 'Int' | 'Float' = 'Bool') => ({ name, input: { address: `/avatar/parameters/${name}`, type } })

it.each([
  ['VF132_LipPiercing', 'Lip piercing'],
  ['SNEAKERS C', 'SNEAKERS C'],
  ['Outfits/Outfit1', 'Outfit 1'],
  ['M_Color', 'M color'],
  ['LS', 'LS'],
  ['\u5c3b\u5c3e', '\u5c3b\u5c3e'],
  ['Trailing/', 'Trailing/']
])('names %s %s', (name, label) => {
  expect(parameterLabel(name)).toBe(label)
})

it('counts what VRChat saves as settings, whatever its name', () => {
  const list = pickableParameters([param('VF132_Boots'), param('PAT'), param('FT/v2/JawOpen', 'Float'), { name: 'GestureLeft' }], ['VF132_Boots', 'FT/v2/JawOpen'])

  expect(list.map((p) => [p.name, p.setting])).toEqual([
    ['VF132_Boots', true],
    ['PAT', false],
    ['FT/v2/JawOpen', false]
  ])
})

it('goes by names when VRChat saved nothing for the avatar', () => {
  const list = pickableParameters([param('Hat'), param('OGB/Orf/x', 'Float'), param('VF70_TC_current')], [])

  expect(list.filter((p) => p.setting).map((p) => p.name)).toEqual(['Hat'])
})

it('adds the folder to names that would be the same', () => {
  expect(pickableParameters([param('HUE/Hair/Base'), param('HUE/Clothes/Base'), param('HUE/Eyes')], []).map((p) => p.label)).toEqual(['Hair base', 'Clothes base', 'Eyes'])
})
