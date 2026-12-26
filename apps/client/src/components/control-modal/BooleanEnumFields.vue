<script setup lang="ts">
import ToggleList from '@renderer/components/control-modal/ToggleList.vue'
import IconSelectMenu from '@renderer/components/IconSelectMenu.vue'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import type { ToggleState } from '@renderer/utils/toggleOptions'
import { newOption, togglesOf, toggleState, withToggle } from '@renderer/utils/toggleOptions'
import type { BooleanEnumControl } from '@toolkitosc/shared-ui'
import { computed, ref } from 'vue'

type Option = BooleanEnumControl['inputs'][number]

const inputs = defineModel<Option[]>('inputs', { required: true })
const { byAddress } = usePickableParameters()

const picked = ref(togglesOf(inputs.value))

const toggles = computed<string[]>({
  get: () => picked.value,
  set: (value) => {
    const removed = picked.value.filter((address) => !value.includes(address))
    const added = value.filter((address) => !picked.value.includes(address))

    picked.value = value
    inputs.value = inputs.value.map((option, index) => {
      const kept = removed.reduce((o, address) => withToggle(o, address, 'leave'), option)

      return added.reduce((o, address) => withToggle(o, address, value.indexOf(address) === index ? 'on' : 'off'), kept)
    })
  }
})

const STATES: Record<ToggleState, { label: string; next: ToggleState }> = {
  on: { label: 'On', next: 'off' },
  off: { label: 'Off', next: 'leave' },
  leave: { label: 'Leave alone', next: 'on' }
}

const labelOf = (address: string): string => byAddress.value.get(address)?.label ?? address.replace('/avatar/parameters/', '')

const change = (index: number, patch: Partial<Option>): void => {
  inputs.value = inputs.value.map((option, i) => (i === index ? { ...option, ...patch } : option))
}

const cycle = (index: number, address: string): void => {
  const option = inputs.value[index]!

  change(index, withToggle(option, address, STATES[toggleState(option, address)].next))
}
</script>

<template>
  <UFormField
    label="Toggles"
    description="The toggles these options switch between."
  >
    <ToggleList v-model="toggles" />
  </UFormField>
  <UFormField
    label="Options"
    :description="toggles.length ? 'Press On, Off or Leave alone to change what an option does to a toggle.' : undefined"
    :ui="{ container: 'grid gap-2' }"
  >
    <div
      v-for="(option, index) in inputs"
      :key="option.id"
      class="well grid gap-2 rounded-field p-2.5"
    >
      <div class="flex gap-2">
        <UInput
          :model-value="option.name"
          :placeholder="`Option ${index + 1}`"
          :aria-label="`Name of option ${index + 1}`"
          class="min-w-0 flex-1"
          @update:model-value="change(index, { name: String($event) })"
        />
        <UButton
          icon="i-lucide-trash-2"
          color="error"
          variant="ghost"
          :aria-label="`Delete option ${index + 1}`"
          @click="inputs = inputs.filter((_, i) => i !== index)"
        />
      </div>
      <IconSelectMenu
        :model-value="option.icon"
        class="w-full"
        @update:model-value="change(index, { icon: $event })"
      />
      <div
        v-for="address in toggles"
        :key="address"
        class="flex items-center gap-2"
      >
        <span class="min-w-0 flex-1 truncate text-sm">{{ labelOf(address) }}</span>
        <UButton
          :color="toggleState(option, address) === 'on' ? 'primary' : 'neutral'"
          variant="subtle"
          class="min-h-11 min-w-28 justify-center"
          :aria-label="`${labelOf(address)}: ${STATES[toggleState(option, address)].label}, press to change`"
          @click="cycle(index, address)"
        >
          {{ STATES[toggleState(option, address)].label }}
        </UButton>
      </div>
    </div>
    <UButton
      icon="i-lucide-plus"
      color="neutral"
      variant="outline"
      block
      class="min-h-11"
      @click="inputs = [...inputs, newOption(toggles, inputs.length)]"
    >
      Add an option
    </UButton>
  </UFormField>
</template>
