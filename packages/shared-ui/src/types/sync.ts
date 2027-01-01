export interface SyncToy {
  id: string
  name: string
  motors: string[]
  online: boolean
}

export interface SyncEnd {
  member: string
  toy: string
}

export interface SyncLink {
  id: string
  from: SyncEnd
  to: SyncEnd
  both: boolean
  by: string
  on: boolean
}

export interface SyncPerson {
  id: string
  name: string
  avatar: string | null
}

export interface SyncMember extends SyncPerson {
  online: boolean
  paused: boolean
  toys: SyncToy[]
}

export interface SyncState {
  you: string
  code: string
  creator: string
  leftMs: number | null
  maxMembers: number
  members: SyncMember[]
  waiting: SyncPerson[]
  links: SyncLink[]
}

export interface SyncToyLevel {
  motors: number[]
  viewer: boolean
}

export type SyncLevels = Record<string, SyncToyLevel>

export type SyncEndReason = 'time' | 'removed' | 'declined' | 'not-found' | 'full' | 'elsewhere' | 'left' | 'signed-out'

export type SyncClientMessage =
  | { type: 'sync-auth'; message: { token: string; create?: { minutes: number | null }; join?: string } }
  | { type: 'let-in'; message: { id: string; yes: boolean } }
  | { type: 'remove'; message: { id: string } }
  | { type: 'extend'; message: { minutes: number | null } }
  | { type: 'leave'; message: null }
  | { type: 'toys'; message: SyncToy[] }
  | { type: 'paused'; message: boolean }
  | { type: 'link'; message: { from: SyncEnd; to: SyncEnd; both: boolean } }
  | { type: 'link-answer'; message: { id: string; yes: boolean } }
  | { type: 'unlink'; message: { id: string } }
  | { type: 'invite'; message: { id: string } }
  | { type: 'levels'; message: SyncLevels }

export type SyncServerMessage =
  | { type: 'auth-error'; message: string }
  | { type: 'sync-waiting'; message: null }
  | { type: 'sync-state'; message: SyncState }
  | { type: 'sync-ended'; message: SyncEndReason }
  | { type: 'sync-refused'; message: { reason: 'link' | 'wait' | 'limit'; name: string | null } }
  | { type: 'sync-levels'; message: { from: string; toys: SyncLevels } }

export interface SyncInvite {
  code: string
  from: SyncPerson
}
