import { markVrchatVerified, vrchatAccountOf, vrchatAccountState } from '~~/server/db/vrchatAccounts'
import { refreshVrchatAccount } from '~~/server/routes/ws/[ws]'

export default defineEventHandler(async (event) => {
  const discordId = await shareLinkOwner(event)
  const account = await vrchatAccountOf(discordId)

  if (!account?.code || !account.codeExpiresAt || account.codeExpiresAt <= new Date()) {
    throw createError({ statusCode: 409, statusMessage: 'This code expired. Get a new one.' })
  }

  requireCooldown(`vrchat-verify:${discordId}`, 10_000)

  const profile = await readVrchatProfile(account.vrchatId)

  if (!profile) throw createError({ statusCode: 404, statusMessage: 'This VRChat account no longer exists' })

  if (!hasVerifyCode(profile.bio, account.code) && !hasVerifyCode(await readVrchatStatus(account.vrchatId), account.code)) {
    throw createError({ statusCode: 422, statusMessage: 'The code isn’t in your status or bio yet. Save it in VRChat, then try again.' })
  }

  const previousOwners = await markVrchatVerified(discordId, account.vrchatId, account.code, profile.displayName)

  await Promise.all([discordId, ...previousOwners].map(refreshVrchatAccount))

  return vrchatAccountState(discordId)
})
