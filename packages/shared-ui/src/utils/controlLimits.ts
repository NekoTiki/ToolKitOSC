import type { ControlLimits, ControlType, ViewerGroupInfo } from '../types/controls'

const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value))

export const isOptionDisabled = (limits: ControlLimits | undefined, key: string | number): boolean =>
  !!limits?.disabledOptions?.includes(key)

// The range a viewer may set on a Slider or Toy, 0-1.
export const limitRange = (limits: ControlLimits | undefined): { min: number; max: number } => {
  const min = clamp(limits?.min ?? 0, 0, 1)

  return { min, max: clamp(limits?.max ?? 1, min, 1) }
}

// Drops the parts of a ControlLimits that don't limit anything (full range, nothing disabled), so
// "no limits" is always stored and sent as `undefined`.
export const normalizeLimits = (limits: ControlLimits | undefined): ControlLimits | undefined => {
  if (!limits) return undefined

  const normalized: ControlLimits = {}

  if (limits.min !== undefined && limits.min > 0) normalized.min = clamp(limits.min, 0, 1)
  if (limits.max !== undefined && limits.max < 1) normalized.max = clamp(limits.max, normalized.min ?? 0, 1)
  if (limits.disabledOptions?.length) normalized.disabledOptions = [...limits.disabledOptions]
  for (const key of ['maxDurationMs', 'stopsAfterMs', 'minCooldownMs'] as const) if ((limits[key] ?? 0) > 0) normalized[key] = limits[key]
  for (const key of ['noViewerPatterns', 'signedInOnly'] as const) if (limits[key]) normalized[key] = true

  return Object.keys(normalized).length ? normalized : undefined
}

// The most generous of several limits: the lowest min, the highest max, and only the options every
// one of them blocks. Any `undefined` (no limits) wins outright.
export const mostGenerousLimits = (list: (ControlLimits | undefined)[]): ControlLimits | undefined => {
  if (!list.length || list.some((limits) => !normalizeLimits(limits))) return undefined

  const ranges = list.map(limitRange)
  const [first, ...rest] = list.map((limits) => limits?.disabledOptions ?? [])
  const longest = (key: 'maxDurationMs' | 'stopsAfterMs'): number | undefined =>
    list.every((limits) => limits?.[key] !== undefined) ? Math.max(...list.map((limits) => limits![key]!)) : undefined
  const every = (key: 'noViewerPatterns' | 'signedInOnly'): boolean => list.every((limits) => limits?.[key])

  return normalizeLimits({
    min: Math.min(...ranges.map((range) => range.min)),
    max: Math.max(...ranges.map((range) => range.max)),
    disabledOptions: (first ?? []).filter((key) => rest.every((keys) => keys.includes(key))),
    maxDurationMs: longest('maxDurationMs'),
    stopsAfterMs: longest('stopsAfterMs'),
    noViewerPatterns: every('noViewerPatterns'),
    signedInOnly: every('signedInOnly')
  })
}

const atMost = (value: number | null | undefined, most: number | undefined): number => Math.min(value ?? Infinity, most ?? Infinity)

