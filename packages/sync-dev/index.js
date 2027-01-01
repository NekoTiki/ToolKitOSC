#!/usr/bin/env node
import { readFileSync } from 'node:fs'
import http from 'node:http'
import { parseEnv } from 'node:util'

import { WebSocketServer } from 'ws'

import { Person, startTicking } from './person.js'
import { fakeToys, startFakeToys, TOYS_PORT } from './toys.js'

const PORT = 4777
const NAMES = ['Alex', 'Sam', 'Kim', 'Robin', 'Charlie', 'Noa', 'Eden', 'Lou', 'Sacha', 'Max', 'Jo', 'Andrea']
const server = process.env.SYNC_SERVER ?? 'ws://localhost:3000'

if (!['localhost', '127.0.0.1', '[::1]'].includes(new URL(server).hostname)) {
  console.error('Only a server on this PC can be used.')
  process.exit(1)
}

const readSecret = () => {
  try {
    return parseEnv(readFileSync(new URL('../../apps/server/.env', import.meta.url), 'utf8')).NUXT_SESSION_PASSWORD
  } catch {
    return undefined
  }
}

const secret = process.env.NUXT_SESSION_PASSWORD ?? readSecret()

if (!secret) {
  console.error('No NUXT_SESSION_PASSWORD in apps/server/.env.')
  process.exit(1)
}

const page = new URL('./index.html', import.meta.url)
const people = []
const toys = startFakeToys()

const web = http.createServer((request, response) => {
  if (request.url !== '/') return response.writeHead(404).end()
  response.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(readFileSync(page))
})

const origins = [`http://localhost:${PORT}`, `http://127.0.0.1:${PORT}`]
const pages = new WebSocketServer({ server: web, verifyClient: ({ origin }) => origins.includes(origin) })

const show = () => {
  const text = JSON.stringify({ server, toys: { port: TOYS_PORT, connected: toys.connected(), list: fakeToys }, people: people.map((person) => person.view()) })

  for (const client of pages.clients) client.send(text)
}

const addPerson = () => {
  const number = [...Array(NAMES.length).keys()].find((at) => !people.some(({ name }) => name === NAMES[at]))

  if (number !== undefined) people.push(new Person({ number: 10 + number, name: NAMES[number], server, secret, changed: show }))
}

pages.on('connection', (client) => {
  client.on('message', (data) => {
    const { person: id, action, value } = JSON.parse(String(data))
    const person = people.find((entry) => entry.id === id)

    if (action === 'add') addPerson()
    else if (action === 'toggle-toy') toys.toggle(value)
    else if (action === 'forget' && person) {
      person.close()
      people.splice(people.indexOf(person), 1)
    } else person?.run(action, value)
    show()
  })
  show()
})

addPerson()
startTicking(people)
setInterval(show, 100)

web.on('error', (error) => {
  console.error(error.code === 'EADDRINUSE' ? `Port ${PORT} is taken: is it already running?` : error.message)
  process.exit(1)
})
web.listen(PORT, '127.0.0.1', () => console.log(`Toy sync test page: http://localhost:${PORT} (server ${server})`))
