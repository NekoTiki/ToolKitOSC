<script setup lang="ts">
import type { StatusInfo } from '@renderer/components/settings/StatusLine.vue'
import StatusLine from '@renderer/components/settings/StatusLine.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useMicrophones } from '@renderer/composables/useMicrophones'
import type { MicrophonesSettings, MixerKey } from '@renderer/lib/tauri-bridge'
import {
  currentPlace,
  DESKTOP,
  type MicrophoneRow,
  microphoneRows,
  type MicrophoneWanted,
  MIXERS,
  nextWanted,
  placesOf,
  shortName,
  sourcePlace,
  sourcesToAdd,
  VR,
  wantedIn,
  withoutSource,
  withSource,
  withWanted
} from '@renderer/utils/microphones'
import { computed, ref } from 'vue'

const { settings, state, save } = useMicrophones()
const toast = useToast()

const LOOKS: Record<MicrophoneWanted, { label: string; icon: string; class: string; color?: 'success' | 'error' }> = {
  leave: { label: 'Leave as is', icon: 'i-lucide-minus', class: 'border-transparent bg-(--aurora-well) text-muted' },
  on: { label: 'On', icon: 'i-lucide-mic', class: 'border-success/50 bg-success/15 text-success', color: 'success' },
  muted: { label: 'Muted', icon: 'i-lucide-mic-off', class: 'border-error/40 bg-error/12 text-error', color: 'error' }
}

const picked = ref<MixerKey | null>(null)
const tab = computed<MixerKey>({
  get: () => picked.value ?? (state.value.voicemeeter.connected && !state.value.wavelink.connected ? 'voicemeeter' : 'wavelink'),
  set: (value) => (picked.value = value)
})
const mixer = computed(() => state.value[tab.value])
const mixerName = computed(() => MIXERS.find((item) => item.value === tab.value)!.label)
const anyRunning = computed(() => MIXERS.some((item) => state.value[item.value].connected))
const tabs = computed(() => MIXERS.map((item) => ({ ...item, dot: state.value[item.value].connected ? 'Connected' : undefined })))
const looking = computed(() => MIXERS.some((item) => !state.value[item.value].error))

const rows = computed(() => (settings.value ? microphoneRows(settings.value, state.value, tab.value) : []))
const places = computed(() => (settings.value ? placesOf(settings.value) : []))
const addable = computed(() => (settings.value ? sourcesToAdd(settings.value, state.value.source) : []))
const current = computed(() => (settings.value ? currentPlace(settings.value, state.value) : null))

const status = computed<StatusInfo>(() => {
  if (mixer.value.error) return { icon: 'i-lucide-triangle-alert', class: 'text-warning', label: mixer.value.error }
  if (!mixer.value.connected) return { icon: 'i-lucide-circle-dashed', class: 'text-muted animate-pulse', label: `Connecting to ${mixerName.value}…` }

  return { icon: 'i-lucide-circle-check', class: 'text-success', label: `Connected to ${mixerName.value}` }
})

const empty = computed(() => {
  if (!mixer.value.connected) return { title: `Open ${mixerName.value}`, description: `Your microphones show up here once ${mixerName.value} is running.` }

  return tab.value === 'wavelink'
    ? { title: 'No microphone in Wave Link', description: 'Add your microphones to the Wave Link mixer and they show up here.' }
    : { title: 'No microphone in Voicemeeter', description: 'Pick a device on one of the hardware inputs in Voicemeeter and it shows up here.' }
})

const where = computed<StatusInfo>(() => {
  const { vr, source } = state.value
  if (vr === null) return { icon: 'i-lucide-circle-dashed', class: 'text-muted', label: 'Waiting for VRChat to say if you\'re in VR' }
  if (!vr) return { icon: DESKTOP.icon, class: 'text-muted', label: 'You\'re on desktop' }

  return { icon: VR.icon, class: 'text-muted', label: source ? `You're in VR with ${sourcePlace(source).label}` : 'You\'re in VR' }
})

const isSource = (key: string): boolean => key !== DESKTOP.key && key !== VR.key

const apply = async (next: MicrophonesSettings): Promise<void> => {
  try {
    await save(next)
  } catch (error) {
    toast.add({ title: 'Could not save your microphones', description: String(error), color: 'error' })
  }
}

const choose = (place: string, mic: MicrophoneRow, wanted: MicrophoneWanted): void => {
  if (settings.value) void apply(withWanted(settings.value, place, mic, wanted))
}

const choices = (place: string, mic: MicrophoneRow): { label: string; icon: string; color?: 'success' | 'error'; onSelect: () => void }[] =>
  (['on', 'muted', 'leave'] as const).map((wanted) => ({ label: LOOKS[wanted].label, icon: LOOKS[wanted].icon, color: LOOKS[wanted].color, onSelect: () => choose(place, mic, wanted) }))
</script>

