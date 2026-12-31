import { describe, expect, it } from 'vitest'

import { accessMessageFor, parseViewerAccess } from '../server/utils/viewerAccess'

const sam = { id: 'usr_sam', name: 'Sam' }

describe('viewer access', () => {
  it('keeps only the states it knows', () => {
    expect(parseViewerAccess({ sameInstance: true, viewers: { a: 'ok', b: 'admin', c: 4 } })).toEqual({ sameInstance: true, viewers: { a: 'ok' } })
    expect(parseViewerAccess({ sameInstance: true })).toEqual({ sameInstance: true, viewers: {} })
    expect(parseViewerAccess(null)).toEqual({ sameInstance: false, viewers: {} })
    expect(parseViewerAccess({ sameInstance: 'yes', viewers: { a: 'ok' } })).toEqual({ sameInstance: false, viewers: {} })
  })

  it('tells a viewer only their own state', () => {
    const update = parseViewerAccess({ sameInstance: true, viewers: { a: 'elsewhere', b: 'ok' } })

    expect(accessMessageFor(update, 'a', sam)).toEqual({ access: 'elsewhere', vrchatName: 'Sam' })
    expect(accessMessageFor(update, 'new', null)).toEqual({ access: 'checking' })
  })

  it('says nothing while the rule is off', () => {
    expect(accessMessageFor(undefined, 'a', sam)).toBeNull()
    expect(accessMessageFor(parseViewerAccess({ sameInstance: false }), 'a', sam)).toBeNull()
  })
})
