import { randomInt, randomUUID } from 'node:crypto'

import type { SyncEnd, SyncEndReason, SyncLevels, SyncLink, SyncPerson, SyncServerMessage, SyncToy } from '#shared/types/protocol'

export const MAX_SYNC_MEMBERS = 10

const MAX_WAITING = 20
const MAX_TOYS = 20
const MAX_MOTORS = 8
const MAX_LINKS = 60
const MAX_MINUTES = 24 * 60
const GONE_MS = 2 * 60_000
const ASK_MS = 60_000
const REFUSED_MS = 60_000
const INVITE_MS = 10_000
const CODE_LETTERS = 'abcdefghjkmnpqrstuvwxyz23456789'
const CODE_LENGTH = 8

interface Member extends SyncPerson {
  toys: SyncToy[]
  paused: boolean
  goneAt: number | null
}

interface StoredLink extends SyncLink {
  askedAt: number
}

interface Group {
  code: string
  creator: string
  endsAt: number | null
  members: Map<string, Member>
  waiting: Map<string, SyncPerson>
  invited: Set<string>
  invitedAt: Map<string, number>
  refused: Map<string, number>
  links: Map<string, StoredLink>
}

type Send = (person: string, message: SyncServerMessage) => void

const isText = (value: unknown, max: number): value is string => typeof value === 'string' && value.length > 0 && value.length <= max

const parseMinutes = (value: unknown): number | null | undefined => {
  if (value === null) return null

  return typeof value === 'number' && value >= 1 && value <= MAX_MINUTES ? value : undefined
}

const parseToys = (value: unknown): SyncToy[] => {
  if (!Array.isArray(value)) return []

  const toys = new Map<string, SyncToy>()

  for (const toy of value.slice(0, MAX_TOYS) as Partial<SyncToy>[]) {
    if (!isText(toy?.id, 64) || !Array.isArray(toy.motors)) continue

    toys.set(toy.id, {
      id: toy.id,
      name: typeof toy.name === 'string' ? toy.name.slice(0, 64) : '',
      motors: toy.motors.slice(0, MAX_MOTORS).map((motor) => String(motor).slice(0, 32)),
      online: toy.online === true
    })
  }

  return [...toys.values()]
}

const parseEnd = (value: unknown): SyncEnd | null => {
  const end = value as Partial<SyncEnd> | null

  return end && isText(end.member, 64) && isText(end.toy, 64) ? { member: end.member, toy: end.toy } : null
}

const sameEnd = (a: SyncEnd, b: SyncEnd): boolean => a.member === b.member && a.toy === b.toy

const otherEnd = (link: SyncLink): string => (link.from.member === link.by ? link.to.member : link.from.member)

const hasEnd = (link: SyncLink, person: string): boolean => link.from.member === person || link.to.member === person

export class SyncGroups {
  private groups = new Map<string, Group>()
  private groupOf = new Map<string, Group>()

  constructor(
    private send: Send,
    private close: (person: string) => void,
    private now: () => number = Date.now
  ) {}

  get size(): number {
    return this.groups.size
  }

  isIn(person: string): boolean {
    return !!this.groupOf.get(person)?.members.has(person)
  }

  create(person: SyncPerson, minutes: unknown): void {
    this.leave(person.id, 'elsewhere', false)

    const parsed = parseMinutes(minutes)
    const group: Group = {
      code: this.newCode(),
      creator: person.id,
      endsAt: parsed === null ? null : this.now() + (parsed ?? 60) * 60_000,
      members: new Map(),
      waiting: new Map(),
      invited: new Set(),
      invitedAt: new Map(),
      refused: new Map(),
      links: new Map()
    }

    this.groups.set(group.code, group)
    this.admit(group, person)
  }

  join(person: SyncPerson, code: unknown): void {
    const group = typeof code === 'string' ? this.groups.get(code.trim().toLowerCase()) : undefined

    if (!group) return this.refuse(person.id, 'not-found')

    const member = group.members.get(person.id)

    if (member) {
      Object.assign(member, person, { goneAt: null })
      this.tell(group)
      return
    }

    if (this.groupOf.get(person.id) !== group) this.leave(person.id, 'elsewhere', false)
    if (group.members.size >= MAX_SYNC_MEMBERS) return this.refuse(person.id, 'full')
    if (group.invited.has(person.id)) return this.admit(group, person)
    if (group.waiting.size >= MAX_WAITING) return this.refuse(person.id, 'full')

    group.waiting.set(person.id, person)
    this.groupOf.set(person.id, group)
    this.send(person.id, { type: 'sync-waiting', message: null })
    this.tell(group)
  }

