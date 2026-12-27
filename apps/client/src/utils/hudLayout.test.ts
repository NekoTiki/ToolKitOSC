import { arrangementOf, DEFAULT_ARRANGEMENT, hudLists, moveCard, placeOf } from '@renderer/utils/hudLayout'
import { describe, expect, it } from 'vitest'

describe('HUD layout', () => {
  it('reads and writes the same arrangement', () => {
    const lists = hudLists(DEFAULT_ARRANGEMENT)

    expect(lists['bottom-left']).toEqual(['status', 'lastAction', 'radialHelper', 'controlledBy', 'warnings', 'voiceCommands'])
    expect(lists.off).toEqual(['location', 'remotes', 'leash', 'toys'])
    expect(hudLists(arrangementOf(lists, DEFAULT_ARRANGEMENT))).toEqual(lists)
  })

  it('moves a card to a place and an order', () => {
    const lists = moveCard(moveCard(hudLists(DEFAULT_ARRANGEMENT), 'toys', 'top-right'), 'warnings', 'top-right', 0)
    const saved = arrangementOf(lists, DEFAULT_ARRANGEMENT)

    expect(lists['top-right']).toEqual(['warnings', 'toys'])
    expect(placeOf(lists, 'toys')).toBe('top-right')
    expect(saved.toys).toBe(true)
    expect(saved.cards).toHaveLength(10)
  })

  it('remembers where a hidden card was', () => {
    const placed = arrangementOf(moveCard(hudLists(DEFAULT_ARRANGEMENT), 'status', 'top-center'), DEFAULT_ARRANGEMENT)
    const hidden = arrangementOf(moveCard(hudLists(placed), 'status', 'off'), placed)

    expect(hidden.status).toBe(false)
    expect(hidden.cards.find(({ card }) => card === 'status')?.spot).toBe('top-center')
  })
})
