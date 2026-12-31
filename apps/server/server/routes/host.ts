import type { Peer } from 'crossws'
import { eq } from 'drizzle-orm'

import type { User } from '#auth-utils'
import type {
  ControlGroup,
  HostToServerMessage,
  OSCArg,
  RemoteAccess,
  ShareAccess,
  ShareSettingsMessage,
  TopViewer,
  ViewerAccessUpdate,
  ViewerActionMessage,
  ViewerGroupsMessage
} from '#shared/types/protocol'
import {
  KNOWN_CONTROL_TYPES,
  MIN_SUPPORTED_PROTOCOL_VERSION,
  PROTOCOL_VERSION,
  REMOTE_ACCESS,
  SHARE_ACCESS
} from '#shared/types/protocol'
import { getDb } from '~~/server/db'
import { users } from '~~/server/db/schema'
import { markSeen, recordAppVersion, upsertUserFromAuth } from '~~/server/db/users'
import { verifiedVrchatOf } from '~~/server/db/vrchatAccounts'
import {
  broadcastPresence,
  clientList,
  declineWaiting,
  presenceOf,
  recheckAccess,
  sendControlsToRoom,
  sendToClient,
  sendToEveryoneInRoom,
  sendToyHolds,
  sendViewerAccess,
  sendWaitingToHost,
  showViewers,
  viewerCount
} from '~~/server/routes/ws/[ws]'
import { parseAddonStats, recordAddonUsage } from '~~/server/utils/addonStats'
import { getAiAccess } from '~~/server/utils/ai/access'
import { countControlActivation, recordControlInventory } from '~~/server/utils/controlStats'
import { checkDesktopToken } from '~~/server/utils/desktopToken'
import { startsAction } from '~~/server/utils/drags'
import { roomsChanged } from '~~/server/utils/liveRooms'
import { noteHosts } from '~~/server/utils/relayStats'
import { currentNotice } from '~~/server/utils/serverNotice'
import { noteAction, sendTopViewers, streamEnded, streamStarted } from '~~/server/utils/streamRecap'
import { dropFromSync } from '~~/server/utils/syncPeers'
import type { StoredHolds } from '~~/server/utils/toyHolds'
import { useWsIp } from '~~/server/utils/useWsIp'
import { parseViewerAccess } from '~~/server/utils/viewerAccess'

type RoomId = string
type PeerId = string

const authenticateHost = new Map<PeerId, User>()
export const hostList = new Map<RoomId, Host>()
// Note: this stores whole ControlGroup[] trees (each with a nested `controls: ControlType[]`),
// not a flat ControlType[] — the old untyped `Map<RoomId, ControlType[]>` annotation was wrong
// and only went unnoticed because this file had no real type checking on the WS payloads before.
export const hostControls = new Map<RoomId, ControlGroup[]>()

// A command the desktop app accepted (command-accepted), for the daily stats: counted under the
// control's type as the room's controls say, so a viewer can't pick what gets counted. Live
// recordings and bHaptics holds after their first message are never accepted, so never counted.
const countAction = (roomId: RoomId, viewer: Omit<TopViewer, 'count'>, command: ViewerActionMessage): void => {
  const control = hostControls
    .get(roomId)
    ?.find((group) => group.id === command.groupId)
    ?.controls.find((c) => c.id === command.controlId)

  if (!startsAction(roomId, viewer.id, command.controlId, control?.type ?? command.type)) return

  noteAction(roomId, viewer)
  if (control) countControlActivation(roomId, control.type)
}
export const hostArgs = new Map<RoomId, Record<string, OSCArg[]>>()
export const hostTheme = new Map<RoomId, { primary: string | null; secondary: string | null }>()
export const hostShareSettings = new Map<RoomId, ShareSettingsMessage>()
// Rooms whose host pressed Stop everything. Kept while the host is away, like share settings: the
// host stays paused across restarts and says so again when it reconnects.
export const hostPaused = new Set<RoomId>()
// The room's most recent accepted command, with the viewer always filled in - hidden per send while
// the host hides viewers. Replayed to anyone who joins, so the bar isn't empty until the next one.
export const hostToyHolds = new Map<RoomId, StoredHolds>()
export const hostLastAction = new Map<RoomId, ViewerActionMessage>()
// Which viewer groups the room's viewers are in (see ViewerGroupsMessage). Kept while the host is
// away, like share settings, so viewers keep what their groups give them.
export const hostViewerGroups = new Map<RoomId, ViewerGroupsMessage>()
export const hostViewerAccess = new Map<RoomId, ViewerAccessUpdate>()