<template>
  <div class="grid min-w-0 grid-cols-1 gap-3.5">
    <div
      v-if="anyRunning"
      class="flex flex-wrap items-center justify-between gap-x-5 gap-y-2"
    >
      <SegmentedControl
        v-model="tab"
        :items="tabs"
        aria-label="Microphone app"
      />
      <StatusLine :status="where" />
    </div>

    <FormSection
      title="Which microphones are on"
      :description="anyRunning ? 'Press a cell to change what happens to that microphone, or pick from its arrow. You can still mute and unmute by hand in between. Once VRChat and SteamVR are both closed, the microphones the app changed go back to how they were.' : undefined"
    >
      <EmptyState
        v-if="!anyRunning"
        icon="i-lucide-mic"
        :title="looking ? 'Looking for your microphones…' : 'Open Wave Link or Voicemeeter'"
        description="This add-on mutes and unmutes your microphones in Elgato Wave Link 3 or Voicemeeter. Start the one you use and your microphones show up here."
      >
        <div class="mt-2 grid gap-1.5">
          <StatusLine
            v-for="item in MIXERS"
            :key="item.value"
            :status="{ icon: 'i-lucide-circle-dashed', class: 'text-muted', label: state[item.value].error ?? `Looking for ${item.label}…` }"
          />
        </div>
      </EmptyState>

      <template v-else>
        <StatusLine :status="status" />

        <EmptyState
          v-if="!rows.length"
          icon="i-lucide-mic"
          :title="empty.title"
          :description="empty.description"
        />
      </template>

      <template v-if="anyRunning && settings && rows.length">
        <div class="overflow-x-auto">
          <table class="w-full table-fixed border-separate border-spacing-1.5 text-left">
            <thead>
              <tr>
                <th
                  scope="col"
                  class="w-50 px-2 pb-1 align-bottom text-[13px] font-medium text-muted"
                >
                  When you use
                </th>
                <th
                  v-for="mic in rows"
                  :key="mic.id"
                  scope="col"
                  class="w-40 px-2 pb-1 align-bottom"
                >
                  <span class="grid min-w-0 gap-0.5">
                    <b
                      class="truncate text-sm font-semibold text-highlighted"
                      :title="mic.name"
                    >{{ shortName(mic.name) }}</b>
                    <small
                      class="flex items-center gap-1 text-xs font-normal"
                      :class="mic.muted === false ? 'text-success' : 'text-muted'"
                    >
                      <UIcon
                        :name="mic.muted === false ? 'i-lucide-mic' : 'i-lucide-mic-off'"
                        class="size-3.5 shrink-0"
                      />
                      {{ mic.muted === null ? `Not in ${mixerName}` : mic.muted ? 'Muted now' : 'On now' }}
                    </small>
                  </span>
                </th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="place in places"
                :key="place.key"
              >
                <th
                  scope="row"
                  class="rounded-field px-2.5 py-1"
                  :class="current === place.key ? 'bg-primary/14' : undefined"
                >
                  <span class="flex min-h-10 items-center gap-2.5">
                    <UIcon
                      :name="place.icon"
                      class="size-5 shrink-0 text-muted"
                    />
                    <span class="grid min-w-0 flex-1">
                      <b class="text-sm font-medium text-highlighted">{{ place.key === VR.key && places.length > 2 ? 'Any other VR' : place.label }}</b>
                      <small
                        v-if="current === place.key"
                        class="text-xs font-normal text-primary"
                      >Now</small>
                    </span>
                    <UButton
                      v-if="isSource(place.key)"
                      icon="i-lucide-x"
                      color="neutral"
                      variant="ghost"
                      size="lg"
                      :aria-label="`Remove ${place.label}`"
                      @click="apply(withoutSource(settings, place.key))"
                    />
                  </span>
                </th>
                <td
                  v-for="mic in rows"
                  :key="mic.id"
                >
                  <div
                    class="flex min-h-12 items-stretch overflow-hidden rounded-field border transition-colors"
                    :class="LOOKS[wantedIn(settings, place.key, mic.id)].class"
                  >
                    <button
                      type="button"
                      class="flex min-w-0 flex-1 cursor-pointer items-center justify-center gap-2 pl-3 text-sm font-medium transition-colors hover:bg-black/5 dark:hover:bg-white/10"
                      :aria-label="`${place.label}, ${mic.name}: ${LOOKS[wantedIn(settings, place.key, mic.id)].label}`"
                      @click="choose(place.key, mic, nextWanted(wantedIn(settings, place.key, mic.id)))"
                    >
                      <UIcon
                        :name="LOOKS[wantedIn(settings, place.key, mic.id)].icon"
                        class="size-4 shrink-0"
                      />
                      <span class="truncate">{{ LOOKS[wantedIn(settings, place.key, mic.id)].label }}</span>
                    </button>
                    <UDropdownMenu
                      :items="choices(place.key, mic)"
                      :content="{ align: 'end' }"
                      size="xl"
                    >
                      <button
                        type="button"
                        class="grid w-10 shrink-0 cursor-pointer place-items-center transition-colors hover:bg-black/5 dark:hover:bg-white/10"
                        :aria-label="`Choose for ${place.label}, ${mic.name}`"
                      >
                        <UIcon
                          name="i-lucide-chevron-down"
                          class="size-4"
                        />
                      </button>
                    </UDropdownMenu>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div
          v-if="addable.length"
          class="flex flex-wrap items-center gap-2"
        >
          <span class="mr-1 text-[13px] text-muted">Give a VR source its own row:</span>
          <UButton
            v-for="source in addable"
            :key="source.key"
            icon="i-lucide-plus"
            color="neutral"
            variant="subtle"
            size="lg"
            class="rounded-2xl"
            @click="apply(withSource(settings, source.key))"
          >
            {{ source.label }}
          </UButton>
        </div>
      </template>
    </FormSection>
  </div>
</template>
