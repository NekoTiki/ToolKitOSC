import { describe, expect, it } from 'vitest'

import { accessDecision, remoteDecision } from '../server/utils/shareAccess'

describe('accessDecision', () => {
  it('lets everyone in when the host lets anyone in', () => {
    expect(accessDecision(undefined, undefined)).toBe('admit')
    expect(accessDecision({ approval: false }, undefined)).toBe('admit')
  })

  it('asks a guest to sign in when the host approves people', () => {
    expect(accessDecision({ approval: true, approved: ['1'] }, undefined)).toBe('sign-in')
  })

  it('lets an approved account in and keeps others waiting', () => {
    expect(accessDecision({ approval: true, approved: ['1'] }, '1')).toBe('admit')
    expect(accessDecision({ approval: true, approved: ['1'] }, '2')).toBe('wait')
  })

  it('keeps everyone waiting while the approved list is unknown', () => {
    expect(accessDecision({ approval: true }, '1')).toBe('wait')
  })
})

describe('remoteDecision', () => {
  it('turns apps away while remote access is off or unknown', () => {
    expect(remoteDecision(undefined, '1')).toBe('refuse')
    expect(remoteDecision({ remoteAccess: 'off' }, '1')).toBe('refuse')
    expect(remoteDecision({ approval: true, approved: ['1'] } as never, '1')).toBe('refuse')
  })

  it('lets any signed-in app in when the host takes anyone with Discord', () => {
    expect(remoteDecision({ remoteAccess: 'discord' }, '1')).toBe('admit')
  })

  it('asks the host first, except for people already let in', () => {
    expect(remoteDecision({ remoteAccess: 'ask', remoteApproved: ['1'] }, '1')).toBe('admit')
    expect(remoteDecision({ remoteAccess: 'ask', remoteApproved: ['1'] }, '2')).toBe('wait')
    expect(remoteDecision({ remoteAccess: 'ask' }, '1')).toBe('wait')
  })
})
