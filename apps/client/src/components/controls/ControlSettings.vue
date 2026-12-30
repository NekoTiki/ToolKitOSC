<script setup lang="ts">
import AddressSelect from '@renderer/components/control-modal/AddressSelect.vue'
import type { BhapticsOptions } from '@renderer/components/control-modal/BhapticsFields.vue'
import BhapticsFields from '@renderer/components/control-modal/BhapticsFields.vue'
import BooleanEnumFields from '@renderer/components/control-modal/BooleanEnumFields.vue'
import BooleanGroupFields from '@renderer/components/control-modal/BooleanGroupFields.vue'
import EnumOptionsField from '@renderer/components/control-modal/EnumOptionsField.vue'
import IntifaceFields from '@renderer/components/control-modal/IntifaceFields.vue'
import IntifacePatternFields from '@renderer/components/control-modal/IntifacePatternFields.vue'
import OpenShockFields from '@renderer/components/control-modal/OpenShockFields.vue'
import OpenShockHoldFields from '@renderer/components/control-modal/OpenShockHoldFields.vue'
import type { OwoOptions } from '@renderer/components/control-modal/OwoFields.vue'
import OwoFields from '@renderer/components/control-modal/OwoFields.vue'
import PresetField from '@renderer/components/control-modal/PresetField.vue'
import type { VoiceFxOptions } from '@renderer/components/control-modal/VoiceFxFields.vue'
import VoiceFxFields from '@renderer/components/control-modal/VoiceFxFields.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useAddons } from '@renderer/composables/useAddons'
import { useAddonSwitch } from '@renderer/composables/useAddonSwitch'
import type { ControlEditor } from '@renderer/composables/useControlEditor'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import { unnamedOptions } from '@renderer/utils/valueNames'
import type { BooleanEnumControl, BooleanGroupControl, ControlType, EnumControl, IntifacePatternControl, IntifaceToyControl } from '@toolkitosc/shared-ui'
import { isOpenShockType } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const props = defineProps<{ editor: ControlEditor }>()
const emit = defineEmits<{ nameValues: [] }>()
const { model, type, addresses, presetId, openShockAvailable, intiface, shockerList } = props.editor

const { offAddonForControlType } = useAddons()
const { setAddon } = useAddonSwitch()
const addonOff = computed(() => (type.value ? offAddonForControlType(type.value) : undefined))

type Choice = { value: ControlType['type']; label: string }
const FAMILIES: { label: string; items: Choice[] }[] = [
  {
    label: 'Shown as',
    items: [
      { value: 'boolean', label: 'Toggle' },
      { value: 'button', label: 'Button' }
    ]
  },
  {
    label: 'Shown as',
    items: [
      { value: 'enum', label: 'Options' },
      { value: 'step-enum', label: 'Previous / next' }
    ]
  },
  {
    label: 'How strong and how long',
    items: [
      { value: 'open-shock-fixed', label: 'Same' },
      { value: 'open-shock-shocker', label: 'Random' },
      { value: 'open-shock-choice', label: 'Viewers pick' }
    ]
  }
]
const family = computed(() => FAMILIES.find(({ items }) => items.some((item) => item.value === type.value)))
const familyType = computed<ControlType['type']>({
  get: () => type.value!,
  set: (value) => {
    const options = model.value.options
    const enums = [type.value, value].every((t) => t === 'enum' || t === 'step-enum')

    type.value = value
    if (enums && options) model.value.options = options
  }
})
const hasParameter = computed(() => ['boolean', 'button', 'enum', 'step-enum', 'slider'].includes(type.value ?? ''))

const { get } = useOscMessages()
const { byAddress } = usePickableParameters()
const sliderOnInt = computed(() => type.value === 'slider' && byAddress.value.get(model.value.inputAddress ?? '')?.kind === 'Int')

const turnIntoOptions = (): void => {
  const inputAddress = model.value.inputAddress ?? ''

  type.value = 'enum'
  Object.assign(model.value, { inputAddress, options: unnamedOptions(Number(get<number>(inputAddress, 0))) })
  emit('nameValues')
}

const autoWidth = computed(() => {
  if (type.value === 'bhaptics' || type.value === 'owo') return 'Always 2×2, with room for the body.'
  if (type.value === 'voice-fx') return 'Automatic: 1 cell, or 2 for All in one.'

  return 'Automatic: 2 cells, or 2×2 above 8 options.'
})

