<script setup lang="ts">
import { computed, useTemplateRef } from 'vue'

const props = defineProps<{ min: number; reserved: number }>()
const width = defineModel<number>({ required: true })

const KEY_STEP = 2
const handle = useTemplateRef('handle')

const remPx = (): number => parseFloat(getComputedStyle(document.documentElement).fontSize)
const highest = (): number => Math.max(props.min, (handle.value?.parentElement?.clientWidth ?? 0) / remPx() - props.reserved)
const set = (value: number): void => {
  width.value = Math.min(highest(), Math.max(props.min, value))
}
const shown = (): number => Math.min(highest(), Math.max(props.min, width.value))
const valueText = computed(() => (width.value <= props.min ? 'Smallest' : `${Math.round((width.value / props.min) * 100)}% of the smallest width`))

const onPointerDown = (event: PointerEvent): void => {
  if (event.button !== 0 || !handle.value) return

  event.preventDefault()

  const el = handle.value
  const from = { x: event.clientX, width: shown(), rem: remPx() }
  const onMove = (e: PointerEvent): void => set(from.width + (from.x - e.clientX) / from.rem)
  const onEnd = (): void => {
    el.removeEventListener('pointermove', onMove)
    el.removeEventListener('lostpointercapture', onEnd)
  }

  el.setPointerCapture(event.pointerId)
  el.addEventListener('pointermove', onMove)
  el.addEventListener('lostpointercapture', onEnd)
}
</script>

<template>
  <div
    ref="handle"
    role="separator"
    tabindex="0"
    aria-orientation="vertical"
    aria-label="Panel width"
    :aria-valuemin="min"
    :aria-valuenow="width"
    :aria-valuetext="valueText"
    title="Drag to resize. Double-click for the smallest size."
    class="group absolute inset-y-0 z-20 grid w-3.5 cursor-col-resize touch-none place-items-center outline-none"
    @pointerdown="onPointerDown"
    @dblclick="width = min"
    @keydown.left.prevent="set(shown() + KEY_STEP)"
    @keydown.right.prevent="set(shown() - KEY_STEP)"
  >
    <span class="h-14 w-1 rounded-full bg-(--ui-text-muted)/60 transition-colors group-hover:bg-primary group-focus-visible:bg-primary group-active:bg-primary" />
  </div>
</template>
