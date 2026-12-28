import noisy from '@renderer/utils/noisyAddresses.json'

const NOISY_ADDRESS_PATTERN = /VF\d+_/

export const isNoisyNamespace = (name: string): boolean =>
  noisy.prefixes.some((prefix) => name.startsWith(prefix)) || noisy.suffixes.some((suffix) => name.endsWith(suffix))

export const isNoisyAddress = (name: string): boolean => isNoisyNamespace(name) || NOISY_ADDRESS_PATTERN.test(name)
