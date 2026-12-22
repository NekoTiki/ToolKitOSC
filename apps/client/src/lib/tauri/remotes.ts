import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { ControlCommand, ControlGroup, OSCArg, ServerToViewerMessage, ThemeUpdateMessage } from '@toolkitosc/shared-ui'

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

export interface RemoteMessage {
  id: string
  message: ServerToViewerMessage
}

export const remotesApi = {
  remotesList: (): Promise<Remote[]> => invoke('remotes_list'),
  remotesAdd: (link: string): Promise<Remote> => invoke('remotes_add', { link }),
  remotesRemove: (id: string): Promise<void> => invoke('remotes_remove', { id }),
  remotesReconnect: (id: string): Promise<void> => invoke('remotes_reconnect', { id }),
  remotesCommand: (id: string, command: ControlCommand): Promise<void> => invoke('remotes_command', { id, command }),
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
