import type { Peer } from 'crossws'

import type { SyncEndReason } from '#shared/types/protocol'
import { SyncGroups } from '~~/server/utils/syncGroups'

const TICK_MS = 1000

const peers = new Map<string, Peer>()

export const syncGroups = new SyncGroups(
  (person, message) => peers.get(person)?.send(message),
  (person) => {
    const peer = peers.get(person)

    peers.delete(person)
    peer?.close(4410, 'Ended')
  }
)

let ticking: ReturnType<typeof setInterval> | undefined

export const syncChanged = (): void => {
  if (syncGroups.size) ticking ??= setInterval(() => {
    syncGroups.tick()
    syncChanged()
  }, TICK_MS)
  else {
    clearInterval(ticking)
    ticking = undefined
  }
}

export const attachSyncPeer = (person: string, peer: Peer): void => {
  const old = peers.get(person)

  peers.set(person, peer)
  if (!old || old.id === peer.id) return

  old.send({ type: 'sync-ended', message: 'elsewhere' satisfies SyncEndReason })
  old.close(4410, 'Replaced')
}

export const detachSyncPeer = (person: string, peer: Pick<Peer, 'id'>): void => {
  if (peers.get(person)?.id !== peer.id) return

  peers.delete(person)
  syncGroups.gone(person)
  syncChanged()
}

export const isSyncPeer = (person: string, peer: Pick<Peer, 'id'>): boolean => peers.get(person)?.id === peer.id

export const dropFromSync = (person: string, reason: SyncEndReason): void => {
  syncGroups.leave(person, reason)
  syncChanged()
}
