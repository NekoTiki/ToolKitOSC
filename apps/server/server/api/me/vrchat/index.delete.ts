import { unlinkVrchatAccount, vrchatAccountState } from '~~/server/db/vrchatAccounts'
import { refreshVrchatAccount } from '~~/server/routes/ws/[ws]'

export default defineEventHandler(async (event) => {
  const discordId = await shareLinkOwner(event)

  await unlinkVrchatAccount(discordId)
  await refreshVrchatAccount(discordId)

  return vrchatAccountState(discordId)
})
