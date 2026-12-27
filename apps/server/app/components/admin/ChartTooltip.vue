<script setup lang="ts">
defineProps<{ title: string; rows: { label: string; value: string }[]; color?: string }>()
</script>

<template>
  <UTooltip
    :delay-duration="0"
    disable-hoverable-content
    :content="{ side: 'top' }"
    :ui="{ content: 'grid h-auto max-w-72 gap-0.5 rounded-md bg-default px-2.5 py-2 text-xs shadow-lg' }"
  >
    <slot />
    <template #content>
      <b class="flex items-center gap-1.5 text-highlighted">
        <i
          v-if="color"
          class="size-2 rounded-xs"
          :style="{ background: color }"
        />{{ title }}
      </b>
      <span
        v-for="row in rows"
        :key="row.label"
        class="flex justify-between gap-4 text-muted"
      >{{ row.label }}<span class="text-default tabular-nums">{{ row.value }}</span></span>
    </template>
  </UTooltip>
</template>
