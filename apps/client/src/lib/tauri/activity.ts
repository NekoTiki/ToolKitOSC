import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { CommandValue } from '@toolkitosc/shared-ui'

export interface Command {
  id: number
  peerId: string
  discordId?: string
  ip: string
  groupId: string
  controlId: string
  controlName: string
  type: string
  value?: CommandValue
  samples?: number[]
  endedAt?: number
  createdAt: number
  peak?: number
}

export interface CommandOwner {
  discordId: string | null
  peerIds: string[]
  legacyIp: string | null
}

export interface ActivityFilter {
  from?: number
  controlId?: string
  type?: string
  viewers?: CommandOwner[]
  limit?: number
}

export const activityApi = {
  activityList: (filter: ActivityFilter): Promise<Command[]> => invoke('activity_list', { filter }),
  activityCount: (filter: Omit<ActivityFilter, 'limit'> = {}): Promise<number> => invoke('activity_count', { filter }),
  activityGet: (id: number): Promise<Command | null> => invoke('activity_get', { id }),
  activityLastUsed: (controlIds: string[]): Promise<Command[]> => invoke('activity_last_used', { controlIds }),
  activityDeleteViewer: (viewer: CommandOwner): Promise<number> => invoke('activity_delete_viewer', { viewer }),
  activityClear: (): Promise<void> => invoke('activity_clear'),
  activityPurge: (before: number): Promise<void> => invoke('activity_purge', { before }),
  activityImport: (commands: Command[]): Promise<void> => invoke('activity_import', { commands }),
  onActivityChanged: (callback: () => void): Promise<() => void> => listen('activity-changed', () => callback())
}
