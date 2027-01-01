// Typed WS message envelope, replacing the stringly-typed `{type, message}` blobs previously
// hand-parsed independently in useWebsocketHost.ts (client), useWebsocketClient.ts (server app),
// and the Nitro routes server/routes/host.ts + server/routes/ws/[ws].ts. Shapes below are taken
// directly from those call sites, not guessed.
import type { BhapticsPosition, ControlCommand, ControlGroup, ControlTypes, OwoMuscle, ViewerGroupInfo, VoiceFxEffect } from './controls'
import type { OpenShockCommandResult, OpenShockControlValue } from './openShock'
import type { OSCArg } from './osc'
import type { ColorFamilyWithoutNeutral } from './theme'
import type { VrchatIdentity } from './vrchatAccount'

export interface WsEnvelope<Type extends string, Message> {
  type: Type
  message: Message
}

// Bumped only when a wire-format change actually breaks compatibility (a message shape changes or
// a required field is added/removed) — not on every feature release. The desktop client reports
// this at auth-token time so the server (the one long-lived instance, redeployed independently of
// any given client build - see apps/server/deploy.mjs) can tell a stale client apart from a bad
// token, instead of silently misparsing or dropping its messages.
//
// v2: 'controls-update' (host -> server) changed from a bare ControlGroup[] to
// ControlsUpdateMessage (adds `avatarId`) - see that type's own comment.
//
// Additive, no bump: controls may carry an optional `limits` (ControlLimits, from the host's active
// profile). An older server forwards it untouched and an older viewer page ignores it; the host
// enforces it either way, so mixed versions keep working.
//
// Additive, no bump: 'pause-state' (host -> server) and 'host-paused' (server -> viewer). An older
// server drops the first and an older viewer page ignores the second; the host rejects commands
// while paused either way.
//
// Additive, no bump: controls may carry `groupRules` (host -> server) and `viaGroup` (server ->
// viewer), and the host sends 'viewer-groups'. An older server drops 'viewer-groups' and sends
// everyone the rules for everyone; the host checks each viewer's groups either way, so groups just
// don't open anything up until the server is updated.
//
// Additive, no bump: Toy Pattern controls may carry `viewerPatterns`, and viewers may send the
// pattern values 'viewer' (with `samples`) and 'viewer-live' (with `level`). An older server or
// host drops both as unknown patterns, and 'intiface-pattern-value-update' gains optional `by` and
// `endsAt`, which an older viewer page ignores.
//
// Additive, no bump: Toy and Toy Pattern controls may carry `paused` while avatar touch drives their
// toy. An older server forwards it and an older viewer page just doesn't dim the tile.
//
// Additive, no bump: the 'bhaptics' control type and its commands, and 'bhaptics-value-update'
// (host -> server -> viewers). An older server drops both (its sanitizeCommand doesn't know the
// type) and an older viewer page can't draw the tile, so viewers need an updated server for it.
//
// Additive, no bump: the 'owo' control type and its commands, and 'owo-value-update', the same way.
//
// Additive, no bump: the 'voice-fx' control type and its commands, and 'voicefx-value-update', the
// same way.
//
// No bump: the relay no longer checks commands against the controls, only their shape; the
// desktop app always did and now does alone. Its daily stats count command-accepted. A new control
// type then needs no relay change to be let through, only a viewer page that can draw it.
export const PROTOCOL_VERSION = 2

// Oldest client PROTOCOL_VERSION the server still accepts. Raise this only once no compatibility
// shim is needed for versions below it; for now (no shim exists yet) it tracks PROTOCOL_VERSION.
export const MIN_SUPPORTED_PROTOCOL_VERSION = 2

export interface ProtocolMismatchMessage {
  reason: string
  serverVersion: number
  minSupportedVersion: number
}

