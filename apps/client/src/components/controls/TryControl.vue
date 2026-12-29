<script setup lang="ts">
import { useAddons } from '@renderer/composables/useAddons'
import { useBhaptics } from '@renderer/composables/useBhaptics'
import type { ControlEditor } from '@renderer/composables/useControlEditor'
import { useControls } from '@renderer/composables/useControls'
import { useOpenShock } from '@renderer/composables/useOpenShock'
import { useOwo } from '@renderer/composables/useOwo'
import { usePresets } from '@renderer/composables/usePresets'
import { triedControl, tryNote } from '@renderer/utils/tryControl'
import type { ControlType } from '@toolkitosc/shared-ui'
import { Control, controlTileSpan, isOpenShockType } from '@toolkitosc/shared-ui'
import { useMediaQuery } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

const props = defineProps<{ editor: ControlEditor }>()
const { model, type, untryable, openShockAvailable } = props.editor

const { handleCommand } = useControls()
const { offAddonForControlType } = useAddons()
const { presets } = usePresets()
const { hubsOffline, shockersPaused } = useOpenShock()
const { state: bhaptics } = useBhaptics()
const { state: owo } = useOwo()

const control = computed(() => triedControl(model.value))
const span = computed(() => controlTileSpan(control.value))
const large = computed(() => span.value === 'l')
const short = useMediaQuery('(max-height: 800px)')
const open = ref(!large.value && !short.value)
watch([short, large], () => (open.value = !large.value && !short.value))

const onShocker = computed(() => isOpenShockType(type.value) || type.value === 'open-shock-hold')

const offline = computed(() => {
  if (onShocker.value && !openShockAvailable.value) return "OpenShock isn't set up."
  if (onShocker.value && hubsOffline(model.value.shockers ?? [])) return "The shocker's hub is offline."
  if (onShocker.value && shockersPaused(model.value.shockers ?? [])) return 'The shocker is paused on OpenShock.'
  if (type.value === 'preset' && !presets.value.some((preset) => preset.id === model.value.presetId)) return 'This preset no longer exists.'
  if (type.value === 'bhaptics' && bhaptics.value.status !== 'connected') return "bHaptics Player isn't connected."
  if (type.value === 'owo' && owo.value.status !== 'connected') return "The OWO app isn't connected."

  return undefined
})
const reason = computed(() => {
  const addon = type.value && offAddonForControlType(type.value)

  return addon ? `${addon.name} is off.` : (untryable.value ?? offline.value)
})
const shown = computed(() => ({ ...control.value, unavailableReason: 'Not ready yet' }) as ControlType)

watch(
  () => model.value.kind,
  () => {
    if (type.value === 'voice-fx') handleCommand(control.value, { type: 'voice-fx', value: false })
  }
)
</script>

<template>
  <section
    aria-label="Try it"
    class="grid gap-x-3 rounded-field bg-(--aurora-well) px-2.5"
    :class="[open && span === 's' ? 'grid-cols-[auto_minmax(0,1fr)] grid-rows-[auto_1fr]' : 'grid-cols-[minmax(0,1fr)]', open ? 'py-2.5' : 'py-0.5']"
    :data-density="span === 'm' ? 'm' : 's'"
  >
    <button
      type="button"
      class="flex min-h-11 cursor-pointer items-center gap-3 text-left"
      :class="{ 'col-start-2': open && span === 's' }"
      :aria-expanded="open"
      @click="open = !open"
    >
      <UIcon
        name="i-lucide-play"
        class="size-4.5 shrink-0 text-primary"
      />
      <b class="flex-1 text-sm font-medium text-highlighted">Try it</b>
      <UIcon
        name="i-lucide-chevron-down"
        class="size-4.5 shrink-0 text-muted transition-transform"
        :class="{ 'rotate-180': open }"
      />
    </button>
    <template v-if="open">
      <div :class="[span === 's' ? 'col-start-1 row-span-2 row-start-1 w-(--tile-cell)' : 'w-full', large ? 'h-[calc(var(--tile-cell)*2+var(--tile-gap))]' : 'h-(--tile-cell)']">
        <Control
          :key="shown.type"
          :control="shown"
          :unavailable="!!reason"
          :inert="!!reason"
          @command="handleCommand(control, $event)"
        />
      </div>
      <p
        class="text-[13px] text-muted"
        :class="span === 's' ? 'col-start-2' : 'pt-2'"
      >
        {{ reason ?? tryNote(type) }}
      </p>
    </template>
  </section>
</template>
