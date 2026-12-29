<script setup lang="ts">
import CheckChip from '@renderer/components/ui/CheckChip.vue'

defineProps<{ shockerList: { label: string; value: string }[]; notes: string[] }>()

const shockers = defineModel<string[]>()

const toggleShocker = (id: string, on: boolean): void => {
  const rest = (shockers.value ?? []).filter((shocker) => shocker !== id)

  shockers.value = on ? [...rest, id] : rest
}
</script>

<template>
  <UFormField
    label="Shockers"
    required
  >
    <div
      v-if="shockerList.length"
      class="flex flex-wrap gap-2"
    >
      <CheckChip
        v-for="shocker in shockerList"
        :id="`shocker-${shocker.value}`"
        :key="shocker.value"
        :label="shocker.label"
        :model-value="shockers?.includes(shocker.value) ?? false"
        @update:model-value="toggleShocker(shocker.value, $event)"
      />
    </div>
    <p
      v-else
      class="text-sm text-muted"
    >
      No shockers found on your OpenShock account.
    </p>
    <ul
      v-if="notes.length"
      class="mt-2 grid gap-1 text-[13px] text-warning"
    >
      <li
        v-for="note in notes"
        :key="note"
        class="flex items-start gap-1.5"
      >
        <UIcon
          name="i-lucide-triangle-alert"
          class="mt-0.5 size-3.5 shrink-0"
        />
        {{ note }}
      </li>
    </ul>
  </UFormField>
</template>
