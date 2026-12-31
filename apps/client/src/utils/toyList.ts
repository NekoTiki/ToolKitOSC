import type { IntifaceDevice } from '@renderer/lib/tauri/toys'
import { THIS_PC } from '@renderer/lib/tauri/toys'
import type { IntifaceToyControl } from '@toolkitosc/shared-ui'

type Motors = IntifaceToyControl['actuators']

export interface ListedToy {
  device: IntifaceDevice
  online: boolean
}

const keyOf = (server: string | undefined, index: number): string => `${server ?? THIS_PC}:${index}`
const byName = (a: ListedToy, b: ListedToy): number =>
  a.device.name.localeCompare(b.device.name) || a.device.server.localeCompare(b.device.server) || a.device.index - b.device.index

export const listToys = (connected: IntifaceDevice[], known: IntifaceDevice[], picked: Motors): { shown: ListedToy[]; offline: ListedToy[] } => {
  const online = new Set(connected.map((device) => keyOf(device.server, device.index)))
  const pickedToys = new Set(picked.map((motor) => keyOf(motor.server, motor.deviceIndex)))
  const off = new Map<string, IntifaceDevice>()

  for (const device of known) {
    const key = keyOf(device.server, device.index)

    if (!online.has(key)) off.set(key, device)
  }
  for (const motor of picked) {
    const key = keyOf(motor.server, motor.deviceIndex)

    if (online.has(key)) continue

    const device = off.get(key) ?? { server: motor.server ?? THIS_PC, index: motor.deviceIndex, name: motor.deviceName, actuators: [], batterySensorIndex: null, battery: null }

    off.set(
      key,
      device.actuators.some((actuator) => actuator.index === motor.actuatorIndex)
        ? device
        : {
            ...device,
            actuators: [...device.actuators, { index: motor.actuatorIndex, description: motor.actuatorDescription, actuatorType: motor.actuatorType }].sort((a, b) => a.index - b.index)
          }
    )
  }

  const toys = [...off].map(([key, device]) => ({ key, toy: { device, online: false } }))

  return {
    shown: [
      ...connected.map((device) => ({ device, online: true })).sort(byName),
      ...toys.filter(({ key }) => pickedToys.has(key)).map(({ toy }) => toy).sort(byName)
    ],
    offline: toys.filter(({ key }) => !pickedToys.has(key)).map(({ toy }) => toy).sort(byName)
  }
}