export interface AuthSuccessMessage {
  message: string
  serverVersion: number
  // Every control type this server's bundled shared-ui build currently knows how to render (see
  // KNOWN_CONTROL_TYPES in controls.ts) - lets the client warn when a control it just created uses
  // a type this server (and so the browser viewer page, which is served from the same build)
  // can't display yet, without needing a full protocol-version bump/disconnect over it: the server
  // itself doesn't care what a control's `type` is, it only stores and relays the JSON.
  supportedControlTypes: ControlTypes[]
  // This account's current AI feature access state (see apps/server's utils/ai/access.ts), so the
  // client has it the instant it connects instead of needing a separate round trip - kept live
  // afterward by 'ai-access-update' pushes on this same connection.
  aiAccess: AiAccessUpdateMessage
}

// Pushed whenever an admin grants/revokes AI access or changes the model-select permission for
// this account from /dashboard (see apps/server's api/admin/users/*) - lets the desktop client
// dynamically show/hide the "AI Generate" button and provider/profile pickers without needing to
// reconnect or re-poll for it.
// A notice from the server's admins ("restarting in 5 minutes"), to every host and, when the admin
// chooses, every share page. null clears it. Sent again on connect until it expires.
export interface ServerNotice {
  id: string
  text: string
  level: 'info' | 'warning'
  // Unix ms, or null until an admin clears it.
  expiresAt: number | null
  onSharePages: boolean
}

export interface AiAccessUpdateMessage {
  hasAccess: boolean
  canSelectModel: boolean
}

// Pushed right after a POST /api/ai/suggest-controls request spends from the account's credit pool
// (see apps/server's rateLimit.ts) - sent over the same host connection rather than left for the
// client to notice by polling GET /api/ai/providers again, so the AI modal's displayed balance
// updates the moment a generation is actually charged for, whether or not it goes on to succeed.
export interface AiCreditsUpdateMessage {
  // One overall pool per account per day, shared across every provider (see rateLimit.ts) - not
  // per-provider.
  remainingCredits: number
  dailyCredits: number
}

// POST /api/ai/suggest-controls now only kicks a generation off and returns { requestId } right
// away - a Cloudflare tunnel in front of the server enforces a ~2.1 minute request timeout,
// comfortably shorter than a Heavy-profile generation can take, so the actual result is delivered
// asynchronously over this same host connection instead, correlated by that requestId. Progress
// messages are purely cosmetic flavor text (see apps/server's suggest-controls.post.ts) so the
// client's "Generating…" state doesn't look frozen for however long the upstream provider takes.
export interface AiGenerateProgressMessage {
  requestId: string
  message: string
}

export interface AiGenerateResultMessage {
  requestId: string
  groups: ControlGroup[]
}

export interface AiGenerateErrorMessage {
  requestId: string
  message: string
}

export type ClientType = 'everyone' | 'username' | 'discord'

export interface ArgUpdateMessage {
  address: string
  args: OSCArg[]
}

export interface ThemeUpdateMessage {
  primary: ColorFamilyWithoutNeutral | null
  secondary: ColorFamilyWithoutNeutral | null
}

export interface OpenShockValueUpdateMessage {
  controlId: string
  value: OpenShockControlValue
}

// Broadcasts the value last sent to an 'intiface-toy' control's actuators, purely so every
// viewer's slider (and the host's own) shows the same position - mirrors OpenShockValueUpdateMessage,
// but the value itself is just the raw slider value (0-1), not a struct to animate.
export interface IntifaceValueUpdateMessage {
  controlId: string
  value: number
}

export interface ToyLevelsUpdateMessage {
  controls: Record<string, number[]>
}

export interface HostToyHold {
  by: string | null
  peerIds: string[]
  leftMs?: number
  barred?: boolean
  sync?: boolean
}

export interface HostToyHoldsMessage {
  controls: Record<string, HostToyHold[]>
  canAsk?: boolean
  asking?: { controlId: string; peerIds: string[] }[]
  refused?: { peerIds: string[]; leftMs: number }[]
}

