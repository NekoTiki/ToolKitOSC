import { intifaceLaunch } from '@renderer/utils/intifaceLaunch'
import { expect, it } from 'vitest'

const here = { local: true, launchAttempts: 0 }
const phone = { local: false, launchAttempts: 0 }

it('is stopped only when nothing is connected and Intiface is not running here', () => {
  expect(intifaceLaunch([{ ...here, status: 'error' }])).toBe('stopped')
  expect(intifaceLaunch([{ ...here, status: 'error' }, { ...phone, status: 'connected' }])).toBe('running')
  expect(intifaceLaunch([{ ...here, status: 'busy' }])).toBe('running')
  expect(intifaceLaunch([{ ...phone, status: 'error' }])).toBe('unknown')
  expect(intifaceLaunch([{ ...here, status: 'connecting' }])).toBe('unknown')
})

it('tells a launch by hand from an automatic one', () => {
  expect(intifaceLaunch([{ ...here, status: 'launching' }])).toBe('starting')
  expect(intifaceLaunch([{ ...here, status: 'launching', launchAttempts: 1 }])).toBe('unknown')
})
