import type { RemoteStatus } from '@renderer/lib/tauri-bridge'

export interface RemoteStatusInfo {
  label: string
  tone: 'success' | 'warning' | 'error' | 'neutral'
  icon: string
  title: string
  description: string
  retry: boolean
}

export const REMOTE_STATUS: Record<RemoteStatus, RemoteStatusInfo> = {
  off: { label: 'Off', tone: 'neutral', icon: 'i-lucide-power-off', title: 'Remotes is off', description: 'Turn the Remotes add-on on to connect.', retry: false },
  'signed-out': { label: 'Sign in first', tone: 'warning', icon: 'i-lucide-log-in', title: 'Sign in first', description: 'Sign in with Discord on this server under Settings > Account & server, so they know who you are.', retry: true },
  connecting: { label: 'Connecting', tone: 'neutral', icon: 'i-lucide-loader-circle', title: 'Connecting…', description: 'Reaching their share link.', retry: false },
  waiting: { label: 'Waiting', tone: 'warning', icon: 'i-lucide-hourglass', title: 'Waiting for them to let you in', description: 'They asked to approve people who control them from an app. You only wait once: they remember you after.', retry: false },
  online: { label: 'Connected', tone: 'success', icon: 'i-lucide-circle-check', title: 'Connected', description: '', retry: false },
  lost: { label: 'Reconnecting', tone: 'warning', icon: 'i-lucide-wifi-off', title: 'Connection lost', description: 'Trying again every few seconds.', retry: true },
  refused: { label: 'Remote control off', tone: 'error', icon: 'i-lucide-ban', title: 'They turned remote control off', description: "Their Remote access is off, so apps can't connect. Checking again every 30 seconds. Their share link still works in a browser.", retry: true },
  declined: { label: 'Said no', tone: 'error', icon: 'i-lucide-hand', title: 'They said no', description: 'They declined your request. You can ask again later.', retry: true },
  rejected: { label: 'Sign-in refused', tone: 'error', icon: 'i-lucide-shield-x', title: 'The server refused your sign-in', description: 'Sign in again under Settings > Account & server.', retry: true },
  full: { label: 'Room full', tone: 'error', icon: 'i-lucide-users', title: 'Their room is full', description: 'Too many people are connected right now. Checking again every 30 seconds.', retry: true },
  outdated: { label: 'Server needs an update', tone: 'error', icon: 'i-lucide-server-cog', title: 'This server needs an update', description: "Their server doesn't know about remote control from the app yet. Whoever runs it needs to update it.", retry: true }
}
