import type { ControlGroup, PresenceEntry, ServerNotice, ServerToViewerMessage, TopViewer, ViewerAccessMessage, ViewerActionMessage } from '@toolkitosc/shared-ui'
import { useToyHolds, useToyLevels } from '@toolkitosc/shared-ui'

import { useBhapticsControl } from '~/composables/useBhapticsControl'
import { useClientTheme } from '~/composables/useClientTheme'
import { useIntifaceControl } from '~/composables/useIntifaceControl'
import { useIntifacePatternControl } from '~/composables/useIntifacePatternControl'
import { useOpenShockControl } from '~/composables/useOpenShockControl'
import { useOwoControl } from '~/composables/useOwoControl'
import { useVoiceFxControl } from '~/composables/useVoiceFxControl'

export function useWebsocketClient(roomId: string) {
  const sendMessage = (type: string, message: unknown) => {
    console.log(
      `%c[⇧ WS]%c[${roomId}]%c[${type}] %c${JSON.stringify(message)}`,
      'color: #42b983; font-weight: bold;',
      'color: #ba43ba; font-weight: bold;',
      'color: #437cba; font-weight: bold;',
      'color: #ffffff;'
    )

    send(JSON.stringify({ type, message }))
  }

  const { args } = useOscMessages()
  const { setValue } = useOpenShockControl()
  const { setValue: setIntifaceValue } = useIntifaceControl()
  const { setLevels: setToyLevels } = useToyLevels()
  const { asking, setMessage: setToyHolds } = useToyHolds()
  const { setState: setBhapticsState } = useBhapticsControl()
  const { setState: setOwoState } = useOwoControl()
  const { setControls: setVoiceFxControls } = useVoiceFxControl()
  const { setValue: setIntifacePatternValue } = useIntifacePatternControl()
  const { setTheme } = useClientTheme()
  const controlGroups = ref<ControlGroup[]>([])
  const hostStatus = ref<'online' | 'offline'>('offline')
  const authRequired = ref<'username' | 'discord' | null>(null)
  const banned = ref<{ scope: 'ip' | 'discord'; reason?: string } | null>(null)
  // Who is on the page right now. null while the host hides viewers from each other (or the
  // server is too old to send it).
  const viewers = ref<PresenceEntry[] | null>(null)
  const you = ref<string | null>(null)
  const lastAction = ref<ViewerActionMessage | null>(null)
  // The host pressed Stop everything. Commands are dropped until they resume.
  const paused = ref(false)
  // A message from the server's admins, shown above the controls.
  const notice = ref<ServerNotice | null>(null)
  // The server closed this page: the room is full, or too many pages are open from this network.
  const refused = ref<'room-full' | 'too-many-connections' | null>(null)
  // "Only people you let in": waiting for the host, or turned away by them.
  const waiting = ref(false)
  // Most actions this stream, when the host shows it.
  const topViewers = ref<TopViewer[] | null>(null)
  const declined = ref(false)
  const access = ref<ViewerAccessMessage | null>(null)

  const { status, data, send, open, close } = useWebSocket(`/ws/${roomId}`, {
    heartbeat: {
      message: 'ping',
      interval: 5000,
      pongTimeout: 5000
    },
    immediate: false,
    onMessage: (ws, ev) => {
      if (ev.data === 'pong') return

      const data = JSON.parse(ev.data) as ServerToViewerMessage

      console.log(
        `%c[⇩ WS]%c[${roomId}]%c[${data.type}] %c${JSON.stringify(data.message)}`,
        'color: #42b983; font-weight: bold;',
        'color: #ba43ba; font-weight: bold;',
        'color: #437cba; font-weight: bold;',
        'color: #ffffff;'
      )

      if (data.type === 'controls-update') {
        controlGroups.value = data.message
      } else if (data.type === 'args-initial') {
        args.value = data.message
      } else if (data.type === 'args-update') {
        if (args.value) {
          args.value[data.message.address] = data.message.args
        }
      } else if (data.type === 'host-status') {
        hostStatus.value = data.message
        if (data.message === 'offline') {
          setToyLevels({})
          setToyHolds({ controls: {} })
        }
      } else if (data.type === 'open-shock-value-update') {
        setValue(data.message.controlId, data.message.value)
      } else if (data.type === 'intiface-value-update') {
        setIntifaceValue(data.message.controlId, data.message.value)
      } else if (data.type === 'toy-levels-update') {
        setToyLevels(data.message.controls ?? {})
      } else if (data.type === 'toy-holds') {
        const { asked, refused } = asking.value

        setToyHolds(data.message)
        if (asking.value.refused && !refused) useToast().add({ title: 'Not this time', description: 'You can ask again in a minute.', icon: 'i-lucide-hand', color: 'warning' })
        else if (asked && !data.message.asked && !data.message.controls[asked]) {
          const name = controlGroups.value.flatMap((group) => group.controls).find((control) => control.id === asked)?.name

          useToast().add({ title: `You can use ${name ?? 'it'} now`, description: 'Go ahead before someone else does.', icon: 'i-lucide-check', color: 'success' })
        }
      } else if (data.type === 'intiface-pattern-value-update') {
        const { controlId, value, by, endsAt } = data.message

        setIntifacePatternValue(controlId, value, by || endsAt ? { by, endsAt } : undefined)
      } else if (data.type === 'bhaptics-value-update') {
        setBhapticsState({ playing: data.message.playing ?? {}, touched: data.message.touched ?? [] })
      } else if (data.type === 'owo-value-update') {
        setOwoState({ playing: data.message.playing ?? {}, touched: data.message.touched ?? [] })
      } else if (data.type === 'voicefx-value-update') {
        setVoiceFxControls(data.message.controls ?? {})
      } else if (data.type === 'client-invalid') {
        // The wire type is the full ClientType union ('everyone' | 'username' | 'discord'), but
        // checkClient() (see apps/client/src/utils/checkClient.ts) never fails validation when
        // the host's policy is 'everyone', so client-invalid.type in practice is always
        // 'username' | 'discord' — the only two the share page's sign-in state has a flow for.
        authRequired.value = data.message.type === 'username' ? 'username' : 'discord'
      } else if (data.type === 'client-banned') {
        banned.value = { scope: data.message.scope, reason: data.message.reason }
      } else if (data.type === 'rate-limited') {
        useToast().add({ title: 'Slow down', description: data.message.reason, color: 'warning' })
      } else if (data.type === 'theme-update') {
        if (data.message.primary) setTheme('primary', data.message.primary)
        if (data.message.secondary) setTheme('secondary', data.message.secondary)
      } else if (data.type === 'host-paused') {
        paused.value = data.message
      } else if (data.type === 'server-notice') {
        notice.value = data.message
      } else if (data.type === 'connection-refused') {
        refused.value = data.message.reason
      } else if (data.type === 'access-waiting') {
        // A guest is asked to sign in first; approval is by Discord account.
        if (data.message.signedIn) waiting.value = true
        else authRequired.value = 'discord'
      } else if (data.type === 'viewer-access') {
        access.value = data.message
      } else if (data.type === 'top-viewers') {
        topViewers.value = data.message
      } else if (data.type === 'access-declined') {
        declined.value = true
      } else if (data.type === 'access-changed') {
        // Let in (or no longer): the server closes this connection, the next one lands right.
        waiting.value = false
        setTimeout(open, 300)
      } else if (data.type === 'presence') {
        you.value = data.message.you
        viewers.value = data.message.viewers
      } else if (data.type === 'viewer-action') {
        lastAction.value = data.message

        const actor = viewers.value?.find((viewer) => viewer.id === data.message.viewer?.id)

        if (actor) actor.lastActiveAt = data.message.at
      }
    }
  })

  return {
    controlGroups,
    authRequired,
    banned,
    viewers,
    you,
    lastAction,
    paused,
    notice,
    refused,
    waiting,
    declined,
    access,
    topViewers,
    status,
    hostStatus,
    data,
    send,
    sendMessage,
    open,
    close
  }
}
