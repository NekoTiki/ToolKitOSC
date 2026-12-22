import jwt from 'jsonwebtoken'

import type { User } from '#auth-utils'
import { accountProblem } from '~~/server/db/accounts'

export type DesktopTokenCheck = { user: User } | { problem: string }

export async function checkDesktopToken(token: string): Promise<DesktopTokenCheck> {
  let payload: jwt.JwtPayload & { sub: string; user: User; tv?: number }

  try {
    payload = jwt.verify(token, useRuntimeConfig().session.password) as typeof payload
  } catch {
    return { problem: 'Invalid authentication token' }
  }

  const discordId = payload.user.discord?.id
  const problem = discordId ? await accountProblem(discordId, payload.tv ?? 0) : null

  return problem ? { problem } : { user: payload.user }
}
