<script setup lang="ts">
import ToggleList from '@renderer/components/control-modal/ToggleList.vue'
import type { BooleanGroupControl } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const inputs = defineModel<BooleanGroupControl['inputs']>('inputs', { required: true })

const addresses = computed<string[]>({
  get: () => inputs.value.map((input) => input.inputAddress).filter(Boolean),
  set: (value) => (inputs.value = value.map((inputAddress) => inputs.value.find((input) => input.inputAddress === inputAddress) ?? { inputAddress }))
})
</script>

<template>
  <UFormField label="Toggles">
    <ToggleList v-model="addresses" />
  </UFormField>
</template>
