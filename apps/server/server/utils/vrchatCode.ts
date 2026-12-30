import { createHmac, randomInt } from 'node:crypto'

const CODE_ALPHABET = 'BCDFGHJKMNPQRSTVWXYZ23456789'
const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'
const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'" }

export function parseVrchatId(input: string): string | null {
  const id = input.trim().match(/^(?:https:\/\/(?:www\.)?vrchat\.com\/home\/user\/)?([\w-]+)\/?$/)?.[1]

  return id && /^(usr_[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}|[A-Za-z0-9]{10})$/.test(id) ? id : null
}

export function newVerifyCode(): string {
  return `TKOSC${Array.from({ length: 8 }, () => CODE_ALPHABET[randomInt(CODE_ALPHABET.length)]).join('')}`
}

export function hasVerifyCode(text: string, code: string): boolean {
  return text.toUpperCase().includes(code)
}

export function nameFromProfilePage(html: string): string | null {
  const name = html.match(/<meta name="description" content="VRChat user ([^"]+)">/)?.[1]

  return name?.replace(/&(amp|lt|gt|quot|#39);/g, (_, entity: string) => ENTITIES[entity]!) ?? null
}

export function totp(secret: string, now = Date.now()): string {
  const bits = [...secret.toUpperCase().replace(/[\s=-]/g, '')].map((char) => BASE32.indexOf(char).toString(2).padStart(5, '0')).join('')
  const key = Buffer.from((bits.match(/.{8}/g) ?? []).map((byte) => parseInt(byte, 2)))
  const counter = Buffer.alloc(8)

  counter.writeBigUInt64BE(BigInt(Math.floor(now / 30_000)))

  const hash = createHmac('sha1', key).update(counter).digest()
  const value = hash.readUInt32BE(hash[19]! & 15) & 0x7fffffff

  return String(value % 1_000_000).padStart(6, '0')
}
