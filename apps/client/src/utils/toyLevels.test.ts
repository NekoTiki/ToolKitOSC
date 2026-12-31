import type { ControlGroup } from '@toolkitosc/shared-ui'
import { describe, expect, it } from 'vitest'

import { controlToyLevels } from './toyLevels'

const motor = (deviceIndex: number, actuatorIndex = 0, server?: string) => ({ server, deviceIndex, actuatorIndex, deviceName: '', actuatorDescription: '', actuatorType: 'Vibrate' })
const groups = (...actuators: ReturnType<typeof motor>[]): ControlGroup[] => [{ id: 'g', name: 'G', controls: [{ id: 'c', name: 'C', type: 'intiface-toy', actuators }] }]
const level = (deviceIndex: number, actuatorIndex: number, value: number, server = 'this-pc') => ({ server, deviceIndex, actuatorIndex, level: value })

describe('controlToyLevels', () => {
  it('gives one level per toy, its strongest motor on the control', () => {
    const motors = [level(0, 0, 0.2), level(0, 1, 0.6), level(1, 0, 0.4), level(1, 1, 0.9)]

    expect(controlToyLevels(groups(motor(0), motor(0, 1), motor(1)), new Set(['this-pc:0', 'this-pc:1']), motors)).toEqual({ c: [0.6, 0.4] })
  })

  it('leaves offline toys out', () => {
    expect(controlToyLevels(groups(motor(0), motor(1)), new Set(['this-pc:1']), [level(0, 0, 0.5)])).toEqual({ c: [0] })
    expect(controlToyLevels(groups(motor(0)), new Set(), [])).toEqual({})
  })

  it('tells servers apart', () => {
    expect(controlToyLevels(groups(motor(0), motor(0, 0, 'phone')), new Set(['this-pc:0', 'phone:0']), [level(0, 0, 0.3, 'phone')])).toEqual({ c: [0, 0.3] })
  })
})
