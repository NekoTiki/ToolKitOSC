// OpenShock - src-tauri/src/openshock/. The token never comes back from Rust.
import { invoke } from '@tauri-apps/api/core'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { listen } from '@tauri-apps/api/event'
import type { OpenShockControlValue } from '@toolkitosc/shared-ui'

// OpenShock - mirrors src-tauri/src/openshock/mod.rs. The token never comes back from Rust.
export interface OpenShockShocker {
  id: string
  name: string
  isPaused: boolean
  permissions: { shock: boolean; vibrate: boolean; sound: boolean; live: boolean }
  limits: { intensity: number | null; duration: number | null }
}

export interface OpenShockKeyRange {
  min: number
  max: number
  mode: string
}

export interface OpenShockKey {
  name: string
  validUntil: string | null
  permissions: string[]
  shockerControl: { paused: boolean; intensity: OpenShockKeyRange; duration: OpenShockKeyRange }
}

// GET /1/shockers/own returns one entry per hub (the device), each grouping the shockers paired
// to it.
export interface OpenShockHub {
  id: string
  name: string
  shockers: OpenShockShocker[]
}

export interface OpenShockState {
  enabled: boolean
  hasToken: boolean
  status: 'unconfigured' | 'checking' | 'valid' | 'invalid' | 'unreachable'
  hubs: OpenShockHub[]
  // Whether Rust is connected to OpenShock's live hub. Only then is `online` known.
  live: boolean
  // Ids of the hubs that are online.
  online: string[]
  key: OpenShockKey | null
  keyWarning: string | null
  // Where the token is saved: the system's password store, or a file when there's none.
  secretStore: 'keyring' | 'file'
}

// One rolled shock or vibration. Rust sends it once `delayMs` (the reel animation) is over.
export interface OpenShockFire {
  shockers: string[]
  mode: 'Shock' | 'Vibrate' | 'Sound'
  intensity: number
  duration: number
  delayMs: number
  // Shown in the OpenShock log after "ToolKitOSC".
  viewerName: string | null
}

export interface OpenShockLogEntry {
  shockerId: string
  shocker: string
  at: string
  mode: 'Stop' | 'Shock' | 'Vibrate' | 'Sound'
  intensity: number
  duration: number
  live: boolean
  by: string
  ours: boolean
  via: string | null
}

export interface OpenShockTotals {
  type: 'Stop' | 'Shock' | 'Vibrate' | 'Sound'
  live: boolean
  count: number
  durationMs: number
  averageIntensity: number
  maxIntensity: number
}

export interface OpenShockStats {
  totals: OpenShockTotals[]
  shockers: { shockerId: string | null; shockerName: string | null; stats: OpenShockTotals[] }[]
}

export const openshockApi = {
  onShockValue: (callback: (value: { controlId: string; value: OpenShockControlValue }) => void): void => {
    void listen<{ controlId: string; value: OpenShockControlValue }>('shock-value', (event) => callback(event.payload))
  },
  openShockState: (): Promise<OpenShockState> => invoke('openshock_state'),
  // Once, from the values the webview used to keep in localStorage.
  openShockMigrate: (token: string | null, enabled: boolean | null): Promise<void> =>
    invoke('openshock_migrate', { token, enabled }),
  // An empty token removes it. Rejects with a message when the password store refuses it.
  openShockSetToken: (token: string): Promise<void> => invoke('openshock_set_token', { token }),
  openShockRecheck: (): Promise<void> => invoke('openshock_recheck'),
  openShockRefresh: (): Promise<void> => invoke('openshock_refresh'),
  openShockHistory: (): Promise<OpenShockLogEntry[]> => invoke('openshock_history'),
  onOpenShockLog: (callback: (entries: OpenShockLogEntry[]) => void): Promise<UnlistenFn> =>
    listen<OpenShockLogEntry[]>('openshock-log', (event) => callback(event.payload)),
  openShockStats: (tz: string, from: string | null): Promise<OpenShockStats> => invoke('openshock_stats', { tz, from }),
  openShockPause: (shockerId: string, paused: boolean): Promise<void> => invoke('openshock_pause', { shockerId, paused }),
  openShockShockers: (): Promise<OpenShockHub[]> => invoke('openshock_shockers'),
  // Rejects when OpenShock isn't available. A failure while sending arrives as onOpenShockError.
  openShockFire: (fire: OpenShockFire): Promise<void> => invoke('openshock_fire', { fire }),
  // Drops pending shocks and stops every shocker. Rejects when OpenShock can't be reached.
  openShockStopAll: (): Promise<void> => invoke('openshock_stop_all'),
  onOpenShockState: (callback: (state: OpenShockState) => void): void => {
    void listen<OpenShockState>('openshock-state', (event) => callback(event.payload))
  },
  onOpenShockError: (callback: (message: string) => void): Promise<() => void> => listen<string>('openshock-error', (event) => callback(event.payload))
}
