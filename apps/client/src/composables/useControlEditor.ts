import { useIntiface } from '@renderer/composables/useIntiface'
import { useOpenShock } from '@renderer/composables/useOpenShock'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import { usePresets } from '@renderer/composables/usePresets'
import { keptControl } from '@renderer/utils/aiMark'
import { newOption, togglesOf } from '@renderer/utils/toggleOptions'
import { getUUID } from '@renderer/utils/uuid'
import type {
  BhapticsControl,
  BooleanControl,
  BooleanEnumControl,
  BooleanGroupControl,
  ControlType,
  EnumControl,
  IntifacePatternControl,
  IntifaceToyControl,
  OpenShockControl,
  OpenShockHoldControl,
  OwoControl,
  PresetControl,
  SliderControl,
  StepEnumControl,
  VoiceFxControl
} from '@toolkitosc/shared-ui'
import { isOpenShockType } from '@toolkitosc/shared-ui'
import _ from 'lodash'
import type { ComputedRef, Ref, WritableComputedRef } from 'vue'
import { computed, ref, watch } from 'vue'

// Every type's fields at once, all optional: a draft changes type as the user clicks through the
// type cards, and the page reads whichever fields the current type uses. `type` is dropped from
// each before merging (the literals would intersect to `never`) and added back as the union;
// likewise `inputs`, whose shape differs between Toggle Group and Toggle Logic.
type Fields<T> = Omit<T, 'type' | 'inputs'>
type AnyDraft = Partial<
  Fields<BooleanControl> &
    Fields<BooleanGroupControl> &
    Fields<BooleanEnumControl> &
    Fields<EnumControl> &
    Fields<SliderControl> &
    Fields<StepEnumControl> &
    Fields<OpenShockControl> &
    Fields<OpenShockHoldControl> &
    Fields<IntifaceToyControl> &
    Fields<IntifacePatternControl> &
    Fields<PresetControl> &
    Fields<BhapticsControl> &
    Fields<OwoControl> &
    // Its `effects` are a narrower list than bHaptics' and its `cooldown` is in seconds: the
    // defaults below reset both when the type changes.
    Omit<Fields<VoiceFxControl>, 'effects'>
> & {
  type?: ControlType['type']
  inputs?: BooleanGroupControl['inputs'] | BooleanEnumControl['inputs']
}

function shockerDefaults(m: AnyDraft, intensity: OpenShockControl['intensity'], duration: OpenShockControl['duration']): void {
  m.mode = 'Shock'
  m.shockers = []
  m.intensity = intensity
  m.duration = duration
  m.cooldown = 1000
  m.animationDuration = 3000
}

const typeDefaults: Record<ControlType['type'], (m: AnyDraft) => void> = {
  boolean: (m) => (m.inputAddress = ''),
  button: (m) => (m.inputAddress = ''),
  slider: (m) => (m.inputAddress = ''),
  'step-enum': (m) => {
    m.inputAddress = ''
    m.options = [{ name: '', value: 0, icon: '' }]
  },
  enum: (m) => {
    m.inputAddress = ''
    m.options = [{ name: '', value: 0, icon: '' }]
  },
  'boolean-group': (m) => (m.inputs = []),
  'boolean-enum': (m) => (m.inputs = [newOption([], 0), newOption([], 1)]),
  'open-shock-shocker': (m) => shockerDefaults(m, { min: 0, max: 100 }, { min: 300, max: 1000 }),
  // Fixed keeps each range's min and max equal: the host sends the minimum.
  'open-shock-fixed': (m) => shockerDefaults(m, { min: 25, max: 25 }, { min: 1000, max: 1000 }),
  'open-shock-choice': (m) => shockerDefaults(m, { min: 0, max: 50 }, { min: 300, max: 3000 }),
  'open-shock-hold': (m) => {
    m.shockers = []
    m.maxIntensity = 0.3
    m.maxHoldMs = 10_000
  },
  'intiface-toy': (m) => (m.actuators = []),
  'intiface-pattern': (m) => {
    m.actuators = []
    m.allowedPatterns = []
  },
  preset: (m) => (m.presetId = ''),
  bhaptics: (m) => {
    m.positions = ['VestFront', 'VestBack']
    m.grid = 'motors'
    m.spread = 'soft'
    m.maxIntensity = 0.6
    m.pulseMs = 400
    m.maxHoldMs = 10_000
    m.effects = ['heartbeat']
  },
  // Electrical: a shocker's care by default.
  owo: (m) => {
    m.muscles = ['PectoralR', 'PectoralL', 'AbdominalR', 'AbdominalL', 'ArmR', 'ArmL', 'DorsalR', 'DorsalL', 'LumbarR', 'LumbarL']
    m.maxIntensity = 0.3
    m.maxDurationMs = 500
    m.sensations = ['tap']
    m.cooldown = 2000
    m.signedInOnly = true
  },
  'voice-fx': (m) => {
    m.kind = 'toggle'
    m.effect = 'muffled'
    m.level = 0.7
    m.seconds = 20
    m.cooldown = 30
    m.effects = ['muffled', 'underwater', 'radio', 'soft-mute']
  }
}

