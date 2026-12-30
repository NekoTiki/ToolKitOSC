import type { ControlTypes } from '#shared/types/protocol'

const DRAGGED = new Set<ControlTypes>(['slider', 'intiface-toy'])
const DRAG_GAP_MS = 3000

const drags = new Map<string, ReturnType<typeof setTimeout>>()

export function startsAction(roomId: string, viewerId: string, controlId: string, type: ControlTypes): boolean {
  if (!DRAGGED.has(type)) return true

  const key = `${roomId}:${viewerId}:${controlId}`
  const drag = drags.get(key)

  clearTimeout(drag)
  drags.set(
    key,
    setTimeout(() => drags.delete(key), DRAG_GAP_MS)
  )

  return !drag
}
