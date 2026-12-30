import { unlinkVrchatAccount, vrchatAccountState } from '~~/server/db/vrchatAccounts'

export default defineEventHandler(async (event) => {
  const discordId = await shareLinkOwner(event)

  await unlinkVrchatAccount(discordId)

  return vrchatAccountState(discordId)
})
