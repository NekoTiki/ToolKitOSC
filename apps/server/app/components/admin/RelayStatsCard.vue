<script setup lang="ts">
// How busy share pages were over the range: the most hosts and viewers online at once per day,
// viewers joining, and messages rate limited.
interface RelayDay {
  day: string
  peakHosts: number
  peakViewers: number
  joins: number
  appJoins: number
  rateLimited: number
}

const props = defineProps<{ days: number }>()

const { redirectIfUnauthorized } = useAdminApi()

const { data, error } = await useFetch<{ days: RelayDay[] }>('/api/admin/relay-stats', { query: { days: toRef(props, 'days') } })

if (error.value) await redirectIfUnauthorized(error.value)

const rows = computed(() => data.value?.days ?? [])
const maxViewers = computed(() => Math.max(1, ...rows.value.map((row) => row.peakViewers)))

const sum = (key: 'joins' | 'appJoins' | 'rateLimited'): number => rows.value.reduce((total, row) => total + row[key], 0)

const dayLabel = (day: string): string => new Date(day).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' })
const tooltip = (row: RelayDay): { label: string; value: string }[] => [
  { label: 'Most viewers at once', value: formatCount(row.peakViewers) },
  { label: 'Most hosts at once', value: formatCount(row.peakHosts) },
  { label: 'Joined on the website', value: formatCount(row.joins - row.appJoins) },
  { label: 'Joined from the app', value: formatCount(row.appJoins) }
]

const totals = computed(() => [
  { label: 'Most hosts at once', value: Math.max(0, ...rows.value.map((row) => row.peakHosts)) },
  { label: 'Most viewers at once', value: Math.max(0, ...rows.value.map((row) => row.peakViewers)) },
  { label: 'Joined on the website', value: sum('joins') - sum('appJoins') },
  { label: 'Joined from the app', value: sum('appJoins') },
  { label: 'Messages rate limited', value: sum('rateLimited') }
])
</script>

<template>
  <UCard :ui="{ body: 'grid content-start gap-3' }">
    <h2 class="text-base font-semibold text-highlighted">
      Share pages
    </h2>
    <dl class="grid grid-cols-2 gap-x-3 gap-y-2 sm:grid-cols-3">
      <div
        v-for="total in totals"
        :key="total.label"
        class="grid gap-0.5"
      >
        <dt class="text-xs text-muted">
          {{ total.label }}
        </dt>
        <dd class="text-xl font-semibold tabular-nums">
          {{ total.value.toLocaleString('en-US') }}
        </dd>
      </div>
    </dl>
    <div class="grid gap-1.5">
      <span class="text-xs text-muted">Most viewers at once, per day</span>
      <div
        v-if="rows.length"
        class="flex h-14"
        role="img"
        aria-label="Most viewers at once, per day"
      >
        <AdminChartTooltip
          v-for="row in rows"
          :key="row.day"
          :title="dayLabel(row.day)"
          :rows="tooltip(row)"
        >
          <span class="flex flex-1 items-end px-px hover:bg-(--aurora-glass)">
            <i
              class="min-h-px w-full rounded-t bg-secondary"
              :style="{ height: `${(row.peakViewers / maxViewers) * 100}%` }"
            />
          </span>
        </AdminChartTooltip>
      </div>
      <p
        v-else
        class="py-4 text-center text-sm text-muted"
      >
        Nothing in this range.
      </p>
    </div>
  </UCard>
</template>
