import type { Client } from '@renderer/db/clients.db'
import type { Command, CommandOwner } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'

// The one rule for "whose command is this", used by the Viewers and Activity pages and the
// Controls page's last-user badges. A Discord account owns its commands plus the ones it sent as a
// guest before logging in; a guest owns their session's; a viewer recorded before sessions were
// tracked owns the guest commands from their IP.
const isLegacy = (client: Client): boolean => client.key.startsWith('legacy-ip:')

export const commandOwner = (client: Client): CommandOwner => ({
  discordId: client.discordId,
  peerIds: client.peerIds,
  legacyIp: isLegacy(client) ? client.ip : null
})

export const countViewerCommands = (client: Client): Promise<number> => api.activityCount({ viewers: [commandOwner(client)] })

// An AI assistant's commands are logged under `assistant:<name>` (see
// src-tauri/src/server/viewer_commands.rs): its name, or null for a viewer's.
export const assistantName = (peerId: string): string | null => (peerId.startsWith('assistant:') ? peerId.slice('assistant:'.length) : null)

// Finds the viewer a logged command belongs to, without scanning every viewer per row.
export const viewerLookup = (clients: Client[]): ((command: Command) => Client | undefined) => {
  const byDiscordId = new Map<string, Client>()
  const byPeerId = new Map<string, Client>()
  const byLegacyIp = new Map<string, Client>()

  clients.forEach((client) => {
    if (client.discordId) byDiscordId.set(client.discordId, client)
    if (isLegacy(client)) byLegacyIp.set(client.ip, client)
    client.peerIds.forEach((peerId) => byPeerId.set(peerId, client))
  })

  return (command) =>
    command.discordId ? byDiscordId.get(command.discordId) : (byPeerId.get(command.peerId) ?? byLegacyIp.get(command.ip))
}
