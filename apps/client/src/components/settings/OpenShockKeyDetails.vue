<script setup lang="ts">
import type { OpenShockKey, OpenShockKeyRange } from '@renderer/lib/tauri-bridge'
import { computed } from 'vue'

const props = defineProps<{ apiKey: OpenShockKey; warning: string | null }>()

const expiry = computed(() =>
  props.apiKey.validUntil ? new Date(props.apiKey.validUntil).toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' }) : 'Never'
)

const abilities = computed(() =>
  [
    { label: 'Use shockers', permission: 'shockers.use' },
    { label: 'Pause shockers', permission: 'shockers.pause' }
  ].map(({ label, permission }) => ({ label, allowed: props.apiKey.permissions.includes(permission) }))
)

const seconds = (ms: number): string => `${Number((ms / 1000).toFixed(1))} s`
const range = ({ min, max, mode }: OpenShockKeyRange, full: [number, number], show: (value: number) => string): string => {
  if (min <= full[0] && max >= full[1]) return ''

  const span = min <= full[0] ? `up to ${show(max)}` : `${show(min)} to ${show(max)}`

  return mode === 'Lerp' ? `scaled to ${span}` : span
}

const limits = computed(() => {
  const { intensity, duration } = props.apiKey.shockerControl
  const parts = [range(intensity, [0, 100], (value) => `${value}%`), range(duration, [300, 65535], seconds)].filter(Boolean)

  return parts.length ? parts.join(', ') : 'None'
})
</script>

<template>
  <UAlert
    v-if="warning"
    color="warning"
    variant="subtle"
    icon="i-lucide-triangle-alert"
    :title="warning"
    description="Create or change keys in your OpenShock account settings."
  />
  <dl class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-5 gap-y-2 rounded-field bg-(--aurora-well) px-3.5 py-3 text-sm">
    <dt class="text-muted">
      Name
    </dt>
    <dd class="truncate font-medium text-highlighted">
      {{ apiKey.name }}
    </dd>
    <dt class="text-muted">
      Expires
    </dt>
    <dd class="text-highlighted">
      {{ expiry }}
    </dd>
    <dt class="text-muted">
      Allowed to
    </dt>
    <dd class="flex flex-wrap gap-x-4 gap-y-1">
      <span
        v-for="ability in abilities"
        :key="ability.label"
        class="flex items-center gap-1.5"
        :class="ability.allowed ? 'text-highlighted' : 'text-muted line-through'"
      >
        <UIcon
          :name="ability.allowed ? 'i-lucide-check' : 'i-lucide-x'"
          class="size-4"
          :class="{ 'text-success': ability.allowed }"
        />
        {{ ability.label }}
      </span>
    </dd>
    <dt class="text-muted">
      Key limits
    </dt>
    <dd class="text-highlighted">
      {{ limits }}
    </dd>
  </dl>
</template>
