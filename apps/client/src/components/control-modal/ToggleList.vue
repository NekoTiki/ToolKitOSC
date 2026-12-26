<script setup lang="ts">
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import { matchesParameter } from '@renderer/utils/pickableParameters'
import { computed, ref } from 'vue'

const FOUND = 5

const model = defineModel<string[]>({ required: true })
const { parameters, byAddress } = usePickableParameters()
const query = ref('')

const chosen = computed(() =>
  model.value.map((address) => {
    const name = address.replace('/avatar/parameters/', '')

    return byAddress.value.get(address) ?? { address, name, label: name }
  })
)

const found = computed(() => {
  const search = query.value.trim().toLowerCase()
  if (!search) return []

  return parameters.value
    .filter((param) => param.kind === 'Bool' && !model.value.includes(param.address) && matchesParameter(param, search))
    .sort((a, b) => Number(b.setting) - Number(a.setting))
})
</script>

<template>
  <div class="grid gap-2">
    <div
      v-for="param in chosen"
      :key="param.address"
      class="flex items-center gap-2 rounded-field border border-primary/40 bg-primary/12 py-1 pr-1 pl-3"
    >
      <span class="grid min-w-0 flex-1">
        <b class="truncate text-sm font-medium text-highlighted">{{ param.label }}</b>
        <span class="truncate font-mono text-[11.5px] text-muted">{{ param.name }}</span>
      </span>
      <UButton
        icon="i-lucide-x"
        color="neutral"
        variant="ghost"
        class="size-11 justify-center"
        :aria-label="`Remove ${param.label}`"
        @click="model = model.filter((address) => address !== param.address)"
      />
    </div>
    <UInput
      v-model="query"
      icon="i-lucide-search"
      placeholder="Search toggles to add"
      aria-label="Search toggles to add"
      class="w-full"
    />
    <button
      v-for="param in found.slice(0, FOUND)"
      :key="param.address"
      type="button"
      class="flex min-h-12 cursor-pointer items-center gap-3 rounded-field px-3 text-left transition-colors hover:bg-elevated"
      @click="model = [...model, param.address]"
    >
      <UIcon
        name="i-lucide-plus"
        class="size-4.5 shrink-0 text-primary"
      />
      <span class="grid min-w-0 flex-1">
        <b class="truncate text-sm font-medium text-highlighted">{{ param.label }}</b>
        <span class="truncate font-mono text-[11.5px] text-muted">{{ param.name }}</span>
      </span>
    </button>
    <p
      v-if="query.trim() && found.length !== Math.min(found.length, FOUND)"
      class="text-[13px] text-muted"
    >
      {{ found.length - FOUND }} more match. Keep typing to narrow it down.
    </p>
    <p
      v-else-if="query.trim() && !found.length"
      class="text-[13px] text-muted"
    >
      No toggle matches.
    </p>
  </div>
</template>
