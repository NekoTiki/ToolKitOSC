import { controlForParameter, withRealOptions } from '@renderer/utils/parameterControls'
import { expect, it } from 'vitest'

const param = { name: 'Suit', address: '/avatar/parameters/Suit', label: 'Suit', kind: 'Int' as const, setting: true }

it('gives a number options up to the value it has now', () => {
  expect(controlForParameter(param, 'enum', '', 3)).toMatchObject({ type: 'enum', name: 'Suit', options: [{ value: 0 }, { value: 1 }, { value: 2 }, { value: 3, name: '' }] })
  expect(controlForParameter(param, 'enum', '', 0)).toMatchObject({ options: [{ value: 0 }, { value: 1 }] })
})

it('uses the name you typed', () => {
  expect(controlForParameter({ ...param, kind: 'Bool' }, 'boolean', ' Coat ', 0)).toMatchObject({ type: 'boolean', name: 'Coat', inputAddress: param.address })
})

it('turns what the AI made for a whole number into options to name', () => {
  const kindOf = (address: string): 'Int' | 'Float' => (address === param.address ? 'Int' : 'Float')
  const slider = { id: 'a', name: 'Suit', icon: 'mdi:tie', type: 'slider' as const, inputAddress: param.address }

  expect(withRealOptions(slider, kindOf, () => 1)).toEqual({ ...slider, type: 'enum', options: [{ name: '', value: 0, icon: '' }, { name: '', value: 1, icon: '' }] })
  expect(withRealOptions({ ...slider, type: 'step-enum', options: [{ name: 'Made up', value: 5 }] }, kindOf, () => 0)).toMatchObject({ type: 'enum', options: [{ name: '' }, { name: '' }] })

  const hue = { ...slider, inputAddress: '/avatar/parameters/Hue' }
  expect(withRealOptions(hue, kindOf, () => 1)).toBe(hue)
})
