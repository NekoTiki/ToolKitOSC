export const FT_PREFIX = '/avatar/parameters/FT/v2/'

export const FACE_GROUPS = ['Eyes', 'Brows', 'Cheeks and nose', 'Jaw', 'Mouth', 'Lips', 'Tongue', 'Other'] as const

export type FaceGroup = (typeof FACE_GROUPS)[number]

export interface FaceParameter {
  name: string
  group: FaceGroup
  signed: boolean
  floatAddress?: string
  bits: { address: string; weight: number }[]
  negativeAddress?: string
}

const SIGNED = new Set([
  'EyeX',
  'EyeY',
  'EyeLeftX',
  'EyeLeftY',
  'EyeRightX',
  'EyeRightY',
  'JawX',
  'JawZ',
  'MouthX',
  'MouthUpperX',
  'MouthLowerX',
  'TongueX',
  'TongueY',
  'BrowExpression',
  'BrowExpressionLeft',
  'BrowExpressionRight',
  'SmileFrown',
  'SmileFrownLeft',
  'SmileFrownRight',
  'SmileSad',
  'SmileSadLeft',
  'SmileSadRight',
  'CheekPuffSuck',
  'CheekPuffSuckLeft',
  'CheekPuffSuckRight'
])

const GROUP_PREFIXES: [string, FaceGroup][] = [
  ['Eye', 'Eyes'],
  ['Pupil', 'Eyes'],
  ['Brow', 'Brows'],
  ['Cheek', 'Cheeks and nose'],
  ['Nose', 'Cheeks and nose'],
  ['Jaw', 'Jaw'],
  ['MouthClosed', 'Jaw'],
  ['Lip', 'Lips'],
  ['Mouth', 'Mouth'],
  ['Smile', 'Mouth'],
  ['Tongue', 'Tongue']
]

export const isTrackingStatus = (name: string): boolean => name.endsWith('TrackingActive')

export const faceGroup = (name: string): FaceGroup => GROUP_PREFIXES.find(([prefix]) => name.startsWith(prefix))?.[1] ?? 'Other'

const isPowerOfTwo = (n: number): boolean => n > 0 && (n & (n - 1)) === 0

export const faceParameters = (addresses: Iterable<string>): FaceParameter[] => {
  const all = new Set([...addresses].filter((address) => address.startsWith(FT_PREFIX)))
  const map = new Map<string, FaceParameter>()
  const entry = (name: string): FaceParameter => {
    let param = map.get(name)
    if (!param) {
      param = { name, group: faceGroup(name), signed: SIGNED.has(name), bits: [] }
      map.set(name, param)
    }
    return param
  }

  for (const address of all) {
    const name = address.slice(FT_PREFIX.length)
    if (isTrackingStatus(name)) continue

    const bit = /^(.+?)(\d+)$/.exec(name)
    const weight = bit ? Number(bit[2]) : 0
    if (bit && isPowerOfTwo(weight) && all.has(`${FT_PREFIX}${bit[1]}1`)) {
      entry(bit[1]).bits.push({ address, weight })
    } else if (name.endsWith('Negative') && name.length > 'Negative'.length) {
      const param = entry(name.slice(0, -'Negative'.length))
      param.negativeAddress = address
      param.signed = true
    } else {
      entry(name).floatAddress = address
    }
  }

  return [...map.values()]
    .map((param) => ({ ...param, bits: param.floatAddress ? [] : param.bits.sort((a, b) => a.weight - b.weight) }))
    .filter((param) => param.floatAddress || param.bits.length)
}

export const faceValue = (param: FaceParameter, read: (address: string) => unknown): number | undefined => {
  if (param.floatAddress) {
    const value = read(param.floatAddress)
    return typeof value === 'number' ? value : undefined
  }

  let received = false
  let total = 0
  let max = 0
  for (const bit of param.bits) {
    const value = read(bit.address)
    if (value !== undefined) received = true
    if (value === true) total += bit.weight
    max += bit.weight
  }
  if (!received) return undefined

  const value = total / max
  return param.negativeAddress && read(param.negativeAddress) === true ? -value : value
}