export interface ToyHoldsMessage {
  controls: Record<string, ToyHoldState>
  canAsk?: boolean
  asked?: string
  refusedMs?: number
}

export interface ToyHoldState {
  by: string | null
  leftMs?: number
  barred?: boolean
  sync?: boolean
}

// Broadcasts the pattern id (or 'off') currently playing for an 'intiface-pattern' control, purely
// so every viewer's chip picker (and the host's own) highlights the same choice - mirrors
// IntifaceValueUpdateMessage, but the value is a pattern id string instead of a raw slider value.
export interface IntifacePatternValueUpdateMessage {
  controlId: string
  value: string
  // Only while a viewer's own pattern plays (value VIEWER_PATTERN_ID): their name and when it stops.
  by?: string
  endsAt?: number
}

// What the host's bHaptics gear plays right now, for every bHaptics tile (see useBhapticsControl.ts).
// Sent only when it changes, at most every 100 ms.
export interface BhapticsValueUpdateMessage {
  // 0-100 per motor, for the positions that play.
  playing: Partial<Record<BhapticsPosition, number[]>>
  // Positions avatar touch drives: viewers' taps there wait.
  touched: BhapticsPosition[]
}

// What the host's OWO Skin plays right now, for every OWO tile (see useOwoControl.ts). Sent only
// when it changes, at most every 100 ms.
export interface VoiceFxValueUpdateMessage {
  // By control id: the Voice effects controls that are on or cooling down (see useVoiceFxControl.ts).
  controls: Record<string, VoiceFxControlState>
}

export interface VoiceFxControlState {
  on: boolean
  // The viewer who turned it on.
  by?: string | null
  effect?: VoiceFxEffect | null
  level?: number | null
  // Host clock, ms since 1970: when a timed one ends, and when it can be used again.
  endsAt?: number | null
  cooldownUntil?: number | null
  viewerCooldownUntil?: number | null
}

// What the host's OWO Skin plays right now, for every OWO tile (see useOwoControl.ts). Sent only
// when it changes, at most every 100 ms.
export interface OwoValueUpdateMessage {
  // 0-100, for the muscles that play.
  playing: Partial<Record<OwoMuscle, number>>
  // Sides avatar touch drives: viewers' taps there wait.
  touched: ('front' | 'back')[]
}

// The value a command was run with, as the host logs it: the command's own value, or for a
// shocker (whose command carries none) what was actually sent to OpenShock.
export type CommandValue = boolean | number | string | OpenShockCommandResult

export interface ClientInvalidMessage {
  peerId: string
  reason: string
  type: ClientType
}

// One shape, sent from either of two chokepoints - the relay itself, when a viewer's raw message
// rate trips its own ingress limit (apps/server's ws/[ws].ts, straight to that same peer, no host
// round trip needed), or the host, when a specific client's *executed* commands trip its own
// per-client limit (apps/client's useWebsocketHost.ts, relayed on to that client the same way
// client-invalid/client-banned already are - see host.ts). `peerId` is only meaningful for the
// second case (routing through sendToClient); the relay's own direct send already knows who to
// reach, but fills it in too so ServerToViewerMessage's handler doesn't need to care which
// chokepoint a given message came from.
export interface RateLimitedMessage {
  peerId: string
  reason: string
}

// Mirrors BanScope in apps/client/src/db/clients.db.ts (duplicated rather than imported, same as
// ClientType above - the desktop app's local db types aren't shared through this package).
export type BanScope = 'ip' | 'discord'

export interface ClientBannedMessage {
  peerId: string
  scope: BanScope
  reason?: string
}