const sizeable = computed(() => !['enum', 'boolean-enum', 'intiface-pattern', 'bhaptics', 'owo', 'voice-fx'].includes(model.value.type ?? ''))

const tileWidth = computed<'normal' | 'wide'>({
  get: () => (model.value.size === 'wide' ? 'wide' : 'normal'),
  set: (value) => (model.value.size = value === 'wide' ? 'wide' : undefined)
})

const booleanGroupInputs = computed<BooleanGroupControl['inputs']>({
  get: () => (model.value.inputs as BooleanGroupControl['inputs'] | undefined) ?? [],
  set: (value) => (model.value.inputs = value)
})
const booleanEnumInputs = computed<BooleanEnumControl['inputs']>({
  get: () => (model.value.inputs as BooleanEnumControl['inputs'] | undefined) ?? [],
  set: (value) => (model.value.inputs = value)
})
const enumOptions = computed<EnumControl['options']>({
  get: () => model.value.options ?? [],
  set: (value) => (model.value.options = value)
})
const actuators = computed<IntifaceToyControl['actuators']>({
  get: () => model.value.actuators ?? [],
  set: (value) => (model.value.actuators = value)
})
const toyMax = computed(() => Math.round((model.value.maxIntensity ?? 1) * 100))

const setToyMax = (value: number | number[] | undefined): void => {
  if (typeof value === 'number') model.value.maxIntensity = value < 100 ? value / 100 : undefined
}

const allowedPatterns = computed<IntifacePatternControl['allowedPatterns']>({
  get: () => model.value.allowedPatterns ?? [],
  set: (value) => (model.value.allowedPatterns = value)
})
const viewerPatterns = computed<IntifacePatternControl['viewerPatterns']>({
  get: () => model.value.viewerPatterns,
  set: (value) => (model.value.viewerPatterns = value)
})

const bhapticsOptions = computed<BhapticsOptions>({
  get: () => ({
    positions: model.value.positions ?? ['VestFront', 'VestBack'],
    grid: model.value.grid ?? 'motors',
    spread: model.value.spread ?? 'soft',
    maxIntensity: model.value.maxIntensity ?? 0.6,
    pulseMs: model.value.pulseMs ?? 400,
    maxHoldMs: model.value.maxHoldMs ?? 10_000,
    effects: model.value.effects ?? []
  }),
  set: (value) => Object.assign(model.value, value)
})

const owoOptions = computed<OwoOptions>({
  get: () => ({
    muscles: model.value.muscles ?? [],
    maxIntensity: model.value.maxIntensity ?? 0.3,
    maxDurationMs: model.value.maxDurationMs ?? 500,
    sensations: model.value.sensations ?? ['tap'],
    cooldown: model.value.cooldown ?? 2000,
    signedInOnly: model.value.signedInOnly ?? true
  }),
  set: (value) => Object.assign(model.value, value)
})

const voiceFxOptions = computed<VoiceFxOptions>({
  get: () => ({
    kind: model.value.kind ?? 'toggle',
    effect: model.value.effect ?? 'muffled',
    level: model.value.level ?? 0.7,
    seconds: model.value.seconds ?? 20,
    cooldown: model.value.cooldown ?? 30,
    effects: (model.value.effects ?? []) as VoiceFxOptions['effects']
  }),
  set: (value) => Object.assign(model.value, value)
})
</script>

