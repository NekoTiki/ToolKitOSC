import type { VrchatAccountState, VrchatIdentity } from '@toolkitosc/shared-ui/types'
import { and, eq, ne } from 'drizzle-orm'

import { getDb } from './index'
import { vrchatAccounts } from './schema'

const CODE_LIFETIME_MS = 30 * 60_000

export async function vrchatAccountOf(discordId: string) {
  const [account] = await getDb().select().from(vrchatAccounts).where(eq(vrchatAccounts.discordId, discordId)).limit(1)

  return account
}

export async function verifiedVrchatOf(discordId: string): Promise<VrchatIdentity | null> {
  const account = await vrchatAccountOf(discordId)

  return account?.verifiedAt ? { id: account.vrchatId, name: account.displayName } : null
}

export async function vrchatAccountState(discordId: string): Promise<VrchatAccountState> {
  const account = await vrchatAccountOf(discordId)
  const pending = !!account?.code && !!account.codeExpiresAt && account.codeExpiresAt > new Date()

  return {
    canVerify: canVerifyVrchat(),
    account: account
      ? {
          vrchatId: account.vrchatId,
          displayName: account.displayName,
          verified: !!account.verifiedAt,
          code: pending ? account.code : null,
          codeExpiresAt: pending ? account.codeExpiresAt!.getTime() : null
        }
      : null
  }
}

export async function linkVrchatAccount(discordId: string, vrchatId: string, displayName: string): Promise<void> {
  const db = getDb()

  if ((await vrchatAccountOf(discordId))?.vrchatId === vrchatId) {
    await db
      .update(vrchatAccounts)
      .set({ displayName })
      .where(and(eq(vrchatAccounts.discordId, discordId), eq(vrchatAccounts.vrchatId, vrchatId)))
    return
  }

  const record = { vrchatId, displayName, linkedAt: new Date(), verifiedAt: null, code: null, codeExpiresAt: null }

  await db.insert(vrchatAccounts).values({ discordId, ...record }).onConflictDoUpdate({ target: vrchatAccounts.discordId, set: record })
}

export async function unlinkVrchatAccount(discordId: string): Promise<void> {
  await getDb().delete(vrchatAccounts).where(eq(vrchatAccounts.discordId, discordId))
}

export async function startVrchatCode(discordId: string): Promise<void> {
  await getDb()
    .update(vrchatAccounts)
    .set({ code: newVerifyCode(), codeExpiresAt: new Date(Date.now() + CODE_LIFETIME_MS) })
    .where(eq(vrchatAccounts.discordId, discordId))
}

export async function markVrchatVerified(discordId: string, vrchatId: string, code: string, displayName: string): Promise<string[]> {
  const db = getDb()

  const [previous] = await db.batch([
    db
      .update(vrchatAccounts)
      .set({ verifiedAt: null })
      .where(and(eq(vrchatAccounts.vrchatId, vrchatId), ne(vrchatAccounts.discordId, discordId)))
      .returning({ discordId: vrchatAccounts.discordId }),
    db
      .update(vrchatAccounts)
      .set({ verifiedAt: new Date(), displayName, code: null, codeExpiresAt: null })
      .where(and(eq(vrchatAccounts.discordId, discordId), eq(vrchatAccounts.vrchatId, vrchatId), eq(vrchatAccounts.code, code)))
  ])

  return previous.map((owner) => owner.discordId)
}
