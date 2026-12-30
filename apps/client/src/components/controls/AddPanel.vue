<script setup lang="ts">
import AvatarParameterRow from '@renderer/components/controls/AvatarParameterRow.vue'
import ControlSetup from '@renderer/components/controls/ControlSetup.vue'
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import ChoiceCard from '@renderer/components/ui/ChoiceCard.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useAddons } from '@renderer/composables/useAddons'
import { useControls } from '@renderer/composables/useControls'
import { useIntiface } from '@renderer/composables/useIntiface'
import { useOpenShock } from '@renderer/composables/useOpenShock'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import { usePresets } from '@renderer/composables/usePresets'
import { controlsByAddress } from '@renderer/utils/controlAddresses'
import type { ParameterControlType } from '@renderer/utils/parameterControls'
import { controlForParameter, PARAMETER_CONTROL_TYPES } from '@renderer/utils/parameterControls'
import type { PickableParameter } from '@renderer/utils/pickableParameters'
import { matchesParameter } from '@renderer/utils/pickableParameters'
import type { ControlGroup, ControlType } from '@toolkitosc/shared-ui'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

const PAGE = 80
const MAX_CHANGED = 6

const props = defineProps<{ group: ControlGroup | null }>()
const emit = defineEmits<{ close: []; add: [controls: ControlType[], newGroup?: string] }>()

const { parameters, byAddress, changed, clearChanged, listen, refresh } = usePickableParameters()
const { get } = useOscMessages()
const { controls } = useControls()
const { offAddonForControlType } = useAddons()
const { isAvailable: openShockAvailable } = useOpenShock()
const { isAvailable: intifaceAvailable } = useIntiface()
const { presets } = usePresets()

onMounted(() => {
  listen(true)
  void refresh()
})
onBeforeUnmount(() => listen(false))

const tab = ref<'avatar' | 'other'>('avatar')
const query = ref('')
const search = computed(() => query.value.trim().toLowerCase())
const scope = ref<'settings' | 'all'>('settings')
const limit = ref(PAGE)
watch([search, scope], () => (limit.value = PAGE))

const picks = ref<string[]>([])
const openRow = ref('')
const names = ref<Record<string, string>>({})
const types = ref<Record<string, ParameterControlType>>({})
const typeOf = (param: PickableParameter): ParameterControlType => types.value[param.address] ?? PARAMETER_CONTROL_TYPES[param.kind][0]!.value

const usedIn = computed(() => {
  const map = new Map<string, string>()
  for (const group of controls.value) for (const address of controlsByAddress(group.controls).keys()) map.set(address, group.name)

  return map
})

const settingsCount = computed(() => parameters.value.filter((param) => param.setting).length)
const inFilter = (param: PickableParameter): boolean => (search.value ? matchesParameter(param, search.value) : scope.value === 'all' || param.setting)
const changedRows = computed(() =>
  changed.value
    .flatMap((address) => byAddress.value.get(address) ?? [])
    .filter(inFilter)
    .slice(0, MAX_CHANGED)
)
const listed = computed(() => {
  const matching = parameters.value.filter((param) => !changedRows.value.includes(param) && inFilter(param))
  const rank = (param: PickableParameter): number => (usedIn.value.has(param.address) ? 2 : 0) + (param.setting ? 0 : 1)

  return search.value || scope.value === 'settings' ? matching.sort((a, b) => rank(a) - rank(b)) : matching
})
const free = computed(() => listed.value.filter((param) => !usedIn.value.has(param.address)).map((param) => param.address))
const allPicked = computed(() => free.value.length > 0 && free.value.every((address) => picks.value.includes(address)))

const pick = (address: string, on: boolean): void => {
  picks.value = on ? [...picks.value, address] : picks.value.filter((a) => a !== address)
  openRow.value = on ? address : ''
}

const pickAll = (): void => {
  picks.value = allPicked.value ? picks.value.filter((address) => !free.value.includes(address)) : [...new Set([...picks.value, ...free.value])]
  openRow.value = ''
}

watch(parameters, () => (picks.value = picks.value.filter((address) => byAddress.value.has(address))))

const intoNew = ref(!props.group)
const newName = ref('')
watch(
  () => props.group,
  (group) => (intoNew.value = !group)
)
const startNew = (): void => {
  intoNew.value = true
  newName.value ||= query.value.trim()
}

