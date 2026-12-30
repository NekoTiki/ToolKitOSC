import type { IntifaceDevice } from '@renderer/lib/tauri-bridge'
import { listToys } from '@renderer/utils/toyList'
import { expect, test } from 'vitest'

const toy = (name: string, index: number): IntifaceDevice => ({
  server: 'this-pc',
  index,
  name,
  actuators: [{ index: 0, description: 'Vibrate', actuatorType: 'Vibrate' }],
  batterySensorIndex: null,
  battery: null
})
const motor = (name: string, deviceIndex: number, actuatorIndex = 0) => ({ deviceIndex, deviceName: name, actuatorIndex, actuatorDescription: 'Vibrate', actuatorType: 'Vibrate' as const })
const names = (list: { device: IntifaceDevice }[]): string[] => list.map(({ device }) => device.name)

test('only toys that are off and not picked are put away', () => {
  const { shown, offline } = listToys([toy('Lush', 0)], [toy('Lush', 0), toy('Nora', 1), toy('Edge', 2), toy('Domi', 3)], [motor('Nora', 1)])

  expect(names(shown)).toEqual(['Lush', 'Nora'])
  expect(shown.map(({ online }) => online)).toEqual([true, false])
  expect(names(offline)).toEqual(['Domi', 'Edge'])
})

test('a picked toy Intiface no longer lists still shows, with its motors', () => {
  const { shown, offline } = listToys([], [], [motor('Old', 7, 1), motor('Old', 7, 0)])

  expect(names(shown)).toEqual(['Old'])
  expect(shown[0]!.device.actuators.map(({ index }) => index)).toEqual([0, 1])
  expect(offline).toEqual([])
})
