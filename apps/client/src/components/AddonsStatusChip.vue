<script setup lang="ts">
import type { StatusTone } from '@renderer/components/layout/StatusChip.vue'
import type { Addon, AddonState } from '@renderer/composables/useAddons'
import { ADDON_ICON, ADDON_SETUP, useAddons } from '@renderer/composables/useAddons'
import { useCompact } from '@renderer/composables/useCompact'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

// The top bar's Add-ons chip: one dot per add-on that's on, the chip itself in the worst of their
// tones, and a popover (opened by a tap, never hover) listing each one's status. A row opens that
// add-on's settings.
const { addons } = useAddons()
const { compact } = useCompact()
const router = useRouter()

const open = ref(false)

const TONE: Record<AddonState, StatusTone> = { ok: 'success', busy: 'warning', warn: 'warning', error: 'error', off: 'muted' }
const RANK: StatusTone[] = ['error', 'warning', 'success', 'muted']

const DOT: Record<StatusTone, string> = {
  success: 'bg-success shadow-[0_0_6px_var(--ui-success)]',
  warning: 'bg-warning shadow-[0_0_6px_var(--ui-warning)]',
  error: 'bg-error',
  muted: 'bg-(--ui-text-dimmed)'
}

const enabled = computed(() => addons.value.filter((addon) => addon.enabled))

const needsYou = (addon: Addon): boolean => addon.status.state === 'warn' || addon.status.state === 'error'
const rows = computed(() => (compact.value ? enabled.value.filter(needsYou) : enabled.value))
const tiles = computed(() => (compact.value ? enabled.value.filter((addon) => !needsYou(addon)) : []))

const counts = computed(() =>
  (['success', 'warning', 'error', 'muted'] as const)
    .map((dot) => ({ dot, count: enabled.value.filter((addon) => TONE[addon.status.state] === dot).length }))
    .filter(({ count }) => count)
)

const tone = computed<StatusTone>(() => RANK.find((t) => enabled.value.some((addon) => TONE[addon.status.state] === t)) ?? 'muted')

const summary = computed(() => {
  const needYou = enabled.value.filter((addon) => TONE[addon.status.state] !== 'success').length

  return needYou ? `${needYou} of ${enabled.value.length} add-ons need a look` : `${enabled.value.length} add-ons, all fine`
})

const go = (to: string): void => {
  open.value = false
  void router.push(to)
}

const openAddon = (addon: Addon): void => go(ADDON_SETUP[addon.id] ?? '/settings/addons')
</script>

<template>
  <UPopover
    v-if="enabled.length"
    v-model:open="open"
    :content="{ align: 'end', collisionPadding: 8 }"
  >
    <StatusChip
      icon="i-lucide-puzzle"
      label="Add-ons"
      :tone="tone"
      :title="summary"
    >
      <span
        v-if="compact"
        class="flex items-center gap-2"
        aria-hidden="true"
      >
        <span
          v-for="{ dot, count } in counts"
          :key="dot"
          class="flex items-center gap-1 font-mono"
        >
          <span
            class="size-2 rounded-full"
            :class="DOT[dot]"
          />
          {{ count }}
        </span>
      </span>
      <span
        v-else
        class="flex items-center gap-1"
        aria-hidden="true"
      >
        <span
          v-for="addon in enabled"
          :key="addon.id"
          class="size-2 rounded-full"
          :class="[DOT[TONE[addon.status.state]], addon.status.state === 'busy' && 'animate-pulse']"
        />
      </span>
    </StatusChip>

    <template #content>
      <div class="flex max-h-(--reka-popover-content-available-height) w-80 flex-col gap-2 p-2">
        <div class="grid min-h-0 gap-1 overflow-y-auto">
          <button
            v-for="addon in rows"
            :key="addon.id"
            type="button"
            class="grid min-h-13 cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 rounded-md px-3 py-2 text-left transition-colors hover:bg-elevated"
            @click="openAddon(addon)"
          >
            <span
              class="size-2.5 rounded-full"
              :class="[DOT[TONE[addon.status.state]], addon.status.state === 'busy' && 'animate-pulse']"
            />
            <span class="grid min-w-0">
              <b class="truncate text-sm font-semibold text-highlighted">{{ addon.name }}</b>
              <small
                class="truncate text-xs"
                :class="addon.status.state === 'error' ? 'text-error' : 'text-muted'"
              >{{ addon.status.text }}</small>
            </span>
            <UIcon
              name="i-lucide-chevron-right"
              class="size-4 text-muted"
            />
          </button>
          <div
            v-if="tiles.length"
            class="grid grid-cols-3 gap-1.5"
          >
            <button
              v-for="addon in tiles"
              :key="addon.id"
              type="button"
              class="relative grid min-h-20 cursor-pointer content-center justify-items-center gap-1.5 rounded-md bg-elevated/50 px-0.5 py-2 text-center transition-colors hover:bg-elevated"
              :title="`${addon.name}: ${addon.status.text}`"
              :aria-label="`${addon.name}: ${addon.status.text}`"
              @click="openAddon(addon)"
            >
              <UIcon
                :name="ADDON_ICON[addon.id] ?? 'i-lucide-puzzle'"
                class="size-6 text-default"
              />
              <span class="w-full truncate text-xs font-medium text-highlighted">{{ addon.name }}</span>
              <span
                class="absolute top-2 right-2 size-2 rounded-full"
                :class="[DOT[TONE[addon.status.state]], addon.status.state === 'busy' && 'animate-pulse']"
              />
            </button>
          </div>
        </div>
        <UButton
          icon="i-lucide-settings-2"
          color="neutral"
          variant="subtle"
          block
          class="shrink-0 rounded-2xl"
          @click="go('/settings/addons')"
        >
          Manage add-ons
        </UButton>
      </div>
    </template>
  </UPopover>
</template>
