import type { Peer } from 'crossws'

import type { SyncClientMessage, SyncPerson } from '#shared/types/protocol'
import { sendMessageToHost } from '~~/server/routes/host'
import { checkDesktopToken } from '~~/server/utils/desktopToken'
import { clearRateLimit, isRateLimited } from '~~/server/utils/rateLimiter'
import { attachSyncPeer, detachSyncPeer, isSyncPeer, syncChanged, syncGroups } from '~~/server/utils/syncPeers'

const AUTH_MS = 10_000
const MAX_PER_WINDOW = 60
const MAX_MESSAGE = 32_768

const personOf = (peer: Peer): string | undefined => peer.context.syncPerson as string | undefined

const refuse = (peer: Peer, message: string): void => {
  peer.send({ type: 'auth-error', message })
  peer.close(4401, 'Auth failed')
}

const authenticate = async (peer: Peer, data: SyncClientMessage): Promise<void> => {
  if (data.type !== 'sync-auth' || typeof data.message?.token !== 'string' || peer.context.syncAuthing) return

  peer.context.syncAuthing = true

  const check = await checkDesktopToken(data.message.token)

  if ('problem' in check) return refuse(peer, check.problem)

  const discord = check.user.discord

  if (!discord?.id) return refuse(peer, 'Sign in with Discord first')

  clearTimeout(peer.context.syncTimer as ReturnType<typeof setTimeout>)
  if (peer.context.syncClosed) return

  const person: SyncPerson = { id: discord.id, name: discord.name, avatar: discord.avatar ?? null }

  attachSyncPeer(person.id, peer)
  peer.context.syncPerson = person.id

  if (data.message.create) syncGroups.create(person, data.message.create.minutes)
  else syncGroups.join(person, data.message.join)
  syncChanged()
}

export default defineWebSocketHandler({
  open(_peer) {
    const peer = _peer as unknown as Peer

    peer.context.syncTimer = setTimeout(() => peer.close(4401, 'No sync-auth'), AUTH_MS)
  },
  async message(_peer, message) {
    const peer = _peer as unknown as Peer
    const text = message.text()

    if (text === 'ping') {
      peer.send('pong')
      return
    }

    if (text.length > MAX_MESSAGE) return

    let data: SyncClientMessage

    try {
      data = JSON.parse(text) as SyncClientMessage
    } catch {
      return
    }

    if (typeof data?.type !== 'string') return

    const person = personOf(peer)

    if (!person) return authenticate(peer, data)
    if (!isSyncPeer(person, peer) || isRateLimited(`sync:${person}`, MAX_PER_WINDOW)) return

    if (data.type === 'invite') {
      const invite = syncGroups.invite(person, data.message?.id)

      if (invite) sendMessageToHost(data.message.id, 'sync-invite', invite)
    } else syncGroups.handle(person, data.type, data.message)

    syncChanged()
  },
  close(_peer) {
    const peer = _peer as unknown as Peer
    const person = personOf(peer)

    peer.context.syncClosed = true
    clearTimeout(peer.context.syncTimer as ReturnType<typeof setTimeout>)

    if (!person || !isSyncPeer(person, peer)) return

    detachSyncPeer(person, peer)
    clearRateLimit(`sync:${person}`)
  },
  error(peer, error) {
    console.error('[sync] error', peer.id, error)
  }
})
