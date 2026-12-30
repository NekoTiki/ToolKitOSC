import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { api } from '@renderer/lib/tauri-bridge'
import { isNoisyAddress } from '@renderer/utils/addressFilter'
import type { OSCArg, Preset, PresetParameter } from '@toolkitosc/shared-ui'
import type { ComputedRef } from 'vue'
import { computed, ref } from 'vue'

// One row per input-addressable parameter VRChat declared for the current avatar, joined with
// whatever we've actually captured for it so far - the single source both the coverage banner and
// PresetModal's parameter table read from.
export type FilterableParameter = {
  address: string
  name: string
  kind: PresetParameter['kind']
  captured: boolean
  excluded: boolean
}

const presets = ref<Preset[]>([])
const excludedAddresses = ref<string[]>([])
const worldPresetId = ref<string>()
// Guards against a slow load_presets response landing after the user has already switched to a
// different avatar (or switched again before the first one resolved) - only the response for the
// avatar we're still on is allowed to overwrite `presets`/`excludedAddresses`.
const loadedAvatarId = ref<string | null>(null)
// The unsaved "Original state" preset of the avatar we're on: its values when it first loaded this
// session. Kept apart from `presets` so only the Presets page offers it, not control pickers.
export const ORIGINAL_STATE_ID = 'original'
const rawOriginalState = ref<Preset | null>(null)

api.onOriginalState((preset) => {
  if (preset.avatarId === loadedAvatarId.value) rawOriginalState.value = preset
})

// All of this is shared, and set up once: per call, every computed below would rebuild separately,
// and every call would add another avatar-change listener that's never removed.
const { avatarDetails } = useAvatarDetails((details) => loadForAvatar(details.id))
const { args, update } = useOscMessages()

const avatarId = computed(() => avatarDetails.value?.id)

const loadForAvatar = (id: string): void => {
  loadedAvatarId.value = id
  rawOriginalState.value = null

  void api.originalState(id).then((preset) => {
    if (loadedAvatarId.value === id && preset) rawOriginalState.value = preset
  })

  void api.loadPresets(id).then((store) => {
    if (loadedAvatarId.value !== id) return

    worldPresetId.value = store.worldPresetId
    presets.value = store.presets
    excludedAddresses.value = store.excludedAddresses
  })
}

const persist = (): void => {
  if (!avatarId.value) return

  void api.savePresets(avatarId.value, {
    excludedAddresses: excludedAddresses.value,
    presets: presets.value,
    worldPresetId: worldPresetId.value
  })
}

// The addresses heard so far. Only reads the key list, so it changes when a parameter is heard for
// the first time, not on every value VRChat sends (many a second) - which used to rebuild and
// re-sort every list below each time.
const known = computed(() => new Set(Object.keys(args.value)))

const filterableParameters = computed<FilterableParameter[]>(() => {
  if (!avatarDetails.value) return []

  const excluded = new Set(excludedAddresses.value)

  return avatarDetails.value.parameters
    .filter((param) => !!param.input)
    .map((param) => {
      const address = param.input!.address

      return {
        address,
        name: param.name,
        kind: param.input!.type,
        captured: known.value.has(address),
        excluded: excluded.has(address)
      }
    })
    .sort((a, b) => a.name.localeCompare(b.name))
})

// What "enough parameters received" is judged against, and what the parameter picker offers by
// default: everything not hidden by the hardcoded noisy-address denylist or this avatar's own
// custom exclude list. A caller that needs the full unfiltered list (e.g. a "show all" toggle,
// or to manage the exclude list itself) reads `filterableParameters` directly instead.
const includedParameters = computed(() =>
  filterableParameters.value.filter((param) => !param.excluded && !isNoisyAddress(param.name))
)

const originalState = computed<Preset | null>(() => {
  if (!rawOriginalState.value) return null

  const excluded = new Set(excludedAddresses.value)

  return {
    ...rawOriginalState.value,
    parameters: rawOriginalState.value.parameters.filter((param) => !excluded.has(param.address) && !isNoisyAddress(param.name))
  }
})