// Which parameter type each address-based control type can drive.
const ADDRESS_TYPE: Partial<Record<ControlType['type'], 'Bool' | 'Int' | 'Float'>> = {
  boolean: 'Bool',
  button: 'Bool',
  'boolean-group': 'Bool',
  'boolean-enum': 'Bool',
  enum: 'Int',
  'step-enum': 'Int',
  slider: 'Float'
}

// A plain shape rather than Nuxt UI's recursive SelectMenuItem, which is too deep for TS to unwrap
// through the returned refs.
export interface ShockerOption {
  label: string
  value: string
}

export interface ControlEditor {
  model: Ref<AnyDraft>
  type: WritableComputedRef<ControlType['type'] | undefined>
  problem: ComputedRef<string | undefined>
  untryable: ComputedRef<string | undefined>
  addresses: ComputedRef<{ label: string; value: string }[]>
  presetId: WritableComputedRef<string>
  openShockAvailable: ComputedRef<boolean>
  intiface: {
    available: ComputedRef<boolean>
    devices: ReturnType<typeof useIntiface>['devices']
    knownDevices: ReturnType<typeof useIntiface>['knownDevices']
  }
  hasPresets: ComputedRef<boolean>
  shockerList: Ref<ShockerOption[]>
  finished: () => ControlType | undefined
}

