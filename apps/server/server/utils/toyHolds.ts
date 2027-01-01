import type { HostToyHold, ToyHoldState } from '#shared/types/protocol'

export type StoredHolds = { controls: Record<string, HostToyHold[]>; at: number }

export const toyHoldsFor = (stored: StoredHolds | undefined, peerId: string, now = Date.now()): Record<string, ToyHoldState> => {
  const mine: Record<string, ToyHoldState> = {}

  for (const [controlId, holds] of Object.entries(stored?.controls ?? {})) {
    if (!Array.isArray(holds)) continue

    const inTheWay = holds.filter((hold) => !!hold.barred === !!hold.peerIds?.includes(peerId))
    const others = inTheWay.filter((hold) => !hold.barred)
    const shown = others.length ? others : inTheWay

    if (!shown.length) continue

    const lefts = shown.map((hold) => hold.leftMs)

    mine[controlId] = {
      by: shown.every((hold) => hold.by) ? shown.map((hold) => hold.by).join(', ') : null,
      ...(lefts.every((left) => left !== undefined) && { leftMs: Math.max(0, Math.max(...lefts) - (now - stored!.at)) }),
      ...(!others.length && { barred: true })
    }
  }

  return mine
}