  gone(person: string): void {
    const group = this.groupOf.get(person)
    const member = group?.members.get(person)

    if (!group) return
    if (!member) return this.leave(person, 'left', false)

    member.goneAt = this.now()
    this.sendLevels(group, person, {})
    this.tell(group)
  }

  leave(person: string, reason: SyncEndReason, tellThem = true): void {
    const group = this.groupOf.get(person)

    if (!group) return

    this.groupOf.delete(person)
    group.waiting.delete(person)

    if (group.members.delete(person)) {
      for (const [id, link] of group.links) if (hasEnd(link, person)) group.links.delete(id)

      const next = [...group.members.values()].find((member) => member.goneAt === null) ?? group.members.values().next().value

      if (!next) this.end(group, 'left')
      else if (group.creator === person) group.creator = next.id
    }

    if (tellThem) this.refuse(person, reason)
    this.tell(group)
  }

  handle(person: string, type: string, message: unknown): void {
    const group = this.groupOf.get(person)
    const member = group?.members.get(person)

    if (type === 'leave') return this.leave(person, 'left')
    if (!group || !member) return

    const data = (message && typeof message === 'object' ? message : {}) as Record<string, unknown>
    const isCreator = group.creator === person

    switch (type) {
      case 'levels':
        return this.sendLevels(group, person, data as SyncLevels)
      case 'toys':
        member.toys = parseToys(message)
        for (const [id, link] of group.links) {
          if ([link.from, link.to].some((end) => end.member === person && !member.toys.some((toy) => toy.id === end.toy))) group.links.delete(id)
        }
        return this.tell(group)
      case 'paused':
        member.paused = message === true
        return this.tell(group)
      case 'let-in': {
        const waiting = isCreator && typeof data.id === 'string' ? group.waiting.get(data.id) : undefined

        if (!waiting) return
        if (data.yes !== true) return this.leave(waiting.id, 'declined')
        if (group.members.size >= MAX_SYNC_MEMBERS) return this.leave(waiting.id, 'full')

        group.waiting.delete(waiting.id)
        return this.admit(group, waiting)
      }
      case 'remove':
        if (isCreator && typeof data.id === 'string' && data.id !== person && group.members.has(data.id)) {
          group.invited.delete(data.id)
          this.leave(data.id, 'removed')
        }
        return
      case 'extend': {
        const minutes = parseMinutes(data.minutes)

        if (!isCreator || minutes === undefined) return
        group.endsAt = minutes === null ? null : this.now() + minutes * 60_000
        return this.tell(group)
      }
      case 'link':
        return this.link(group, member, data)
      case 'link-answer': {
        const link = typeof data.id === 'string' ? group.links.get(data.id) : undefined

        if (!link || link.on || otherEnd(link) !== person) return
        if (data.yes === true) link.on = true
        else {
          group.links.delete(link.id)
          group.refused.set(`${link.by}>${person}`, this.now() + REFUSED_MS)
          this.send(link.by, { type: 'sync-refused', message: { reason: 'link', name: member.name } })
        }
        return this.tell(group)
      }
      case 'unlink':
        if (typeof data.id === 'string' && group.links.has(data.id) && hasEnd(group.links.get(data.id)!, person)) {
          group.links.delete(data.id)
          this.tell(group)
        }
    }
  }

  invite(person: string, to: unknown): { code: string; from: SyncPerson } | null {
    const group = this.groupOf.get(person)

    if (!group || group.creator !== person || !isText(to, 64) || group.members.has(to)) return null

    const waiting = group.waiting.get(to)

    if (waiting) {
      this.handle(person, 'let-in', { id: to, yes: true })
      return null
    }

    if ((group.invitedAt.get(to) ?? -Infinity) > this.now() - INVITE_MS || group.invitedAt.size >= 100) return null

    group.invitedAt.set(to, this.now())
    group.invited.add(to)

    const { id, name, avatar } = group.members.get(person)!

    return { code: group.code, from: { id, name, avatar } }
  }

