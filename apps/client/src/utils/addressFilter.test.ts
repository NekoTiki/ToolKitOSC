import { isNoisyAddress } from '@renderer/utils/addressFilter'
import { expect, it } from 'vitest'

it.each(['TKOSC/Panic', 'TKOSC/Remote/P1/Toggle/3', 'VF_kbXSnNGM_SyncDataBool1', 'VF114_SyncIndex0', 'VF 1.1369.0', 'VF/BrokenWd', 'VFH/Beacon', 'Tail_IsGrabbed'])('hides %s', (name) => {
  expect(isNoisyAddress(name)).toBe(true)
})

it.each(['Ears', 'Clothing/Top/Jacket', 'VFX', 'Toggles/TKOSC'])('keeps %s', (name) => {
  expect(isNoisyAddress(name)).toBe(false)
})
