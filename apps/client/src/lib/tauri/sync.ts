import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { SyncState } from '@toolkitosc/shared-ui'

export type SyncPhase = 'off' | 'connecting' | 'waiting' | 'in' | 'lost'

export interface SyncMyToy {
  key: string
  id: string | null
  name: string
  shared: boolean
}

export interface SyncRequest {
  id: string
  name: string
  avatar: string | null
  wants: string
  yes: string
  no: string
}

export interface SyncView {
  phase: SyncPhase
  link: string | null
  ended: string | null
  endsAt: number | null
  state: SyncState | null
  shareAll: boolean
  toys: SyncMyToy[]
  requests: SyncRequest[]
}

export const syncApi = {
  syncView: (): Promise<SyncView> => invoke('sync_view'),
  syncCreate: (minutes: number | null): Promise<void> => invoke('sync_create', { minutes }),
  syncJoin: (link: string): Promise<void> => invoke('sync_join', { link }),
  syncLeave: (): Promise<void> => invoke('sync_leave'),
  syncExtend: (minutes: number | null): Promise<void> => invoke('sync_extend', { minutes }),
  syncRemove: (id: string): Promise<void> => invoke('sync_remove', { id }),
  syncAnswer: (id: string, yes: boolean): Promise<void> => invoke('sync_answer', { id, yes }),
  syncShareAll: (on: boolean): Promise<void> => invoke('sync_share_all', { on }),
  syncShare: (toy: string, on: boolean): Promise<void> => invoke('sync_share', { toy, on }),
  onToySync: (callback: (view: SyncView) => void): void => {
    void listen<SyncView>('toy-sync', (event) => callback(event.payload))
  }
}
