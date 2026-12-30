import type { OpenShockTotals } from '@renderer/lib/tauri-bridge'

export type Mode = Exclude<OpenShockTotals['type'], 'Stop'>
export interface ModeTotal {
  mode: Mode
  count: number
  seconds: number
  average: number
  strongest: number
}
export type Period = 'today' | 'week' | 'month' | 'all'

const MODES: Mode[] = ['Shock', 'Vibrate', 'Sound']

export const byMode = (totals: OpenShockTotals[]): ModeTotal[] =>
  MODES.map((mode) => {
    const rows = totals.filter((row) => row.type === mode)
    const ms = rows.reduce((sum, row) => sum + row.durationMs, 0)

    return {
      mode,
      count: rows.reduce((sum, row) => sum + row.count, 0),
      seconds: ms / 1000,
      average: ms ? rows.reduce((sum, row) => sum + row.averageIntensity * row.durationMs, 0) / ms : 0,
      strongest: Math.max(0, ...rows.map((row) => row.maxIntensity))
    }
  }).filter((total) => total.count > 0)

export const countOf = (totals: OpenShockTotals[]): number => byMode(totals).reduce((sum, total) => sum + total.count, 0)

const DAYS_BACK: Record<Exclude<Period, 'all'>, number> = { today: 0, week: 6, month: 29 }

export const firstDay = (period: Period, now = new Date()): string | null => {
  if (period === 'all') return null

  const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - DAYS_BACK[period])
  const pad = (value: number): string => String(value).padStart(2, '0')

  return `${day.getFullYear()}-${pad(day.getMonth() + 1)}-${pad(day.getDate())}`
}