const coverage = computed(() => {
  const total = includedParameters.value.length
  const captured = includedParameters.value.filter((param) => param.captured).length

  return { total, captured, ratio: total === 0 ? 0 : captured / total }
})

// Read when needed, not kept in the lists, so they don't depend on every value.
const currentValue = (address: string): OSCArg | undefined => args.value[address]?.[0]

const isExcluded = (address: string): boolean => excludedAddresses.value.includes(address)

const setExcluded = (address: string, excluded: boolean): void => {
  if (excluded) {
    if (!excludedAddresses.value.includes(address)) excludedAddresses.value.push(address)
  } else {
    excludedAddresses.value = excludedAddresses.value.filter((a) => a !== address)
  }

  persist()
}

const captureParameters = (): PresetParameter[] => {
  return includedParameters.value
    .filter((param) => param.captured)
    .map((param) => ({
      address: param.address,
      name: param.name,
      kind: param.kind,
      value: currentValue(param.address) as OSCArg
    }))
}

const getPreset = (id: string): Preset | undefined =>
  id === ORIGINAL_STATE_ID ? (originalState.value ?? undefined) : presets.value.find((p) => p.id === id)

const addPreset = (name: string, icon: string | undefined, parameters: PresetParameter[], sharedWith: string[] = []): string | null => {
  if (!avatarId.value) return null

  const now = new Date().toISOString()
  const id = self.crypto.randomUUID()

  presets.value.push({
    id,
    avatarId: avatarId.value,
    avatarName: avatarDetails.value?.name ?? '',
    name,
    icon,
    createdAt: now,
    updatedAt: now,
    parameters,
    sharedWith
  })

  persist()

  return id
}

const updatePreset = (
  id: string,
  patch: Partial<Pick<Preset, 'name' | 'icon' | 'parameters' | 'sharedWith'>>
): void => {
  const preset = getPreset(id)

  if (!preset) return

  Object.assign(preset, patch, { updatedAt: new Date().toISOString() })

  persist()
}

const deletePreset = (id: string): void => {
  presets.value = presets.value.filter((p) => p.id !== id)
  if (worldPresetId.value === id) worldPresetId.value = undefined

  persist()
}

const setWorldPreset = (id: string | undefined): void => {
  worldPresetId.value = id

  persist()
}

const setPresets = (list: Preset[]): void => {
  presets.value = list

  persist()
}

const applyPresetParameters = (parameters: PresetParameter[]): void => {
  parameters.forEach((param) => update({ address: param.address, args: [param.value] }))
}

const applyPreset = (id: string): void => {
  const preset = getPreset(id)

  if (preset) applyPresetParameters(preset.parameters)
}

export function usePresets(): {
  presets: typeof presets
  worldPresetId: typeof worldPresetId
  originalState: typeof originalState
  filterableParameters: ComputedRef<FilterableParameter[]>
  includedParameters: ComputedRef<FilterableParameter[]>
  coverage: ComputedRef<{ captured: number; total: number; ratio: number }>
  isExcluded: (address: string) => boolean
  setExcluded: (address: string, excluded: boolean) => void
  captureParameters: () => PresetParameter[]
  currentValue: (address: string) => OSCArg | undefined
  getPreset: (id: string) => Preset | undefined
  // Returns the new preset's id, or null when no avatar is loaded.
  addPreset: (name: string, icon: string | undefined, parameters: PresetParameter[], sharedWith?: string[]) => string | null
  updatePreset: (
    id: string,
    patch: Partial<Pick<Preset, 'name' | 'icon' | 'parameters' | 'sharedWith'>>
  ) => void
  deletePreset: (id: string) => void
  setPresets: (list: Preset[]) => void
  setWorldPreset: (id: string | undefined) => void
  applyPresetParameters: (parameters: PresetParameter[]) => void
  applyPreset: (id: string) => void
} {
  return {
    presets,
    worldPresetId,
    originalState,
    filterableParameters,
    includedParameters,
    coverage,
    isExcluded,
    setExcluded,
    captureParameters,
    currentValue,
    getPreset,
    addPreset,
    updatePreset,
    deletePreset,
    setPresets,
    setWorldPreset,
    applyPresetParameters,
    applyPreset
  }
}
