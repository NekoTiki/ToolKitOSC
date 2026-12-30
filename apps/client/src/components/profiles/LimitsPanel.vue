<script setup lang="ts">
import CappedSlider from '@renderer/components/profiles/CappedSlider.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import type { LimitOptions, LimitSlider } from '@renderer/utils/limitFields'
import { hasRange, limitOptions, limitSliders, rangeTop, shownLimit, viewerPatternsOf, withLimit } from '@renderer/utils/limitFields'
import type { ControlLimits, ControlType } from '@toolkitosc/shared-ui'
import { formatDuration, isOptionDisabled, limitRange } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const props = defineProps<{ control: ControlType; groupId: string; limits?: ControlLimits; groupName?: string }>()
const emit = defineEmits<{ change: [limits: ControlLimits | undefined] }>()

const sliders = computed(() => limitSliders(props.control))
const options = computed(() => limitOptions(props.control))
const patterns = computed(() => viewerPatternsOf(props.control))
const patternsOn = computed(() => !!patterns.value && !props.limits?.noViewerPatterns)
const shownSliders = computed(() => (props.control.type === 'intiface-pattern' && !patternsOn.value ? [] : sliders.value))

const change = (part: ControlLimits): void => emit('change', { ...props.limits, ...part })

const top = computed(() => rangeTop(props.control))

const range = computed(() => {
  const { min, max } = limitRange(props.limits)

  return [Math.round(Math.min(min, top.value) * 100), Math.round(Math.min(max, top.value) * 100)]
})

const setRange = (value: number | number[] | undefined): void => {
  if (!Array.isArray(value) || value.length < 2) return

  const highest = Math.round(top.value * 100)
  const max = Math.max(value[0]!, value[1]!)

  change({ min: Math.min(value[0]!, value[1]!, highest) / 100, max: max >= highest ? undefined : max / 100 })
}

const isCooldown = (slider: LimitSlider): boolean => slider.key === 'minCooldownMs'
const format = (slider: LimitSlider, value: number): string => (slider.key === 'max' ? `${Math.round(value * 100)}%` : formatDuration(value))
const isOwn = (slider: LimitSlider): boolean => shownLimit(slider, props.limits) === (isCooldown(slider) ? slider.min : slider.max)

const hint = (slider: LimitSlider): string => {
  const own = format(slider, isCooldown(slider) ? slider.min : slider.max)
  const wanted = props.limits?.[slider.key]

  if (!isOwn(slider)) return isCooldown(slider) ? `The control waits ${own}` : `The control allows ${own}`
  if (wanted !== undefined && Math.abs(wanted - shownLimit(slider, props.limits)) > 0.0001) return `The control's limit wins over this profile's ${format(slider, wanted)}`

  return "The control's own limit"
}

const setSlider = (slider: LimitSlider, value: number | number[] | undefined): void => {
  if (typeof value === 'number') emit('change', withLimit(slider, props.limits, value))
}

const isBlocked = (key: string | number): boolean => isOptionDisabled(props.limits, key)

const isLastAllowed = (group: LimitOptions, key: string | number): boolean =>
  group.keepOne && !isBlocked(key) && group.items.filter((item) => !isBlocked(item.key)).length === 1

const toggleOption = (group: LimitOptions, key: string | number): void => {
  if (isLastAllowed(group, key)) return

  const disabled = props.limits?.disabledOptions ?? []

  change({ disabledOptions: disabled.includes(key) ? disabled.filter((other) => other !== key) : [...disabled, key] })
}

const STOPS_AFTER = [
  { value: '1', label: '1 min', ms: 60_000 },
  { value: '5', label: '5 min', ms: 5 * 60_000 },
  { value: '15', label: '15 min', ms: 15 * 60_000 },
  { value: 'never', label: 'Never', ms: Infinity }
]
const ownStop = computed(() => patterns.value?.stopsAfterMs ?? Infinity)
const stopItems = computed(() => STOPS_AFTER.map((item) => ({ ...item, disabled: item.ms > ownStop.value, title: item.ms > ownStop.value ? 'The control stops sooner' : item.label })))
const stopsAfter = computed({
  get: () => STOPS_AFTER.find((item) => item.ms === Math.min(props.limits?.stopsAfterMs ?? Infinity, ownStop.value))?.value ?? 'never',
  set: (value: string) => {
    const ms = STOPS_AFTER.find((item) => item.value === value)!.ms

    change({ stopsAfterMs: ms >= ownStop.value ? undefined : ms })
  }
})

const ownSignIn = computed(() => (props.control.type === 'owo' ? props.control.signedInOnly : patterns.value?.signedInOnly))
const showSignIn = computed(() => props.control.type === 'owo' || patternsOn.value)
</script>

