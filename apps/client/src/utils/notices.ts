export interface Notice {
  key: string
  at: number
  title: string
  description?: string
  icon: string
  color: 'info' | 'success' | 'warning' | 'error'
  to?: string
  count?: number
  request?: { discordId: string; avatar: string; app: boolean }
}

const MAX_NOTICES = 50

export const withNotice = (list: Notice[], notice: Omit<Notice, 'key'> & { key?: string }): Notice[] => {
  if (notice.key && list.some((old) => old.key === notice.key)) return list

  const key = notice.key ?? `${notice.title}\n${notice.description ?? ''}`
  const same = notice.request ? undefined : list.find((old) => old.key === key)
  const added: Notice = { ...notice, key: notice.request ? `${key}\n${notice.at}` : key, ...(same && { count: (same.count ?? 1) + 1 }) }

  return [added, ...list.filter((old) => old !== same)].slice(0, MAX_NOTICES)
}
