import { vrchatAccountState } from '~~/server/db/vrchatAccounts'

export default defineEventHandler(async (event) => vrchatAccountState(await shareLinkOwner(event)))
