import { useAiAccess } from '@renderer/composables/useAiAccess'
import { useAiCredits } from '@renderer/composables/useAiCredits'
import { useAiGenerationStatus } from '@renderer/composables/useAiGenerationStatus'
import { useAuth } from '@renderer/composables/useAuth'
import { useChatbox } from '@renderer/composables/useChatbox'
import { setOnlineViewers, useClientsDb } from '@renderer/composables/useClientsDb'
import { useClientType } from '@renderer/composables/useClientType'
import { useControls } from '@renderer/composables/useControls'
import { notify } from '@renderer/composables/useNotifications'
import { useRemoteAccess } from '@renderer/composables/useRemoteAccess'
import { hostVrchat, useSameInstance } from '@renderer/composables/useSameInstance'
import { useShareSettings } from '@renderer/composables/useShareSettings'
import { useTheme } from '@renderer/composables/useTheme'
import { useToySharing } from '@renderer/composables/useToySharing'
import { serverWsUrl } from '@renderer/composables/useWebsocketSettings'
import type { ServerPolicy, ServerStatus } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { assistantName } from '@renderer/utils/viewers'
import type { ControlTypes, RoomStatsMessage, ServerNotice, WaitingViewer } from '@toolkitosc/shared-ui'
import { PROTOCOL_VERSION, useBhapticsControl, useIntifaceControl, useIntifacePatternControl, useOpenShockControl, useOwoControl, useToyLevels, useVoiceFxControl } from '@toolkitosc/shared-ui'
import type { WebSocketStatus } from '@vueuse/core'
import type { ComputedRef } from 'vue'
import { computed, onScopeDispose, ref, watch } from 'vue'

// Signed-in viewers waiting on the share page for you to let them in ("Only people you let in").
export const waitingViewers = ref<WaitingViewer[]>([])
export const shareWaiting = computed(() => waitingViewers.value.filter((viewer) => viewer.via !== 'app'))

// This stream so far, as the server counts it: when it started and the most viewers at once.
export const roomStats = ref<RoomStatsMessage | null>(null)

const { onlineViewers } = useClientsDb()

export const uniqueClientCount = computed(() => onlineViewers.value.length)

// The socket itself lives in Rust (src-tauri/src/server), so it stays up while this window reloads
// or sits in the tray. Rust only keeps one, but only StatusBar.vue calls useWebsocketHost(), since
// the message handler in it must run once. Other places - e.g. Settings → Account's server status
// line - read the connection state from here.
export const hostStatus = ref<WebSocketStatus>('CLOSED')
const serverStatus = ref<ServerStatus>('closed')
// Set by useWebsocketHost(). The listeners are registered at module scope, and connecting waits
// for them, so nothing Rust replays on connect is missed (see useAvatarDetails.ts).
let onServerText: ((text: string) => void) | undefined
let onServerDebug: ((text: string) => void) | undefined
const listening = Promise.all([
  api.onServerStatus((status) => (serverStatus.value = status)),
  api.onServerMessage((text) => onServerText?.(text)),
  api.onViewersOnline(setOnlineViewers),
  api.onServerDebug((text) => onServerDebug?.(text))
])
// Set from auth-success/protocol-mismatch (both report the server's own version, whether or not
// it accepted this client) so the "Server" tooltip can show a client/server version pair even
// though a real mismatch closes the connection before `hostStatus` ever reaches 'OPEN'.
export const serverProtocolVersion = ref<number | null>(null)
export const protocolMismatchReason = ref<string | null>(null)
// Every control type the connected server can currently render (from auth-success) - null until
// then, since we don't know yet.
export const serverSupportedControlTypes = ref<ControlTypes[] | null>(null)
// Control types actually sent to the server (i.e. from `visibleControls`, same set `sendControls`
// forwards - a hidden group's controls never reach the server at all, so their types can't be
// unsupported in any way that matters) that `serverSupportedControlTypes` doesn't list - controls
// this client can create but the connected server can't display for viewers yet. Recomputed by
// the watch in useWebsocketHost() below.
export const unsupportedControlTypes = ref<ControlTypes[]>([])
// The server sends its notice again on every reconnect: show each one once.
let shownNoticeId: string | null = null

const showServerNotice = (notice: ServerNotice | null): void => {
  if (!notice || notice.id === shownNoticeId) return

  shownNoticeId = notice.id
  notify({
    key: `server-notice-${notice.id}`,
    title: 'Message from the server',
    description: notice.text,
    icon: 'i-lucide-megaphone',
    color: notice.level === 'warning' ? 'warning' : 'info'
  }, 20_000)
}

