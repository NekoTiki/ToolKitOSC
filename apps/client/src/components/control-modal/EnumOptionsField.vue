<script setup lang="ts">
import IconSelectMenu from '@renderer/components/IconSelectMenu.vue'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import type { EnumControl } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const props = defineProps<{ address?: string }>()
const options = defineModel<EnumControl['options']>({ required: true })

const { get } = useOscMessages()
const { send } = usePickableParameters()
const current = computed(() => (props.address ? get<number | null>(props.address, null) : null))

const sortedOptions = computed(() => [...options.value].sort((a, b) => a.value - b.value))

const addOption = (): void => {
  const nextValue = Math.max(-1, ...options.value.map((option) => option.value)) + 1

  options.value = [...options.value, { name: '', value: nextValue, icon: '' }]
}

const removeOption = (value: number): void => {
  options.value = options.value.filter((option) => option.value !== value)
}
</script>

<template>
  <div
    v-for="option in sortedOptions"
    :key="option.value"
    class="well grid gap-2 rounded-field p-2.5"
  >
    <div class="flex items-center gap-2">
      <span class="min-w-6 text-center font-mono text-sm text-secondary">{{ option.value }}</span>
      <UInput
        v-model="option.name"
        class="min-w-0 flex-1"
        placeholder="Name this option"
        :aria-label="`Name for value ${option.value}`"
      />
      <UButton
        v-if="address"
        :color="current === option.value ? 'primary' : 'neutral'"
        variant="subtle"
        class="min-h-11"
        :aria-label="`Try value ${option.value}`"
        @click="send(address, option.value)"
      >
        Try
      </UButton>
    </div>
    <div class="flex gap-2">
      <IconSelectMenu
        v-model="option.icon"
        class="min-w-0 flex-1"
        @keyup.backspace="option.icon = ''"
      />
      <UButton
        icon="i-lucide-trash-2"
        color="error"
        variant="ghost"
        :aria-label="`Delete value ${option.value}`"
        @click="removeOption(option.value)"
      />
    </div>
  </div>
  <UButton
    icon="i-lucide-plus"
    color="neutral"
    variant="outline"
    block
    class="min-h-11"
    @click="addOption"
  >
    Add an option
  </UButton>
</template>
