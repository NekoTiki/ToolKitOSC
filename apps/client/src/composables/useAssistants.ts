import { useLiveQuery } from '@renderer/composables/useLiveQuery'
import { useMcpClients } from '@renderer/composables/useMcpBridge'
import { db } from '@renderer/db/assistantCalls.db'
import type { McpClient } from '@renderer/lib/tauri-bridge'
import type { ComputedRef } from 'vue'
import { computed } from 'vue'

export interface Assistant {
  name: string
  calls: number
  lastAt: number
  connected: McpClient | null
}

const recorded = async (): Promise<Omit<Assistant, 'connected'>[]> => {
  const names = (await db.calls.orderBy('client').uniqueKeys()) as string[]

  return Promise.all(
    names.map(async (name) => {
      const [calls, last] = await Promise.all([
        db.calls.where('client').equals(name).count(),
        db.calls.where('[client+createdAt]').between([name, 0], [name, Infinity]).last()
      ])

      return { name, calls, lastAt: last?.createdAt ?? 0 }
    })
  )
}

export function useAssistants(): ComputedRef<Assistant[]> {
  const clients = useMcpClients()
  const history = useLiveQuery(() => null, recorded, [])

  return computed(() => {
    const online = clients.value.map((client) => ({
      ...(history.value.find((entry) => entry.name === client.name) ?? { name: client.name, calls: 0, lastAt: client.since }),
      connected: client
    }))
    const offline = history.value.filter((entry) => !clients.value.some((client) => client.name === entry.name)).map((entry) => ({ ...entry, connected: null }))

    return [...online, ...offline.sort((a, b) => b.lastAt - a.lastAt)]
  })
}
