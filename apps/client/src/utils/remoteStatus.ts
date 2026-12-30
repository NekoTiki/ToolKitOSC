import type { Remote, RemoteStatus } from '@renderer/lib/tauri-bridge'

export interface RemoteStatusInfo {
  label: string
  tone: 'success' | 'warning' | 'error' | 'neutral'
  icon: string
  title: string
  description: string
  retry: boolean
}

export interface RemoteAway {
  label: string
  tile: string
  title: string
  description: string
  verify?: boolean
}

export const remoteAway = (remote: Remote): RemoteAway | null => {
  if (remote.status !== 'online' || !remote.hostOnline || !remote.access) return null

  switch (remote.access.access) {
    case 'ok':
      return null
    case 'sign-in':
    case 'unverified':
      return {
        label: 'Verify your VRChat account',
        tile: 'Not verified',
        title: 'Verify your VRChat account',
        description: 'They only share their controls with people in their VRChat instance. Link and verify your VRChat account so they know it’s you. You only do this once.',
        verify: true
      }
    case 'elsewhere':
      return {
        label: 'Not in their instance',
        tile: 'Other instance',
        title: 'You’re not in the same instance',
        description: `Join them in VRChat to use their controls. You’re verified as ${remote.access.vrchatName}, and this opens up by itself.`
      }
    case 'host-away':
      return { label: 'They’re not in a world', tile: 'Not in a world', title: 'They’re not in a VRChat world', description: 'You can use their controls once you’re both in the same instance.' }
    case 'host-unverified':
      return { label: 'They’re not verified yet', tile: 'Not available yet', title: 'They need to verify their VRChat account', description: 'They only share their controls with people in their VRChat instance, but their own account isn’t verified yet.' }
    default:
      return { label: 'Checking your instance', tile: 'Checking', title: 'Checking your instance', description: 'They only share their controls with people in their VRChat instance.' }
  }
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
