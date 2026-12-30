import type { Command } from '@renderer/lib/tauri-bridge'
import { formatCommandValue, formatDuration } from '@toolkitosc/shared-ui'

const percent = (level: number): string => `${Math.round(level * 100)}%`

export const formatActivityValue = ({ type, value, peak, createdAt, endedAt }: Pick<Command, 'type' | 'value' | 'peak' | 'createdAt' | 'endedAt'>): string => {
  if (type !== 'intiface-toy' || typeof value !== 'number') return formatCommandValue(value)

  const wentHigher = peak !== undefined && percent(peak) !== percent(value)
  const parts = [wentHigher ? `up to ${percent(peak)}` : percent(value)]

  if (endedAt && endedAt - createdAt >= 1000) parts.push(formatDuration(endedAt - createdAt, 0))
  if (wentHigher) parts.push(`ended at ${percent(value)}`)

  return parts.join(' · ')
}
