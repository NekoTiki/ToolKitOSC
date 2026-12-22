<script setup lang="ts">
import AddressListToggle from '@renderer/components/control-modal/AddressListToggle.vue'
import type { FilterableParameter } from '@renderer/composables/usePresets'
import { usePresets } from '@renderer/composables/usePresets'
import { isNoisyAddress } from '@renderer/utils/addressFilter'
import type { PresetParameter } from '@toolkitosc/shared-ui'
import { computed, ref } from 'vue'

defineProps<{ lanes: number }>()

const parameters = defineModel<PresetParameter[]>('parameters', { required: true })

const { filterableParameters, setExcluded, currentValue } = usePresets()

const showAll = ref(false)

const includedAddresses = computed(() => new Set(parameters.value.map((p) => p.address)))

// virtualize below: an avatar's full parameter list can run into the hundreds, same reasoning as
// every other potentially-long list in this app (see pages/ParametersPage.vue).
const availableParameters = computed<FilterableParameter[]>(() =>
  filterableParameters.value
    .filter((param) => !includedAddresses.value.has(param.address))
    .filter((param) => showAll.value || (!param.excluded && !isNoisyAddress(param.name)))
)

const add = (param: FilterableParameter): void => {
  parameters.value = [
    ...parameters.value,
    { address: param.address, name: param.name, kind: param.kind, value: currentValue(param.address) ?? false }
  ]
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <AddressListToggle v-model="showAll" />

    <p
      v-if="!availableParameters.length"
      class="text-sm text-muted"
    >
      Nothing left to add{{ showAll ? '' : ' - try "Show raw address list" for noisy/excluded parameters' }}.
    </p>

    <UScrollArea
      v-else
      :items="availableParameters"
      :virtualize="{ lanes, estimateSize: 44, skipMeasurement: true, overscan: 6 }"
      class="h-80 @4xl:h-auto @4xl:min-h-0 @4xl:flex-1"
      :ui="{ item: lanes > 1 ? 'h-11 pr-6 pb-2' : 'h-11 pb-2' }"
    >
      <template #default="{ item: parameter }">
        <div class="flex items-center gap-2">
          <div class="min-w-0 grow">
            <p class="truncate text-sm font-medium">
              {{ parameter.name }}
            </p>
            <p class="truncate text-xs text-muted">
              {{ parameter.address }}
              <span v-if="!parameter.captured">- not seen yet</span>
            </p>
          </div>
          <UButton
            :icon="parameter.excluded ? 'i-lucide-eye' : 'i-lucide-eye-off'"
            color="neutral"
            variant="outline"
            size="sm"
            :title="parameter.excluded ? 'Re-include this address avatar-wide' : 'Exclude this address avatar-wide from future presets'"
            @click="setExcluded(parameter.address, !parameter.excluded)"
          />
          <UButton
            icon="i-lucide-plus"
            color="primary"
            variant="subtle"
            size="sm"
            @click="add(parameter)"
          >
            Add
          </UButton>
        </div>
      </template>
    </UScrollArea>
  </div>
</template>

<style scoped></style>
