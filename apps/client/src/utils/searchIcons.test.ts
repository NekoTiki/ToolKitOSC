import { searchIcons } from '@renderer/utils/searchIcons'
import { CONTROL_ICONS } from '@toolkitosc/shared-ui'
import { expect, it } from 'vitest'

it('finds icons for each word, plurals too', () => {
  const found = searchIcons(['Socks', 'tattoos', 'spaceship', ' '])

  expect(found.Socks).toContainEqual({ label: 'Sock', icon: 'mingcute:sock-fill' })
  expect(found.tattoos).toContainEqual({ label: 'Tattoo', icon: 'temaki:tattoo-machine' })
  expect(found.spaceship).toEqual([])
  expect(found[' ']).toEqual([])
})

it('lists every icon without words, all in a form create_controls takes', () => {
  expect(searchIcons([]).all).toHaveLength(CONTROL_ICONS.length)
  for (const { icon } of CONTROL_ICONS) expect(icon).toMatch(/^[a-z0-9-]+:[a-z0-9-]+$/)
})