<template>
  <UAlert
    v-if="addonOff"
    color="warning"
    variant="subtle"
    icon="i-lucide-puzzle"
    :title="`${addonOff.name} is off`"
    description="This control is kept, but it's hidden from viewers and does nothing until you turn the add-on back on."
    :actions="[{ label: `Turn on ${addonOff.name}`, icon: 'i-lucide-power', color: 'neutral', variant: 'subtle', onClick: () => void setAddon(addonOff!, true) }]"
  />

  <UFormField
    v-if="family"
    :label="family.label"
  >
    <SegmentedControl
      v-model="familyType"
      :items="family.items"
      :aria-label="family.label"
      class="w-fit"
    />
  </UFormField>

  <UAlert
    v-if="sliderOnInt"
    color="warning"
    variant="subtle"
    icon="i-lucide-list"
    title="A slider can't reach every value"
    description="This parameter is a whole number, one per choice. A slider only gets to 0 and 1."
    :actions="[{ label: 'Turn into options', icon: 'i-lucide-list', color: 'neutral', variant: 'subtle', onClick: turnIntoOptions }]"
  />

  <UFormField
    v-if="hasParameter"
    label="Parameter"
  >
    <AddressSelect
      v-model="model.inputAddress"
      :addresses="addresses"
    />
  </UFormField>
  <UCheckbox
    v-if="type === 'boolean' || type === 'button'"
    v-model="model.reverse"
    label="Reverse"
    :description="type === 'boolean' ? 'On sends false, off sends true.' : 'A press sends false, then true.'"
  />
  <UFormField
    v-if="type === 'enum' || type === 'step-enum'"
    label="Options"
    description="Viewers only see the options that have a name."
    :ui="{ container: 'grid gap-2' }"
  >
    <UButton
      icon="i-lucide-tags"
      variant="subtle"
      block
      class="min-h-11"
      :disabled="!model.inputAddress"
      @click="emit('nameValues')"
    >
      Name the values one by one
    </UButton>
    <EnumOptionsField
      v-model="enumOptions"
      :address="model.inputAddress"
    />
  </UFormField>

  <BooleanGroupFields
    v-if="type === 'boolean-group'"
    v-model:inputs="booleanGroupInputs"
  />
  <BooleanEnumFields
    v-if="type === 'boolean-enum'"
    v-model:inputs="booleanEnumInputs"
  />

  <template v-if="isOpenShockType(type) || type === 'open-shock-hold'">
    <UAlert
      v-if="!openShockAvailable && !addonOff"
      color="warning"
      variant="subtle"
      icon="i-lucide-shield-off"
      title="OpenShock unavailable"
      description="No valid OpenShock API key is set. Add one in Settings; until then this control is unavailable to everyone."
    />
    <OpenShockHoldFields
      v-if="type === 'open-shock-hold'"
      v-model:shockers="model.shockers"
      v-model:max-intensity="model.maxIntensity"
      v-model:max-hold-ms="model.maxHoldMs"
      :shocker-list="shockerList"
    />
    <OpenShockFields
      v-else
      v-model:mode="model.mode"
      v-model:warn="model.warn"
      v-model:shockers="model.shockers"
      v-model:intensity="model.intensity"
      v-model:duration="model.duration"
      v-model:cooldown="model.cooldown"
      :type="type"
      :shocker-list="shockerList"
    />
  </template>

  <template v-if="type === 'intiface-toy' || type === 'intiface-pattern'">
    <UAlert
      v-if="!intiface.available.value && !addonOff"
      color="warning"
      variant="subtle"
      icon="i-lucide-shield-off"
      title="Intiface unavailable"
      description="Not connected to Intiface. Turn it on in Settings; until then this control is unavailable to everyone."
    />
    <IntifaceFields
      v-model:actuators="actuators"
      :devices="intiface.devices.value"
      :known-devices="intiface.knownDevices.value"
    />
    <UFormField
      v-if="type === 'intiface-toy'"
      :label="`Highest intensity: ${toyMax}%`"
      description="For everyone, you included. A profile can go lower for viewers."
    >
      <USlider
        :model-value="toyMax"
        :min="5"
        :max="100"
        :step="1"
        aria-label="Highest intensity"
        @update:model-value="setToyMax"
      />
    </UFormField>
    <IntifacePatternFields
      v-if="type === 'intiface-pattern'"
      v-model:allowed-patterns="allowedPatterns"
      v-model:viewer-patterns="viewerPatterns"
    />
  </template>

  <BhapticsFields
    v-if="type === 'bhaptics'"
    v-model="bhapticsOptions"
  />
  <OwoFields
    v-if="type === 'owo'"
    v-model="owoOptions"
  />
  <VoiceFxFields
    v-if="type === 'voice-fx'"
    v-model="voiceFxOptions"
  />
  <PresetField
    v-if="type === 'preset'"
    v-model="presetId"
  />

  <UFormField
    label="Tile width"
    :description="sizeable ? undefined : autoWidth"
  >
    <SegmentedControl
      v-if="sizeable"
      v-model="tileWidth"
      aria-label="Tile width"
      class="w-fit"
      :items="[
        { value: 'normal', label: '1 cell' },
        { value: 'wide', label: '2 cells' }
      ]"
    />
  </UFormField>
</template>
