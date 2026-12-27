import { isNoisyAddress, isNoisyNamespace } from '@renderer/utils/addressFilter'
import type { AvatarParameter } from '@toolkitosc/shared-ui'

export type ParameterKind = 'Bool' | 'Int' | 'Float'

export interface PickableParameter {
  name: string
  address: string
  kind: ParameterKind
  label: string
  setting: boolean
}

const withoutBuildPrefix = (name: string): string => name.replace(/^VF\d+_/, '')

export const parameterLabel = (name: string): string =>
  withoutBuildPrefix(name)
    .split('/')
    .pop()!
    .replace(/_/g, ' ')
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .replace(/([a-z])(\d)/g, '$1 $2')
    .replace(/ ([A-Z])(?=[a-z])/g, (_, letter: string) => ` ${letter.toLowerCase()}`)
    .trim() || name

export const pickableParameters = (parameters: AvatarParameter[], savedNames: string[]): PickableParameter[] => {
  const writable = parameters.filter((param) => param.input)
  const saved = new Set(savedNames)
  const hasSaved = writable.some((param) => saved.has(param.name))
  const labels = new Map<string, number>()

  for (const { name } of writable) labels.set(parameterLabel(name), (labels.get(parameterLabel(name)) ?? 0) + 1)

  return writable.map(({ name, input }) => {
    const label = parameterLabel(name)
    const folder = withoutBuildPrefix(name).split('/').at(-2)

    return {
      name,
      address: input!.address,
      kind: input!.type,
      label: folder && labels.get(label)! > 1 ? `${parameterLabel(folder)} ${label.toLowerCase()}` : label,
      setting: !name.startsWith('TKOSC/') && (hasSaved ? saved.has(name) && !isNoisyNamespace(withoutBuildPrefix(name)) : !isNoisyAddress(name))
    }
  })
}

export const matchesParameter = (param: PickableParameter, query: string): boolean => `${param.label} ${param.name}`.toLowerCase().includes(query)
