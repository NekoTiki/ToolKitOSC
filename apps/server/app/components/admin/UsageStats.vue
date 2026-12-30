<script setup lang="ts">
import { formatDuration } from '@toolkitosc/shared-ui'

import type { ControlStatsResult, StatsResult } from '~/types/adminStats'

// KPI tiles plus the usage charts, shared by the Overview (every host) and a user's page
// (just them): generations per day, AI providers, and controls by type.
const props = defineProps<{ ai: StatsResult | null | undefined; controls: ControlStatsResult | null | undefined; days: number; dailyTitle: string }>()

const { labelFor: controlTypeLabel } = useControlTypeLabels()

const num = formatCount

const kpis = computed(() => {
  const success = props.ai?.totalSuccess ?? 0
  const failure = props.ai?.totalFailure ?? 0

  return [
    { icon: 'i-lucide-circle-check', label: 'Successful generations', value: success, note: `last ${props.days} days` },
    {
      icon: 'i-lucide-circle-x',
      label: 'Failed generations',
      value: failure,
      note: success + failure ? `${Math.round((failure / (success + failure)) * 100)}% failure rate` : 'no generations'
    },
    { icon: 'i-lucide-layout-grid', label: 'Controls configured', value: props.controls?.totalControls ?? 0, note: 'latest snapshot per avatar' },
    { icon: 'i-lucide-zap', label: 'Control activations', value: props.controls?.totalActivations ?? 0, note: `last ${props.days} days` }
  ]
})

const providers = computed(() =>
  [...(props.ai?.byProvider ?? [])]
    .map((row) => ({ ...row, label: row.providerLabel ?? row.provider ?? 'Unknown', value: row.success + row.failure }))
    .filter((row) => row.value)
    .sort((a, b) => b.value - a.value)
)
const providerBar = computed(() => stackedRows(providers.value))
const providerList = computed(() =>
  providers.value.map((row, i) => ({
    label: row.label,
    color: (providerBar.value[i] ?? providerBar.value.at(-1)!).color,
    value: row.value,
    rate: `${Math.round((row.success / row.value) * 100)}%`,
    time: row.avgDurationMs === null ? '—' : formatDuration(row.avgDurationMs, 1)
  }))
)

const controlRows = computed(() => {
  const configured = new Map(props.controls?.inventory.map((row) => [row.type, row.count]))
  const used = new Map(props.controls?.activationByType.map((row) => [row.type, row.count]))
  const types = [...new Set([...configured.keys(), ...used.keys()])].sort(
    (a, b) => (configured.get(b) ?? 0) - (configured.get(a) ?? 0) || (used.get(b) ?? 0) - (used.get(a) ?? 0)
  )
  const rowsOf = (counts: Map<string, number>) => stackedRows(types.map((type) => ({ label: controlTypeLabel(type), value: counts.get(type) ?? 0 })))

  return { configured: rowsOf(configured), used: rowsOf(used) }
})
</script>

<template>
  <div class="grid grid-cols-2 gap-3 sm:grid-cols-[repeat(auto-fill,minmax(190px,1fr))]">
    <div
      v-for="kpi in kpis"
      :key="kpi.label"
      class="grid gap-1 rounded-field glass p-4"
    >
      <small class="flex items-center gap-1.5 text-[12.5px] text-muted">
        <UIcon
          :name="kpi.icon"
          class="size-3.5"
        />{{ kpi.label }}
      </small>
      <b class="text-3xl leading-tight font-semibold text-highlighted tabular-nums">{{ num(kpi.value) }}</b>
      <span class="text-xs text-muted">{{ kpi.note }}</span>
    </div>
  </div>

  <div class="grid gap-3.5 lg:grid-cols-2">
    <AdminDailyGenerationsChart
      :title="dailyTitle"
      :daily="ai?.daily ?? []"
      :days="days"
    />

    <UCard :ui="{ body: 'grid content-start gap-3' }">
      <h2 class="text-base font-semibold text-highlighted">
        By provider
      </h2>
      <AdminStackedBar
        :rows="providerBar"
        label="Generations by provider"
        :legend="false"
      />
      <table
        v-if="providerList.length"
        class="w-full text-[13px]"
      >
        <thead class="text-xs text-muted">
          <tr>
            <th class="pb-1 text-left font-normal">
              Provider
            </th>
            <th class="pb-1 text-right font-normal">
              Requests
            </th>
            <th class="pb-1 text-right font-normal">
              Success
            </th>
            <th class="pb-1 text-right font-normal">
              Avg time
            </th>
          </tr>
        </thead>
        <tbody class="tabular-nums">
          <tr
            v-for="row in providerList"
            :key="row.label"
          >
            <td class="py-0.5">
              <span class="flex items-center gap-1.5">
                <i
                  class="size-2.5 shrink-0 rounded-[3px]"
                  :style="{ background: row.color }"
                />{{ row.label }}
              </span>
            </td>
            <td class="text-right">
              {{ num(row.value) }}
            </td>
            <td class="text-right">
              {{ row.rate }}
            </td>
            <td class="text-right">
              {{ row.time }}
            </td>
          </tr>
        </tbody>
      </table>
    </UCard>

    <UCard
      class="lg:col-span-2"
      :ui="{ body: 'grid content-start gap-3' }"
    >
      <h2 class="text-base font-semibold text-highlighted">
        Controls by type
      </h2>
      <div class="grid gap-x-4 gap-y-1.5 sm:grid-cols-[auto_minmax(0,1fr)] sm:items-center sm:gap-y-2.5">
        <span class="text-[13px] text-muted">Configured</span>
        <AdminStackedBar
          :rows="controlRows.configured"
          label="Controls configured, by type"
          :legend="false"
        />
        <span class="text-[13px] text-muted">Activated</span>
        <AdminStackedBar
          :rows="controlRows.used"
          label="Activations, by type"
          :legend="false"
        />
      </div>
      <ul class="grid grid-cols-2 gap-x-4 gap-y-2 text-[13px] md:grid-cols-4">
        <li
          v-for="(row, i) in controlRows.configured"
          :key="row.label"
          class="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-1.5"
        >
          <i
            class="size-2.5 rounded-[3px]"
            :style="{ background: row.color }"
          />
          <span class="truncate">{{ row.label }}</span>
          <small class="col-start-2 text-xs text-muted tabular-nums">{{ num(row.value) }} configured · {{ num(controlRows.used[i]!.value) }} used</small>
        </li>
      </ul>
    </UCard>
  </div>
</template>
