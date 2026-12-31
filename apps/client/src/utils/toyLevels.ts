import type { ToyLevel } from '@renderer/lib/tauri/toys'
import { THIS_PC } from '@renderer/lib/tauri/toys'
import type { ControlGroup, ToyLevels } from '@toolkitosc/shared-ui'

const toyOf = (server: string | undefined, deviceIndex: number): string => `${server ?? THIS_PC}:${deviceIndex}`

export const controlToyLevels = (groups: ControlGroup[], online: Set<string>, motors: ToyLevel[]): ToyLevels => {
  const levels = new Map(motors.map((motor) => [`${toyOf(motor.server, motor.deviceIndex)}:${motor.actuatorIndex}`, motor.level]))
  const result: ToyLevels = {}

  for (const control of groups.flatMap((group) => group.controls)) {
    if (control.type !== 'intiface-toy') continue

    const toys = new Map<string, number>()

    for (const motor of control.actuators) {
      const toy = toyOf(motor.server, motor.deviceIndex)

      if (online.has(toy)) toys.set(toy, Math.max(toys.get(toy) ?? 0, levels.get(`${toy}:${motor.actuatorIndex}`) ?? 0))
    }
    if (toys.size) result[control.id] = [...toys.values()]
  }

  return result
}
