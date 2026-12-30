import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { nameFromProfilePage, totp } from '../server/utils/vrchatCode'

const answer = (status: number, body: unknown, headers: [string, string][] = []) => new Response(JSON.stringify(body), { status, headers })

let dir: string
let api: typeof import('../server/utils/vrchatApi')
const fetchMock = vi.fn<(url: string, init: { headers: Record<string, string> }) => Promise<Response>>()

const sendAlert = vi.fn()

beforeEach(async () => {
  dir = mkdtempSync(join(tmpdir(), 'vrchat-'))
  fetchMock.mockReset()
  vi.resetModules()
  vi.spyOn(console, 'error').mockImplementation(() => {})
  vi.stubGlobal('fetch', fetchMock)
  vi.stubGlobal('totp', totp)
  vi.stubGlobal('nameFromProfilePage', nameFromProfilePage)
  vi.stubGlobal('sendAlert', sendAlert.mockReset())
  vi.stubGlobal('createError', (input: { statusCode: number; statusMessage: string }) => Object.assign(new Error(input.statusMessage), input))
  vi.stubGlobal('useRuntimeConfig', () => ({
    sqlitePath: join(dir, 'app.db'),
    vrchatUsername: 'bot',
    vrchatPassword: 'p@ss',
    vrchatTotpSecret: 'GEZDGNBVGY3TQOJQ',
    vrchatContact: 'admin@example.com'
  }))
  api = await import('../server/utils/vrchatApi')
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  rmSync(dir, { recursive: true, force: true })
})

const signInAnswers = () =>
  fetchMock
    .mockResolvedValueOnce(answer(401, {}))
    .mockResolvedValueOnce(answer(200, { requiresTwoFactorAuth: ['totp', 'otp'] }, [['set-cookie', 'auth=a1; Path=/; HttpOnly']]))
    .mockResolvedValueOnce(answer(200, { verified: true }, [['set-cookie', 'twoFactorAuth=t1; Path=/']]))
    .mockResolvedValueOnce(answer(200, { displayName: 'Neko', bio: 'hi' }))

describe('readVrchatProfile', () => {
  it('signs in when needed, then keeps the session across restarts', async () => {
    signInAnswers()
    expect(await api.readVrchatProfile('usr_1')).toEqual({ displayName: 'Neko', bio: 'hi' })
    expect(fetchMock.mock.calls[3]![1].headers).toMatchObject({ Cookie: 'auth=a1; twoFactorAuth=t1', 'User-Agent': 'ToolKitOSC-Server/1.0 admin@example.com' })

    vi.resetModules()
    api = await import('../server/utils/vrchatApi')
    fetchMock.mockResolvedValueOnce(answer(200, { displayName: 'Neko', bio: null }))
    expect(await api.readVrchatProfile('usr_1')).toEqual({ displayName: 'Neko', bio: '' })
    expect(fetchMock).toHaveBeenCalledTimes(5)
  })

  it('says so when VRChat leaves the bio out', async () => {
    fetchMock.mockResolvedValueOnce(answer(200, { displayName: 'Neko' }))
    await expect(api.readVrchatProfile('usr_1')).rejects.toMatchObject({ statusCode: 503 })
    expect(sendAlert).toHaveBeenCalledOnce()
  })

  it('reads the status text', async () => {
    fetchMock.mockResolvedValueOnce(answer(200, { statusDescription: 'TKOSC' })).mockResolvedValueOnce(answer(200, {}))
    expect(await api.readVrchatStatus('usr_1')).toBe('TKOSC')
    expect(await api.readVrchatStatus('usr_1')).toBe('')
    expect(fetchMock.mock.calls[0]![0]).toMatch(/\/users\/usr_1$/)
  })

  it('stops asking after a refused sign-in', async () => {
    fetchMock.mockImplementation(async () => answer(401, {}))
    await expect(api.readVrchatProfile('usr_1')).rejects.toMatchObject({ statusCode: 503 })
    await expect(api.readVrchatProfile('usr_1')).rejects.toMatchObject({ statusCode: 503 })
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })

  it('stops asking while VRChat rate limits', async () => {
    fetchMock.mockImplementation(async () => answer(429, {}))
    await expect(api.readVrchatProfile('usr_1')).rejects.toMatchObject({ statusCode: 503 })
    await expect(api.readVrchatProfile('usr_1')).rejects.toMatchObject({ statusCode: 503 })
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })
})
