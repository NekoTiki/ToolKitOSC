import { startVrchatCode, vrchatAccountState } from '~~/server/db/vrchatAccounts'

export default defineEventHandler(async (event) => {
  const discordId = await shareLinkOwner(event)

  if (!canVerifyVrchat()) throw createError({ statusCode: 503, statusMessage: 'This server can’t verify VRChat accounts' })

  await startVrchatCode(discordId)

  return vrchatAccountState(discordId)
})
