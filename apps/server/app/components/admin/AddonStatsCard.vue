<script setup lang="ts">
import { addonInfo } from '~/types/adminStats'

// Which add-ons the accounts seen in the last 30 days have on, and how many devices they connect.
interface Row {
  addonId: string
  reported: number
  enabled: number
  devices: number
  withDevices: number
}

const { redirectIfUnauthorized } = useAdminApi()

const { data, error } = await useFetch<Row[]>('/api/admin/addon-stats')

if (error.value) await redirectIfUnauthorized(error.value)

const rows = computed(() => data.value ?? [])
// Every app reports every add-on its OS can run, so the most-reported one is how many apps reported.
const apps = computed(() => Math.max(0, ...rows.value.map((row) => row.reported)))

const addons = computed(() =>
  rows.value
    .filter((row) => row.enabled)
    .map((row) => {
      const { name, icon, devices } = addonInfo(row.addonId)

      return {
        id: row.addonId,
        name,
        icon,
        enabled: row.enabled,
        share: Math.round((row.enabled / apps.value) * 100),
        devices: row.withDevices ? `${oneDecimal(row.devices / row.withDevices)} ${devices ?? 'devices'} each` : null
      }
    })
    .sort((a, b) => b.enabled - a.enabled)
)

const oneDecimal = (value: number): string => value.toLocaleString('en-US', { maximumFractionDigits: 1 })
</script>

<template>
  <UCard :ui="{ body: 'grid gap-3' }">
    <h2 class="text-base font-semibold text-highlighted">
      Add-ons on <small class="font-normal text-muted">· {{ formatCount(apps) }} apps, last 30 days</small>
    </h2>
    <ul
      v-if="addons.length"
      class="grid gap-x-6 gap-y-3 sm:grid-cols-2 xl:grid-cols-3"
    >
      <li
        v-for="addon in addons"
        :key="addon.id"
        class="grid gap-1.5 text-[13px]"
      >
        <span class="flex items-center gap-2">
          <UIcon
            :name="addon.icon"
            class="size-4 shrink-0 text-muted"
          />
          <span class="min-w-0 flex-1 truncate">{{ addon.name }}<small
            v-if="addon.devices"
            class="text-xs text-muted"
          > · {{ addon.devices }}</small></span>
          <span class="tabular-nums">{{ formatCount(addon.enabled) }} <small class="text-xs text-muted">{{ addon.share }}%</small></span>
        </span>
        <span class="h-1 overflow-hidden rounded-full bg-secondary/20">
          <i
            class="block h-full rounded-full bg-secondary"
            :style="{ width: `${addon.share}%` }"
          />
        </span>
      </li>
    </ul>
    <p
      v-else
      class="py-3 text-center text-sm text-muted"
    >
      Nothing yet.
    </p>
  </UCard>
</template>
