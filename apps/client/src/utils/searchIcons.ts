import { CONTROL_ICONS } from '@toolkitosc/shared-ui'

export interface IconMatch {
  label: string
  icon: string
}

const matches = (word: string, label: string, icon: string): boolean => {
  const names = label.toLowerCase()

  return `${names} ${icon}`.includes(word) || names.split(/\W+/).some((part) => part.length > 2 && word.startsWith(part))
}

export const searchIcons = (words: string[]): Record<string, IconMatch[]> => {
  const all = CONTROL_ICONS.map(({ label, icon }) => ({ label, icon }))
  if (!words.length) return { all }

  return Object.fromEntries(words.map((word) => [word, all.filter(({ label, icon }) => word.trim() && matches(word.trim().toLowerCase(), label, icon))]))
}
