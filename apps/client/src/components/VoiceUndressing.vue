<script setup lang="ts">
import CardColumns from '@renderer/components/ui/CardColumns.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useVoiceCommands } from '@renderer/composables/useVoiceCommands'
import type { VoiceCommandsInstance, VoiceCommandsUndress } from '@renderer/lib/tauri-bridge'
import { computed } from 'vue'

const emit = defineEmits<{ change: [undress: VoiceCommandsUndress]; list: [] }>()
const { settings, state, controls } = useVoiceCommands()

const PLACES: { label: string; items: { value: VoiceCommandsInstance; label: string }[] }[] = [
  {
    label: 'Private',
    items: [
      { value: 'invite', label: 'Invite' },
      { value: 'invite-plus', label: 'Invite+' },
      { value: 'friends', label: 'Friends' },
      { value: 'friends-plus', label: 'Friends+' }
    ]
  },
  {
    label: 'Groups',
    items: [
      { value: 'group', label: 'Group' },
      { value: 'group-plus', label: 'Group+' },
      { value: 'group-public', label: 'Group public' }
    ]
  },
  { label: 'Open to all', items: [{ value: 'public', label: 'Public' }] }
]

const LINES = [
  { say: 'take off my pants', does: 'One thing' },
  { say: 'get me naked', does: 'All clothing and underwear. Accessories and clothes sliders stay as they are.' },
  { say: 'get dressed', does: 'Puts back only what your voice took off, until you change avatar.' }
]

const undress = computed(() => settings.value!.undress)
const save = (changes: Partial<VoiceCommandsUndress>): void => emit('change', { ...undress.value, ...changes })
const works = (place: VoiceCommandsInstance): boolean => undress.value.places.includes(place)
const flip = (place: VoiceCommandsInstance): void =>
  save({ places: works(place) ? undress.value.places.filter((other) => other !== place) : [...undress.value.places, place] })

const here = computed(() => {
  const { instance } = state.value
  const label = PLACES.flatMap((group) => group.items).find((item) => item.value === instance)?.label

  if (!instance || !label) return { works: false, title: "Can't tell which instance you're in", text: "Undressing is refused until it can. It reads VRChat's log." }

  return { works: works(instance), title: `You're in: ${label}`, text: works(instance) ? 'Undressing works here.' : 'Undressing is refused here.' }
})

const count = (category: string): number => controls.value.filter((control) => control.category === category && !control.choice?.ignored).length
</script>

<template>
  <CardColumns
    v-if="settings"
    :one="['allow', 'ask', 'places', 'phrases', 'clothing']"
    :two="[['allow', 'ask', 'phrases'], ['places', 'clothing']]"
    :three="[['allow', 'ask'], ['places'], ['phrases', 'clothing']]"
  >
    <template #allow>
      <FormSection
        title="Allow undressing by voice"
        description="While it's off, a command that would undress you is refused. Dressing still works."
      >
        <template #actions>
          <USwitch
            :model-value="undress.allow"
            size="xl"
            aria-label="Allow undressing by voice"
            @update:model-value="save({ allow: $event })"
          />
        </template>
        <p
          class="text-[13px]"
          :class="undress.allow ? 'text-warning' : 'text-muted'"
        >
          {{ undress.allow ? 'On. Anyone your mic picks up could say it too, so choose where it works.' : 'Off. “Take off my pants” does nothing.' }}
        </p>
      </FormSection>
    </template>

    <template
      v-if="undress.allow"
      #ask
    >
      <FormSection
        title="Ask me first"
        description="You say “yes” within 8 seconds, or nothing happens."
      >
        <template #actions>
          <USwitch
            :model-value="undress.ask"
            size="xl"
            aria-label="Ask me first"
            @update:model-value="save({ ask: $event })"
          />
        </template>
        <p
          v-if="undress.ask"
          class="text-[13px] text-muted"
        >
          The question shows under Last heard.{{ settings.wake ? '' : ' Hold push to talk again to say “yes”.' }}
        </p>
      </FormSection>
    </template>

    <template
      v-if="undress.allow"
      #places
    >
      <FormSection
        title="Where it works"
        description="Anywhere else, and when the app can't tell where you are, it's refused."
      >
        <div
          v-for="group in PLACES"
          :key="group.label"
          class="grid gap-2"
        >
          <span class="text-[13px] text-toned">{{ group.label }}</span>
          <div class="flex flex-wrap gap-2">
            <UButton
              v-for="place in group.items"
              :key="place.value"
              size="lg"
              class="min-h-11"
              :icon="works(place.value) ? 'i-lucide-check' : undefined"
              :color="works(place.value) ? 'primary' : 'neutral'"
              :variant="works(place.value) ? 'solid' : 'subtle'"
              :aria-pressed="works(place.value)"
              @click="flip(place.value)"
            >
              {{ place.label }}
            </UButton>
          </div>
        </div>
        <div
          class="flex min-h-15 items-center gap-3 rounded-field bg-(--aurora-well) px-3.5 py-2"
          role="status"
        >
          <UIcon
            :name="here.works ? 'i-lucide-check' : 'i-lucide-lock'"
            class="size-5 shrink-0"
            :class="here.works ? 'text-success' : 'text-muted'"
          />
          <span class="grid min-w-0 gap-0.5">
            <b class="text-sm font-medium text-highlighted">{{ here.title }}</b>
            <small class="text-xs text-muted">{{ here.text }}</small>
          </span>
        </div>
      </FormSection>
    </template>

    <template #phrases>
      <FormSection title="What you can say">
        <div class="grid gap-2">
          <div
            v-for="line in LINES"
            :key="line.say"
            class="grid gap-0.5 rounded-field bg-(--aurora-well) px-3.5 py-2.5"
          >
            <b class="text-sm font-medium text-highlighted">“{{ line.say }}”</b>
            <small class="text-xs text-muted">{{ line.does }}</small>
          </div>
        </div>
      </FormSection>
    </template>

    <template #clothing>
      <FormSection
        title="What counts as clothing"
        :description="`${count('clothing')} clothing and ${count('intimate')} intimate controls on this avatar.`"
      >
        <p class="text-[13px] text-muted">
          A control marked as something else isn't protected, so check that your clothes are in the right place. A preset, or an option like “None”, counts when it takes clothes off. A clothes slider always counts.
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
