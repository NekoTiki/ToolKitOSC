import { describe, expect, it } from 'vitest'

import { canTry, triedControl } from './tryControl'

describe('tryControl', () => {
  it('leaves out the types that have their own test', () => {
    expect(['enum', 'step-enum', 'intiface-toy', 'intiface-pattern'].some((type) => canTry(type as never))).toBe(false)
    expect(['boolean', 'slider', 'open-shock-fixed', 'owo'].every((type) => canTry(type as never))).toBe(true)
  })

  it('skips the empty parameters of a group', () => {
    const control = triedControl({ id: 'a', type: 'boolean-group', name: 'Lights', inputs: [{ inputAddress: '' }, { inputAddress: '/avatar/parameters/Light' }] })

    expect(control).toMatchObject({ name: 'Lights', inputs: [{ inputAddress: '/avatar/parameters/Light' }] })
  })

  it('numbers options that have no name yet and leaves the draft alone', () => {
    const inputs = [
      { id: '1', name: '', icon: '', inputAddress: { true: ['/a'], false: ['/b'] } },
      { id: '2', name: 'Red', icon: '', inputAddress: { true: ['/b'], false: ['/a'] } }
    ]
    const control = triedControl({ id: 'a', type: 'boolean-enum', name: ' ', inputs })

    expect(control).toMatchObject({ name: 'Untitled control', inputs: [{ name: 'Option 1' }, { name: 'Red' }] })
    expect(inputs[0]!.name).toBe('')
  })
})