export function useControlEditor(source: ControlType | ControlType['type']): ControlEditor {
  const { parameters } = usePickableParameters()
  const { getShockers, isAvailable: openShockAvailable } = useOpenShock()
  const { devices: intifaceDevices, knownDevices: intifaceKnownDevices, isAvailable: intifaceAvailable } = useIntiface()
  const { presets } = usePresets()

  const initial = (): AnyDraft => {
    if (typeof source !== 'string') return _.omit(_.cloneDeep(source), ['locked', 'unavailable', 'paused', 'limits', 'groupRules']) as AnyDraft

    const draft: AnyDraft = { type: source, name: '' }
    typeDefaults[source](draft)

    return draft
  }

  // Cast rather than ref<AnyDraft>(): unwrapping this wide type sends TS past its depth limit.
  const model = ref(initial()) as Ref<AnyDraft>
  const type = computed({
    get: () => model.value.type,
    set: (value) => {
      if (!value || value === model.value.type) return

      // Keep what carries over between types (name, icon, tile width, pin), reset the rest.
      const { name, icon, size, pinned, createdBy, ai, id, inputAddress, reverse, mode, warn, shockers, cooldown } = model.value
      const fromShocker = isOpenShockType(model.value.type)
      const sameKind = !!model.value.type && ADDRESS_TYPE[model.value.type] === ADDRESS_TYPE[value]

      model.value = { id, name, icon, size, pinned, createdBy, ai, type: value } as AnyDraft
      typeDefaults[value](model.value)
      // The parameter too, when the new type takes the same kind (Toggle to Button, Enum to Step Enum).
      if (sameKind && inputAddress && model.value.inputAddress !== undefined) model.value.inputAddress = inputAddress
      if (reverse && (value === 'boolean' || value === 'button')) model.value.reverse = reverse
      // From one Shocker type to another: the shockers, mode and cooldown too.
      if (fromShocker && isOpenShockType(value)) Object.assign(model.value, { mode, warn, shockers, cooldown })
    }
  })

  const addresses = computed(() => {
    const wanted = model.value.type ? ADDRESS_TYPE[model.value.type] : undefined

    return parameters.value
      .filter((param) => param.kind === wanted)
      .sort((a, b) => Number(b.setting) - Number(a.setting))
      .map((param) => ({ label: param.name, value: param.address }))
  })

  // Picking a preset fills in an empty name/icon from it.
  const presetId = computed({
    get: () => model.value.presetId ?? '',
    set: (value: string) => {
      const preset = presets.value.find((p) => p.id === value)

      model.value.presetId = value
      if (preset && !model.value.name) model.value.name = preset.name
      if (preset && !model.value.icon) model.value.icon = preset.icon
    }
  })

  const shockerList = ref<ShockerOption[]>([])

  watch(
    openShockAvailable,
    (available) => {
      if (!available) {
        shockerList.value = []

        return
      }

      getShockers()
        .then((devices) => (shockerList.value = devices.flatMap((device) => device.shockers).map((shocker) => ({ label: shocker.name, value: shocker.id }))))
        .catch(() => (shockerList.value = []))
    },
    { immediate: true }
  )

  const untryable = computed((): string | undefined => {
    const m = model.value

    switch (m.type) {
      case 'boolean':
      case 'button':
      case 'slider':
        if (!m.inputAddress) return 'Pick the parameter this control changes.'
        break
      case 'enum':
      case 'step-enum':
        if (!m.inputAddress) return 'Pick the parameter this control changes.'
        if (!m.options?.length) return 'Add at least one option.'
        break
      case 'boolean-group':
        if (!(m.inputs as BooleanGroupControl['inputs'] | undefined)?.some((input) => input.inputAddress)) return 'Add at least one parameter.'
        break
      case 'boolean-enum':
        if (!togglesOf((m.inputs ?? []) as BooleanEnumControl['inputs']).length) return 'Pick at least one toggle.'
        break
      case 'open-shock-shocker':
      case 'open-shock-fixed':
      case 'open-shock-choice':
        if (!m.shockers?.length) return 'Pick at least one shocker.'
        if (m.intensity && m.intensity.min > m.intensity.max) return 'Minimum intensity is higher than the maximum.'
        if (m.duration && m.duration.min > m.duration.max) return 'Minimum duration is longer than the maximum.'
        break
      case 'open-shock-hold':
        if (!m.shockers?.length) return 'Pick at least one shocker.'
        break
      case 'intiface-toy':
        if (!m.actuators?.length) return 'Pick at least one toy.'
        break
      case 'intiface-pattern':
        if (!m.actuators?.length) return 'Pick at least one toy.'
        if (!m.allowedPatterns?.length) return 'Pick at least one pattern.'
        break
      case 'preset':
        if (!m.presetId) return 'Pick a preset.'
        break
      case 'bhaptics':
        if (!m.positions?.length) return 'Pick a device.'
        break
      case 'owo':
        if (!m.muscles?.length) return 'Pick at least one muscle.'
        if (!m.sensations?.length) return 'Pick at least one sensation.'
        break
      case 'voice-fx':
        if (m.kind === 'pick' && !m.effects?.length) return 'Pick at least one effect.'
        break
    }

    return undefined
  })

  const problem = computed((): string | undefined => {
    const { name, type, inputs } = model.value

    if (!name?.trim()) return 'Give the control a name.'
    if (type === 'boolean-enum' && (!inputs?.length || (inputs as BooleanEnumControl['inputs']).some((input) => !input.name.trim()))) return 'Every option needs a name.'

    return untryable.value
  })

  const finished = (): ControlType | undefined => {
    if (problem.value) return undefined

    const control = _.cloneDeep(keptControl({ ...model.value, id: model.value.id ?? getUUID(), name: model.value.name!.trim() })) as ControlType

    if (control.type === 'boolean-group') control.inputs = control.inputs.filter((input) => input.inputAddress)

    return control
  }

  return {
    model,
    type,
    problem,
    untryable,
    addresses,
    presetId,
    openShockAvailable,
    intiface: { available: intifaceAvailable, devices: intifaceDevices, knownDevices: intifaceKnownDevices },
    hasPresets: computed(() => presets.value.length > 0),
    shockerList,
    finished
  }
}
