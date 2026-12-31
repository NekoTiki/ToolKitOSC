import { profileRulesFor } from '@renderer/utils/profileRules'
import { expect, test } from 'vitest'

const groups = [{ id: 'f', name: 'Friends' }]

test('only the profiles with a rule for the control are listed', () => {
  const profiles = [
    { id: 'a', name: 'Nothing', lockedControls: {}, limits: { other: { max: 0.5 } } },
    { id: 'b', name: 'Locks', lockedControls: { c: true }, limits: { c: { max: 0.5 } } },
    { id: 'd', name: 'Limits', lockedControls: {}, limits: { c: { max: 0.5 } }, groupOverrides: { f: { c: { limits: {} } } } },
    { id: 'e', name: 'Group only', lockedControls: {}, groupOverrides: { f: { c: { locked: true } }, deleted: { c: { locked: true } } } }
  ]

  expect(profileRulesFor('c', profiles as never, groups).map(({ name, summary, link }) => [name, summary, link])).toEqual([
    ['Locks', 'Locked', '/profiles/b?control=c'],
    ['Limits', 'Limited · Different for Friends', '/profiles/d?control=c'],
    ['Group only', 'Different for Friends', '/profiles/e?control=c&group=f']
  ])
})
