import type { ComputedRef, InjectionKey } from 'vue'

// Small status badges Control.vue adds to whichever tile it renders (last user, "locked for
// viewers"...). Provided rather than passed as props so every control type shows them in its
// title row without each wrapper having to forward them - ControlBase injects and renders them.
export interface TileBadge {
  key: string
  label: string
  icon?: string
  avatar?: string
  // A CSS color: the badge is a dot of that color instead of an icon (a viewer group's color).
  color?: string
  tone?: 'warning' | 'info' | 'muted'
  action?: () => void
}

export const TILE_BADGES: InjectionKey<ComputedRef<TileBadge[]>> = Symbol('tile-badges')
