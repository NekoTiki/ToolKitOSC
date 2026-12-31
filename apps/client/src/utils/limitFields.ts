import type { ControlLimits, ControlType, ViewerPatternOptions } from '@toolkitosc/shared-ui'
import { BHAPTICS_EFFECTS, DEFAULT_VIEWER_PATTERN_OPTIONS, isOpenShockControl, OPEN_SHOCK_MAX_COOLDOWN_MS, optionLabel, OWO_MAX_COOLDOWN_MS, OWO_MIN_COOLDOWN_MS, OWO_MUSCLES, OWO_SENSATIONS, PATTERN_MAX_MS, PATTERN_MIN_MS, VOICE_FX_EFFECTS, VOICE_FX_MAX_COOLDOWN_SECONDS } from '@toolkitosc/shared-ui'
import _ from 'lodash'

export interface LimitSlider {
  key: 'max' | 'maxDurationMs' | 'minCooldownMs'
  label: string
  min: number
  max: number
  from: number
  to: number
  step: number
}

export interface LimitOptions {
  label: string
  keepOne: boolean
  items: { key: string | number; name: string; icon?: string }[]
}

const percent = (label: string, max: number, min = 0.01): LimitSlider => ({ key: 'max', label, min, max, from: min, to: 1, step: 0.01 })
const longest = (label: string, max: number, min: number, to: number, step: number): LimitSlider => ({ key: 'maxDurationMs', label, min, max, from: min, to: Math.max(max, to), step })
const cooldown = (min: number, max: number, from = 0): LimitSlider => ({ key: 'minCooldownMs', label: 'Cooldown', min, max: Math.max(min, max), from, to: Math.max(min, max), step: 1000 })

export const viewerPatternsOf = (control: ControlType): ViewerPatternOptions | undefined =>
  control.type === 'intiface-pattern' && control.viewerPatterns?.enabled ? { ...DEFAULT_VIEWER_PATTERN_OPTIONS, ...control.viewerPatterns } : undefined

export const hasRange = (control: ControlType): boolean =>
  control.type === 'slider' || control.type === 'intiface-toy' || (control.type === 'voice-fx' && control.kind === 'pick')

export const rangeTop = (control: ControlType): number => (control.type === 'intiface-toy' ? (control.maxIntensity ?? 1) : 1)

export const limitSliders = (control: ControlType): LimitSlider[] => {
  if (isOpenShockControl(control))
    return [
      ...(control.mode === 'Sound' ? [] : [percent('Highest intensity', control.intensity.max / 100)]),
      longest('Longest', control.duration.max, 300, 10_000, 100),
      cooldown(control.cooldown, OPEN_SHOCK_MAX_COOLDOWN_MS)
    ]

  switch (control.type) {
    case 'open-shock-hold':
      return [percent('Highest strength', control.maxIntensity), longest('Longest hold', control.maxHoldMs, 1000, 30_000, 1000)]
    case 'bhaptics':
      return [percent('Highest intensity', control.maxIntensity), longest('Longest hold', control.maxHoldMs, 2000, 30_000, 1000)]
    case 'owo':
      return [
        percent('Highest intensity', control.maxIntensity),
        longest('Longest sensation', control.maxDurationMs, 100, 2000, 100),
        cooldown(Math.max(control.cooldown, OWO_MIN_COOLDOWN_MS), OWO_MAX_COOLDOWN_MS, OWO_MIN_COOLDOWN_MS)
      ]
    case 'voice-fx':
      return [
        ...(control.kind === 'pick' ? [] : [percent('Highest strength', control.level)]),
        ...(control.kind === 'toggle'
          ? []
          : [longest('Plays for at most', control.seconds * 1000, 1000, 120_000, 1000), cooldown(control.cooldown * 1000, VOICE_FX_MAX_COOLDOWN_SECONDS * 1000)])
      ]
    case 'intiface-pattern': {
      const options = viewerPatternsOf(control)

      return options ? [percent('Highest intensity', options.maxIntensity), longest('Longest recording', options.maxMs, PATTERN_MIN_MS, PATTERN_MAX_MS, 1000)] : []
    }
    default:
      return []
  }
}

export const limitOptions = (control: ControlType): LimitOptions[] => {
  switch (control.type) {
    case 'enum':
      return [{ label: 'Viewers can pick', keepOne: true, items: control.options.map((option) => ({ key: option.value, name: optionLabel(option), icon: option.icon })) }]
    case 'boolean-enum':
      return [{ label: 'Viewers can pick', keepOne: true, items: control.inputs.map((input) => ({ key: input.id, name: input.name, icon: input.icon })) }]
    case 'intiface-pattern':
      return [{ label: 'Viewers can pick', keepOne: false, items: control.allowedPatterns.map((pattern) => ({ key: pattern.id, name: pattern.name, icon: pattern.icon })) }]
    case 'bhaptics':
      return control.effects?.length
        ? [{ label: 'Effects', keepOne: false, items: BHAPTICS_EFFECTS.filter((effect) => control.effects!.includes(effect.id)).map((effect) => ({ key: effect.id, name: effect.label })) }]
        : []
    case 'owo':
      return [
        { label: 'Sensations', keepOne: true, items: OWO_SENSATIONS.filter((sensation) => control.sensations.includes(sensation.id)).map((sensation) => ({ key: sensation.id, name: sensation.label })) },
        { label: 'Muscles', keepOne: true, items: control.muscles.map((muscle) => ({ key: muscle, name: OWO_MUSCLES[muscle].label })) }
      ]
    case 'voice-fx':
      return control.kind === 'pick'
        ? [{ label: 'Effects', keepOne: true, items: VOICE_FX_EFFECTS.filter((effect) => control.effects.includes(effect.id)).map((effect) => ({ key: effect.id, name: effect.label, icon: effect.icon })) }]
        : []
    default:
      return []
  }
}

export const isLimitable = (control: ControlType): boolean => hasRange(control) || limitSliders(control).length > 0 || limitOptions(control).length > 0

export const shownLimit = (slider: LimitSlider, limits: ControlLimits | undefined): number => {
  const own = slider.key === 'minCooldownMs' ? slider.min : slider.max

  return Math.min(slider.max, Math.max(slider.min, limits?.[slider.key] ?? own))
}

export const withLimit = (slider: LimitSlider, limits: ControlLimits | undefined, value: number): ControlLimits => {
  const own = slider.key === 'minCooldownMs' ? slider.min : slider.max
  const rest = _.omit(limits, slider.key)

  const kept = Math.min(slider.max, Math.max(slider.min, value))

  return Math.abs(kept - own) < 0.0001 ? rest : { ...rest, [slider.key]: kept }
}
