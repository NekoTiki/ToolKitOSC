import { faceParameters, faceValue, FT_PREFIX } from '@renderer/utils/faceTracking'
import { describe, expect, it } from 'vitest'

const at = (name: string): string => FT_PREFIX + name

describe('faceParameters', () => {
  it('keeps float parameters and groups them', () => {
    const params = faceParameters([at('EyeLidLeft'), at('JawX'), '/avatar/parameters/Other'])

    expect(params.map((p) => [p.name, p.group, p.signed])).toEqual([
      ['EyeLidLeft', 'Eyes', false],
      ['JawX', 'Jaw', true]
    ])
  })

  it('joins binary bits and the negative flag into one parameter', () => {
    const [param] = faceParameters([at('TongueX1'), at('TongueX2'), at('TongueX4'), at('TongueXNegative')])

    expect(param.name).toBe('TongueX')
    expect(param.bits.map((b) => b.weight)).toEqual([1, 2, 4])
    expect(param.signed).toBe(true)

    const values: Record<string, boolean> = { [at('TongueX1')]: true, [at('TongueX4')]: true, [at('TongueX2')]: false, [at('TongueXNegative')]: true }
    expect(faceValue(param, (a) => values[a])).toBeCloseTo(-5 / 7)
  })

  it('leaves out tracking status parameters and keeps names ending in a digit without a 1 bit', () => {
    const params = faceParameters([at('EyeTrackingActive'), at('Mouth2')])

    expect(params.map((p) => p.name)).toEqual(['Mouth2'])
  })

  it('has no value until something is received', () => {
    const [param] = faceParameters([at('JawOpen1'), at('JawOpen2')])

    expect(faceValue(param, () => undefined)).toBeUndefined()
  })
})
