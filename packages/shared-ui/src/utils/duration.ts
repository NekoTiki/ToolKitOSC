export const formatDuration = (ms: number, decimals?: number): string => {
  const shown = (ms / 1000).toFixed(decimals ?? 2)

  if (Number(shown) < 60) return `${decimals === undefined ? Number(shown) : shown}s`

  const total = Math.round(ms / 1000)
  const [hours, minutes, seconds] = [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60]

  return (hours ? [`${hours}h`, minutes && `${minutes}m`] : [`${minutes}m`, seconds && `${seconds}s`]).filter(Boolean).join(' ')
}

export const formatCountdown = (ms: number): string => formatDuration(Math.ceil(Math.max(0, ms) / 1000) * 1000)
