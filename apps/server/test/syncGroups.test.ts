import { beforeEach, describe, expect, it } from 'vitest'

import { MAX_SYNC_MEMBERS, SyncGroups } from '../server/utils/syncGroups'
import type { SyncServerMessage, SyncState } from '../shared/types/protocol'

const person = (id: string) => ({ id, name: id.toUpperCase(), avatar: null })
const toy = (id: string) => ({ id, name: id, motors: ['Vibrate'], online: true })
const level = (value: number, viewer = false) => ({ motors: [value], viewer })

let now = 0
let sent: { to: string; message: SyncServerMessage }[] = []
let groups: SyncGroups

const last = <T extends SyncServerMessage['type']>(to: string, type: T) =>
  sent.filter((entry) => entry.to === to && entry.message.type === type).at(-1)?.message.message as Extract<SyncServerMessage, { type: T }>['message'] | undefined

const state = (id: string): SyncState => last(id, 'sync-state')!

const enter = (id: string): void => {
  groups.join(person(id), state('a').code)
  groups.handle('a', 'let-in', { id, yes: true })
  groups.handle(id, 'toys', [toy(`${id}1`)])
}

const link = (from: string, to: string, both = true, accept = true): string => {
  groups.handle(from, 'link', { from: { member: from, toy: `${from}1` }, to: { member: to, toy: `${to}1` }, both })
  const { id } = state(from).links.at(-1)!

  if (accept) groups.handle(to, 'link-answer', { id, yes: true })

  return id
}

beforeEach(() => {
  now = 1_000_000
  sent = []
  groups = new SyncGroups(
    (to, message) => sent.push({ to, message: structuredClone(message) }),
    () => {},
    () => now
  )
  groups.create(person('a'), 60)
  groups.handle('a', 'toys', [toy('a1')])
})

describe('getting in', () => {
  it('waits for the creator, and shows nothing until then', () => {
    groups.join(person('b'), state('a').code)
    expect(last('b', 'sync-state')).toBeUndefined()
    expect(state('a').waiting.map(({ id }) => id)).toEqual(['b'])

    groups.handle('b', 'let-in', { id: 'b', yes: true })
    expect(groups.isIn('b')).toBe(false)

    groups.handle('a', 'let-in', { id: 'b', yes: true })
    expect(state('b').members.map(({ id }) => id)).toEqual(['a', 'b'])
  })

  it('refuses a wrong code and a declined person', () => {
    groups.join(person('b'), 'nope')
    expect(last('b', 'sync-ended')).toBe('not-found')
    groups.join(person('c'), state('a').code)
    groups.handle('a', 'let-in', { id: 'c', yes: false })
    expect(last('c', 'sync-ended')).toBe('declined')
  })

  it('lets an invited person straight in, and only the creator invites', () => {
    enter('b')
    expect(groups.invite('b', 'c')).toBeNull()
    expect(groups.invite('a', 'c')).toMatchObject({ code: state('a').code, from: { id: 'a' } })
    expect(groups.invite('a', 'c')).toBeNull()
    groups.join(person('c'), state('a').code)
    expect(groups.isIn('c')).toBe(true)
  })

  it('stops at the limit', () => {
    for (let i = 1; i < MAX_SYNC_MEMBERS; i++) enter(`p${i}`)
    groups.join(person('late'), state('a').code)
    expect(last('late', 'sync-ended')).toBe('full')
  })

  it('does not let a removed person back in without asking', () => {
    groups.invite('a', 'b')
    groups.join(person('b'), state('a').code)
    groups.handle('a', 'remove', { id: 'b' })
    groups.join(person('b'), state('a').code)
    expect(groups.isIn('b')).toBe(false)
  })
})

describe('links', () => {
  beforeEach(() => {
    enter('b')
    enter('c')
  })

  it('carries nothing until the other person accepts', () => {
    const id = link('a', 'b', true, false)

    groups.handle('a', 'levels', { a1: level(0.5) })
    expect(last('b', 'sync-levels')).toBeUndefined()
    groups.handle('a', 'link-answer', { id, yes: true })
    groups.handle('c', 'link-answer', { id, yes: true })
    expect(state('a').links[0]!.on).toBe(false)
    expect(state('c').links).toEqual([])

    groups.handle('b', 'link-answer', { id, yes: true })
    groups.handle('a', 'levels', { a1: level(0.5) })
    expect(last('b', 'sync-levels')).toEqual({ from: 'a', toys: { a1: level(0.5) } })
    expect(last('c', 'sync-levels')).toBeUndefined()
  })

  it('keeps a one-way link one way', () => {
    link('a', 'b', false)
    groups.handle('b', 'levels', { b1: level(1) })
    expect(last('a', 'sync-levels')).toBeUndefined()
  })

  it('needs one end to be yours', () => {
    groups.handle('c', 'link', { from: { member: 'a', toy: 'a1' }, to: { member: 'b', toy: 'b1' }, both: true })
    expect(state('a').links).toEqual([])
  })

  it('clamps levels', () => {
    link('a', 'b')
    groups.handle('a', 'levels', { a1: { motors: [9, -1, 'x'], viewer: 'yes' } })
    expect(last('b', 'sync-levels')!.toys).toEqual({ a1: { motors: [1, 0, 0], viewer: false } })
  })

  it('makes a refused person wait, and drops unanswered requests', () => {
    groups.handle('b', 'link-answer', { id: link('a', 'b', true, false), yes: false })
    expect(last('a', 'sync-refused')).toEqual({ reason: 'link', name: 'B' })
    groups.handle('a', 'link', { from: { member: 'a', toy: 'a1' }, to: { member: 'b', toy: 'b1' }, both: true })
    expect(last('a', 'sync-refused')).toEqual({ reason: 'wait', name: 'B' })
    link('a', 'c', true, false)
    now += 60_000
    groups.tick()
    expect(state('a').links).toEqual([])
  })

  it('goes away with its toy or either person', () => {
    link('a', 'b')
    groups.handle('b', 'toys', [])
    expect(state('a').links).toEqual([])
    link('a', 'c')
    groups.handle('c', 'leave', null)
    expect(state('a').links).toEqual([])
  })

  it('zeroes a dropped person, and keeps their link for two minutes', () => {
    link('a', 'b')
    groups.gone('a')
    expect(last('b', 'sync-levels')).toEqual({ from: 'a', toys: {} })
    now += 60_000
    groups.tick()
    groups.join(person('a'), state('b').code)
    expect(state('a').links).toHaveLength(1)
    groups.gone('a')
    now += 120_000
    groups.tick()
    expect(state('b')).toMatchObject({ creator: 'b', links: [] })
  })
})

describe('the end', () => {
  it('ends on time, and can be extended by the creator only', () => {
    enter('b')
    groups.handle('b', 'extend', { minutes: null })
    now += 59 * 60_000
    groups.handle('a', 'extend', { minutes: 30 })
    expect(state('b').leftMs).toBe(30 * 60_000)
    now += 30 * 60_000
    groups.tick()
    expect(last('a', 'sync-ended')).toBe('time')
    expect(last('b', 'sync-ended')).toBe('time')
    expect(groups.size).toBe(0)
  })

  it('goes away with the last person', () => {
    groups.join(person('b'), state('a').code)
    groups.handle('a', 'leave', null)
    expect(last('b', 'sync-ended')).toBe('left')
    expect(groups.size).toBe(0)
  })

  it('leaves the old group when starting another', () => {
    enter('b')
    groups.create(person('b'), null)
    expect(state('a').members.map(({ id }) => id)).toEqual(['a'])
    expect(state('b')).toMatchObject({ creator: 'b', leftMs: null })
  })
})