const ready = computed(() => picks.value.filter((address) => !usedIn.value.has(address)))
const addLabel = computed(() => {
  if (!ready.value.length) return 'Tick what you want'
  if (intoNew.value && !newName.value.trim()) return 'Name the new group'

  return `Add ${ready.value.length} ${ready.value.length === 1 ? 'control' : 'controls'}`
})

const addPicked = (): void => {
  const made = ready.value.flatMap((address) => {
    const param = byAddress.value.get(address)

    return param ? [controlForParameter(param, typeOf(param), names.value[address] ?? '', Number(get<number>(address, 0)))] : []
  })

  picks.value = []
  names.value = {}
  types.value = {}
  emit('add', made, intoNew.value ? newName.value.trim() : undefined)
  newName.value = ''
}

interface Choice {
  type: ControlType['type']
  title: string
  icon: string
  description: string
  off?: string
}
const choices = computed(() =>
  (
    [
      { type: 'boolean-group', title: 'One switch, several toggles', icon: 'i-lucide-layers', description: 'Turns several parameters on and off together' },
      { type: 'boolean-enum', title: 'Options from toggles', icon: 'i-lucide-git-fork', description: 'Outfit 1, Outfit 2… where each one is its own toggle' },
      { type: 'preset', title: 'Preset', icon: 'i-lucide-play', description: 'Bring back a saved look in one tap', off: presets.value.length ? undefined : 'Create a preset first' },
      {
        type: 'open-shock-fixed',
        title: 'Shock',
        icon: 'material-symbols:electric-bolt',
        description: 'The same each time, random, or chosen by viewers',
        off: openShockAvailable.value ? undefined : 'Add an OpenShock API key in Settings'
      },
      {
        type: 'open-shock-hold',
        title: 'Hold to vibrate',
        icon: 'i-lucide-waves',
        description: 'The shocker vibrates for as long as they hold it · Beta',
        off: openShockAvailable.value ? undefined : 'Add an OpenShock API key in Settings'
      },
      { type: 'intiface-toy', title: 'Toy', icon: 'mdi:vibrate', description: 'Vibration strength', off: intifaceAvailable.value ? undefined : "Intiface isn't connected" },
      { type: 'intiface-pattern', title: 'Toy pattern', icon: 'i-lucide-audio-waveform', description: 'Pick a vibration pattern', off: intifaceAvailable.value ? undefined : "Intiface isn't connected" },
      { type: 'voice-fx', title: 'Voice effect', icon: 'i-lucide-audio-lines', description: 'Viewers put an effect on your voice · Beta' },
      { type: 'bhaptics', title: 'bHaptics', icon: 'i-lucide-shirt', description: 'Viewers draw on your vest, head or arms · Beta' },
      { type: 'owo', title: 'OWO', icon: 'i-lucide-zap', description: 'Viewers fire a muscle on your OWO Skin · Beta' }
    ] satisfies Choice[] as Choice[]
  ).filter((choice) => !offAddonForControlType(choice.type))
)
const setup = ref<Choice | null>(null)

const addOther = (control: ControlType): void => {
  setup.value = null
  emit('add', [control])
}
</script>