interface Host {
  peer: Peer
  user: User
  ip: string
  connectedAt: number
}

const getRoomId = (peerId: string): string | null => {
  const user = authenticateHost.get(peerId)

  if (user) return user.discord?.id || null

  return null
}

const addClient = (roomId: string, peerId: string, data: Host) => {
  authenticateHost.set(peerId, data.user!)
  hostList.get(roomId)?.peer.close()
  hostList.set(roomId, data)
}

const removeClient = (roomId: string) => {
  authenticateHost.delete(hostList.get(roomId)?.peer.id || '')
  hostList?.delete(roomId)
}

export const sendClientListToHost = (roomId: RoomId) => {
  const host = hostList.get(roomId)

  if (!host) return

  const sameInstance = hostViewerAccess.get(roomId)?.sameInstance

  host.peer.send({
    type: 'client-list',
    message: Array.from(clientList.get(roomId!)?.values() || []).map((client) => ({
      user: client.user,
      ip: client.ip,
      // `peerId` here must match `from`/the clientList map key, which is the session id
      // (see ws/[ws].ts addClient), not crossws' own ephemeral client.peer.id.
      peerId: client.sessionId,
      guestId: client.guestId,
      ...(client.via && { via: client.via }),
      ...(sameInstance && { vrchat: client.vrchat ?? null })
    }))
  })
}

// Signs the host's app out with a reason (a suspension, sign out everywhere): it forgets its token
// on auth-error and shows the reason.
export const signOutHost = (roomId: RoomId, reason: string) => {
  dropFromSync(roomId, 'signed-out')

  const host = hostList.get(roomId)

  if (!host) return

  host.peer.send({ type: 'auth-error', message: reason })
  host.peer.close()
}

export const sendMessageToHost = (
  roomId: RoomId,
  type: string,
  command: unknown,
  opts?: unknown
) => {
  const host = hostList.get(roomId)

  if (!host) return

  host.peer.send({
    type,
    message: command,
    ...opts!
  })
}

