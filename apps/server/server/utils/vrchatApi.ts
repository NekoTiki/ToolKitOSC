import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const API = 'https://api.vrchat.cloud/api/1'
const TIMEOUT_MS = 10_000
const LOGIN_RETRY_MS = 15 * 60_000
const DEFAULT_BACKOFF_SECONDS = 60

let cookies: Record<string, string> | null = null
let login: Promise<void> | null = null
let pausedUntil = 0

export function canVerifyVrchat(): boolean {
  const config = useRuntimeConfig()

  return !!(config.vrchatUsername && config.vrchatPassword && config.vrchatTotpSecret && config.vrchatContact)
}

const unavailable = (statusMessage: string) => createError({ statusCode: 503, statusMessage })

const userAgent = (): string => `ToolKitOSC-Server/1.0 ${useRuntimeConfig().vrchatContact}`.trim()

const sessionFile = (): string => join(dirname(useRuntimeConfig().sqlitePath), 'vrchat-session.json')

function readCookies(): Record<string, string> {
  if (cookies) return cookies

  try {
    cookies = JSON.parse(readFileSync(sessionFile(), 'utf8')) as Record<string, string>
  } catch {
    cookies = {}
  }

  return cookies
}

function keepCookies(response: Response): void {
  const received = response.headers.getSetCookie().map((cookie) => cookie.split(';')[0]!.split(/=(.*)/s))

  if (!received.length) return

  cookies = { ...readCookies(), ...Object.fromEntries(received.map(([name, value]) => [name, value ?? ''])) }

  try {
    mkdirSync(dirname(sessionFile()), { recursive: true })
    writeFileSync(sessionFile(), JSON.stringify(cookies), { mode: 0o600 })
  } catch (error) {
    console.error('[vrchat] could not save the session:', error)
  }
}

async function send(url: string, init: { method?: string; headers?: Record<string, string>; body?: string } = {}): Promise<Response> {
  if (Date.now() < pausedUntil) throw unavailable('VRChat is busy right now. Try again in a few minutes.')

  const response = await fetch(url, {
    ...init,
    headers: { ...init.headers, 'User-Agent': userAgent() },
    signal: AbortSignal.timeout(TIMEOUT_MS)
  }).catch((error) => {
    console.error('[vrchat] request failed:', error)
    throw unavailable('Could not reach VRChat. Try again in a few minutes.')
  })

  if (response.status === 429) {
    pausedUntil = Date.now() + (Number(response.headers.get('retry-after')) || DEFAULT_BACKOFF_SECONDS) * 1000
    throw unavailable('VRChat is busy right now. Try again in a few minutes.')
  }

  if (response.status >= 500) throw unavailable('VRChat has a problem right now. Try again in a few minutes.')

  return response
}

async function call(path: string, init: { method?: string; headers?: Record<string, string>; body?: string } = {}): Promise<Response> {
  const cookie = Object.entries(readCookies()).map(([name, value]) => `${name}=${value}`).join('; ')
  const response = await send(API + path, { ...init, headers: { ...init.headers, ...(cookie && { Cookie: cookie }) } })

  keepCookies(response)

  return response
}

function loginFailed(reason: string) {
  pausedUntil = Date.now() + LOGIN_RETRY_MS
  console.error(`[vrchat] sign-in failed: ${reason}`)
  sendAlert('vrchat-login', `could not sign in to VRChat, so nobody can verify their VRChat account: ${reason}`)

  return unavailable('This server could not sign in to VRChat. Try again later.')
}

async function signIn(): Promise<void> {
  const { vrchatUsername, vrchatPassword, vrchatTotpSecret } = useRuntimeConfig()
  const { twoFactorAuth } = readCookies()

  cookies = twoFactorAuth ? { twoFactorAuth } : {}

  const basic = Buffer.from(`${encodeURIComponent(vrchatUsername)}:${encodeURIComponent(String(vrchatPassword))}`).toString('base64')
  const response = await call('/auth/user', { headers: { Authorization: `Basic ${basic}` } })

  if (!response.ok) throw loginFailed(`VRChat answered ${response.status} to the username and password`)

  const { requiresTwoFactorAuth: methods } = (await response.json()) as { requiresTwoFactorAuth?: string[] }

  if (!methods?.length) return
  if (!methods.includes('totp')) throw loginFailed('turn on two-factor authentication with an authenticator app for the account')

  const verified = await call('/auth/twofactorauth/totp/verify', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ code: totp(String(vrchatTotpSecret)) })
  })

  if (!verified.ok) throw loginFailed(`VRChat answered ${verified.status} to the two-factor code`)
}

async function read<T>(path: string): Promise<T | null> {
  if (!canVerifyVrchat()) throw unavailable('This server can’t verify VRChat accounts')

  let response = await call(path)

  if (response.status === 401) {
    login ??= signIn().finally(() => (login = null))
    await login
    response = await call(path)
  }

  if (response.status === 404) return null
  if (!response.ok) throw unavailable(`VRChat answered ${response.status}. Try again in a few minutes.`)

  return (await response.json()) as T
}

export async function readVrchatProfile(vrchatId: string): Promise<{ displayName: string; bio: string } | null> {
  const profile = await read<{ displayName: string; bio?: string | null }>(`/profile/${encodeURIComponent(vrchatId)}`)

  if (!profile) return null

  const { displayName, bio } = profile

  if (bio === undefined) {
    sendAlert('vrchat-bio', 'VRChat no longer sends the bio, so nobody can verify their VRChat account.')
    throw unavailable('VRChat didn’t send your bio. Try again later.')
  }

  return { displayName, bio: bio ?? '' }
}

export async function readVrchatStatus(vrchatId: string): Promise<string> {
  const user = await read<{ statusDescription?: string | null }>(`/users/${encodeURIComponent(vrchatId)}`)

  return user?.statusDescription ?? ''
}

export async function findVrchatName(vrchatId: string): Promise<string | null> {
  const response = await send(`https://vrchat.com/home/user/${encodeURIComponent(vrchatId)}`)

  if (response.status === 404) return null
  if (!response.ok) throw unavailable(`VRChat answered ${response.status}. Try again in a few minutes.`)

  return nameFromProfilePage(await response.text())
}
