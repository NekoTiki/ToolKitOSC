import { describe, expect, it } from 'vitest'

import { canDrop, EVERYTHING, folderPlace, folderRows, placeAvatars, sortAvatars, spotAt, UNSORTED, visibleRows, wornFor } from './wardrobe'

const folder = (id: string, name: string, parent: string | null = null) => ({ id, name, parent })
const avatar = (id: string, name: string) => ({ id, name, mine: null, picture: false, description: null, controls: 0 })

describe('wardrobe', () => {
  it('lists folders under their parent in their own order, with everything inside', () => {
    const rows = folderRows([folder('3', 'Snow', '2'), folder('2', 'Winter', '1'), folder('4', 'Bots'), folder('1', 'fluffy')])

    expect(rows.map((row) => [row.path, row.depth])).toEqual([['Bots', 0], ['fluffy', 0], ['fluffy / Winter', 1], ['fluffy / Winter / Snow', 2]])
    expect([...rows[1]!.inside]).toEqual(['1', '2', '3'])
  })

  it('sorts by how often, how long and how recently, then by name', () => {
    const avatars = [avatar('a', 'Zed'), avatar('b', 'bee'), avatar('c', 'Ant')]
    const wears = { a: { count: 5, timeMs: 10, lastAt: 1 }, b: { count: 1, timeMs: 90, lastAt: 9 } }
    const ids = (sort: Parameters<typeof sortAvatars>[1]): string => sortAvatars(avatars, sort, wears).map((item) => item.id).join('')

    expect([ids('name'), ids('count'), ids('time'), ids('recent')]).toEqual(['cba', 'abc', 'bac', 'bac'])
  })

  it('hides what is inside collapsed folders', () => {
    const rows = folderRows([folder('1', 'A'), folder('2', 'B', '1'), folder('3', 'C', '2'), folder('4', 'D')])
    const ids = (expanded: string[]): string => visibleRows(rows, expanded).map((row) => row.folder.id).join('')

    expect([ids([]), ids(['1']), ids(['2']), ids(['1', '2'])]).toEqual(['14', '124', '14', '1234'])
  })

  it('only lets avatars drop where that changes something', () => {
    const avatars = { kind: 'avatars' as const, ids: ['a', 'b'], folders: [['1'], []], adds: true }

    expect(['1', '2', EVERYTHING, UNSORTED].map((target) => canDrop(avatars, target))).toEqual([true, true, false, true])
    expect(canDrop({ ...avatars, folders: [['1', '2'], ['1']] }, '1')).toBe(false)
    expect(canDrop({ ...avatars, folders: [[], []] }, UNSORTED)).toBe(false)
  })

  it('adds avatars to a folder, or moves them out of the others', () => {
    const placed = { a: ['1'], b: ['1', '2'] }

    expect(placeAvatars(placed, ['a', 'b', 'c'], '2', [])).toEqual({ a: ['1', '2'], b: ['1', '2'], c: ['2'] })
    expect(placeAvatars(placed, ['a', 'b'], '3', ['1'])).toEqual({ a: ['3'], b: ['2', '3'] })
    expect(placeAvatars(placed, ['a', 'b'], null, ['1'])).toEqual({ b: ['2'] })
    expect(placed).toEqual({ a: ['1'], b: ['1', '2'] })
  })

  it('places a folder above, inside or below another', () => {
    const rows = folderRows([folder('1', 'A'), folder('2', 'B'), folder('3', 'C'), folder('4', 'D', '2')])
    const drag = (id: string) => {
      const row = rows.find((item) => item.folder.id === id)!

      return { kind: 'folder' as const, id, parent: row.folder.parent, inside: row.inside }
    }
    const place = (id: string, over: string, spot: 'before' | 'inside' | 'after') => folderPlace(rows, drag(id), rows.find((item) => item.folder.id === over)!.folder, spot)

    expect(place('3', '1', 'before')).toEqual({ parent: null, before: '1' })
    expect(place('1', '2', 'after')).toEqual({ parent: null, before: '3' })
    expect(place('1', '3', 'after')).toEqual({ parent: null, before: null })
    expect(place('1', '2', 'before')).toBeNull()
    expect(place('3', '2', 'after')).toBeNull()
    expect(place('3', '4', 'before')).toEqual({ parent: '2', before: '4' })
    expect(place('4', '2', 'after')).toEqual({ parent: null, before: '3' })
    expect(place('4', '2', 'inside')).toBeNull()
    expect(place('2', '4', 'after')).toBeNull()
    expect(place('1', '2', 'inside')).toEqual({ parent: '2', before: null })
    expect(canDrop(drag('4'), EVERYTHING)).toBe(true)
    expect(canDrop(drag('1'), EVERYTHING)).toBe(false)
    expect([spotAt(0.1, true), spotAt(0.5, false), spotAt(0.9, false), spotAt(0.9, true)]).toEqual(['before', 'inside', 'after', 'inside'])
  })

  it('says how long in hours and minutes', () => {
    expect([60_000, 59 * 60_000, 3_600_000, 5_400_000, 45_000_000].map(wornFor)).toEqual(['1 min', '59 min', '1 h', '1 h 30 min', '12 h'])
  })
})
