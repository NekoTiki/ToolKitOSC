import assert from 'node:assert/strict'
import test from 'node:test'

import { feeds, mapMotors } from './levels.js'

test('same kinds match in order, anything else plays the strongest', () => {
  assert.deepEqual(mapMotors(['Vibrate', 'Rotate'], ['Rotate', 'Vibrate'], [0.2, 0.8]), [0.8, 0.2])
  assert.deepEqual(mapMotors(['Vibrate', 'Vibrate'], ['Vibrate', 'Vibrate'], [0.2, 0.8]), [0.2, 0.8])
  assert.deepEqual(mapMotors(['Vibrate', 'Vibrate'], ['Vibrate'], [0.2, 0.8]), [0.8])
  assert.deepEqual(mapMotors(['Vibrate'], ['Rotate', 'Vibrate'], [0.4]), [0.4, 0.4])
})

test('a one-way link only feeds its target', () => {
  const link = { on: true, both: false, from: { member: 'a', toy: '1' }, to: { member: 'b', toy: '2' } }

  assert.equal(feeds(link, 'a').length, 0)
  assert.equal(feeds(link, 'b').length, 1)
  assert.equal(feeds({ ...link, both: true }, 'a').length, 1)
  assert.equal(feeds({ ...link, on: false }, 'b').length, 0)
})
