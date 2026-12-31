<script setup lang="ts">
import { computed, onBeforeUnmount, provide, ref, watch } from 'vue'

import { toyHoldLabel, useToyHolds } from '../composables/useToyHolds'
import type { CommandWithoutIds, ControlLimits, ControlType, LastUser, ViewerGroupInfo } from '../types/controls'
import { hasUnnamed } from '../utils/optionNames'
import ControlBhaptics from './ControlBhaptics.vue'
import ControlBoolean from './ControlBoolean.vue'
import ControlBooleanEnum from './ControlBooleanEnum.vue'
import ControlBooleanGroup from './ControlBooleanGroup.vue'
import ControlEnum from './ControlEnum.vue'
import ControlIntifacePattern from './ControlIntifacePattern.vue'
import ControlIntifaceToy from './ControlIntifaceToy.vue'
import ControlOpenShock from './ControlOpenShock.vue'
import ControlOpenShockHold from './ControlOpenShockHold.vue'
import ControlOpenShockPick from './ControlOpenShockPick.vue'
import ControlOwo from './ControlOwo.vue'
import ControlPreset from './ControlPreset.vue'
import ControlSlider from './ControlSlider.vue'
import ControlStepEnum from './ControlStepEnum.vue'
import ControlVoiceFx from './ControlVoiceFx.vue'
import type { TileBadge } from './tileBadges'
import { TILE_BADGES } from './tileBadges'

type Props = {
  lastUser?: LastUser
  control: ControlType
  offline?: boolean
  blocked?: string
  // Blocking states (viewer side): the tile can't be used at all.
  locked?: boolean
  unavailable?: boolean
  // The active profile's limits (viewer side): blocked options can't be picked, sliders stop at the
  // range.
  limits?: ControlLimits
  // The viewer group that lets this viewer use more of the control than everyone else (viewer side).
  viaGroup?: Pick<ViewerGroupInfo, 'name' | 'color'>
  // Informational states (host side): the host can still use the tile, but viewers can't.
  lockedIndicator?: boolean
  unavailableIndicator?: boolean
  limitedIndicator?: boolean
  showUnnamed?: boolean
  // Toy Pattern on the share page: whether this viewer can record their own pattern (see
  // ControlIntifacePattern.vue), and whether the one playing is theirs.
  patternMaker?: 'allowed' | 'sign-in'
  minePattern?: boolean
  // Share page: this viewer isn't signed in with Discord, so controls kept to signed-in viewers
  // are blocked. Absent (the host's own tiles): nothing is.
  signedOut?: boolean
}

const props = defineProps<Props>()
const emit = defineEmits<{
  (e: 'command', command: CommandWithoutIds): void
  (e: 'free'): void
  (e: 'ask'): void
  (e: 'make-pattern'): void
}>()

// Every control type that can go unavailable has its own reason, shown on the tile itself.
const UNAVAILABLE_REASON: Partial<Record<ControlType['type'], string>> = {
  'open-shock-shocker': "OpenShock isn't set up",
  'open-shock-fixed': "OpenShock isn't set up",
  'open-shock-choice': "OpenShock isn't set up",
  'open-shock-hold': "OpenShock isn't set up",
  'intiface-toy': 'Intiface or its toys are offline',
  'intiface-pattern': 'Intiface or its toys are offline',
  preset: 'This preset no longer exists',
  bhaptics: "bHaptics Player isn't connected",
  owo: "The OWO app isn't connected",
  'voice-fx': 'Voice effects are off'
}

const unavailableReason = computed(
  () => props.control.unavailableReason ?? UNAVAILABLE_REASON[props.control.type] ?? 'Not available right now'
)

const { holds, asking } = useToyHolds()
const hold = computed(() => holds.value[props.control.id])

const now = ref(Date.now())
let clock: ReturnType<typeof setInterval> | undefined

watch(
  () => hold.value?.endsAt,
  (endsAt) => {
    clearInterval(clock)
    now.value = Date.now()
    if (endsAt) clock = setInterval(() => (now.value = Date.now()), 1000)
  },
  { immediate: true }
)

onBeforeUnmount(() => clearInterval(clock))

