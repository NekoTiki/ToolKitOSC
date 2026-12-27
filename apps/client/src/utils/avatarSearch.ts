import type { WardrobeAvatar } from '@renderer/lib/tauri-bridge'

export interface SearchSuggestion {
  label: string
  value: string
  count: number
}

const plain = (text: string): string => text.normalize('NFKC').toLowerCase()
const words = (text: string): string[] => plain(text).split(/\s+/).filter(Boolean)

const PLACEHOLDER = /^loading\.*$/i

export const descriptionOf = (avatar: WardrobeAvatar): string | undefined => {
  const text = avatar.description?.trim()

  return text && !PLACEHOLDER.test(text) && plain(text) !== plain(avatar.name.trim()) ? text : undefined
}

export const searchAvatars = (avatars: WardrobeAvatar[], query: string): WardrobeAvatar[] => {
  const wanted = words(query)

  if (!wanted.length) return avatars

  return avatars.filter((avatar) => {
    const text = plain(`${avatar.name} ${descriptionOf(avatar) ?? ''}`)

    return wanted.every((word) => text.includes(word))
  })
}

const partsOf = (avatar: WardrobeAvatar): string[] =>
  [avatar.name, descriptionOf(avatar) ?? '']
    .flatMap((text) => text.normalize('NFKC').split(/\s+[-–—|~•]+\s+|[()[\]]/))
    .map((part) => part.trim())
    .filter((part) => part.length > 1)

const completes = (part: string, typed: string): boolean => plain(part) !== typed && ` ${plain(part)}`.includes(` ${typed}`)

export const suggestSearches = (avatars: WardrobeAvatar[], query: string, limit = 8): SearchSuggestion[] => {
  const typed = words(query)
  const finished = !typed.length || /\s$/.test(query)
  const found = new Map<string, SearchSuggestion & { starts: boolean }>()

  for (let from = 0; from <= typed.length; from++) {
    if (from === typed.length && !finished) break

    const before = typed.slice(0, from).join(' ')
    const typing = typed.slice(from).join(' ')
    const seen = new Map<string, { label: string; count: number }>()

    for (const avatar of searchAvatars(avatars, before)) {
      const parts = new Map(partsOf(avatar).map((part) => [plain(part), part]))

      parts.forEach((label, key) => {
        const entry = seen.get(key) ?? { label, count: 0 }

        entry.count++
        seen.set(key, entry)
      })
    }

    seen.forEach(({ label, count }, key) => {
      if (count < 2 || found.has(key) || (typing ? !completes(label, typing) : typed.length > 0 && words(key).every((word) => typed.includes(word)))) return

      found.set(key, { label, count, value: before ? `${before} ${label}` : label, starts: key.startsWith(typing) })
    })
  }

  return [...found.values()]
    .sort((a, b) => Number(b.starts) - Number(a.starts) || b.count - a.count || a.label.localeCompare(b.label))
    .slice(0, limit)
    .map(({ label, value }) => ({ label, value, count: searchAvatars(avatars, value).length }))
}
