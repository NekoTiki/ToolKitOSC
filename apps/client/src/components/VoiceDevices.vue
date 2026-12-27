<script setup lang="ts">
import CardColumns from '@renderer/components/ui/CardColumns.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useAddons } from '@renderer/composables/useAddons'
import { useVoiceCommands } from '@renderer/composables/useVoiceCommands'
import type { VoiceCommandsControl, VoiceCommandsDevices } from '@renderer/lib/tauri-bridge'
import { computed, ref, watch } from 'vue'

const emit = defineEmits<{ change: [devices: VoiceCommandsDevices]; list: [] }>()
const { settings, controls } = useVoiceCommands()
const { isOn } = useAddons()

const devices = computed(() => settings.value!.devices)
const save = (changes: Partial<VoiceCommandsDevices>): void => emit('change', { ...devices.value, ...changes })

const limit = ref(devices.value.toyLimit)
watch(() => devices.value.toyLimit, (value) => (limit.value = value))
const percent = computed(() => Math.round(limit.value * 100))
const drag = (value: number | number[] | undefined): void => {
  if (typeof value === 'number') limit.value = value
}

const power = ref(devices.value.shockPower)
const length = ref(devices.value.shockMs)
watch(() => devices.value.shockPower, (value) => (power.value = value))
watch(() => devices.value.shockMs, (value) => (length.value = value))

const named = (kind: VoiceCommandsControl['kind'], fallback: string): string =>
  controls.value.find((control) => control.kind === kind && !control.choice?.ignored && control.phrases.length)?.phrases[0] ?? fallback
const count = (...kinds: VoiceCommandsControl['kind'][]): number => controls.value.filter((control) => kinds.includes(control.kind) && !control.choice?.ignored).length

const lines = computed(() => {
  const toy = named('toy', 'toy')
  const patterns = controls.value.find((control) => control.kind === 'pattern' && control.phrases.length)

  return [
    { say: `set ${toy} to thirty`, does: 'In steps of ten, up to your limit.' },
    { say: `turn on ${toy}`, does: 'Goes to your limit.' },
    { say: `play ${patterns?.options.find(Boolean) ?? 'wave'} on ${patterns?.phrases[0] ?? 'patterns'}`, does: 'For a control that plays patterns. Also “next” and “previous”.' },
    { say: `stop ${toy}`, does: 'Always works, even with toys by voice off.' },
    { say: `fire ${named('shocker', 'shocker')}`, does: 'Or “shock me”, when you have only one shocker. Ones with the same name get a number.' }
  ]
})
</script>

