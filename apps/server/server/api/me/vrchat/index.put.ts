import { z } from 'zod'

import { linkVrchatAccount, vrchatAccountState } from '~~/server/db/vrchatAccounts'
import { refreshVrchatAccount } from '~~/server/routes/ws/[ws]'

const bodySchema = z.object({ profile: z.string().max(200) })

export default defineEventHandler(async (event) => {
  const discordId = await shareLinkOwner(event)
  const { profile } = await readValidatedBody(event, bodySchema.parse)
  const vrchatId = parseVrchatId(profile)

  if (!vrchatId) throw createError({ statusCode: 400, statusMessage: 'Paste your VRChat profile link or your usr_ ID' })

  requireCooldown(`vrchat-link:${discordId}`, 3000)

  const displayName = await findVrchatName(vrchatId)

  if (!displayName) throw createError({ statusCode: 404, statusMessage: 'No VRChat account was found with this ID' })

  await linkVrchatAccount(discordId, vrchatId, displayName)
  await refreshVrchatAccount(discordId)

  return vrchatAccountState(discordId)
})