export default defineWebSocketHandler({
  async message(_peer, message) {
    const peer: Peer = _peer as unknown as Peer

    if (message.text() === 'ping') {
      peer.send('pong')
      return
    }

    const roomId = getRoomId(peer.id)
    const data = JSON.parse(message.text()) as HostToServerMessage

    if (data.type === 'auth-token') {
      const { protocolVersion } = data.message

      // Checked before the token itself: a client outside the supported range needs a clear
      // "please update" signal, not a confusing "invalid token" (auth-error), and there's no
      // point spending a JWT verification on a message this server won't service anyway.
      if (
        typeof protocolVersion !== 'number' ||
        protocolVersion < MIN_SUPPORTED_PROTOCOL_VERSION ||
        protocolVersion > PROTOCOL_VERSION
      ) {
        peer.send({
          type: 'protocol-mismatch',
          message: {
            reason: `Client protocol version ${protocolVersion ?? 'unknown'} is not supported by this server (supported: ${MIN_SUPPORTED_PROTOCOL_VERSION}-${PROTOCOL_VERSION})`,
            serverVersion: PROTOCOL_VERSION,
            minSupportedVersion: MIN_SUPPORTED_PROTOCOL_VERSION
          }
        })
        peer.close()
        return
      }

      if (!data.message.token) {
        peer.send({ type: 'auth-error', message: 'Missing authentication token' })
        peer.close()
        return
      }

      const check = await checkDesktopToken(data.message.token)

      // The app forgets its token on auth-error and shows why.
      if ('problem' in check) {
        peer.send({ type: 'auth-error', message: check.problem })
        peer.close()
        return
      }

      const { user } = check
      const roomId = user.discord?.id

      try {
        await upsertUserFromAuth(user, 'client')

        if (typeof data.message.appVersion === 'string') {
          await recordAppVersion(roomId!, data.message.appVersion, typeof data.message.os === 'string' ? data.message.os : null)
        }

        const aiAccess = await getAiAccess(roomId!)
        const vrchat = await verifiedVrchatOf(roomId!)

        peer.send({
          type: 'auth-success',
          message: {
            message: 'Authentication successful',
            serverVersion: PROTOCOL_VERSION,
            supportedControlTypes: KNOWN_CONTROL_TYPES,
            aiAccess
          }
        })

        const userIp = useWsIp(peer)

        hostViewerAccess.delete(roomId!)
        addClient(roomId!, peer.id, { peer, user, ip: userIp, connectedAt: Date.now() })

        peer.send({ type: 'vrchat-account', message: vrchat })
        sendClientListToHost(roomId!)
        sendWaitingToHost(roomId!)
        streamStarted(roomId!, viewerCount(roomId!))
        noteHosts(hostList.size)

        const notice = currentNotice()

        if (notice) peer.send({ type: 'server-notice', message: notice })

        sendToEveryoneInRoom(roomId!, { type: 'host-status', message: 'online' })
        roomsChanged()
      } catch (error) {
        console.error('Authentication failed:', error)
        peer.send({ type: 'auth-error', message: 'Invalid authentication token' })

        peer.close()
      }
    } else if (!roomId) {
      // Everything below acts on the host's room - ignore it from a peer that never authenticated
      // (it used to run with an undefined room, e.g. recording inventory under a NULL discord id).
      return
    } else if (data.type === 'controls-update') {
      const { avatarId, groups } = data.message

      hostControls.set(roomId!, groups)
      // Fire-and-forget: this shouldn't add DB latency to relaying the update to every viewer.
      void recordControlInventory(roomId!, avatarId, groups).catch((error) =>
        console.error('[controls] failed to record inventory:', error)
      )

      // Re-sent as just `groups` (ServerToViewerMessage's own 'controls-update' shape never
      // changed) - viewers don't need, and shouldn't rely on, which avatar these came from. Each
      // viewer gets their own copy, with what their viewer groups give them.
      sendControlsToRoom(roomId!)
    } else if (data.type === 'addon-stats') {
      void recordAddonUsage(roomId, parseAddonStats(data.message)).catch((error) =>
        console.error('[addons] failed to record usage:', error)
      )
    } else if (data.type === 'viewer-groups') {
      const { groups, members } = data.message

      if (!Array.isArray(groups) || !members || typeof members !== 'object') return

      hostViewerGroups.set(roomId, { groups, members })
      sendControlsToRoom(roomId)
    } else if (data.type === 'viewer-access') {
      const update = parseViewerAccess(data.message)
      const before = !!hostViewerAccess.get(roomId)?.sameInstance

      hostViewerAccess.set(roomId, update)
      sendViewerAccess(roomId)
      if (update.sameInstance !== before) sendClientListToHost(roomId)
    } else if (data.type === 'args-initial') {
      hostArgs.set(roomId!, data.message)

      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'args-update') {
      const args = hostArgs.get(roomId!)

      if (!args) {
        hostArgs.set(roomId!, {
          [data.message.address]: data.message.args
        })
      } else args[data.message.address] = data.message.args

      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'open-shock-value-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'intiface-value-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'toy-levels-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'toy-holds') {
      hostToyHolds.set(roomId, { ...data.message, at: Date.now() })
      sendToyHolds(roomId)
    } else if (data.type === 'intiface-pattern-value-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'bhaptics-value-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'owo-value-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'voicefx-value-update') {
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'client-invalid') {
      sendToClient(roomId!, data.message.peerId, message.text())
    } else if (data.type === 'client-banned') {
      sendToClient(roomId!, data.message.peerId, message.text())
    } else if (data.type === 'rate-limited') {
      sendToClient(roomId!, data.message.peerId, message.text())
    } else if (data.type === 'theme-update') {
      hostTheme.set(roomId!, data.message)
      sendToEveryoneInRoom(roomId!, message.text())
    } else if (data.type === 'share-settings') {
      const approval = data.message.approval === true
      const approved = Array.isArray(data.message.approved) ? data.message.approved.filter((id): id is string => typeof id === 'string') : []

      const previous = hostShareSettings.get(roomId)
      const access = SHARE_ACCESS.includes(data.message.access as ShareAccess) ? data.message.access : undefined

      if (approval !== !!previous?.approval || (access && access !== previous?.access)) {
        void getDb()
          .update(users)
          .set({ shareApproval: approval, ...(access && { shareAccess: access }) })
          .where(eq(users.discordId, roomId))
          .catch((error) => console.error('[host] failed to save share settings:', error))
      }

      const remoteAccess = REMOTE_ACCESS.includes(data.message.remoteAccess as RemoteAccess) ? data.message.remoteAccess : undefined
      const remoteApproved = Array.isArray(data.message.remoteApproved)
        ? data.message.remoteApproved.filter((id): id is string => typeof id === 'string')
        : []

      if (remoteAccess && remoteAccess !== previous?.remoteAccess) {
        void getDb()
          .update(users)
          .set({ remoteAccess })
          .where(eq(users.discordId, roomId))
          .catch((error) => console.error('[host] failed to save remote access:', error))
      }

      hostShareSettings.set(roomId, {
        showViewers: data.message.showViewers !== false,
        access,
        approval,
        approved,
        showTopViewers: data.message.showTopViewers === true,
        remoteAccess,
        remoteApproved
      })
      broadcastPresence(roomId)
      recheckAccess(roomId)
      sendTopViewers(roomId)
    } else if (data.type === 'viewer-declined') {
      if (typeof data.message?.peerId === 'string') declineWaiting(roomId, data.message.peerId)
    } else if (data.type === 'pause-state') {
      const paused = data.message.paused === true

      if (paused === hostPaused.has(roomId)) return

      if (paused) hostPaused.add(roomId)
      else hostPaused.delete(roomId)

      sendToEveryoneInRoom(roomId, { type: 'host-paused', message: paused })
      roomsChanged()
    } else if (data.type === 'command-accepted') {
      const client = clientList.get(roomId)?.get(data.message.peerId)

      if (!client) return

      const at = Date.now()

      client.lastActiveAt = at

      // Each viewer updates the actor's "active" label from this message, so the whole list isn't
      // re-sent for every step of a dragged slider.
      const { id, name, avatar } = presenceOf(client)
      const action: ViewerActionMessage = {
        viewer: { id, name, avatar },
        groupId: data.message.groupId,
        controlId: data.message.controlId,
        controlName: data.message.controlName,
        type: data.message.type,
        value: data.message.value,
        at
      }

      hostLastAction.set(roomId, action)
      countAction(roomId, { id, name, avatar }, action)
      roomsChanged()
      sendToEveryoneInRoom(roomId, {
        type: 'viewer-action',
        message: showViewers(roomId) ? action : { ...action, viewer: null }
      })
    }
  },
  close(peer) {
    const roomId = getRoomId(peer.id)

    authenticateHost.delete(peer.id)

    // Only the room's current host going away takes it offline - a connection that was already
    // replaced by a newer one (addClient closes the old peer) must not remove its successor.
    if (!roomId || hostList.get(roomId)?.peer.id !== peer.id) return

    removeClient(roomId)
    // Share settings are kept: viewers who stay on the page while the host is away must not suddenly
    // see each other because the host's choice was forgotten.
    hostLastAction.delete(roomId)
    hostToyHolds.delete(roomId)
    streamEnded(roomId)
    void getDb()
      .update(users)
      .set({ lastOnlineAt: new Date() })
      .where(eq(users.discordId, roomId))
      .catch((error) => console.error('[host] failed to save last online time:', error))
    void markSeen([roomId], 'client').catch((error) => console.error('[host] failed to save last seen time:', error))
    sendToEveryoneInRoom(roomId, { type: 'host-status', message: 'offline' })
    roomsChanged()
  },
  error(peer, error) {
    console.error('[ws] error', peer, error)
  }
})
