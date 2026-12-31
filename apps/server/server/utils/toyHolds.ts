import type { HostToyHoldsMessage, ToyHoldsMessage, ToyHoldState } from '#shared/types/protocol'

export type StoredHolds = HostToyHoldsMessage & { at: number }

export const toyHoldsFor = (stored: StoredHolds | undefined, peerId: string, now = Date.now()): ToyHoldsMessage => {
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
      ...(!others.length && { barred: true }),
      ...(shown.some((hold) => hold.sync) && { sync: true })
    }
  }

  const asked = stored?.asking?.find((ask) => ask.peerIds.includes(peerId))?.controlId
  const refused = stored?.refused?.find((refusal) => refusal.peerIds.includes(peerId))

  return { controls: mine, canAsk: stored?.canAsk === true, ...(asked && { asked }), ...(refused && { refusedMs: refused.leftMs }) }
}
