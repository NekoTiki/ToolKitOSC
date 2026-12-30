import { db as callsDb } from '@renderer/db/assistantCalls.db'
import type { Command } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { useLocalStorage } from '@vueuse/core'
import Dexie from 'dexie'
import _ from 'lodash'
import type { Ref, WatchSource } from 'vue'
import { onScopeDispose, shallowRef, watch } from 'vue'

const DAY_MS = 24 * 60 * 60 * 1000
const REFRESH_MS = 200
const LEGACY_DB = 'CommandDB'
const IMPORT_BATCH = 1000

export const LOG_RETENTION_CHOICES = [1, 7, 30] as const
export const logRetentionDays = useLocalStorage<number>('logRetentionDays', 7)

const importLegacyLog = async (): Promise<void> => {
  if (!(await Dexie.exists(LEGACY_DB))) return

  const legacy = await new Dexie(LEGACY_DB).open()

  if (legacy.tables.some((table) => table.name === 'commands')) {
    const commands = legacy.table<Command, number>('commands')
    let rows = await commands.orderBy(':id').limit(IMPORT_BATCH).toArray()

    while (rows.length) {
      await api.activityImport(rows)
      rows = await commands.where(':id').above(rows.at(-1)!.id).limit(IMPORT_BATCH).toArray()
    }
  }

  legacy.close()
  await Dexie.delete(LEGACY_DB)
}

const imported = importLegacyLog().catch((error) => console.error('Could not move the activity log to the app:', error))

export const purgeOldActivity = async (): Promise<void> => {
  await imported

  const oldest = Date.now() - logRetentionDays.value * DAY_MS
  const results = await Promise.allSettled([api.activityPurge(oldest), callsDb.calls.where('createdAt').below(oldest).delete()])

  results.forEach((result) => {
    if (result.status === 'rejected') console.error('Failed to purge old logs:', result.reason)
  })
}

export function useActivityQuery<T, S>(source: WatchSource<S>, query: (value: S) => Promise<T>, initial: T): Ref<T> {
  const result = shallowRef<T>(initial)
  let latest = 0
  let rerun = (): void => {}

  watch(
    source,
    (value) => {
      rerun = () => {
        const run = ++latest

        query(value)
          .then((next) => {
            if (run === latest) result.value = next
          })
          .catch((error) => console.error('Could not read the activity log:', error))
      }
      rerun()
    },
    { immediate: true, deep: true }
  )

  const refresh = _.throttle(() => rerun(), REFRESH_MS)
  const listener = api.onActivityChanged(refresh)

  onScopeDispose(() => {
    latest++
    refresh.cancel()
    void listener.then((unlisten) => unlisten())
  })

  return result
}
