import { describe, expect, it } from 'vitest'

import { createControlScope, withControlScope } from './controlScope'
import { useIntifaceControl } from './useIntifaceControl'
import { args, useOscMessages } from './useOscMessages'

describe('control scope', () => {
  it('keeps a scope apart from the global state', () => {
    const scope = createControlScope()

    withControlScope(scope, () => {
      useOscMessages().args.value = { '/a': [1] }
      useIntifaceControl().setValue('toy', 0.5)
    })

    expect(args.value['/a']).toBeUndefined()
    expect(useIntifaceControl().controlValue.value.get('toy')).toBeUndefined()
    expect(withControlScope(scope, () => useOscMessages().get('/a', 0))).toBe(1)
    expect(withControlScope(scope, () => useIntifaceControl().controlValue.value.get('toy'))).toBe(0.5)
  })
})
