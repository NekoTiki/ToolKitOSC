// Response shapes of GET /api/admin/stats and /api/admin/control-stats (and the `ai`/`controls`
// halves of a user's /api/admin/users/:id/stats), shared by the Overview and user pages.
export interface StatsResult {
  daily: { day: string; success: number; failure: number }[]
  byProvider: { provider: string | null; providerLabel: string | null; success: number; failure: number; avgDurationMs: number | null }[]
  byProfile: { profile: string | null; count: number }[]
  totalSuccess: number
  totalFailure: number
}

export interface ControlStatsResult {
  inventory: { type: string; count: number }[]
  totalControls: number
  activationByType: { type: string; count: number }[]
  activationDaily: { day: string; count: number }[]
  totalActivations: number
}

// The date ranges every dashboard usage view offers (the API accepts 1-90 days).
export const DAY_RANGES = [7, 14, 30, 90].map((value) => ({ value, label: `${value} days` }))

// The app's add-ons, as its Add-ons page names them. `devices` names what the count counts; none
// for add-ons without devices. An id missing here (an app newer than this server) shows as itself.
export const ADDONS: Record<string, { name: string; icon: string; devices?: string }> = {
  openshock: { name: 'OpenShock', icon: 'i-lucide-zap', devices: 'shockers' },
  intiface: { name: 'Intiface toys', icon: 'i-lucide-vibrate', devices: 'toys' },
  haptics: { name: 'Avatar haptics', icon: 'i-lucide-hand' },
  leash: { name: 'Avatar leash', icon: 'i-lucide-link' },
  bhaptics: { name: 'bHaptics', icon: 'i-lucide-shirt', devices: 'devices' },
  owo: { name: 'OWO', icon: 'i-lucide-activity', devices: 'suits' },
  boards: { name: 'ESP32 boards', icon: 'i-lucide-cpu', devices: 'boards' },
  overlay: { name: 'VR overlay', icon: 'i-lucide-glasses' },
  mcp: { name: 'AI assistants', icon: 'i-lucide-bot' },
  remotes: { name: 'Remotes', icon: 'i-lucide-gamepad-2' },
  wardrobe: { name: 'Avatar change', icon: 'i-lucide-shirt' },
  voicefx: { name: 'Voice effects', icon: 'i-lucide-mic' },
  voicecommands: { name: 'Voice commands', icon: 'i-lucide-speech' },
  microphones: { name: 'Microphones', icon: 'i-lucide-mic-off' }
}

export const SHARE_ACCESS_INFO: Record<string, { name: string; icon: string }> = {
  everyone: { name: 'Everyone', icon: 'i-lucide-lock-open' },
  username: { name: 'Ask for a name', icon: 'i-lucide-user-round-pen' },
  discord: { name: 'Discord only', icon: 'ic:baseline-discord' },
  approved: { name: 'Only people you let in', icon: 'i-lucide-door-open' }
}

export const shareAccessInfo = (access: string | null | undefined): { name: string; icon: string } =>
  (access && SHARE_ACCESS_INFO[access]) || { name: 'Unknown (older app)', icon: 'i-lucide-circle-help' }

export type UserKind = 'client' | 'web' | 'both' | 'none'

export const userKind = (user: { clientSeenAt?: string | null; webSeenAt?: string | null }): UserKind =>
  user.clientSeenAt ? (user.webSeenAt ? 'both' : 'client') : user.webSeenAt ? 'web' : 'none'

export const USER_KINDS: Record<UserKind, { name: string; icons: string[] }> = {
  client: { name: 'Client', icons: ['i-lucide-monitor'] },
  web: { name: 'Website', icons: ['i-lucide-globe'] },
  both: { name: 'Client and website', icons: ['i-lucide-monitor', 'i-lucide-globe'] },
  none: { name: 'Never connected', icons: [] }
}

export const addonInfo = (id: string): { name: string; icon: string; devices?: string } => ADDONS[id] ?? { name: id, icon: 'i-lucide-puzzle' }

// One add-on in a user's /api/admin/users/:id/stats `addons`.
export interface AddonUsage {
  addonId: string
  enabled: boolean
  devices: number | null
}

// GET /api/admin/users/:id/stats, shared by a user's page and its subpages.
export interface UserStatsResponse {
  user: {
    discordId: string
    username: string | null
    displayName: string | null
    avatarUrl: string | null
    lastSeenAt: string
    suspendedUntil: string | null
    suspendReason: string | null
    appVersion: string | null
    os: string | null
    shareAccess: string | null
    clientSeenAt: string | null
    webSeenAt: string | null
  }
  ai: StatsResult
  controls: ControlStatsResult
  shareLinks: { main: string | null; custom: string | null }
  addons: AddonUsage[]
  // When their app connected, while it's connected.
  onlineSince: number | null
}
