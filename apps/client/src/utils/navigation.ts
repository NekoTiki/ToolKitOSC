export interface NavPage {
  key: string
  label: string
  aloneLabel?: string
  icon: string
  to: string
  badge?: number
  busy?: boolean
  alert?: 'success' | 'error' | null
  addon?: boolean
}

export interface NavSection {
  key: string
  label: string
  icon: string
  pages: NavPage[]
}

const keysOf = (section: NavSection): string[] => [section.key, ...section.pages.map((page) => page.key)]

export const sortSections = (sections: NavSection[], order: string[]): NavSection[] => {
  const rank = (section: NavSection): number => {
    const index = order.findIndex((key) => keysOf(section).includes(key))
    return index < 0 ? order.length : index
  }

  return [...sections].sort((a, b) => rank(a) - rank(b))
}

export const savedOrder = (shown: NavSection[], previous: string[]): string[] => {
  const known = new Set(shown.flatMap(keysOf))
  const next = shown.map((section) => section.key)
  previous.forEach((key, index) => {
    if (!known.has(key)) next.splice(index, 0, key)
  })

  return next
}

export const isOnPage = (page: NavPage, path: string): boolean => path === page.to || path.startsWith(`${page.to}/`)

export const pageToOpen = (section: NavSection, path: string, lastKey?: string): NavPage | undefined =>
  section.pages.find((page) => isOnPage(page, path)) ?? section.pages.find((page) => page.key === lastKey) ?? section.pages[0]
