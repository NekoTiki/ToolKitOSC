import type { IntifaceServer } from '@renderer/lib/tauri-bridge'

export type IntifaceLaunch = 'running' | 'stopped' | 'starting' | 'unknown'

export const intifaceLaunch = (servers: Pick<IntifaceServer, 'local' | 'status' | 'launchAttempts'>[]): IntifaceLaunch => {
  const here = servers.filter((server) => server.local)

  if (servers.some((server) => server.status === 'connected') || here.some((server) => server.status === 'refused' || server.status === 'busy')) return 'running'
  if (here.some((server) => server.status === 'error')) return 'stopped'

  return here.some((server) => server.status === 'launching' && !server.launchAttempts) ? 'starting' : 'unknown'
}