provide(
  TILE_BADGES,
  computed<TileBadge[]>(() => [
    ...(props.lockedIndicator ? [{ key: 'locked', icon: 'i-lucide-lock', label: 'Locked for viewers by the active profile', tone: 'warning' as const }] : []),
    ...(props.limitedIndicator && !props.lockedIndicator
      ? [{ key: 'limited', icon: 'i-lucide-sliders-horizontal', label: 'Limited for viewers by the active profile', tone: 'info' as const }]
      : []),
    ...(props.unavailableIndicator && !props.lockedIndicator
      ? [{ key: 'unavailable', icon: 'i-lucide-shield-off', label: `${unavailableReason.value}, so viewers can't use it`, tone: 'warning' as const }]
      : []),
    ...(props.showUnnamed && (props.control.type === 'enum' || props.control.type === 'step-enum') && hasUnnamed(props.control.options)
      ? [{ key: 'unnamed', icon: 'i-lucide-tag', label: 'Needs names: viewers only see the options that have one', tone: 'warning' as const }]
      : []),
    ...(hold.value?.canFree ? [{ key: 'hold', icon: 'i-lucide-hand', label: `${hold.value.by} is using this. Press to free it for others`, tone: 'info' as const, action: () => emit('free') }] : []),
    ...(props.viaGroup ? [{ key: 'via-group', color: props.viaGroup.color, label: `You can use more of this as part of ${props.viaGroup.name}` }] : []),
    ...(props.lastUser ? [{ key: 'last-user', avatar: props.lastUser.avatar, label: `Last used by ${props.lastUser.displayName}` }] : [])
  ])
)

// Locked/unavailable/offline tiles show a hatched scrim with the reason at the bottom, instead of
// the old full black cover - the tile's name and state stay readable underneath.
const blocker = computed<{ icon: string; label: string; held?: boolean } | null>(() => {
  if (props.offline) return { icon: 'i-lucide-wifi-off', label: 'Host offline' }
  if (props.blocked) return { icon: 'i-lucide-map-pin-off', label: props.blocked }
  if (props.locked) return { icon: 'i-lucide-lock', label: 'Locked' }
  if (props.unavailable) return { icon: 'i-lucide-shield-off', label: unavailableReason.value }
  if (hold.value && !hold.value.canFree) return { icon: 'i-lucide-hand', label: toyHoldLabel(hold.value, now.value), held: true }

  return null
})

const askLabel = computed(() => {
  if (!blocker.value?.held || hold.value?.barred || hold.value?.sync || !asking.value.allowed) return ''
  if (asking.value.asked === props.control.id) return 'Asked the host'
  if (asking.value.asked) return ''

  return asking.value.refused ? 'Not this time' : 'Ask the host'
})
</script>