export function useWebsocketHost(): {
  status: ComputedRef<WebSocketStatus>
  sendMessage: (type: string, message: unknown) => void
  open: () => void
  close: () => void
} {
  // Rust sends the controls viewers may see, the parameters they use and who is in which viewer
  // group to the server itself (src-tauri/src/setup/sync.rs).
  const { visibleControls, setControlLastUser, getControl } = useControls()
  const { user } = useAuth()

  watch(
    [visibleControls, serverSupportedControlTypes],
    () => {
      if (!serverSupportedControlTypes.value) {
        unsupportedControlTypes.value = []
        return
      }

      const supported = new Set(serverSupportedControlTypes.value)
      const found = new Set<ControlTypes>()

      visibleControls.value?.forEach((group) => {
        group.controls.forEach((control) => {
          if (!supported.has(control.type)) found.add(control.type)
        })
      })

      unsupportedControlTypes.value = Array.from(found)
    },
    { deep: true, immediate: true }
  )

  const { lastUpdate } = useOpenShockControl()
  const { lastUpdate: intifaceLastUpdate } = useIntifaceControl()
  const { lastUpdate: intifacePatternLastUpdate } = useIntifacePatternControl()
  const { levels: toyLevels } = useToyLevels()
  const { state: bhapticsState } = useBhapticsControl()
  const { state: owoState } = useOwoControl()
  const { controls: voiceFxControls } = useVoiceFxControl()
  const { clientType } = useClientType()
  const { remoteAccess } = useRemoteAccess()
  const { sameInstance } = useSameInstance()
  const { toySharing } = useToySharing()
  const { shareSettings, showViewers } = useShareSettings()
  const { announceAction } = useChatbox()
  const { selectedPrimary, selectedSecondary } = useTheme()

  // A viewer's command Rust checked and ran (src-tauri/src/server/commands.rs), or accepted
  // without a control to run: note who used the control last, and post it to VRChat's chatbox if the host
  // turned that on. Rust already logged it, replied to the viewer and started automations.
  const commandListener = api.onCommandExecuted((executed) => {
    const online = onlineViewers.value.find((viewer) => viewer.peerIds.includes(executed.peerId))
    // An AI assistant's command (src-tauri/src/mcp) is announced under its name.
    const assistant = assistantName(executed.peerId)

    if (!online && assistant === null) return

    const viewer = online ?? { key: executed.peerId, discordId: null, ip: '', displayName: assistant!, avatar: '' }
    const control = getControl(executed.groupId, executed.controlId)
    const accepted = {
      groupId: executed.groupId,
      controlId: executed.controlId,
      controlName: executed.controlName,
      type: executed.type as ControlTypes,
      value: executed.value
    }

    if (control) {
      setControlLastUser(executed.groupId, executed.controlId, {
        avatar: viewer.avatar,
        displayName: viewer.displayName,
        discordId: viewer.discordId ?? undefined,
        ip: viewer.ip
      })
    }

    // Names follow the share page's own setting. An assistant is always named.
    announceAction({ ...accepted, viewerKey: viewer.key, viewerName: showViewers.value || assistant !== null ? viewer.displayName : null, control })
  })

  onScopeDispose(() => void commandListener.then((unlisten) => unlisten()))

  // The share settings Rust checks viewer commands against: who may use controls at all, and
  // whether viewers see each other's names. Controls, groups and bans are Rust's own.
  const policy = computed<ServerPolicy>(() => ({
    clientType: clientType.value,
    showViewers: showViewers.value,
    remoteAccess: remoteAccess.value,
    sameInstance: sameInstance.value,
    toySharing: toySharing.value
  }))

  watch(policy, (value) => void api.serverSetPolicy(JSON.parse(JSON.stringify(value))), { deep: true, immediate: true })

  const status = computed<WebSocketStatus>(() =>
    serverStatus.value === 'open' ? 'OPEN' : serverStatus.value === 'connecting' ? 'CONNECTING' : 'CLOSED'
  )
  // From StatusBar's mount to its unmount. Rust retries a dropped link by itself, signs in with the
  // token it keeps for that server, and connects again when that token changes. A new server URL
  // connects again from here.
  let active = false

  const connect = async (): Promise<void> => {
    await listening
    if (active) await api.serverConnect(serverWsUrl.value, PROTOCOL_VERSION)
  }

  const open = (): void => {
    active = true
    void connect()
  }

  const close = (): void => {
    active = false
    void api.serverDisconnect()
  }

  watch(serverWsUrl, () => void connect())

  onServerDebug = (text) => logMessage('⇧', JSON.parse(text))

  onServerText = (text) => {
    const data = JSON.parse(text)

    logMessage('⇩', data)

    if (data.type === 'auth-success') {
      serverProtocolVersion.value = data.message.serverVersion
      serverSupportedControlTypes.value = data.message.supportedControlTypes
      protocolMismatchReason.value = null
      useAiAccess().applyUpdate(data.message.aiAccess)
      sendTheme()
      sendMessage('share-settings', shareSettings.value)
    } else if (data.type === 'auth-error') {
      // Rust forgets this token and connects again, signed out. The reason is the server's own
      // words: an expired token, a suspension, or an admin signing you out.
      console.error('Authentication failed:', data.message)
      notify({ title: 'Signed out of the server', description: data.message, icon: 'i-lucide-log-out', color: 'warning', to: '/settings/account' }, 0)
    } else if (data.type === 'protocol-mismatch') {
      console.error('Protocol mismatch:', data.message.reason)
      serverProtocolVersion.value = data.message.serverVersion
      protocolMismatchReason.value = data.message.reason
      notify({
        title: 'App update required',
        description: data.message.reason,
        icon: 'i-lucide-download',
        color: 'error',
        to: '/settings/about'
      })
      // Not an auth problem - don't clear the token. Rust stops retrying against a server it can
      // never satisfy until the app is updated.
    } else if (data.type === 'ai-credits-update') {
      useAiCredits().applyUpdate(data.message)
    } else if (data.type === 'ai-access-update') {
      useAiAccess().applyUpdate(data.message)
    } else if (data.type === 'ai-generate-progress') {
      useAiGenerationStatus().applyProgress(data.message)
    } else if (data.type === 'ai-generate-result') {
      useAiGenerationStatus().applyResult(data.message)
    } else if (data.type === 'ai-generate-error') {
      useAiGenerationStatus().applyError(data.message)
    } else if (data.type === 'room-stats') {
      roomStats.value = data.message
    } else if (data.type === 'vrchat-account') {
      hostVrchat.value = data.message
    } else if (data.type === 'viewers-waiting') {
      waitingViewers.value = data.message
    } else if (data.type === 'server-notice') {
      showServerNotice(data.message)
    } else if (data.type === 'admin-stop') {
      // Rust already stopped everything.
      notify({
        title: 'An admin of the server stopped everything',
        description: 'Resume when you are ready.',
        icon: 'i-lucide-octagon-x',
        color: 'warning'
      })
    }
  }

  watch(
    status,
    (value) => {
      hostStatus.value = value
      if (value === 'OPEN') return

      waitingViewers.value = []
      hostVrchat.value = undefined
    },
    { immediate: true }
  )

  const logMessage = (arrow: '⇩' | '⇧', data: { type: string; message: unknown }): void => {
    console.log(
      `%c[${arrow} WS]%c[${user.value?.discord.id}]%c[${data.type}] %c${JSON.stringify(data.message)}`,
      'color: #42b983; font-weight: bold;',
      'color: #ba43ba; font-weight: bold;',
      'color: #437cba; font-weight: bold;',
      'color: #ffffff;'
    )
  }

  const sendMessage = (type: string, message: unknown): void => {
    logMessage('⇧', { type, message })
    void api.serverSend(JSON.stringify({ type, message }))
  }

  const sendTheme = (): void => {
    sendMessage('theme-update', {
      primary: selectedPrimary.value,
      secondary: selectedSecondary.value
    })
  }

  // These three are synchronous, so values set together (e.g. Stop everything zeroing every toy)
  // each reach viewers instead of only the last one.
  watch(
    () => lastUpdate.value,
    (newUpdate) => {
      if (!newUpdate) return

      const { viewerCooldownEnd, ...value } = newUpdate.value

      sendMessage('open-shock-value-update', { ...newUpdate, value: { ...value, cooldownEnd: viewerCooldownEnd ?? value.cooldownEnd } })
    },
    { flush: 'sync' }
  )

  watch(
    () => intifaceLastUpdate.value,
    (newUpdate) => {
      if (!newUpdate) return

      sendMessage('intiface-value-update', newUpdate)
    },
    { flush: 'sync' }
  )

  watch(
    () => intifacePatternLastUpdate.value,
    (newUpdate) => {
      if (!newUpdate) return

      sendMessage('intiface-pattern-value-update', newUpdate)
    },
    { flush: 'sync' }
  )

  const sharedToyLevels = computed(() => {
    const shown = new Set(visibleControls.value.flatMap((group) => group.controls.map((control) => control.id)))

    return JSON.stringify(Object.fromEntries(Object.entries(toyLevels.value).filter(([id]) => shown.has(id))))
  })

  watch([sharedToyLevels, status, () => onlineViewers.value.flatMap((viewer) => viewer.peerIds).length], ([controls, state]) => {
    if (state === 'OPEN') sendMessage('toy-levels-update', { controls: JSON.parse(controls) })
  })

  // Rust sends it only when it changes, at most every 100 ms (see bhaptics/mod.rs).
  watch(bhapticsState, (state) => sendMessage('bhaptics-value-update', state))
  // The same for the OWO Skin (see owo/mod.rs).
  watch(owoState, (state) => sendMessage('owo-value-update', state))
  // The Voice effects controls that are on or cooling down (see voicefx/mod.rs). Sent again when
  // someone joins, so their tiles don't read off while an effect plays.
  watch([voiceFxControls, () => onlineViewers.value.flatMap((viewer) => viewer.peerIds).length], ([controls]) =>
    sendMessage('voicefx-value-update', {
      controls: Object.fromEntries(Object.entries(controls).map(([id, { viewerCooldownUntil, ...state }]) => [id, { ...state, cooldownUntil: viewerCooldownUntil ?? state.cooldownUntil }]))
    })
  )

  watch([selectedPrimary, selectedSecondary], () => sendTheme())

  watch(shareSettings, (settings) => {
    if (status.value === 'OPEN') sendMessage('share-settings', settings)
  })

  return { status, sendMessage, open, close }
}
