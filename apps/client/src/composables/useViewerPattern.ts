import { useControls } from '@renderer/composables/useControls'
import { toDefinition, useIntifacePatterns } from '@renderer/composables/useIntifacePatterns'
import { useStopEverything } from '@renderer/composables/useStopEverything'
import type { Command } from '@renderer/lib/tauri-bridge'
import type { IntifaceActuatorRef } from '@toolkitosc/shared-ui'
import { INTIFACE_PATTERN_OFF_ID, useIntifacePatternControl } from '@toolkitosc/shared-ui'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

export type PatternCommand = Command & { samples: number[] }

export const withSamples = (command: Command): PatternCommand | null => (command.samples?.length ? (command as PatternCommand) : null)

const PREVIEW_ID = 'activity-preview'
const previewing = ref<{ commandId?: number; actuators: IntifaceActuatorRef[] } | null>(null)

export const stopViewerPatternPreview = (): void => {
  if (!previewing.value) return

  useIntifacePatterns().playPattern(PREVIEW_ID, INTIFACE_PATTERN_OFF_ID, previewing.value.actuators)
  previewing.value = null
}

export function useViewerPattern(command: () => PatternCommand, viewerName: () => string | undefined) {
  const router = useRouter()
  const { getControl } = useControls()
  const { playDefinition } = useIntifacePatterns()
  const { controlValue: patternValues } = useIntifacePatternControl()
  const { paused } = useStopEverything()

  const pattern = computed(() => toDefinition({ id: PREVIEW_ID, name: 'Viewer pattern', samples: command().samples }))

  const control = computed(() => {
    const found = getControl(command().groupId, command().controlId)

    return found?.type === 'intiface-pattern' ? found : undefined
  })

  const playing = computed(() => patternValues.value.get(PREVIEW_ID) === PREVIEW_ID && previewing.value?.commandId === command().id)
  const canTry = computed(() => !!control.value && !paused.value)

  const tryIt = (): void => {
    if (!control.value) return
    if (playing.value) return stopViewerPatternPreview()

    stopViewerPatternPreview()
    previewing.value = { commandId: command().id, actuators: control.value.actuators }
    playDefinition(PREVIEW_ID, pattern.value, control.value.actuators)
  }

  const tryTitle = computed(() => {
    if (!control.value) return 'The control was deleted'
    if (paused.value) return 'Stop everything is on'

    return playing.value ? 'Stop' : `Try it on ${control.value.name}`
  })

  const save = (): void => {
    const by = viewerName()

    void router.push({ path: '/patterns/new', query: { fromCommand: String(command().id), ...(by ? { by } : {}) } })
  }

  return { pattern, playing, canTry, tryIt, tryTitle, save }
}
