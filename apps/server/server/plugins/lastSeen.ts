import { ensureMigrated } from '~~/server/db'
import { markSeen } from '~~/server/db/users'
import { hostList } from '~~/server/routes/host'
import { clientList } from '~~/server/routes/ws/[ws]'

const stampConnected = async (): Promise<void> => {
  const viewers = [...clientList.values()].flatMap((room) => [...room.values()])
  const idsOf = (app: boolean): string[] => [
    ...new Set(viewers.filter((viewer) => (viewer.via === 'app') === app).flatMap((viewer) => viewer.user?.discord?.id ?? []))
  ]

  await markSeen([...hostList.keys(), ...idsOf(true)], 'client')
  await markSeen(idsOf(false), 'web')
}

export default defineNitroPlugin(async () => {
  await ensureMigrated()

  setInterval(() => void stampConnected().catch((error) => console.error('[last-seen] save failed:', error)), 60_000)
})
