import { describe, expect, it } from 'vitest'

import { hasVerifyCode, nameFromProfilePage, newVerifyCode, parseVrchatId, totp } from '../server/utils/vrchatCode'

const ID = 'usr_01234567-89ab-cdef-0123-456789abcdef'

describe('parseVrchatId', () => {
  it('reads an ID or a profile link', () => {
    expect(parseVrchatId(` ${ID} `)).toBe(ID)
    expect(parseVrchatId(`https://vrchat.com/home/user/${ID}`)).toBe(ID)
    expect(parseVrchatId('https://vrchat.com/home/user/lAwh4huAC9/')).toBe('lAwh4huAC9')
  })

  it('refuses anything else', () => {
    for (const bad of ['', 'NekoTiki', 'usr_1', `${ID}/../x`, `https://example.com/home/user/${ID}`]) expect(parseVrchatId(bad)).toBeNull()
  })
})

describe('the verify code', () => {
  it('is found anywhere in the text, in any case', () => {
    const code = newVerifyCode()

    expect(code).toMatch(/^TKOSC[A-Z0-9]{8}$/)
    expect(hasVerifyCode(`hello\n${code.toLowerCase()} bye`, code)).toBe(true)
    expect(hasVerifyCode('hello', code)).toBe(false)
  })
})

describe('nameFromProfilePage', () => {
  it('reads the name, and nothing from the page of a missing account', () => {
    expect(nameFromProfilePage('<meta name="description" content="VRChat user A &amp; B">')).toBe('A & B')
    expect(nameFromProfilePage('<meta name="description" content="VRChat lets you create worlds">')).toBeNull()
  })
})

describe('totp', () => {
  it('matches the RFC 6238 test values', () => {
    const secret = 'GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ'

    expect(totp(secret, 59_000)).toBe('287082')
    expect(totp(secret, 1_111_111_109_000)).toBe('081804')
  })
})
