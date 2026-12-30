import { useActivityQuery } from '@renderer/composables/useActivity'
import type { Client } from '@renderer/db/clients.db'
import { db as clientsDb } from '@renderer/db/clients.db'
import type { Command } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { viewerLookup } from '@renderer/utils/viewers'
import { from, useObservable } from '@vueuse/rxjs'
import { liveQuery } from 'dexie'
import type { ComputedRef, Ref } from 'vue'
import { computed } from 'vue'

// Live "who used what" data for the Controls page, from the local command log: the last viewer to
// use each shown control (a small avatar badge on its tile) and the latest command overall (the
// log line under the tiles).
export interface ControlActivity {
  lastUsers: ComputedRef<Record<string, Client | undefined>>
  latest: ComputedRef<{ command: Command; client?: Client } | null>
}

export function useControlActivity(controlIds: Ref<string[]>): ControlActivity {
  const clients = useObservable(from(liveQuery(() => clientsDb.clients.toArray())), {
    initialValue: [] as Client[]
  })

  const latestCommand = useActivityQuery(
    () => null,
    () => api.activityList({ limit: 1 }).then(([command]) => command),
    undefined as Command | undefined
  )

  const lastCommands = useActivityQuery(controlIds, (ids) => api.activityLastUsed(ids), [] as Command[])

  const findClient = computed(() => viewerLookup(clients.value))

  const lastUsers = computed(() => {
    const record: Record<string, Client | undefined> = {}

    lastCommands.value.forEach((command) => (record[command.controlId] = findClient.value(command)))

    return record
  })

  const latest = computed(() =>
    latestCommand.value ? { command: latestCommand.value, client: findClient.value(latestCommand.value) } : null
  )

  return { lastUsers, latest }
}
