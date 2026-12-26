import { aiMarkOf, keptControl } from '@renderer/utils/aiMark'
import { expect, it } from 'vitest'

const createdBy = { assistant: 'x', at: 1 }

it('remembers who made a draft once it is kept', () => {
  expect(keptControl({ createdBy })).toEqual({ createdBy: undefined, ai: { ...createdBy, action: 'created' } })
})

it('leaves an existing mark and unmarked controls alone', () => {
  const ai = { ...createdBy, action: 'edited' as const }

  expect(keptControl({ ai }).ai).toEqual(ai)
  expect(aiMarkOf({})).toBeUndefined()
})
