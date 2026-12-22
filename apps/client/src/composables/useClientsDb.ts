import { viewersSetup } from '@renderer/composables/useSetup'
import type { Client } from '@renderer/db/clients.db'
import { db, mergeClients } from '@renderer/db/clients.db'
import { db as commandsDb } from '@renderer/db/commands.db'
import type { OnlineViewer, ViewerSource } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { viewerCommandIds } from '@renderer/utils/viewers'
import { computed, shallowRef, watch } from 'vue'

const onlineViewers = shallowRef<OnlineViewer[]>([])
const onlineClients = computed(() => new Map(onlineViewers.value.map((viewer) => [viewer.key, viewer])))

// "Last seen": stamped on each viewer as they drop off the online list, and once a minute while
// they're on it - so it stays close even when the app is closed while they're still connected.
const stampLastSeen = (keys: string[]): void => {
  if (keys.length) void db.clients.where('key').anyOf(keys).modify({ lastSeenAt: Date.now() })
}

watch(onlineClients, (online, before) => stampLastSeen([...before.keys()].filter((key) => !online.has(key))))
setInterval(() => stampLastSeen([...onlineClients.value.keys()]), 60_000)

const toRow = (viewer: OnlineViewer, now: number): Client => ({
  key: viewer.key,
  discordId: viewer.discordId,
  peerIds: viewer.discordId ? [] : viewer.peerIds,
  ips: [viewer.ip],
  ip: viewer.ip,
  avatar: viewer.avatar,
  displayName: viewer.displayName,
  createdAt: now,
  lastSeenAt: now
})

// Records viewers in one transaction, so two client lists arriving back to back can't both find "nobody yet" and add them twice.
const upsertViewers = (viewers: OnlineViewer[]): Promise<void> =>
  db
    .transaction('rw', db.clients, async () => {
      const now = Date.now()

      for (const viewer of viewers) {
        let row = await db.clients.get({ key: viewer.key })

        // A guest who just logged in with Discord: their guest history becomes their account's.
        // The guest row keeps its id when there's no account row yet, so links to it still work.
        const guest = viewer.discordId && viewer.guestId ? await db.clients.get({ key: `guest:${viewer.guestId}` }) : undefined

        if (guest?.id !== undefined) {
          await db.clients.delete(guest.id)
          row = row ? mergeClients(row, guest) : { ...guest, key: viewer.key, discordId: viewer.discordId }
        }

        await db.clients.put(row ? mergeClients(row, toRow(viewer, now)) : toRow(viewer, now))
      }
    })
    .catch((error) => console.error('Failed to record viewers', error))

export const setOnlineViewers = (viewers: OnlineViewer[]): void => {
  onlineViewers.value = viewers
  void upsertViewers(viewers)
}

// Deletes everything this viewer did from the activity log; returns how many actions that was.
const clearViewerActivity = async (client: Client): Promise<number> => {
  const ids = await viewerCommandIds(client)

  await commandsDb.commands.bulkDelete(ids)

  return ids.length
}

// Forgets a viewer, their activity and their groups. Their bans stay: deleting someone isn't
// unbanning them. The log goes first, so a failure never leaves actions behind with nobody to show
// them under.
const deleteViewer = async (client: Client): Promise<void> => {
  await clearViewerActivity(client)
  await Promise.all((viewersSetup.value.memberships[client.key] ?? []).map((membership) => api.setupRemoveFromGroup(client.key, membership.id)))
  if (client.id !== undefined) await db.clients.delete(client.id)
}

export function useClientsDb(): {
  onlineViewers: typeof onlineViewers
  onlineClients: typeof onlineClients
  isOnline: (client: Client) => boolean
  sourcesOf: (client: Client) => ViewerSource[]
  clearViewerActivity: typeof clearViewerActivity
  deleteViewer: typeof deleteViewer
} {
  const isOnline = (client: Client): boolean => onlineClients.value.has(client.key)
  const sourcesOf = (client: Client): ViewerSource[] => onlineClients.value.get(client.key)?.sources ?? []

  return { onlineViewers, onlineClients, isOnline, sourcesOf, clearViewerActivity, deleteViewer }
}
