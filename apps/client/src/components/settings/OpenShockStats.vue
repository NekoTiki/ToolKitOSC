<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import type { OpenShockStats } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { Mode, ModeTotal, Period } from '@renderer/utils/openShockStats'
import { byMode, countOf, firstDay } from '@renderer/utils/openShockStats'
import { SHOCK_MODES } from '@toolkitosc/shared-ui'
import { useLocalStorage } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

const shown = useLocalStorage('openShock_showStats', false)
const period = ref<Period>('week')
const stats = ref<OpenShockStats | null>(null)
const loading = ref(false)
const problem = ref('')

const PERIODS: { value: Period; label: string }[] = [
  { value: 'today', label: 'Today' },
  { value: 'week', label: '7 days' },
  { value: 'month', label: '30 days' },
  { value: 'all', label: 'All time' }
]
const COLORS: Record<Mode, string> = { Shock: 'bg-error', Vibrate: 'bg-info', Sound: 'bg-warning' }

let latest = 0

const load = async (): Promise<void> => {
  const request = ++latest

  loading.value = true
  problem.value = ''
  try {
    const result = await api.openShockStats(Intl.DateTimeFormat().resolvedOptions().timeZone, firstDay(period.value))

    if (request === latest) stats.value = result
  } catch (error) {
    if (request === latest) problem.value = String(error)
  } finally {
    if (request === latest) loading.value = false
  }
}

watch(
  [shown, period],
  () => {
    if (shown.value) void load()
    else stats.value = null
  },
  { immediate: true }
)

const totals = computed(() => byMode(stats.value?.totals ?? []))
const total = computed(() => totals.value.reduce((sum, { count }) => sum + count, 0))
const shocks = computed(() => totals.value.find(({ mode }) => mode === 'Shock'))
const shockers = computed(() =>
  (stats.value?.shockers ?? [])
    .map((shocker) => ({ id: shocker.shockerId ?? 'deleted', name: shocker.shockerName ?? 'Deleted shockers', count: countOf(shocker.stats) }))
    .filter(({ count }) => count > 0)
    .sort((a, b) => b.count - a.count)
)

const named = ({ mode, count }: ModeTotal): string => `${count.toLocaleString()} ${SHOCK_MODES[mode].noun}${count === 1 ? '' : 's'}`
const lasted = (seconds: number): string => (seconds < 90 ? `${Math.round(seconds)} s` : `${Math.round(seconds / 60)} min`)
const details = (item: ModeTotal): string => {
  const strength = item.mode === 'Sound' ? '' : ` · average ${Math.round(item.average)}% · strongest ${item.strongest}%`

  return `${lasted(item.seconds)} in total${strength}`
}
</script>

<template>
  <FormSection
    title="Stats"
    description="What your shockers received, as OpenShock counts it. Everything your viewers send counts as you."
  >
    <template #actions>
      <USwitch
        v-model="shown"
        label="Show"
      />
    </template>
    <template v-if="shown">
      <div class="flex flex-wrap items-center gap-2">
        <SegmentedControl
          v-model="period"
          :items="PERIODS"
          aria-label="Period"
        />
        <UButton
          class="min-h-10"
          icon="i-lucide-refresh-cw"
          color="neutral"
          variant="ghost"
          aria-label="Refresh"
          :loading="loading"
          @click="load"
        />
      </div>
      <p
        v-if="problem"
        class="text-sm text-warning"
      >
        Couldn't load your stats: {{ problem }}
      </p>
      <p
        v-else-if="!total"
        class="text-sm text-muted"
      >
        {{ loading ? 'Loading…' : 'Nothing in this period.' }}
      </p>
      <div
        v-else
        class="grid gap-3 transition-opacity"
        :class="{ 'opacity-60': loading }"
      >
        <div class="flex h-5 gap-0.5 overflow-hidden rounded-md">
          <UTooltip
            v-for="item in totals"
            :key="item.mode"
            :ui="{ content: 'h-auto px-3 py-2' }"
          >
            <span
              class="min-w-1.5"
              :class="COLORS[item.mode]"
              :style="{ flexGrow: item.count, flexBasis: 0 }"
              role="img"
              :aria-label="`${named(item)}, ${details(item)}`"
            />
            <template #content>
              <div class="grid gap-0.5 text-[13px]">
                <b class="font-semibold text-highlighted">{{ named(item) }}</b>
                <span class="text-muted">{{ details(item) }}</span>
              </div>
            </template>
          </UTooltip>
        </div>
        <div class="flex flex-wrap gap-x-4 gap-y-1 text-sm">
          <span
            v-for="item in totals"
            :key="item.mode"
            class="flex items-center gap-1.5 text-highlighted"
          >
            <span
              class="size-2.5 rounded-full"
              :class="COLORS[item.mode]"
            />
            {{ named(item) }}
          </span>
        </div>
        <p
          v-if="shocks"
          class="text-sm text-muted"
        >
          Shocks: average <b class="font-medium text-highlighted">{{ Math.round(shocks.average) }}%</b>, strongest
          <b class="font-medium text-highlighted">{{ shocks.strongest }}%</b>
        </p>
        <div class="flex flex-wrap gap-2 text-[13px]">
          <span
            v-for="shocker in shockers"
            :key="shocker.id"
            class="rounded-field bg-(--aurora-well) px-3 py-1.5 text-muted"
          >{{ shocker.name }} <b class="font-semibold text-highlighted tabular-nums">{{ shocker.count.toLocaleString() }}</b></span>
        </div>
      </div>
    </template>
  </FormSection>
</template>