export function lowerControl<T extends ControlType>(control: T, limits: ControlLimits | undefined): T {
  const normalized = normalizeLimits(limits)

  if (!normalized) return control

  const { max, maxDurationMs, minCooldownMs = 0, stopsAfterMs, noViewerPatterns, signedInOnly } = normalized
  const allowed = <K extends string>(keys: K[]): K[] => keys.filter((key) => !isOptionDisabled(normalized, key))
  const range = (value: { min: number; max: number }, most: number | undefined): { min: number; max: number } => ({ min: atMost(value.min, most), max: atMost(value.max, most) })
  const lowered: ControlType = control

  switch (lowered.type) {
    case 'open-shock-shocker':
    case 'open-shock-fixed':
    case 'open-shock-choice':
      return {
        ...lowered,
        intensity: range(lowered.intensity, max === undefined ? undefined : Math.round(max * 100)),
        duration: range(lowered.duration, maxDurationMs),
        cooldown: Math.max(lowered.cooldown, minCooldownMs)
      } as T
    case 'open-shock-hold':
      return { ...lowered, maxIntensity: atMost(lowered.maxIntensity, max), maxHoldMs: atMost(lowered.maxHoldMs, maxDurationMs) } as T
    case 'bhaptics':
      return {
        ...lowered,
        maxIntensity: atMost(lowered.maxIntensity, max),
        maxHoldMs: atMost(lowered.maxHoldMs, maxDurationMs),
        effects: allowed(lowered.effects ?? [])
      } as T
    case 'owo':
      return {
        ...lowered,
        maxIntensity: atMost(lowered.maxIntensity, max),
        maxDurationMs: atMost(lowered.maxDurationMs, maxDurationMs),
        cooldown: Math.max(lowered.cooldown, minCooldownMs),
        muscles: allowed(lowered.muscles),
        sensations: allowed(lowered.sensations),
        signedInOnly: lowered.signedInOnly || !!signedInOnly
      } as T
    case 'voice-fx':
      return {
        ...lowered,
        level: atMost(lowered.level, max),
        seconds: atMost(lowered.seconds, maxDurationMs === undefined ? undefined : maxDurationMs / 1000),
        cooldown: Math.max(lowered.cooldown, minCooldownMs / 1000),
        effects: allowed(lowered.effects)
      } as T
    case 'intiface-pattern': {
      const options = lowered.viewerPatterns

      if (!options) return control

      return {
        ...lowered,
        viewerPatterns: {
          enabled: options.enabled && !noViewerPatterns,
          maxIntensity: atMost(options.maxIntensity, max),
          maxMs: atMost(options.maxMs, maxDurationMs),
          stopsAfterMs: stopsAfterMs === undefined ? options.stopsAfterMs : atMost(options.stopsAfterMs, stopsAfterMs),
          signedInOnly: options.signedInOnly || !!signedInOnly
        }
      } as T
    }
    default:
      return control
  }
}

// One viewer's copy of a control: the active profile's rules for everyone, opened up by the rules
// of the groups the viewer is in (`groupIds`), the most generous one winning. `groups` names those
// groups, for the share page's badge. The returned control never carries `groupRules`, so it can go
// to a viewer as-is. `unavailable` is left alone: no group can use a toy that's offline.
export function resolveControlForViewer<T extends ControlType>(control: T, groupIds: readonly string[], groups: readonly ViewerGroupInfo[] = []): T {
  const { groupRules, ...base } = control

  delete base.viaGroup

  const everyone = { locked: !!control.locked, limits: normalizeLimits(control.limits) }
  const candidates = groupIds
    .filter((id) => groupRules?.[id])
    .map((id) => {
      const rule = groupRules![id]!

      return { id, locked: rule.locked ?? everyone.locked, limits: rule.limits ? normalizeLimits(rule.limits) : everyone.limits }
    })
    .filter((candidate) => !candidate.locked)

  if (!candidates.length) return lowerControl(base as T, everyone.limits)

  const open = everyone.locked ? candidates : [{ id: null, ...everyone }, ...candidates]
  const limits = normalizeLimits({
    ...mostGenerousLimits(open.map((candidate) => normalizeLimits({ ...candidate.limits, minCooldownMs: undefined }))),
    minCooldownMs: everyone.limits?.minCooldownMs
  })
  const changed = everyone.locked || JSON.stringify(limits) !== JSON.stringify(everyone.limits)
  // The first group whose own rule is part of what this viewer gets.
  const via = changed ? groups.find((group) => candidates.some((candidate) => candidate.id === group.id)) : undefined

  return lowerControl(
    {
      ...base,
      locked: false,
      limits,
      ...(via ? { viaGroup: { name: via.name, color: via.color } } : {})
    } as T,
    limits
  )
}
