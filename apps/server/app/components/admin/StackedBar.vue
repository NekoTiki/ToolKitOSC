<script setup lang="ts">
import type { StackedRow } from '~/utils/stackedRows'

const props = withDefaults(defineProps<{ rows: StackedRow[]; label: string; legend?: boolean }>(), { legend: true })

const total = computed(() => props.rows.reduce((sum, row) => sum + row.value, 0))
const parts = computed(() =>
  props.rows.filter((row) => row.value > 0).map((row) => ({ ...row, share: Math.round((row.value / total.value) * 100) }))
)
</script>

<template>
  <div
    v-if="total"
    class="grid gap-2.5"
  >
    <div
      class="flex h-7 gap-0.5"
      role="img"
      :aria-label="`${label}. ${parts.map((part) => `${part.label}: ${formatCount(part.value)}, ${part.share}%`).join('; ')}`"
    >
      <span
        v-for="part in parts"
        :key="part.label"
        class="flex min-w-0.5 items-center rounded-sm text-xs font-semibold text-[#061012]"
        :style="{ flex: `${part.value} 1 0`, background: part.color }"
        :title="part.title"
      >
        <span
          v-if="part.share >= 14"
          class="pl-2"
        >{{ part.share }}%</span>
      </span>
    </div>
    <ul
      v-if="legend"
      class="flex flex-wrap gap-x-4 gap-y-1.5 text-[13px]"
    >
      <li
        v-for="row in rows"
        :key="row.label"
        class="flex items-center gap-1.5"
        :title="row.title"
      >
        <i
          class="size-2.5 shrink-0 rounded-[3px]"
          :style="{ background: row.color }"
        />
        {{ row.label }}
        <span class="text-muted tabular-nums">{{ formatCount(row.value) }}</span>
      </li>
    </ul>
  </div>
  <p
    v-else
    class="py-3 text-center text-sm text-muted"
  >
    Nothing in this range.
  </p>
</template>