<template>
  <ControlSetup
    v-if="setup"
    :key="setup.type"
    :type="setup.type"
    :title="setup.title"
    :group-name="group?.name"
    @add="addOther"
    @back="setup = null"
    @close="emit('close')"
  />
  <SidePanel
    v-else
    title="Add controls"
    @close="emit('close')"
  >
    <template #top>
      <SegmentedControl
        v-model="tab"
        aria-label="What to add"
        :items="[
          { value: 'avatar', label: 'Your avatar' },
          { value: 'other', label: 'Other controls' }
        ]"
        class="w-full *:flex-1"
      />
      <template v-if="tab === 'avatar'">
        <UInput
          v-model="query"
          icon="i-lucide-search"
          :placeholder="`Search all ${parameters.length} parameters`"
          aria-label="Search every parameter"
          class="w-full"
        />
        <div class="flex min-h-11 items-center gap-1.5">
          <span
            v-if="search"
            class="text-[13px] text-muted"
          >{{ changedRows.length + listed.length }} found</span>
          <template v-else>
            <UButton
              v-for="item in [
                { value: 'settings', label: 'Settings', count: settingsCount, title: 'What VRChat saves for this avatar' },
                { value: 'all', label: 'Everything', count: parameters.length, title: 'Every parameter this avatar takes' }
              ] as const"
              :key="item.value"
              :color="scope === item.value ? 'primary' : 'neutral'"
              variant="subtle"
              class="min-h-11"
              :aria-pressed="scope === item.value"
              :title="item.title"
              @click="scope = item.value"
            >
              {{ item.label }}
              <span class="text-secondary tabular-nums">{{ item.count }}</span>
            </UButton>
          </template>
          <UButton
            v-if="free.length > 1 && (search || scope === 'settings')"
            variant="ghost"
            class="ml-auto min-h-11"
            @click="pickAll"
          >
            {{ allPicked ? 'Untick' : 'Tick' }} {{ free.length }}
          </UButton>
        </div>
      </template>
    </template>

    <template v-if="tab === 'avatar'">
      <p class="well flex items-center gap-3 rounded-field px-3.5 py-2.5 text-[13px] text-muted">
        <span class="size-2.5 shrink-0 rounded-full bg-success" />
        Not sure which is which? Press a value to try it, or change it in VRChat and it comes to the top.
      </p>
      <div v-if="changedRows.length">
        <div class="flex items-center justify-between">
          <b class="text-[13px] font-medium">Just changed in VRChat</b>
          <UButton
            color="neutral"
            variant="ghost"
            class="min-h-11"
            @click="clearChanged"
          >
            Clear
          </UButton>
        </div>
        <AvatarParameterRow
          v-for="param in changedRows"
          :key="param.address"
          :param="param"
          :used-in="usedIn.get(param.address)"
          :open="openRow === param.address"
          :picked="picks.includes(param.address)"
          :name="names[param.address] ?? param.label"
          :type="typeOf(param)"
          @update:picked="pick(param.address, $event)"
          @update:name="names[param.address] = $event"
          @update:type="types[param.address] = $event"
        />
        <div class="mt-3 h-px bg-(--ui-border)" />
      </div>
      <div>
        <AvatarParameterRow
          v-for="param in listed.slice(0, limit)"
          :key="param.address"
          :param="param"
          :used-in="usedIn.get(param.address)"
          :open="openRow === param.address"
          :picked="picks.includes(param.address)"
          :name="names[param.address] ?? param.label"
          :type="typeOf(param)"
          @update:picked="pick(param.address, $event)"
          @update:name="names[param.address] = $event"
          @update:type="types[param.address] = $event"
        />
        <UButton
          v-if="listed.length > limit"
          color="neutral"
          variant="outline"
          block
          class="mt-2 min-h-11"
          @click="limit += PAGE"
        >
          Show more ({{ listed.length - limit }} left)
        </UButton>
        <p
          v-if="!changedRows.length && !listed.length"
          class="py-2 text-[13px] text-muted"
        >
          {{ search ? 'Nothing on this avatar matches.' : 'Nothing here. Look in Everything.' }}
        </p>
      </div>
    </template>

    <template v-else>
      <ChoiceCard
        v-for="choice in choices"
        :key="choice.type"
        :title="choice.title"
        :description="choice.description"
        :icon="choice.icon"
        :disabled="!!choice.off"
        :disabled-reason="choice.off"
        @click="setup = choice"
      />
      <p class="text-[13px] text-muted">
        Add-ons you turned off aren't listed.
      </p>
    </template>

    <template
      v-if="tab === 'avatar'"
      #footer
    >
      <div class="flex items-center gap-1.5">
        <span class="text-[13px] font-medium">Into</span>
        <UButton
          v-if="group"
          :color="intoNew ? 'neutral' : 'primary'"
          variant="subtle"
          class="min-h-11 min-w-0 flex-1 justify-center"
          :aria-pressed="!intoNew"
          @click="intoNew = false"
        >
          <span class="truncate">{{ group.name }}</span>
        </UButton>
        <UButton
          icon="i-lucide-folder-plus"
          :color="intoNew ? 'primary' : 'neutral'"
          variant="subtle"
          class="min-h-11 min-w-0 flex-1 justify-center"
          :aria-pressed="intoNew"
          @click="startNew"
        >
          New group
        </UButton>
      </div>
      <UInput
        v-if="intoNew"
        v-model="newName"
        placeholder="Name the new group"
        aria-label="New group name"
        class="w-full"
      />
      <UButton
        block
        size="lg"
        class="min-h-12"
        :disabled="!ready.length || (intoNew && !newName.trim())"
        @click="addPicked"
      >
        {{ addLabel }}
      </UButton>
    </template>
  </SidePanel>
</template>
