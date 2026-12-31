import type { Remote } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { CommandWithoutIds, ControlScope, ControlType, ServerToViewerMessage, ViewerActionMessage } from '@toolkitosc/shared-ui'
import {
  createControlScope,
  useBhapticsControl,
  useIntifaceControl,
  useIntifacePatternControl,
  useOpenShockControl,
  useOscMessages,
  useOwoControl,
  useToyHolds,
  useToyLevels,
  useVoiceFxControl,
  withControlScope
} from '@toolkitosc/shared-ui'
import { ref } from 'vue'

const remotes = ref<Remote[]>([])
const lastActions = ref<Record<string, ViewerActionMessage>>({})
const scopes = new Map<string, ControlScope>()

export const scopeOf = (id: string): ControlScope => {
  if (!scopes.has(id)) scopes.set(id, createControlScope())

  return scopes.get(id)!
}

const feedArgs = (remote: Remote): void =>
  withControlScope(scopeOf(remote.id), () => {
    useOscMessages().args.value = remote.args
  })

const upsert = (remote: Remote): void => {
  if (!remote.hostOnline) {
    withControlScope(scopeOf(remote.id), () => {
      useToyLevels().setLevels({})
      useToyHolds().setMessage({ controls: {} })
    })
  }
  const index = remotes.value.findIndex((r) => r.id === remote.id)

  if (index === -1) remotes.value = [...remotes.value, remote]
  else remotes.value = remotes.value.map((r, i) => (i === index ? remote : r))
  feedArgs(remote)
}

const applyMessage = (id: string, data: ServerToViewerMessage): void =>
  withControlScope(scopeOf(id), () => {
    if (data.type === 'open-shock-value-update') useOpenShockControl().setValue(data.message.controlId, data.message.value)
    else if (data.type === 'intiface-value-update') useIntifaceControl().setValue(data.message.controlId, data.message.value)
    else if (data.type === 'toy-levels-update') useToyLevels().setLevels(data.message.controls ?? {})
    else if (data.type === 'toy-holds') useToyHolds().setMessage(data.message)
    else if (data.type === 'intiface-pattern-value-update') {
      const { controlId, value, by, endsAt } = data.message

      useIntifacePatternControl().setValue(controlId, value, by || endsAt ? { by, endsAt } : undefined)
    } else if (data.type === 'bhaptics-value-update') useBhapticsControl().setState({ playing: data.message.playing ?? {}, touched: data.message.touched ?? [] })
    else if (data.type === 'owo-value-update') useOwoControl().setState({ playing: data.message.playing ?? {}, touched: data.message.touched ?? [] })
    else if (data.type === 'voicefx-value-update') useVoiceFxControl().setControls(data.message.controls ?? {})
    else if (data.type === 'viewer-action') lastActions.value = { ...lastActions.value, [id]: data.message }
  })

api.onRemoteUpdate(upsert)
api.onRemotesList((list) => {
  remotes.value = list
  list.forEach(feedArgs)
})
api.onRemoteMessage(({ id, message }) => applyMessage(id, message))
void api.remotesList().then((list) => {
  remotes.value = list
  list.forEach(feedArgs)
})

const sendCommand = (id: string, groupId: string, control: ControlType, command: CommandWithoutIds): Promise<void> =>
  api.remotesCommand(id, { groupId, controlId: control.id, controlName: control.name, ...command })

export function useRemotes(): {
  remotes: typeof remotes
  lastActions: typeof lastActions
  sendCommand: typeof sendCommand
} {
  return { remotes, lastActions, sendCommand }
}
