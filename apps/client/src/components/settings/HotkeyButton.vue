<script setup lang="ts">
import { formatHotkey } from '@renderer/composables/useStopEverything'
import { ref } from 'vue'

const hotkey = defineModel<string>({ required: true })

const recording = ref(false)

const MODIFIERS = new Set(['Control', 'Shift', 'Alt', 'Meta'])
const ALONE = /^(F\d{1,2}|Pause)$/

const onKeydown = (event: KeyboardEvent): void => {
  if (!recording.value) return

  event.preventDefault()

  if (event.key === 'Escape') {
    recording.value = false
    return
  }

  if (MODIFIERS.has(event.key)) return

  const modifiers = [
    event.ctrlKey && 'CommandOrControl',
    event.altKey && 'Alt',
    event.shiftKey && 'Shift',
    event.metaKey && 'Super'
  ].filter((part): part is string => !!part)

  if (!modifiers.length && !ALONE.test(event.code)) return

  recording.value = false
  hotkey.value = [...modifiers, event.code].join('+')
}
</script>

<template>
  <UButton
    size="lg"
    color="neutral"
    variant="subtle"
    icon="i-lucide-keyboard"
    class="min-w-48 font-mono"
    @click="recording = true"
    @keydown="onKeydown"
    @blur="recording = false"
  >
    {{ recording ? 'Press the keys…' : hotkey ? formatHotkey(hotkey) : 'Off' }}
  </UButton>
</template>
