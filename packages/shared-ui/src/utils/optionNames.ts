import type { EnumControl } from '../types/controls'

type Option = EnumControl['options'][number]

export interface ShownOption extends Option {
  index: number
}

export const isUnnamed = (option: Pick<Option, 'name'>): boolean => !option.name.trim()

export const optionLabel = (option: Pick<Option, 'name' | 'value'>): string => option.name.trim() || String(option.value)

export const hasUnnamed = (options: Option[]): boolean => options.some(isUnnamed)

export const shownOptions = (options: Option[], withUnnamed = false): ShownOption[] =>
  options
    .map((option, index) => ({ ...option, name: withUnnamed ? optionLabel(option) : option.name, index }))
    .filter((option) => withUnnamed || !isUnnamed(option))
    .sort((a, b) => a.value - b.value)
