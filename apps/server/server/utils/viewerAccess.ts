import type { ViewerAccess, ViewerAccessMessage, ViewerAccessUpdate, VrchatIdentity } from '@toolkitosc/shared-ui/types'
import { VIEWER_ACCESS } from '@toolkitosc/shared-ui/types'

export function parseViewerAccess(message: unknown): ViewerAccessUpdate {
  const { sameInstance, viewers } = (message ?? {}) as Partial<ViewerAccessUpdate>

  if (sameInstance !== true) return { sameInstance: false, viewers: {} }

  const known = Object.entries(viewers ?? {}).filter(([, access]) => VIEWER_ACCESS.includes(access as ViewerAccess))

  return { sameInstance: true, viewers: Object.fromEntries(known) }
}

export function accessMessageFor(
  update: ViewerAccessUpdate | undefined,
  sessionId: string,
  vrchat: VrchatIdentity | null | undefined
): ViewerAccessMessage | null {
  if (!update?.sameInstance) return null

  return { access: update.viewers[sessionId] ?? 'checking', ...(vrchat && { vrchatName: vrchat.name }) }
}
