import type { EnumControl } from '@toolkitosc/shared-ui'
import { isUnnamed } from '@toolkitosc/shared-ui'

type Options = EnumControl['options']

export const LAST_VALUE = 255
const MAX_GUESSED = 16

export const unnamedOptions = (current: number): Options => {
  const count = Math.min(MAX_GUESSED, Math.max(1, Math.trunc(current) || 0) + 1)

  return Array.from({ length: count }, (_, value) => ({ name: '', value, icon: '' }))
}

export const withOption = (options: Options, value: number, changes: { name?: string; icon?: string } = {}): Options =>
  options.some((option) => option.value === value)
    ? options.map((option) => (option.value === value ? { ...option, ...changes } : option))
    : [...options, { name: '', icon: '', ...changes, value }]

export const upToLast = (options: Options, at: number): Options => {
  const current = options.find((option) => option.value === at)
  const last = current && !isUnnamed(current) ? at : at - 1

  return options.filter((option) => !isUnnamed(option) || option.value <= last)
}

export const firstToName = (options: Options): number | undefined => {
  const values = options.filter(isUnnamed).map((option) => option.value)

  return values.length ? Math.min(...values) : undefined
}
