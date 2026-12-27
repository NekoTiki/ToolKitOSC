import { controlForParameter } from '@renderer/utils/parameterControls'
import { expect, it } from 'vitest'

const param = { name: 'Suit', address: '/avatar/parameters/Suit', label: 'Suit', kind: 'Int' as const, setting: true }

it('gives a number options up to the value it has now', () => {
  expect(controlForParameter(param, 'enum', '', 3)).toMatchObject({ type: 'enum', name: 'Suit', options: [{ value: 0 }, { value: 1 }, { value: 2 }, { value: 3, name: '3' }] })
  expect(controlForParameter(param, 'enum', '', 0)).toMatchObject({ options: [{ value: 0 }, { value: 1 }] })
})

it('uses the name you typed', () => {
  expect(controlForParameter({ ...param, kind: 'Bool' }, 'boolean', ' Coat ', 0)).toMatchObject({ type: 'boolean', name: 'Coat', inputAddress: param.address })
})
