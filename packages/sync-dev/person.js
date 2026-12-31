import jwt from 'jsonwebtoken'
import WebSocket from 'ws'

import { feeds, mapMotors, wave } from './levels.js'

const HEARTBEAT_MS = 1000
const SILENT_MS = 3000
const GRACE_MS = 1500
const PING_MS = 5000

const TOYS = [
  { id: 't1', name: 'Fake Lush', motors: ['Vibrate'] },
  { id: 't2', name: 'Fake Edge', motors: ['Vibrate', 'Vibrate'] }
]

export class Person {
  constructor({ number, name, server, secret, changed }) {
    this.id = `90000000000000000${number}`
    this.name = name
    this.server = server
    this.secret = secret
    this.changed = changed
    this.trust = false
    this.frozen = false
    this.paused = false
    this.status = 'Not in a group'
    this.state = null
    this.code = null
    this.invites = []
    this.accepted = new Set()
    this.incoming = new Map()
    this.lastSent = ''
    this.sentAt = 0
    this.toys = TOYS.map((toy) => ({ ...toy, level: 0, wave: false, viewer: false, max: 1, output: toy.motors.map(() => 0), syncedAt: 0, held: false }))
  }

  token() {
    const user = { username: this.name, email: '', discord: { id: this.id, name: this.name, avatar: '' } }

    return jwt.sign({ sub: this.id, user, tv: 0 }, this.secret, { expiresIn: '1d' })
  }

  open(how) {
    this.socket?.terminate()
    this.state = null
    this.frozen = false
    this.lastSent = ''
    this.status = 'Connecting'

    const socket = new WebSocket(`${this.server}/sync`)

    this.socket = socket
    socket.on('open', () => this.send('sync-auth', { token: this.token(), ...how }))
    socket.on('message', (data) => this.socket === socket && this.receive(String(data)))
    socket.on('error', (error) => (this.status = `Server not reachable: ${error.message}`))
    socket.on('close', () => {
      if (this.socket !== socket) return
      this.socket = null
      this.state = null
      this.incoming.clear()
      if (this.status === 'In a group' || this.status === 'Connecting') this.status = 'Connection lost'
      this.changed()
    })
    this.changed()
  }

  goOnline() {
    this.host?.terminate()

    const host = new WebSocket(`${this.server}/host`)

    this.host = host
    host.on('open', () => host.send(JSON.stringify({ type: 'auth-token', message: { token: this.token(), protocolVersion: 2 } })))
    host.on('message', (data) => {
      const text = String(data)

      if (text === 'pong') return

      const { type, message } = JSON.parse(text)

      if (type !== 'sync-invite') return
      this.invites = [message, ...this.invites.filter(({ code }) => code !== message.code)]
      this.changed()
    })
    host.on('error', () => {})
    host.on('close', () => {
      if (this.host === host) this.host = null
      this.changed()
    })
  }

  send(type, message = null) {
    if (this.frozen || this.socket?.readyState !== WebSocket.OPEN) return
    this.socket.send(JSON.stringify({ type, message }))
  }

  receive(text) {
    if (text === 'pong' || this.frozen) return

    const { type, message } = JSON.parse(text)

    if (type === 'sync-state') this.onState(message)
    else if (type === 'sync-levels') this.incoming.set(message.from, { toys: message.toys, at: Date.now() })
    else if (type === 'sync-waiting') this.status = 'Waiting to be let in'
    else if (type === 'sync-ended') {
      this.status = `Ended: ${message}`
      this.code = null
    } else if (type === 'sync-refused') this.status = `Refused: ${message.reason} ${message.name ?? ''}`
    else if (type === 'auth-error') this.status = `Sign-in refused: ${message}`

    if (type !== 'sync-levels') this.changed()
  }

  onState(state) {
    const first = !this.state

    this.state = state
    this.code = state.code
    this.status = 'In a group'
    if (first) {
      this.send('toys', this.toys.map(({ id, name, motors }) => ({ id, name, motors, online: true })))
      this.send('paused', this.paused)
    }

    for (const link of state.links) {
      if (link.by === this.id) this.accepted.add(link.id)
      else if (!link.on && this.trust && [link.from.member, link.to.member].includes(this.id)) this.answer(link.id, true)
    }
  }

  answer(id, yes) {
    if (yes) this.accepted.add(id)
    this.send('link-answer', { id, yes })
  }

  tick(now) {
    const { state } = this

    for (const [member, { at }] of this.incoming) {
      if (now - at > SILENT_MS || !state?.members.some(({ id }) => id === member)) this.incoming.delete(member)
    }

    const levels = {}

    for (const toy of this.toys) {
      const synced = toy.motors.map(() => 0)
      let byViewer = true
      let first = ''

      for (const link of state?.links ?? []) {
        if (!this.accepted.has(link.id) || this.paused) continue
        for (const { from, to } of feeds(link, this.id)) {
          const level = to.toy === toy.id ? this.incoming.get(from.member)?.toys[from.toy] : null
          const source = state.members.find(({ id }) => id === from.member)?.toys.find(({ id }) => id === from.toy)

          if (!level || !source || !level.motors.some((motor) => motor > 0)) continue
          mapMotors(source.motors, toy.motors, level.motors).forEach((value, index) => (synced[index] = Math.max(synced[index], Math.min(value, toy.max))))
          byViewer &&= level.viewer
          if (!first || from.member < first) first = from.member
        }
      }

      const wins = toy.viewer && toy.level + (toy.wave ? 1 : 0) > 0 && byViewer && this.id < first

      if (first && !wins) toy.syncedAt = now
      toy.held = toy.viewer && now - toy.syncedAt < GRACE_MS

      const own = this.paused || toy.held ? 0 : toy.wave ? wave(now) : toy.level

      toy.output = synced.map((value) => Math.max(value, own))
      if (own > 0) levels[toy.id] = { motors: toy.motors.map(() => Math.round(own * 100) / 100), viewer: toy.viewer }
    }

    if (!state) return

    const text = JSON.stringify(levels)
    const active = Object.keys(levels).length > 0

    if (text === this.lastSent && !(active && now - this.sentAt >= HEARTBEAT_MS)) return
    this.lastSent = text
    this.sentAt = now
    this.send('levels', levels)
  }

  ping() {
    if (!this.frozen && this.socket?.readyState === WebSocket.OPEN) this.socket.send('ping')
    if (this.host?.readyState === WebSocket.OPEN) this.host.send('ping')
  }

  run(action, value) {
    const toy = this.toys.find(({ id }) => id === value?.toy)

    switch (action) {
      case 'create':
        return this.open({ create: { minutes: value.minutes } })
      case 'join':
        return this.open({ join: value.code.trim().split('/').at(-1) })
      case 'online':
        return this.goOnline()
      case 'trust':
        this.trust = value
        return
      case 'pause':
        this.paused = value
        return this.send('paused', value)
      case 'freeze':
        this.frozen = value
        return
      case 'cut':
        this.status = 'Connection lost'
        return this.socket?.terminate()
      case 'toy':
        return void (toy && Object.assign(toy, value.change))
      case 'answer':
        return this.answer(value.id, value.yes)
      default:
        return this.send(action, value)
    }
  }

  close() {
    this.socket?.terminate()
    this.host?.terminate()
  }

  view() {
    const { id, name, trust, frozen, paused, status, state, code, invites, toys } = this

    return { id, name, trust, frozen, paused, status, state, code, invites, toys, online: !!this.host }
  }
}

export const startTicking = (people) => {
  setInterval(() => people.forEach((person) => person.tick(Date.now())), 50)
  setInterval(() => people.forEach((person) => person.ping()), PING_MS)
}
