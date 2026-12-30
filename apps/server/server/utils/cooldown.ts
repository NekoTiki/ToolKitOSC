const waiting = new Set<string>()

export function requireCooldown(key: string, ms: number): void {
  if (waiting.has(key)) throw createError({ statusCode: 429, statusMessage: 'Wait a few seconds, then try again' })

  waiting.add(key)
  setTimeout(() => waiting.delete(key), ms).unref()
}
