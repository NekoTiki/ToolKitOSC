import { describe, expect, it } from 'vitest'

import { toyHoldsFor } from '../server/utils/toyHolds'

const stored = {
  at: 1000,
  controls: {
    slider: [
      { by: 'Kim', peerIds: ['k1', 'k2'], leftMs: 60_000 },
      { by: null, peerIds: ['a'], leftMs: 15_000, barred: true }
    ],
    freed: [{ by: null, peerIds: ['a'], leftMs: 15_000, barred: true }],
    both: [
      { by: 'Kim', peerIds: ['k1', 'k2'] },
      { by: 'The host', peerIds: [], leftMs: 5000 }
    ]
  }
}

describe('toyHoldsFor', () => {
  it('never blocks the person who has it, on any of their pages', () => {
    for (const peer of ['k1', 'k2']) expect(toyHoldsFor(stored, peer, 1000).controls).toEqual({ both: { by: 'The host', leftMs: 5000 } })
  })

  it('tells everyone else who has it, and how long is left', () => {
    expect(toyHoldsFor(stored, 'x', 11_000).controls).toEqual({ slider: { by: 'Kim', leftMs: 50_000 }, both: { by: 'Kim, The host' } })
  })

  it('tells who had it freed to wait, unless someone took it since', () => {
    expect(toyHoldsFor(stored, 'a', 1000).controls).toMatchObject({ freed: { by: null, leftMs: 15_000, barred: true }, slider: { by: 'Kim' } })
  })

  it('tells only the person asking about their request', () => {
    const asking = { ...stored, canAsk: true, asking: [{ controlId: 'slider', peerIds: ['x'] }], refused: [{ peerIds: ['a'], leftMs: 60_000 }] }

    expect(toyHoldsFor(asking, 'x', 1000)).toMatchObject({ canAsk: true, asked: 'slider' })
    expect(toyHoldsFor(asking, 'a', 1000)).toMatchObject({ canAsk: true, refusedMs: 60_000 })
    expect(toyHoldsFor(asking, 'k1', 1000)).not.toHaveProperty('asked')
  })

  it('says when a sync group plays the toy', () => {
    const synced = { ...stored, controls: { slider: [{ by: 'Toy sync', peerIds: [], sync: true }] } }

    expect(toyHoldsFor(synced, 'k1', 1000).controls).toEqual({ slider: { by: 'Toy sync', sync: true } })
  })

  it('is empty without holds', () => expect(toyHoldsFor(undefined, 'x')).toEqual({ controls: {}, canAsk: false }))
})
