import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { ControlGroup, OSCArg, ServerToViewerMessage, ThemeUpdateMessage } from '@toolkitosc/shared-ui'

export type RemoteStatus = 'off' | 'signed-out' | 'connecting' | 'waiting' | 'online' | 'lost' | 'refused' | 'declined' | 'rejected' | 'full' | 'outdated'

export interface Remote {
  id: string
  server: string
  code: string
  name: string | null
  addedAt: number
  status: RemoteStatus
  hostOnline: boolean
  paused: boolean
  controls: ControlGroup[] | null
  args: Record<string, OSCArg[]>
  theme: ThemeUpdateMessage | null
}

export type RadialKind = 'Toggle' | 'Slider' | 'Button' | 'Option'

export interface RadialSlot {
  key: string
  person: number
  kind: RadialKind
  index: number
}

export interface RadialBinding {
  groupId: string
  controlId: string
}

export interface RadialBindings {
  folders: Record<string, string>
  slots: Record<string, RadialBinding>
  name?: string
}

export interface RadialView {
  avatarId: string | null
  avatarName: string | null
  slots: RadialSlot[]
  bindings: RadialBindings
  others: { id: string; name: string | null }[]
}

export interface RemoteMessage {
  id: string
  message: ServerToViewerMessage
}

export const remotesApi = {
  remotesList: (): Promise<Remote[]> => invoke('remotes_list'),
  remotesAdd: (link: string): Promise<Remote> => invoke('remotes_add', { link }),
  remotesRemove: (id: string): Promise<void> => invoke('remotes_remove', { id }),
  remotesReconnect: (id: string): Promise<void> => invoke('remotes_reconnect', { id }),
  remotesCommand: (id: string, command: Record<string, unknown>): Promise<void> => invoke('remotes_command', { id, command }),
  remotesRadial: (): Promise<RadialView> => invoke('remotes_radial'),
  remotesRadialSave: (bindings: RadialBindings): Promise<void> => invoke('remotes_radial_save', { bindings }),
  remotesRadialCopy: (avatarId: string): Promise<void> => invoke('remotes_radial_copy', { avatarId }),
  onRemoteRadial: (callback: (view: RadialView) => void): void => {
    void listen<RadialView>('remote-radial', (event) => callback(event.payload))
  },
  onRemoteSlot: (callback: (slot: { key: string; value: number }) => void): void => {
    void listen<{ key: string; value: number }>('remote-slot', (event) => callback(event.payload))
  },
  onRemoteUpdate: (callback: (remote: Remote) => void): void => {
    void listen<Remote>('remote-update', (event) => callback(event.payload))
  },
  onRemotesList: (callback: (remotes: Remote[]) => void): void => {
    void listen<Remote[]>('remotes-list', (event) => callback(event.payload))
  },
  onRemoteMessage: (callback: (message: RemoteMessage) => void): void => {
    void listen<RemoteMessage>('remote-message', (event) => callback(event.payload))
  }
}