<template>
  <CardColumns
    v-if="settings"
    :one="['stop', 'toys', 'shocks', 'phrases', 'list']"
    :two="[['stop', 'toys', 'shocks'], ['phrases', 'list']]"
    :three="[['stop', 'toys'], ['shocks', 'list'], ['phrases']]"
  >
    <template #stop>
      <FormSection
        title="Stop everything"
        :description="`Say “${settings.wake ? `${settings.wakeWord}, ` : ''}stop everything”.`"
      >
        <p class="text-[13px] text-muted">
          Same as the red Stop button, and it never asks for a “yes”. Your voice can't resume: do that in the app. Keep the button, its hotkey or <code class="font-mono text-[12.5px] text-toned">TKOSC/Panic</code> within reach too, as a microphone can miss you.
        </p>
      </FormSection>
    </template>

    <template #toys>
      <FormSection
        title="Toys by voice"
        description="Turn toys on, set how strong they are, and play patterns."
      >
        <template #actions>
          <USwitch
            :model-value="devices.toys"
            size="xl"
            aria-label="Toys by voice"
            @update:model-value="save({ toys: $event })"
          />
        </template>
        <template v-if="devices.toys">
          <div class="grid gap-1.5">
            <span class="flex items-baseline justify-between gap-3 text-sm font-medium text-highlighted">
              Strongest your voice can go
              <b class="text-base tabular-nums">{{ percent }} %</b>
            </span>
            <div class="flex min-h-11 items-center">
              <USlider
                :model-value="limit"
                :min="0.1"
                :max="1"
                :step="0.05"
                size="xl"
                aria-label="Strongest your voice can go"
                @update:model-value="drag"
                @change="save({ toyLimit: limit })"
              />
            </div>
            <small class="text-xs text-muted">Patterns play at their own strength: this limit doesn't change them.</small>
          </div>
          <p class="text-[13px] text-warning">
            On. Anyone your mic picks up could say it too.
          </p>
        </template>
        <p
          v-else
          class="text-[13px] text-muted"
        >
          Off. Your voice can only turn a toy off.
        </p>
        <p
          v-if="devices.toys && !isOn('intiface')"
          class="text-[13px] text-warning"
        >
          Toys need the Intiface add-on, which is off.
        </p>
      </FormSection>
    </template>

    <template #shocks>
      <FormSection
        title="Shockers by voice"
        description="Fires one of your shocker controls, within the strength, length and cooldown set on it."
      >
        <template #actions>
          <USwitch
            :model-value="devices.shocks"
            size="xl"
            aria-label="Shockers by voice"
            @update:model-value="save({ shocks: $event })"
          />
        </template>
        <template v-if="devices.shocks">
          <label class="flex min-h-11 cursor-pointer items-center gap-3">
            <span class="grid min-w-0 flex-1 gap-0.5">
              <span class="text-sm font-medium text-highlighted">Ask me first</span>
              <small class="text-xs text-muted">You say “yes” within 8 seconds, or nothing happens. It also hears “shock me” more easily, as a mistake only costs a question.{{ settings.wake ? '' : ' Hold push to talk again to say it.' }}</small>
            </span>
            <USwitch
              :model-value="devices.ask"
              size="xl"
              aria-label="Ask me first"
              @update:model-value="save({ ask: $event })"
            />
          </label>
          <div class="grid gap-1.5">
            <span class="flex items-baseline justify-between gap-3 text-sm font-medium text-highlighted">
              Viewer Shocker strength
              <b class="text-base tabular-nums">{{ power }} %</b>
            </span>
            <div class="flex min-h-11 items-center">
              <USlider
                v-model="power"
                :min="1"
                :max="100"
                size="xl"
                aria-label="Viewer Shocker strength"
                @change="save({ shockPower: power })"
              />
            </div>
            <span class="flex items-baseline justify-between gap-3 text-sm font-medium text-highlighted">
              Viewer Shocker length
              <b class="text-base tabular-nums">{{ (length / 1000).toFixed(1) }} s</b>
            </span>
            <div class="flex min-h-11 items-center">
              <USlider
                v-model="length"
                :min="300"
                :max="10000"
                :step="100"
                size="xl"
                aria-label="Viewer Shocker length"
                @change="save({ shockMs: length })"
              />
            </div>
            <small class="text-xs text-muted">For controls where whoever presses picks. Always kept within the control's own range. The sliders on its tile don't change this.</small>
          </div>
          <p class="text-[13px] text-warning">
            {{ devices.ask ? 'On. Anyone your mic picks up could say it too, and the “yes”.' : 'On, with no question. A misheard word, or anyone your mic picks up, can fire it.' }}
          </p>
        </template>
        <p
          v-else
          class="text-[13px] text-muted"
        >
          Off. “Shock me” does nothing.
        </p>
        <p
          v-if="devices.shocks && !isOn('openshock')"
          class="text-[13px] text-warning"
        >
          Shockers need the OpenShock add-on, which is off.
        </p>
      </FormSection>
    </template>

    <template #phrases>
      <FormSection title="What you can say">
        <div class="grid gap-2">
          <div
            v-for="line in lines"
            :key="line.does"
            class="grid gap-0.5 rounded-field bg-(--aurora-well) px-3.5 py-2.5"
          >
            <b class="text-sm font-medium wrap-break-word text-highlighted">“{{ line.say }}”</b>
            <small class="text-xs text-muted">{{ line.does }}</small>
          </div>
        </div>
      </FormSection>
    </template>

    <template #list>
      <FormSection
        title="Your toys and shockers"
        :description="`Toys and patterns: ${count('toy', 'pattern')}. Shockers: ${count('shocker')}.`"
      >
        <p class="text-[13px] text-muted">
          They come from your Controls page. Open one in the list to rename it, or to keep it away from your voice.
        </p>
        <UButton
          color="neutral"
          variant="subtle"
          size="lg"
          class="min-h-11 w-fit"
          @click="emit('list')"
        >
          Check the list
        </UButton>
      </FormSection>
    </template>
  </CardColumns>
</template>
