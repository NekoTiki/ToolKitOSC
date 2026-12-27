import { newOption, togglesOf, toggleState, withToggle } from '@renderer/utils/toggleOptions'
import { expect, it } from 'vitest'

it('starts each option on its own toggle, with the others off', () => {
  const option = newOption(['a', 'b'], 1)

  expect(option.inputAddress).toEqual({ true: ['b'], false: ['a'] })
  expect(togglesOf([option])).toEqual(['b', 'a'])
})

it('sets one toggle and drops empty rows', () => {
  const option = { id: '1', name: 'Party', inputAddress: { true: [''], false: ['a', 'b'] } }
  const on = withToggle(option, 'a', 'on')

  expect(on.inputAddress).toEqual({ true: ['a'], false: ['b'] })
  expect(toggleState(on, 'a')).toBe('on')
  expect(toggleState(withToggle(on, 'a', 'leave'), 'a')).toBe('leave')
})