// Controls are authored/stored per-avatar client-side (see apps/client's useControls.ts, keyed by
// `controls_${avatarId}` in localStorage) - a bare ControlGroup[] here would only ever tell the
// server about whichever avatar happens to be loaded right now, with no way to distinguish that
// from "this account's controls overall" (see apps/server's controlStats.ts, which keys its
// inventory snapshot by (discordId, avatarId) precisely so switching avatars doesn't wipe out the
// previous one's counts). `avatarId` is null only in the brief window before OSCQuery has reported
// any avatar at all (see useAvatarDetails.ts) - the server skips recording inventory for that case,
// since there's nothing to key it by yet.
export interface ControlsUpdateMessage {
  avatarId: string | null
  groups: ControlGroup[]
}

// Every add-on this OS can run, for the admin dashboard. Ids and counts only, never device names.
// `devices` is null when the add-on is off or has no devices (leash, overlay…).
export interface AddonStatsMessage {
  addons: { id: string; enabled: boolean; devices: number | null }[]
}

export interface ClientListEntry {
  peerId: string
  ip: string
  user: {
    discord?: { id: string; avatar: string; name: string }
    userDefinedDisplayName?: string
    username?: string
    email?: string
  } | null
  sessionId?: string
  // The guest session id this viewer had before logging in with Discord, if they did - lets the
  // host merge that guest's history into their Discord account. Older servers never send it.
  guestId?: string
  via?: 'app'
  vrchat?: VrchatIdentity | null
}

// The host's share-page settings that the server enforces when talking to viewers. An older host
// never sends it, and the server falls back to the defaults (everything shown).
export const SHARE_ACCESS = ['everyone', 'username', 'discord', 'approved'] as const
export type ShareAccess = (typeof SHARE_ACCESS)[number]

export const REMOTE_ACCESS = ['off', 'discord', 'ask'] as const
export type RemoteAccess = (typeof REMOTE_ACCESS)[number]

export interface ShareSettingsMessage {
  // Viewers see who else is on the share page, and who pressed what.
  showViewers: boolean
  access?: ShareAccess
  // "Only people you let in": viewers sign in with Discord and wait on the share page until their
  // Discord id is in `approved`.
  approval?: boolean
  approved?: string[]
  // The viewers with the most actions this stream, on the share page. Needs showViewers.
  showTopViewers?: boolean
  remoteAccess?: RemoteAccess
  remoteApproved?: string[]
}

export const VIEWER_ACCESS = ['ok', 'checking', 'sign-in', 'unverified', 'elsewhere', 'host-away', 'host-unverified'] as const
export type ViewerAccess = (typeof VIEWER_ACCESS)[number]

export interface ViewerAccessUpdate {
  sameInstance: boolean
  viewers: Record<string, ViewerAccess>
}

export interface ViewerAccessMessage {
  access: ViewerAccess
  vrchatName?: string
}

export interface TopViewer {
  id: string
  name: string
  avatar?: string
  count: number
}

// This stream so far (from the app connecting, see the server's streamRecap.ts).
export interface RoomStatsMessage {
  startedAt: number
  peakViewers: number
}

// A signed-in viewer waiting to be let in (ShareSettingsMessage.approval), for the Viewers page.
export interface WaitingViewer {
  peerId: string
  name: string
  avatar?: string
  discordId: string
  via?: 'app'
}

// Which viewer groups the people on the share page are in, so the server can send each of them
// their own copy of the controls (see resolveControlForViewer). Only lists viewers who are online
// and in a group; sent again whenever that or a group's name or color changes, and after each
// auth-success.
export interface ViewerGroupsMessage {
  groups: ViewerGroupInfo[]
  // Session id (ClientListEntry.peerId) -> group ids.
  members: Record<string, string[]>
}

// Stop everything: the host stopped every toy, pattern and shocker, and rejects viewer commands
// until it resumes. Sent on every change and after each auth-success.
export interface PauseStateMessage {
  paused: boolean
}

// Sent by the host once it actually ran a viewer's command (past its ban, sign-in and rate-limit
// checks), so the server can show it to everyone as the room's last action. Mirrors what the host
// logs: `value` is the applied value, or the OpenShock result for a shocker.
export interface CommandAcceptedMessage {
  peerId: string
  groupId: string
  controlId: string
  controlName: string
  type: ControlTypes
  value?: CommandValue
}

