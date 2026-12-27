<script setup lang="ts">
import { usePresets } from '@renderer/composables/usePresets'
import type { PresetParameter } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const parameter = defineModel<PresetParameter>({ required: true })

defineEmits<{ (e: 'remove'): void }>()

const { isExcluded, setExcluded } = usePresets()

const excluded = computed(() => isExcluded(parameter.value.address))

const numberValue = computed({
  get: () => Number(parameter.value.value ?? 0),
  set: (val: number) => (parameter.value.value = val)
})

const boolValue = computed({
  get: () => Boolean(parameter.value.value),
  set: (val: boolean) => (parameter.value.value = val)
})
</script>

<template>
  <div class="flex items-center gap-2">
    <div class="min-w-0 grow">
      <p class="truncate text-sm font-medium">
        {{ parameter.name }}
      </p>
      <p class="truncate text-xs text-muted">
        {{ parameter.address }}
      </p>
    </div>

    <USwitch
      v-if="parameter.kind === 'Bool'"
      v-model="boolValue"
    />
    <UInput
      v-else
      v-model.number="numberValue"
      type="number"
      :step="parameter.kind === 'Int' ? 1 : 'any'"
      class="w-28"
    />

    <button
      type="button"
      class="grid size-7 shrink-0 cursor-pointer place-items-center rounded-full border border-default text-default transition-colors hover:bg-(--aurora-glass)"
      :class="excluded ? 'bg-(--aurora-glass)' : 'bg-(--aurora-well)'"
      :title="excluded ? 'Excluded avatar-wide - re-include it in future presets' : 'Exclude this address avatar-wide from future presets'"
      :aria-label="excluded ? `Re-include ${parameter.name}` : `Exclude ${parameter.name}`"
      @click="setExcluded(parameter.address, !excluded)"
    >
      <UIcon
        :name="excluded ? 'i-lucide-eye-off' : 'i-lucide-eye'"
        class="size-4"
      />
    </button>

    <button
      type="button"
      class="grid size-7 shrink-0 cursor-pointer place-items-center rounded-full border border-error/50 text-error transition-colors hover:bg-error/10"
      :aria-label="`Remove ${parameter.name}`"
      @click="$emit('remove')"
    >
      <UIcon
        name="i-lucide-trash-2"
        class="size-4"
      />
    </button>
  </div>
</template>

<style scoped></style>