<template>
  <div class="my-1 ml-13.5 grid gap-4 rounded-field bg-(--aurora-well) p-3.5">
    <div
      v-if="hasRange(control)"
      class="grid gap-3"
    >
      <div class="flex items-center justify-between gap-3 text-sm">
        <span class="text-muted">Viewers can set it between</span>
        <b class="font-semibold text-highlighted tabular-nums">{{ range[0] }}% – {{ range[1] }}%</b>
      </div>
      <CappedSlider
        :model-value="range"
        :from="0"
        :to="100"
        :min="0"
        :max="Math.round(top * 100)"
        :step="1"
        :label="`${control.name} range for viewers`"
        @update:model-value="setRange"
      />
      <small
        v-if="top < 1"
        class="text-xs text-muted"
      >The control allows up to {{ Math.round(top * 100) }}%</small>
    </div>

    <div
      v-for="group in options"
      :key="group.label"
      class="grid gap-2"
    >
      <span class="text-sm text-muted">{{ group.label }}</span>
      <div class="flex flex-wrap gap-2">
        <UButton
          v-if="control.type === 'intiface-pattern'"
          icon="i-lucide-power-off"
          color="primary"
          variant="soft"
          disabled
          title="Off is always available, so viewers can stop the toy"
        >
          Off
        </UButton>
        <UButton
          v-for="option in group.items"
          :key="option.key"
          :icon="isBlocked(option.key) ? 'i-lucide-ban' : option.icon || 'i-lucide-check'"
          :color="isBlocked(option.key) ? 'neutral' : 'primary'"
          :variant="isBlocked(option.key) ? 'outline' : 'soft'"
          :class="{ 'line-through opacity-70': isBlocked(option.key) }"
          :disabled="isLastAllowed(group, option.key)"
          :title="isLastAllowed(group, option.key) ? 'At least one stays allowed. Lock the control instead.' : undefined"
          :aria-pressed="!isBlocked(option.key)"
          @click="toggleOption(group, option.key)"
        >
          {{ option.name }}
        </UButton>
      </div>
    </div>

    <template v-if="control.type === 'intiface-pattern'">
      <USwitch
        v-if="patterns"
        :model-value="patternsOn"
        label="Viewers can make their own pattern"
        @update:model-value="change({ noViewerPatterns: $event ? undefined : true })"
      />
      <div
        v-else
        class="flex flex-wrap items-center justify-between gap-3 text-sm text-muted"
      >
        <span>Viewers can make their own pattern: off on the control</span>
        <UButton
          icon="i-lucide-pen"
          color="neutral"
          variant="subtle"
          size="sm"
          :to="{ path: `/controls/${groupId}`, query: { edit: control.id } }"
        >
          Edit control
        </UButton>
      </div>
    </template>

    <div
      v-if="shownSliders.length"
      class="grid gap-x-7 gap-y-4 @3xl:grid-cols-2 @7xl:grid-cols-3"
    >
      <div
        v-for="slider in shownSliders"
        :key="slider.key"
        class="grid content-start gap-2.5"
      >
        <div class="flex items-center justify-between gap-3 text-sm">
          <span class="text-muted">{{ slider.label }}</span>
          <b
            class="font-semibold tabular-nums"
            :class="isOwn(slider) ? 'text-muted' : 'text-highlighted'"
          >{{ format(slider, shownLimit(slider, limits)) }}</b>
        </div>
        <p
          v-if="isCooldown(slider) && groupName"
          class="text-xs text-muted"
        >
          The same for every viewer. Change it under Everyone.
        </p>
        <template v-else>
          <CappedSlider
            :model-value="shownLimit(slider, limits)"
            :from="slider.from"
            :to="slider.to"
            :min="slider.min"
            :max="slider.max"
            :step="slider.step"
            :label="`${control.name}: ${slider.label}`"
            @update:model-value="setSlider(slider, $event)"
          />
          <small class="text-xs text-muted">{{ hint(slider) }}</small>
        </template>
      </div>
    </div>

    <div
      v-if="patternsOn"
      class="grid gap-2"
    >
      <span class="text-sm text-muted">Their patterns stop after</span>
      <SegmentedControl
        v-model="stopsAfter"
        class="w-fit"
        aria-label="Their patterns stop after"
        :items="stopItems"
      />
    </div>

    <USwitch
      v-if="showSignIn"
      :model-value="ownSignIn || !!limits?.signedInOnly"
      :disabled="ownSignIn"
      label="Only viewers signed in with Discord"
      :description="ownSignIn ? 'Already on for this control.' : undefined"
      @update:model-value="change({ signedInOnly: $event || undefined })"
    />

    <div
      v-if="limits"
      class="flex justify-end"
    >
      <UButton
        icon="i-lucide-rotate-ccw"
        color="neutral"
        variant="ghost"
        size="sm"
        @click="emit('change', undefined)"
      >
        Remove limits
      </UButton>
    </div>
  </div>
</template>
