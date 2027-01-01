import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { SyncPerson, SyncState } from '@toolkitosc/shared-ui'

export type SyncPhase = 'off' | 'connecting' | 'waiting' | 'in' | 'lost'

export type SyncWay = 'both' | 'out' | 'in'

export interface SyncRefusal {
  reason: 'link' | 'wait' | 'limit'
  name: string | null
}

export interface SyncMyToy {
  key: string
  id: string | null
  name: string
  shared: boolean
  max: number
}

export interface SyncRequest {
  id: string
  name: string
  avatar: string | null
  wants: string
  yes: string
  no: string
  toy: string | null
}

export interface SyncView {
  phase: SyncPhase
  link: string | null
  ended: string | null
  endsAt: number | null
  state: SyncState | null
  halted: boolean
  trust: boolean
  shareAll: boolean
  toys: SyncMyToy[]
  people: SyncPerson[]
  canInvite: boolean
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
  syncTrust: (on: boolean): Promise<void> => invoke('sync_trust', { on }),
  syncMax: (toy: string, level: number): Promise<void> => invoke('sync_max', { toy, level }),
  syncLink: (mine: string, member: string, toy: string, way: SyncWay): Promise<void> => invoke('sync_link', { mine, member, toy, way }),
  syncUnlink: (id: string): Promise<void> => invoke('sync_unlink', { id }),
  syncInvite: (id: string, minutes: number | null): Promise<void> => invoke('sync_invite', { id, minutes }),
  syncForget: (id: string): Promise<void> => invoke('sync_forget', { id }),
  syncResume: (): Promise<void> => invoke('sync_resume'),
  syncShareAll: (on: boolean): Promise<void> => invoke('sync_share_all', { on }),
  syncShare: (toy: string, on: boolean): Promise<void> => invoke('sync_share', { toy, on }),
  onToySync: (callback: (view: SyncView) => void): void => {
    void listen<SyncView>('toy-sync', (event) => callback(event.payload))
  },
  onToySyncRefused: (callback: (refusal: SyncRefusal) => void): void => {
    void listen<SyncRefusal>('toy-sync-refused', (event) => callback(event.payload))
  }
}
