import type { WardrobeAvatar, WardrobeFolder, WardrobeLibrary } from '@renderer/lib/tauri-bridge'

export type WardrobeSort = 'name' | 'count' | 'time' | 'recent'

export interface FolderRow {
  folder: WardrobeFolder
  depth: number
  path: string
  inside: Set<string>
}

const byName = (a: { name: string }, b: { name: string }): number => a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true })

export const folderRows = (folders: WardrobeFolder[], parent: string | null = null, depth = 0, path = ''): FolderRow[] =>
  folders
    .filter((folder) => folder.parent === parent)
    .flatMap((folder) => {
      const own = path ? `${path} / ${folder.name}` : folder.name
      const below = folderRows(folders, folder.id, depth + 1, own)

      return [{ folder, depth, path: own, inside: new Set([folder.id, ...below.map((row) => row.folder.id)]) }, ...below]
    })

export const sortAvatars = (avatars: WardrobeAvatar[], sort: WardrobeSort, wears: WardrobeLibrary['wears']): WardrobeAvatar[] => {
  const score = (avatar: WardrobeAvatar): number => {
    const worn = wears[avatar.id]

    if (!worn || sort === 'name') return 0

    return sort === 'count' ? worn.count : sort === 'time' ? worn.timeMs : worn.lastAt
  }

  return [...avatars].sort((a, b) => score(b) - score(a) || byName(a, b))
}

export const wornFor = (ms: number): string => {
  const minutes = Math.floor(ms / 60_000)

  if (minutes < 60) return `${Math.max(1, minutes)} min`

  const hours = Math.floor(minutes / 60)
  const rest = minutes % 60

  return hours < 10 && rest ? `${hours} h ${rest} min` : `${hours} h`
}

export const UNSORTED = 'unsorted'
export const EVERYTHING = 'all'

export type DropTarget = string
export type Dragged =
  | { kind: 'folder'; id: string; parent: string | null; inside: Set<string> }
  | { kind: 'avatars'; ids: string[]; folders: string[][]; adds: boolean }

export const visibleRows = (rows: FolderRow[], expanded: string[]): FolderRow[] => {
  const open = new Set(expanded)
  const shown = new Set<string>()

  return rows.filter(({ folder }) => {
    const visible = !folder.parent || (shown.has(folder.parent) && open.has(folder.parent))

    if (visible) shown.add(folder.id)

    return visible
  })
}

export const canDrop = (dragged: Dragged, target: DropTarget): boolean => {
  if (dragged.kind === 'folder') return target === EVERYTHING && !!dragged.parent
  if (target === EVERYTHING) return false

  return dragged.folders.some((folders) => (target === UNSORTED ? folders.length : !folders.includes(target)))
}

export const keepsFolders = (event: DragEvent, dragged: Dragged | null): boolean => dragged?.kind === 'avatars' && (dragged.adds || event.ctrlKey)

export const allowDrop = (event: DragEvent, dragged: Dragged | null, target: DropTarget): void => {
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = target !== UNSORTED && keepsFolders(event, dragged) ? 'copy' : 'move'
}

export const placeAvatars = (placed: WardrobeLibrary['placed'], ids: string[], folder: string | null, outOf: string[]): WardrobeLibrary['placed'] => {
  const next = { ...placed }

  ids.forEach((id) => {
    const folders = (next[id] ?? []).filter((item) => !outOf.includes(item))

    if (folder && !folders.includes(folder)) folders.push(folder)
    if (folders.length) next[id] = folders
    else delete next[id]
  })

  return next
}

export type Spot = 'before' | 'inside' | 'after'

export interface FolderPlace {
  parent: string | null
  before: string | null
}

export const spotAt = (ratio: number, opened: boolean): Spot => (ratio < 0.3 ? 'before' : ratio > 0.7 && !opened ? 'after' : 'inside')

export const folderPlace = (rows: FolderRow[], dragged: Extract<Dragged, { kind: 'folder' }>, over: WardrobeFolder, spot: Spot): FolderPlace | null => {
  if (dragged.inside.has(over.id)) return null
  if (spot === 'inside') return dragged.parent === over.id ? null : { parent: over.id, before: null }

  const siblings = rows.map((row) => row.folder).filter((folder) => folder.parent === over.parent)
  const after = (id: string): string | null => siblings[siblings.findIndex((folder) => folder.id === id) + 1]?.id ?? null
  const next = spot === 'before' ? over.id : after(over.id)
  const same = dragged.parent === over.parent && (next === dragged.id || next === after(dragged.id))

  return same ? null : { parent: over.parent, before: next }
}

export const startDrag = (event: DragEvent, label: string): void => {
  if (!event.dataTransfer) return

  const badge = document.createElement('div')

  badge.textContent = label
  badge.className = 'fixed -top-96 left-0 max-w-64 truncate rounded-xl bg-primary px-3 py-2 text-sm font-semibold text-inverted'
  document.body.append(badge)
  event.dataTransfer.clearData()
  event.dataTransfer.setData('text/plain', label)
  event.dataTransfer.effectAllowed = 'copyMove'
  event.dataTransfer.setDragImage(badge, -12, -8)
  setTimeout(() => badge.remove())
}
