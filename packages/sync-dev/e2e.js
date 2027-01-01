import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { parseEnv } from 'node:util'

import { Person, startTicking } from './person.js'

const server = process.env.SYNC_SERVER ?? 'ws://localhost:3000'
const secret = parseEnv(readFileSync(new URL('../../apps/server/.env', import.meta.url), 'utf8')).NUXT_SESSION_PASSWORD
const make = (number, name) => new Person({ number, name, server, secret, changed: () => {} })

const until = async (what, check) => {
  for (let i = 0; i < 100; i++) {
    if (check()) return console.log(`ok ${what}`)
    await new Promise((resolve) => setTimeout(resolve, 50))
  }
  assert.fail(`${what}: ${a.status} / ${b.status}`)
}

const a = make(80, 'A')
const b = make(81, 'B')

startTicking([a, b])
a.run('create', { minutes: 60 })
await until('a group is created', () => a.state)
b.run('join', { code: `http://localhost/sync/${a.code}` })
await until('the creator is asked', () => a.state.waiting.length === 1)
a.run('let-in', { id: b.id, yes: true })
await until('they see each other and their toys', () => b.state?.members.every(({ toys }) => toys.length === 2))
a.run('link', { from: { member: a.id, toy: 't1' }, to: { member: b.id, toy: 't2' }, both: true })
await until('the link is asked', () => b.state.links.length === 1)
a.toys[0].level = 0.6
await new Promise((resolve) => setTimeout(resolve, 200))
assert.deepEqual(b.toys[1].output, [0, 0])
b.run('answer', { id: b.state.links[0].id, yes: true })
await until('both motors follow', () => b.toys[1].output.every((level) => level === 0.6))
b.toys[1].max = 0.3
await until('the highest power holds', () => b.toys[1].output[0] === 0.3)
a.toys[0].level = 0
await until('a two-way link goes back to zero', () => a.toys[0].output[0] === 0 && b.toys[1].output[0] === 0)
a.toys[0].viewer = b.toys[1].viewer = true
b.toys[1].max = 1
a.toys[0].level = 0.5
b.toys[1].level = 0.7
await new Promise((resolve) => setTimeout(resolve, 2500))
const seen = new Set()
for (let i = 0; i < 40; i++) {
  seen.add(`${a.toys[0].output} ${b.toys[1].output}`)
  await new Promise((resolve) => setTimeout(resolve, 50))
}
assert.deepEqual([...seen], ['0.5 0.5,0.5'], 'two viewers never flap')
console.log('ok two viewers never flap')
a.toys[0].viewer = b.toys[1].viewer = false
b.toys[1].level = 0
a.run('freeze', true)
await until('a silent person is cut off', () => b.toys[1].output[0] === 0)
a.run('freeze', false)
await until('and comes back', () => b.toys[1].output[0] === 0.5)
a.run('cut')
await until('a cut goes to zero', () => b.toys[1].output[0] === 0 && b.state.members.some(({ online }) => !online))
a.run('join', { code: a.code })
await until('reconnecting keeps the link', () => a.state?.links.length === 1 && b.toys[1].output[0] === 0.5)
if (!process.argv.includes('--invites')) process.exit(0)
b.run('online')
await new Promise((resolve) => setTimeout(resolve, 1500))
b.run('leave')
await until('leaving removes the link', () => a.state.links.length === 0)
a.run('invite', { id: b.id })
await until('an invite arrives', () => b.invites.length === 1)
b.run('join', b.invites[0])
await until('and lets them straight in', () => b.state)
process.exit(0)
