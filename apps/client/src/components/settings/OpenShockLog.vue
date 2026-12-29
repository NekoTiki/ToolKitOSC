<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import type { OpenShockLogEntry } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { logKey, mergeLogs } from '@renderer/utils/openShockLog'
import { formatDuration, SHOCK_MODES } from '@toolkitosc/shared-ui'
import { onBeforeUnmount, onMounted, ref } from 'vue'

defineProps<{ live: boolean }>()

const entries = ref<OpenShockLogEntry[]>([])
const loading = ref(true)
const problem = ref('')

const listening = api.onOpenShockLog((added) => (entries.value = mergeLogs(added, entries.value)))

onMounted(async () => {
  try {
    entries.value = mergeLogs(entries.value, await api.openShockHistory())
  } catch (error) {
    problem.value = String(error)
  } finally {
    loading.value = false
  }
})

onBeforeUnmount(() => void listening.then((stop) => stop()))

const COLORS = { Shock: 'text-error', Vibrate: 'text-info', Sound: 'text-warning', Stop: 'text-muted' }
const look = (mode: OpenShockLogEntry['mode']): { label: string; icon: string } => (mode === 'Stop' ? { label: 'Stop', icon: 'i-lucide-octagon-x' } : SHOCK_MODES[mode])

const what = ({ mode, intensity, duration }: OpenShockLogEntry): string => {
  if (mode === 'Stop') return 'Stop'

  const time = formatDuration(duration)

  return mode === 'Sound' ? `Beep · ${time}` : `${intensity}% · ${time}`
}

const time = (at: string): string => {
  const date = new Date(at)
  const today = date.toDateString() === new Date().toDateString()

  return date.toLocaleString([], { hour: '2-digit', minute: '2-digit', second: '2-digit', ...(today ? {} : { day: 'numeric', month: 'short' }) })
}

const source = (entry: OpenShockLogEntry): string => {
  if (entry.live) return 'Live control'

  return entry.ours ? '' : (entry.via ?? 'Outside ToolKitOSC')
}
</script>

<template>
  <FormSection
    title="Live"
    description="Everything your shockers receive, from any app or share link, with the strength OpenShock really sent."
  >
    <template #actions>
      <span class="flex items-center gap-1.5 text-[13px] text-muted">
        <span
          class="size-2 rounded-full"
          :class="live ? 'bg-success' : 'bg-warning'"
        />
        {{ live ? 'Following' : 'Reconnecting…' }}
      </span>
    </template>
    <p
      v-if="problem"
      class="text-sm text-warning"
    >
      Couldn't load what happened before: {{ problem }}
    </p>
    <p
      v-if="!entries.length"
      class="text-sm text-muted"
    >
      {{ loading ? 'Loading…' : 'Nothing yet.' }}
    </p>
    <ul
      v-else
      class="-mr-2 grid max-h-96 divide-y divide-(--ui-border) overflow-y-auto pr-2"
    >
      <li
        v-for="entry in entries"
        :key="logKey(entry)"
        class="grid min-h-11 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 py-1.5 text-sm"
      >
        <UIcon
          :name="look(entry.mode).icon"
          :class="COLORS[entry.mode]"
          class="size-4.5"
          role="img"
          :aria-label="look(entry.mode).label"
        />
        <div class="grid min-w-0">
          <span class="flex min-w-0 gap-2">
            <b class="truncate font-medium text-highlighted">{{ entry.shocker }}</b>
            <span class="shrink-0 tabular-nums">{{ what(entry) }}</span>
          </span>
          <span class="truncate text-[13px] text-muted">{{ entry.by }}<template v-if="source(entry)"> · {{ source(entry) }}</template></span>
        </div>
        <time
          :datetime="entry.at"
          class="text-[13px] text-muted tabular-nums"
        >{{ time(entry.at) }}</time>
      </li>
    </ul>
  </FormSection>
</template>
