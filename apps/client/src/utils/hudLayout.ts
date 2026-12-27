import type { OverlayHud, OverlayHudCard, OverlaySpot } from '@renderer/lib/tauri-bridge'

export const HUD_SPOTS: { value: OverlaySpot; label: string }[] = [
  { value: 'top-left', label: 'Top left' },
  { value: 'top-center', label: 'Top center' },
  { value: 'top-right', label: 'Top right' },
  { value: 'bottom-left', label: 'Bottom left' },
  { value: 'bottom-center', label: 'Bottom center' },
  { value: 'bottom-right', label: 'Bottom right' }
]

export type HudPlace = OverlaySpot | 'off'
export type HudLists = Record<HudPlace, OverlayHudCard[]>
export type HudArrangement = Pick<OverlayHud, 'cards' | OverlayHudCard>

export const hudLists = (hud: HudArrangement): HudLists => {
  const lists: HudLists = { 'top-left': [], 'top-center': [], 'top-right': [], 'bottom-left': [], 'bottom-center': [], 'bottom-right': [], off: [] }

  for (const { card, spot } of hud.cards) lists[hud[card] ? spot : 'off'].push(card)

  return lists
}

export const arrangementOf = (lists: HudLists, before: HudArrangement): HudArrangement => {
  const spotBefore = (card: OverlayHudCard): OverlaySpot => before.cards.find((at) => at.card === card)?.spot ?? 'bottom-left'
  const shown = HUD_SPOTS.flatMap(({ value: spot }) => lists[spot].map((card) => ({ card, spot })))
  const hidden = lists.off.map((card) => ({ card, spot: spotBefore(card) }))
  const on = Object.fromEntries([...shown.map(({ card }) => [card, true]), ...hidden.map(({ card }) => [card, false])]) as Record<OverlayHudCard, boolean>

  return { cards: [...shown, ...hidden], ...on }
}

export const placeOf = (lists: HudLists, card: OverlayHudCard): HudPlace =>
  (Object.keys(lists) as HudPlace[]).find((place) => lists[place].includes(card)) ?? 'off'

export const moveCard = (lists: HudLists, card: OverlayHudCard, to: HudPlace, index = Infinity): HudLists => {
  const moved = Object.fromEntries(Object.entries(lists).map(([place, cards]) => [place, cards.filter((other) => other !== card)])) as HudLists

  moved[to].splice(index, 0, card)

  return moved
}

export const DEFAULT_ARRANGEMENT: HudArrangement = {
  cards: (['status', 'location', 'lastAction', 'radialHelper', 'remotes', 'controlledBy', 'leash', 'toys', 'warnings', 'voiceCommands'] as const).map((card) => ({ card, spot: 'bottom-left' })),
  status: true,
  location: false,
  lastAction: true,
  radialHelper: true,
  remotes: false,
  controlledBy: true,
  leash: false,
  toys: false,
  warnings: true,
  voiceCommands: true
}