// One viewer on the share page, as other viewers see them. `id` is an opaque hash of the viewer's
// session, never the session id itself (that's their login cookie) - and no IP.
export interface PresenceEntry {
  id: string
  name: string
  // Discord avatar, as /avatar/<id> on the server (the CDN URL contains the Discord id). Guests
  // have none; the page draws their initials.
  avatar?: string
  discord: boolean
  // Last time one of their commands was accepted. Unset until they do something.
  lastActiveAt?: number
}

export interface PresenceMessage {
  // The recipient's own entry id, or null while they aren't in the list yet.
  you: string | null
  // null when the host hides viewers from each other.
  viewers: PresenceEntry[] | null
}

export interface ViewerActionMessage {
  // null when the host hides viewers from each other.
  viewer: Pick<PresenceEntry, 'id' | 'name' | 'avatar'> | null
  groupId: string
  controlId: string
  controlName: string
  type: ControlTypes
  value?: CommandValue
  at: number
}

// Desktop client ("host") -> server, over /host. `args-initial` is accepted by the Nitro route
// (server/routes/host.ts) but the current client never sends it (it only ever sends per-address
// `args-update`) — kept here to match what the server actually handles, not just what's used today.
export type HostToServerMessage =
  // appVersion/os: for the admin dashboard; older apps leave them out.
  | WsEnvelope<'auth-token', { token: string; protocolVersion: number; appVersion?: string; os?: string }>
  | WsEnvelope<'controls-update', ControlsUpdateMessage>
  | WsEnvelope<'addon-stats', AddonStatsMessage>
  | WsEnvelope<'args-initial', Record<string, OSCArg[]>>
  | WsEnvelope<'args-update', ArgUpdateMessage>
  | WsEnvelope<'theme-update', ThemeUpdateMessage>
  | WsEnvelope<'open-shock-value-update', OpenShockValueUpdateMessage>
  | WsEnvelope<'intiface-value-update', IntifaceValueUpdateMessage>
  | WsEnvelope<'toy-levels-update', ToyLevelsUpdateMessage>
  | WsEnvelope<'intiface-pattern-value-update', IntifacePatternValueUpdateMessage>
  | WsEnvelope<'bhaptics-value-update', BhapticsValueUpdateMessage>
  | WsEnvelope<'owo-value-update', OwoValueUpdateMessage>
  | WsEnvelope<'voicefx-value-update', VoiceFxValueUpdateMessage>
  | WsEnvelope<'client-invalid', ClientInvalidMessage>
  | WsEnvelope<'client-banned', ClientBannedMessage>
  | WsEnvelope<'rate-limited', RateLimitedMessage>
  | WsEnvelope<'toy-holds', HostToyHoldsMessage>
  | WsEnvelope<'share-settings', ShareSettingsMessage>
  | WsEnvelope<'command-accepted', CommandAcceptedMessage>
  | WsEnvelope<'pause-state', PauseStateMessage>
  | WsEnvelope<'viewer-groups', ViewerGroupsMessage>
  | WsEnvelope<'viewer-access', ViewerAccessUpdate>
  // Turns a waiting viewer away (letting one in is adding them to ShareSettingsMessage.approved).
  | WsEnvelope<'viewer-declined', { peerId: string }>