<template>
  <div
    class="relative isolate h-full w-full"
    :class="{ grayscale: offline || blocked }"
  >
    <control-boolean
      v-if="control.type === 'boolean'"
      :icon="control.icon"
      :title="control.name"
      :reverse="control.reverse"
      :address="control.inputAddress"
      @update:value="$emit('command', { type: 'boolean', value: $event })"
    />
    <control-boolean-group
      v-else-if="control.type === 'boolean-group'"
      :icon="control.icon"
      :title="control.name"
      :inputs="control.inputs.map((c) => ({ address: c.inputAddress }))"
      @update:value="$emit('command', { type: 'boolean-group', value: $event })"
    />
    <control-boolean-enum
      v-else-if="control.type === 'boolean-enum'"
      :icon="control.icon"
      :title="control.name"
      :items="control.inputs"
      :disabled-options="limits?.disabledOptions"
      @update:value="$emit('command', { type: 'boolean-enum', value: $event })"
    />
    <control-enum
      v-else-if="control.type === 'enum'"
      :icon="control.icon"
      :title="control.name"
      :address="control.inputAddress"
      :items="control.options"
      :show-unnamed="showUnnamed"
      :disabled-options="limits?.disabledOptions"
      @update:value="$emit('command', { type: 'enum', value: $event })"
    />
    <control-slider
      v-else-if="control.type === 'slider'"
      :title="control.name"
      :icon="control.icon"
      :address="control.inputAddress"
      :limits="limits"
      @update:value="$emit('command', { type: 'slider', value: $event })"
    />
    <control-step-enum
      v-else-if="control.type === 'step-enum'"
      :icon="control.icon"
      :title="control.name"
      :address="control.inputAddress"
      :items="control.options"
      :show-unnamed="showUnnamed"
      @update:value="$emit('command', { type: 'step-enum', value: $event })"
    />
    <control-open-shock
      v-else-if="control.type === 'open-shock-shocker'"
      :control-id="control.id"
      :title="control.name"
      :mode="control.mode"
      :intensity="control.intensity"
      :duration="control.duration"
      @run="$emit('command', { type: 'open-shock-shocker' })"
    />
    <control-open-shock-pick
      v-else-if="control.type === 'open-shock-fixed' || control.type === 'open-shock-choice'"
      :control-id="control.id"
      :title="control.name"
      :mode="control.mode"
      :choice="control.type === 'open-shock-choice'"
      :intensity="control.intensity"
      :duration="control.duration"
      :wide="control.size === 'wide'"
      @run="$emit('command', { type: control.type, ...$event })"
    />
    <control-open-shock-hold
      v-else-if="control.type === 'open-shock-hold'"
      :control="control"
      @command="$emit('command', $event)"
    />
    <control-intiface-toy
      v-else-if="control.type === 'intiface-toy'"
      :control-id="control.id"
      :title="control.name"
      :icon="control.icon"
      :limits="limits"
      :max-intensity="control.maxIntensity"
      @update:value="$emit('command', { type: 'intiface-toy', value: $event })"
    />
    <control-intiface-pattern
      v-else-if="control.type === 'intiface-pattern'"
      :control-id="control.id"
      :title="control.name"
      :icon="control.icon"
      :patterns="control.allowedPatterns"
      :disabled-options="limits?.disabledOptions"
      :pattern-maker="control.viewerPatterns?.enabled ? patternMaker : undefined"
      :mine="minePattern"
      @update:value="$emit('command', { type: 'intiface-pattern', value: $event })"
      @make="$emit('make-pattern')"
    />
    <control-preset
      v-else-if="control.type === 'preset'"
      :title="control.name"
      :icon="control.icon"
      @run="$emit('command', { type: 'preset' })"
    />
    <control-preset
      v-else-if="control.type === 'button'"
      :title="control.name"
      :icon="control.icon"
      action="Press"
      @run="$emit('command', { type: 'button' })"
    />
    <control-bhaptics
      v-else-if="control.type === 'bhaptics'"
      :control="control"
      :limits="limits"
      @command="$emit('command', $event)"
    />
    <control-owo
      v-else-if="control.type === 'owo'"
      :control="control"
      :limits="limits"
      :signed-out="signedOut"
      @command="$emit('command', $event)"
    />
    <control-voice-fx
      v-else-if="control.type === 'voice-fx'"
      :control="control"
      :limits="limits"
      @command="$emit('command', $event)"
    />

    <div
      v-if="blocker"
      class="absolute inset-0 z-20 flex cursor-not-allowed flex-col items-start justify-end gap-2 rounded-panel bg-black/45 bg-[repeating-linear-gradient(135deg,transparent_0_10px,rgb(255_255_255/0.05)_10px_20px)] p-(--tile-pad)"
      @click.stop
    >
      <button
        v-if="askLabel"
        type="button"
        class="flex min-h-10 max-w-full items-center gap-1.5 rounded-full bg-primary px-2.5 text-[13px] font-semibold text-inverted enabled:cursor-pointer enabled:hover:bg-primary/85 disabled:bg-black/70 disabled:text-muted"
        :disabled="askLabel !== 'Ask the host'"
        @click="$emit('ask')"
      >
        <UIcon
          name="i-lucide-bell-ring"
          class="size-4 shrink-0"
        />
        <span class="truncate">{{ askLabel }}</span>
      </button>
      <span class="flex max-w-full min-w-0 items-center gap-1.5 rounded-full bg-black/60 px-2.5 py-1 text-xs font-medium text-warning">
        <UIcon
          :name="blocker.icon"
          class="size-3.5 shrink-0"
        />
        <span class="truncate">{{ blocker.label }}</span>
      </span>
    </div>

    <!-- Paused: avatar touch is driving this toy. Unlike the blockers above, the tile still takes
    input (the scrim lets clicks through), and it doesn't say why. -->
    <div
      v-if="control.paused && !blocker"
      class="pointer-events-none absolute inset-0 z-10 flex items-end rounded-panel bg-black/30 p-(--tile-pad)"
    >
      <span class="flex items-center gap-1.5 rounded-full bg-black/55 px-2.5 py-1 text-xs font-medium text-muted">
        <UIcon
          name="i-lucide-pause"
          class="size-3.5 shrink-0"
        />
        Paused
      </span>
    </div>
  </div>
</template>
