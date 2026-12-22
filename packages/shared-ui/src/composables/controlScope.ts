import type { InjectionKey } from 'vue'
import { getCurrentInstance, inject } from 'vue'

export type ControlScope = Map<string, unknown>

export const CONTROL_SCOPE: InjectionKey<ControlScope> = Symbol('control-scope')

let forced: ControlScope | null = null

export const createControlScope = (): ControlScope => new Map()

export function withControlScope<T>(scope: ControlScope, run: () => T): T {
  const before = forced

  forced = scope
  try {
    return run()
  } finally {
    forced = before
  }
}

export function scoped<T>(key: string, global: T, make: () => T): T {
  const scope = forced ?? (getCurrentInstance() ? inject(CONTROL_SCOPE, null) : null)

  if (!scope) return global
  if (!scope.has(key)) scope.set(key, make())

  return scope.get(key) as T
}