// Server -> desktop client, over /host. `command`/`update-username` are relays of a viewer's
// message with a `from` (session id) field appended directly onto the envelope, not nested.
export type ServerToHostMessage =
  | WsEnvelope<'auth-success', AuthSuccessMessage>
  | WsEnvelope<'auth-error', string>
  | WsEnvelope<'protocol-mismatch', ProtocolMismatchMessage>
  | (WsEnvelope<'command', ControlCommand> & { from: string })
  | (WsEnvelope<'toy-ask', { groupId: string; controlId: string }> & { from: string })
  | (WsEnvelope<'update-username', { displayName: string }> & { from: string })
  | WsEnvelope<'client-list', ClientListEntry[]>
  | WsEnvelope<'ai-credits-update', AiCreditsUpdateMessage>
  | WsEnvelope<'ai-access-update', AiAccessUpdateMessage>
  | WsEnvelope<'ai-generate-progress', AiGenerateProgressMessage>
  | WsEnvelope<'ai-generate-result', AiGenerateResultMessage>
  | WsEnvelope<'ai-generate-error', AiGenerateErrorMessage>
  // A server admin pressed Stop everything for this host (dashboard Live page).
  | WsEnvelope<'admin-stop', null>
  | WsEnvelope<'server-notice', ServerNotice | null>
  | WsEnvelope<'viewers-waiting', WaitingViewer[]>
  | WsEnvelope<'room-stats', RoomStatsMessage>
  | WsEnvelope<'vrchat-account', VrchatIdentity | null>

// Server -> browser viewer, over /ws/[roomId].
export type ServerToViewerMessage =
  | WsEnvelope<'controls-update', ControlGroup[]>
  | WsEnvelope<'args-initial', Record<string, OSCArg[]>>
  | WsEnvelope<'args-update', ArgUpdateMessage>
  | WsEnvelope<'host-status', 'online' | 'offline'>
  | WsEnvelope<'open-shock-value-update', OpenShockValueUpdateMessage>
  | WsEnvelope<'intiface-value-update', IntifaceValueUpdateMessage>
  | WsEnvelope<'toy-levels-update', ToyLevelsUpdateMessage>
  | WsEnvelope<'intiface-pattern-value-update', IntifacePatternValueUpdateMessage>
  | WsEnvelope<'bhaptics-value-update', BhapticsValueUpdateMessage>
  | WsEnvelope<'owo-value-update', OwoValueUpdateMessage>
  | WsEnvelope<'voicefx-value-update', VoiceFxValueUpdateMessage>
  | WsEnvelope<'client-invalid', ClientInvalidMessage>
  | WsEnvelope<'client-banned', ClientBannedMessage>
  | WsEnvelope<'rate-limited', RateLimitedMessage>
  | WsEnvelope<'theme-update', ThemeUpdateMessage>
  | WsEnvelope<'toy-holds', ToyHoldsMessage>
  | WsEnvelope<'welcome', string>
  | WsEnvelope<'presence', PresenceMessage>
  | WsEnvelope<'viewer-action', ViewerActionMessage>
  | WsEnvelope<'host-paused', boolean>
  | WsEnvelope<'server-notice', ServerNotice | null>
  // Sent right before the server closes a share page it won't take (see connectionCaps.ts).
  | WsEnvelope<'connection-refused', { reason: 'room-full' | 'too-many-connections' }>
  // "Only people you let in": waiting for the host (signedIn), or asked to sign in first.
  | WsEnvelope<'access-waiting', { signedIn: boolean }>
  // Let in, or no longer: the page connects again. Declined: it stops there.
  | WsEnvelope<'access-changed', null>
  | WsEnvelope<'access-declined', null>
  // null: hidden (the host turned it off).
  | WsEnvelope<'top-viewers', TopViewer[] | null>
  | WsEnvelope<'viewer-auth-success', { name: string }>
  | WsEnvelope<'auth-error', string>
  | WsEnvelope<'remote-off', null>
  | WsEnvelope<'viewer-access', ViewerAccessMessage | null>

// Browser viewer -> server, over /ws/[roomId].
export type ViewerToServerMessage =
  | WsEnvelope<'command', ControlCommand>
  | WsEnvelope<'toy-ask', { groupId: string; controlId: string }>
  | WsEnvelope<'update-username', { displayName: string }>
  | WsEnvelope<'viewer-auth', ViewerAuthMessage>

export interface ViewerAuthMessage {
  token: string
  protocolVersion: number
  appVersion?: string
}
