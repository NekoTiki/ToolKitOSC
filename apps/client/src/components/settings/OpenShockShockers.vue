<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import type { OpenShockShocker, OpenShockState } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { SHOCK_MODES } from '@toolkitosc/shared-ui'
import { computed, ref } from 'vue'

const props = defineProps<{ state: OpenShockState }>()

const toast = useToast()
const busy = ref<string | null>(null)

const count = computed(() => props.state.hubs.reduce((sum, hub) => sum + hub.shockers.length, 0))
const canPause = computed(() => props.state.key?.permissions.includes('shockers.pause') ?? true)

const MODES = [
  { key: 'shock', look: SHOCK_MODES.Shock, color: 'text-error' },
  { key: 'vibrate', look: SHOCK_MODES.Vibrate, color: 'text-info' },
  { key: 'sound', look: SHOCK_MODES.Sound, color: 'text-warning' }
] as const

const limits = ({ limits: { intensity, duration } }: OpenShockShocker): string => {
  const parts = [intensity !== null ? `${intensity}%` : '', duration !== null ? `${Number((duration / 1000).toFixed(1))} s` : ''].filter(Boolean)

  return parts.length ? `Up to ${parts.join(' · ')}` : 'No limit'
}

const toggle = async (shocker: OpenShockShocker): Promise<void> => {
  busy.value = shocker.id
  try {
    await api.openShockPause(shocker.id, !shocker.isPaused)
  } catch (error) {
    toast.add({ title: `Could not ${shocker.isPaused ? 'resume' : 'pause'} ${shocker.name}`, description: String(error), color: 'error' })
  } finally {
    busy.value = null
  }
}
</script>

<template>
  <FormSection
    title="Shockers"
    :description="`${count} on this account. Pausing one stops it for every app and share link.`"
  >
    <p
      v-if="!count"
      class="text-sm text-muted"
    >
      No shockers found on this account.
    </p>
    <div
      v-for="hub in state.hubs"
      :key="hub.id"
      class="grid gap-1"
    >
      <div class="flex items-center gap-2 text-[13px] text-muted">
        <span
          v-if="state.live"
          class="size-2 rounded-full"
          :class="state.online.includes(hub.id) ? 'bg-success' : 'bg-(--ui-text-dimmed)'"
        />
        <span class="truncate">{{ hub.name }}</span>
        <span v-if="state.live">· {{ state.online.includes(hub.id) ? 'online' : 'offline' }}</span>
      </div>
      <div class="grid divide-y divide-(--ui-border)">
        <div
          v-for="shocker in hub.shockers"
          :key="shocker.id"
          class="flex min-h-14 flex-wrap items-center gap-x-3 gap-y-1 py-1.5"
        >
          <div class="grid min-w-32 flex-1 gap-0.5">
            <b
              class="truncate font-medium"
              :class="shocker.isPaused ? 'text-muted' : 'text-highlighted'"
            >{{ shocker.name }}</b>
            <span
              class="text-[13px]"
              :class="shocker.isPaused ? 'text-warning' : 'text-muted'"
            >{{ shocker.isPaused ? 'Paused' : limits(shocker) }}</span>
          </div>
          <div class="flex gap-1.5">
            <UTooltip
              v-for="{ key, look, color } in MODES"
              :key="key"
              :text="`${look.label}: ${shocker.permissions[key] ? 'allowed' : 'not allowed on OpenShock'}`"
            >
              <span
                class="grid size-8 place-items-center rounded-md bg-(--aurora-well)"
                :class="shocker.permissions[key] ? color : 'text-dimmed opacity-40'"
                role="img"
                :aria-label="`${look.label}: ${shocker.permissions[key] ? 'allowed' : 'not allowed'}`"
              >
                <UIcon
                  :name="look.icon"
                  class="size-4"
                />
              </span>
            </UTooltip>
          </div>
          <UTooltip
            :disabled="canPause"
            text="Your API key isn't allowed to pause shockers."
          >
            <span>
              <UButton
                class="min-h-10 w-24 justify-center"
                :label="shocker.isPaused ? 'Resume' : 'Pause'"
                :icon="shocker.isPaused ? 'i-lucide-play' : 'i-lucide-pause'"
                color="neutral"
                variant="subtle"
                :disabled="!canPause"
                :loading="busy === shocker.id"
                @click="toggle(shocker)"
              />
            </span>
          </UTooltip>
        </div>
      </div>
    </div>
  </FormSection>
</template>
