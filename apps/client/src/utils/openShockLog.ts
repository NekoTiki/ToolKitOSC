import type { OpenShockLogEntry } from '@renderer/lib/tauri-bridge'

export const LOG_LIMIT = 50

export const logKey = (entry: OpenShockLogEntry): string => `${entry.shockerId}/${entry.mode}/${Date.parse(entry.at)}`

export const mergeLogs = (added: OpenShockLogEntry[], known: OpenShockLogEntry[]): OpenShockLogEntry[] => {
  const entries = new Map([...added, ...known].map((entry) => [logKey(entry), entry]))

  return [...entries.values()].sort((a, b) => Date.parse(b.at) - Date.parse(a.at)).slice(0, LOG_LIMIT)
}