  tick(): void {
    const now = this.now()

    for (const group of [...this.groups.values()]) {
      if (group.endsAt !== null && group.endsAt <= now) {
        this.end(group, 'time')
        continue
      }

      for (const member of [...group.members.values()]) {
        if (member.goneAt !== null && member.goneAt + GONE_MS <= now) this.leave(member.id, 'left', false)
      }

      let expired = false

      for (const [id, link] of group.links) {
        if (link.on || link.askedAt + ASK_MS > now) continue
        group.links.delete(id)
        expired = true
      }

      for (const [key, until] of group.refused) if (until <= now) group.refused.delete(key)

      if (expired) this.tell(group)
    }
  }

  private newCode(): string {
    let code: string

    do code = Array.from({ length: CODE_LENGTH }, () => CODE_LETTERS[randomInt(CODE_LETTERS.length)]).join('')
    while (this.groups.has(code))

    return code
  }

  private refuse(person: string, reason: SyncEndReason): void {
    this.send(person, { type: 'sync-ended', message: reason })
    this.close(person)
  }

  private admit(group: Group, { id, name, avatar }: SyncPerson): void {
    group.members.set(id, { id, name, avatar, toys: [], paused: false, goneAt: null })
    this.groupOf.set(id, group)
    this.tell(group)
  }

  private end(group: Group, reason: SyncEndReason): void {
    this.groups.delete(group.code)

    for (const id of [...group.members.keys(), ...group.waiting.keys()]) {
      this.groupOf.delete(id)
      this.refuse(id, reason)
    }

    group.members.clear()
    group.waiting.clear()
  }

  private link(group: Group, member: Member, data: Record<string, unknown>): void {
    const from = parseEnd(data.from)
    const to = parseEnd(data.to)

    if (!from || !to || from.member === to.member || (from.member !== member.id && to.member !== member.id)) return
    if (![from, to].every((end) => group.members.get(end.member)?.toys.some((toy) => toy.id === end.toy))) return

    const other = group.members.get(from.member === member.id ? to.member : from.member)!
    const exists = [...group.links.values()].some(
      (link) => (sameEnd(link.from, from) && sameEnd(link.to, to)) || (sameEnd(link.from, to) && sameEnd(link.to, from))
    )

    if (exists) return
    if (group.links.size >= MAX_LINKS) return this.send(member.id, { type: 'sync-refused', message: { reason: 'limit', name: null } })
    if ((group.refused.get(`${member.id}>${other.id}`) ?? 0) > this.now()) {
      return this.send(member.id, { type: 'sync-refused', message: { reason: 'wait', name: other.name } })
    }

    const id = randomUUID()

    group.links.set(id, { id, from, to, both: data.both === true, by: member.id, on: false, askedAt: this.now() })
    this.tell(group)
  }

  private sendLevels(group: Group, from: string, levels: SyncLevels): void {
    const byMember = new Map<string, SyncLevels>()

    for (const link of group.links.values()) {
      if (!link.on) continue

      const [mine, theirs] = link.from.member === from ? [link.from, link.to] : [link.to, link.from]

      if (mine.member !== from || (!link.both && mine !== link.from)) continue

      const toys = byMember.get(theirs.member) ?? {}
      const level = Object.hasOwn(levels, mine.toy) ? levels[mine.toy] : undefined

      if (Array.isArray(level?.motors)) {
        toys[mine.toy] = {
          motors: level.motors.slice(0, MAX_MOTORS).map((motor) => (Number.isFinite(motor) ? Math.min(1, Math.max(0, motor)) : 0)),
          viewer: level.viewer === true
        }
      }

      byMember.set(theirs.member, toys)
    }

    for (const [member, toys] of byMember) this.send(member, { type: 'sync-levels', message: { from, toys } })
  }

  private tell(group: Group): void {
    if (!this.groups.has(group.code)) return

    const members = [...group.members.values()].map(({ goneAt, ...member }) => ({ ...member, online: goneAt === null }))
    const leftMs = group.endsAt === null ? null : Math.max(0, group.endsAt - this.now())

    for (const you of group.members.keys()) {
      this.send(you, {
        type: 'sync-state',
        message: {
          you,
          code: group.code,
          creator: group.creator,
          leftMs,
          maxMembers: MAX_SYNC_MEMBERS,
          members,
          waiting: you === group.creator ? [...group.waiting.values()] : [],
          links: [...group.links.values()].filter((link) => link.on || hasEnd(link, you)).map(({ askedAt: _, ...link }) => link)
        }
      })
    }
  }
}
