export interface StackedRow {
  label: string
  value: number
  color: string
  title: string
}

const SERIES = ['#338ced', '#e76624', '#00a888', '#d28e05', '#e24d8b', '#0aac23', '#9887ef', '#eb6263']
const OTHER = '#7d8b8e'

export const formatCount = (value: number): string => value.toLocaleString('en-US')

export function stackedRows(rows: { label: string; value: number }[]): StackedRow[] {
  const shown = rows.length > SERIES.length ? rows.slice(0, SERIES.length - 1) : rows
  const rest = rows.slice(shown.length)
  const stacked = shown.map(({ label, value }, i) => ({ label, value, color: SERIES[i]!, title: `${label}: ${formatCount(value)}` }))

  if (!rest.length) return stacked

  return [
    ...stacked,
    {
      label: `Other (${rest.length})`,
      value: rest.reduce((sum, row) => sum + row.value, 0),
      color: OTHER,
      title: rest.map((row) => `${row.label}: ${formatCount(row.value)}`).join('\n')
    }
  ]
}
