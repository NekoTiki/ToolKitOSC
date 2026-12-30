<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'

import type { OpenShockHoldControl, OpenShockHoldControlCommand } from '../types/controls'
import { formatDuration } from '../utils/duration'
import { SHOCK_MODES } from '../utils/shockModes'
import ControlBase from './ControlBase.vue'

const props = defineProps<{ control: OpenShockHoldControl }>()
const emit = defineEmits<{ (e: 'command', command: Omit<OpenShockHoldControlCommand, 'groupId' | 'controlId'>): void }>()

const TICK_MS = 100
const KEY_STEP = 0.1

const share = ref(0.5)
const holding = ref(false)
const status = ref('')
const percent = computed(() => Math.max(1, Math.round(share.value * props.control.maxIntensity * 100)))

let ticker: ReturnType<typeof setInterval> | undefined
let holdId = 0
let started = 0

const send = (value: boolean): void => emit('command', { type: 'open-shock-hold', value, holdId, ...(value && { level: percent.value / 100 }) })

const end = (): void => {
  if (!holding.value) return

  clearInterval(ticker)
  holding.value = false
  send(false)
}

const tick = (): void => {
  if (Date.now() - started >= props.control.maxHoldMs) {
    end()
    status.value = `Stopped after ${formatDuration(props.control.maxHoldMs)}`

    return
  }

  send(true)
}

const start = (): void => {
  if (holding.value) return

  holdId = Math.floor(Math.random() * 2 ** 31)
  started = Date.now()
  holding.value = true
  status.value = ''
  tick()
  ticker = setInterval(tick, TICK_MS)
}

const aim = (event: PointerEvent): void => {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()

  share.value = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width))
}

const onPointerDown = (event: PointerEvent): void => {
  if (event.button > 0) return
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  aim(event)
  start()
}

const onPointerMove = (event: PointerEvent): void => {
  if (holding.value) aim(event)
}

const onKeyDown = (event: KeyboardEvent): void => {
  const step = { ArrowRight: KEY_STEP, ArrowUp: KEY_STEP, ArrowLeft: -KEY_STEP, ArrowDown: -KEY_STEP }[event.key]

  if (step) {
    event.preventDefault()
    share.value = Math.min(1, Math.max(0, share.value + step))
  } else if (event.key === ' ' || event.key === 'Enter') {
    event.preventDefault()
    if (!event.repeat) start()
  }
}

const onKeyUp = (event: KeyboardEvent): void => {
  if (event.key === ' ' || event.key === 'Enter') end()
}

onBeforeUnmount(end)
</script>

<template>
  <ControlBase
    :title="control.name"
    kind="danger"
    :class="SHOCK_MODES.Vibrate.tint"
    fill
  >
    <template #badge>
      <span class="shrink-0 text-xs text-muted tabular-nums">up to {{ Math.round(control.maxIntensity * 100) }}%</span>
    </template>

    <button
      type="button"
      class="relative flex min-h-(--tile-control) w-full flex-1 cursor-pointer touch-none flex-col items-center justify-center gap-1 overflow-hidden rounded-field border text-error transition-colors"
      :class="holding ? 'border-error bg-error/20' : 'border-error/55 bg-error/10'"
      :aria-label="`Hold to vibrate, ${percent}%. Arrow keys change the strength.`"
      @click.stop
      @contextmenu.prevent
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="end"
      @pointercancel="end"
      @lostpointercapture="end"
      @keydown="onKeyDown"
      @keyup="onKeyUp"
      @blur="end"
    >
      <span
        class="absolute inset-y-0 left-0 bg-error/30 transition-opacity"
        :class="holding ? 'opacity-100' : 'opacity-40'"
        :style="{ width: `${share * 100}%` }"
      />
      <UIcon
        :name="SHOCK_MODES.Vibrate.icon"
        class="relative size-5"
        :class="{ 'animate-pulse': holding }"
      />
      <b class="relative text-[calc(var(--tile-title)*0.95)] font-semibold tabular-nums">{{ holding ? `${percent}%` : 'HOLD' }}</b>
    </button>
    <small
      v-if="status"
      class="truncate text-xs text-muted"
      aria-live="polite"
    >{{ status }}</small>
  </ControlBase>
</template>
