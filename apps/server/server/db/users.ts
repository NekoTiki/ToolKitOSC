import { and, count, eq, gte, inArray, isNotNull, like, or } from 'drizzle-orm'

import { getDb } from './index'
import { users } from './schema'

interface UpsertUserInput {
  discordId: string
  username?: string | null
  displayName?: string | null
  avatarUrl?: string | null
}

export type SeenVia = 'client' | 'web'

async function upsertUser(input: UpsertUserInput, via: SeenVia): Promise<void> {
  const db = getDb()
  const now = new Date()
  const record = {
    username: input.username ?? null,
    displayName: input.displayName ?? null,
    avatarUrl: input.avatarUrl ?? null,
    lastSeenAt: now,
    ...(via === 'client' ? { clientSeenAt: now } : { webSeenAt: now })
  }

  await db
    .insert(users)
    .values({ discordId: input.discordId, ...record })
    .onConflictDoUpdate({ target: users.discordId, set: record })
}

// Adapts the two shapes the JWT's `user` field actually takes across call sites (routes/host.ts's
// `User` from #auth-utils, verifyDesktopToken's `DesktopUser`) - both carry the same
// `discord: {id, avatar, name}` + top-level `username` fields, just as differently-named types.
export async function upsertUserFromAuth(user: {
  discord?: { id: string; avatar: string; name: string }
  username?: string
}, via: SeenVia): Promise<void> {
  if (!user.discord?.id) return

  await upsertUser({
    discordId: user.discord.id,
    username: user.username,
    displayName: user.discord.name,
    avatarUrl: user.discord.avatar
  }, via)
}

export async function markSeen(discordIds: string[], via: SeenVia): Promise<void> {
  if (!discordIds.length) return

  const now = new Date()

  await getDb()
    .update(users)
    .set({ lastSeenAt: now, ...(via === 'client' ? { clientSeenAt: now } : { webSeenAt: now }) })
    .where(inArray(users.discordId, discordIds))
}

export async function recordAppVersion(discordId: string, appVersion: string, os: string | null): Promise<void> {
  await getDb().update(users).set({ appVersion: appVersion.slice(0, 32), os: os?.slice(0, 16) ?? null }).where(eq(users.discordId, discordId))
}

// How many accounts seen in the last `days` run each app version and OS.
export async function appVersionCounts(days: number) {
  const db = getDb()
  const recent = and(gte(users.clientSeenAt,new Date(Date.now() - days * 86_400_000)), isNotNull(users.appVersion))
  const [versions, systems] = await Promise.all([
    db.select({ label: users.appVersion, value: count() }).from(users).where(recent).groupBy(users.appVersion).orderBy(users.appVersion),
    db.select({ label: users.os, value: count() }).from(users).where(recent).groupBy(users.os)
  ])

  return { versions, systems }
}

// Used when granting AI access to a Discord id that hasn't connected yet (pre-granting) - inserts
// a bare row with no name/avatar so ai_access's FK has something to point at; upsertUserFromAuth
// fills the real name/avatar in once that user actually connects.
export async function ensureUserExists(discordId: string): Promise<void> {
  await getDb().insert(users).values({ discordId, lastSeenAt: new Date() }).onConflictDoNothing()
}

export async function searchUsers(query: string, limit = 20) {
  const db = getDb()
  const like_ = `%${query}%`

  return db
    .select()
    .from(users)
    .where(or(like(users.discordId, like_), like(users.username, like_), like(users.displayName, like_)))
    .limit(limit)
}
