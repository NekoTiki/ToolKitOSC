<script setup lang="ts">
import HotkeyButton from '@renderer/components/settings/HotkeyButton.vue'
import CardColumns from '@renderer/components/ui/CardColumns.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import VoiceDevices from '@renderer/components/VoiceDevices.vue'
import VoiceUndressing from '@renderer/components/VoiceUndressing.vue'
import { useAddons } from '@renderer/composables/useAddons'
import { useControls } from '@renderer/composables/useControls'
import { useToySharing } from '@renderer/composables/useToySharing'
import { useVoiceCommands } from '@renderer/composables/useVoiceCommands'
import type { VoiceCommandsHeard, VoiceCommandsSettings, VoiceCommandsSound, VoiceCommandsSoundPack } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { examples, groupByCategory, questionFor } from '@renderer/utils/voiceCommands'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'

const toast = useToast()
const { settings, state, controls, hotkeyError, change, correct, talk } = useVoiceCommands()

const route = useRoute()
const tab = ref<'listening' | 'phrases' | 'undressing' | 'devices'>(route.query.tab === 'phrases' ? 'phrases' : 'listening')
const TABS = [
  { value: 'listening' as const, label: 'Listening', icon: 'i-lucide-mic' },
  { value: 'phrases' as const, label: 'What you can say', icon: 'i-lucide-message-square' },
  { value: 'undressing' as const, label: 'Undressing', icon: 'i-lucide-shirt' },
  { value: 'devices' as const, label: 'Toys and shocks', icon: 'i-lucide-zap' }
]

const failed = (title: string) => (error: unknown) => toast.add({ title, description: String(error), color: 'error', icon: 'i-lucide-circle-x' })
const save = (changes: Partial<VoiceCommandsSettings>): void => void change(changes).catch(failed('Could not save'))

const level = ref(0)
const stopLevel = api.onVoiceCommandsLevel((value) => (level.value = value))

const holding = ref(false)
const hold = (on: boolean): void => {
  if (holding.value === on) return

  holding.value = on
  talk(on)
}

onBeforeUnmount(() => {
  stopLevel()
  hold(false)
})

const headline = computed(() => {
  const { phase, progress, listening } = state.value

  if (phase === 'downloading') return `Downloading, ${Math.round(progress * 100)} %`
  if (phase === 'failed') return "Can't listen"
  if (phase !== 'ready') return 'Starting…'
  if (listening) return 'Listening…'
  if (settings.value?.wake && !state.value.unknownWakeWords.length) return `Waiting for “${settings.value.wakeWord}”`

  return settings.value?.talk ? 'Waiting for push to talk' : 'Not listening'
})

const OUTCOMES: Record<VoiceCommandsHeard['outcome'], { icon: string; class: string }> = {
  done: { icon: 'i-lucide-check', class: 'text-success' },
  refused: { icon: 'i-lucide-triangle-alert', class: 'text-warning' },
  asking: { icon: 'i-lucide-message-circle-question', class: 'text-primary' },
  'not-understood': { icon: 'i-lucide-circle-help', class: 'text-muted' }
}

const DEFAULT_MIC = 'default'
const microphones = ref<string[]>([])
const loadingMicrophones = ref(false)

const loadMicrophones = async (): Promise<void> => {
  loadingMicrophones.value = true
  try {
    microphones.value = await api.voiceCommandsMicrophones()
  } catch (error) {
    failed('Could not list your microphones')(error)
  } finally {
    loadingMicrophones.value = false
  }
}

onMounted(loadMicrophones)

const microphoneItems = computed(() => {
  const saved = settings.value?.mic
  const names = saved && !microphones.value.includes(saved) ? [saved, ...microphones.value] : microphones.value

  return [{ label: 'System default microphone', value: DEFAULT_MIC }, ...names.map((name) => ({ label: name, value: name }))]
})

const LANGUAGES = [
  { value: 'english' as const, label: 'English' },
  { value: 'french' as const, label: 'Français (later)', disabled: true }
]

const WAKE_WORDS = ['toolkit', 'claude', 'hey claude', 'chatgpt', 'hey chatgpt']
const writingOwn = ref(false)
const ownWord = computed(() => writingOwn.value || (!!settings.value && !WAKE_WORDS.includes(settings.value.wakeWord)))

const pickWakeWord = (word: string): void => {
  writingOwn.value = false
  save({ wakeWord: word })
}

const saveOwnWord = (event: Event): void => {
  const word = (event.target as HTMLInputElement).value.trim().replace(/\s+/g, ' ').toLowerCase()

  if (word) save({ wakeWord: word })
}

const PARAMETERS = [
  { name: 'TKOSC/VoiceCommands/Talk', way: 'IN', text: "Push to talk while it's true." },
  { name: 'TKOSC/VoiceCommands/Listening', way: 'OUT', text: 'True while a command is being heard.' }
]

const { isOn } = useAddons()
const { toySharing } = useToySharing()
const FEEDBACK = [
  { key: 'messages' as const, label: 'Message in VR', text: 'What it did, or why it didn\'t. Through XSOverlay or OVR Toolkit, unless the HUD already shows it.' },
  { key: 'listeningParameter' as const, label: 'Tell your avatar', text: 'Sends TKOSC/VoiceCommands/Listening while it hears a command.' }
]

const SOUND_PACKS: { value: VoiceCommandsSoundPack; label: string; text: string }[] = [
  { value: 'beeps', label: 'Beeps', text: 'Plain and short' },
  { value: 'marbles', label: 'Marbles', text: 'Glass clicks' },
  { value: 'stardust', label: 'Stardust', text: 'Rising sparkles' },
  { value: 'aurora', label: 'Aurora', text: 'A slow glow' },
  { value: 'wood', label: 'Wood', text: 'Warm marimba' },
  { value: 'thumb-piano', label: 'Thumb piano', text: 'Cozy kalimba' },
  { value: 'felt', label: 'Felt', text: 'Soft piano' },
  { value: 'glass', label: 'Glass', text: 'Airy and dreamy' }
]
const SOUNDS: { value: VoiceCommandsSound; label: string }[] = [
  { value: 'listening', label: 'Listening' },
  { value: 'done', label: 'Done' },
  { value: 'not-done', label: 'Not done' },
  { value: 'question', label: 'Say “yes”?' }
]
const trySound = (pack: VoiceCommandsSoundPack, sound: VoiceCommandsSound): void =>
  void api.voiceCommandsTrySound(pack, sound).catch(failed('Could not play it'))

const pickSoundPack = (pack: VoiceCommandsSoundPack): void => {
  save({ soundPack: pack })
  trySound(pack, 'done')
}

const search = ref('')
const closed = ref(new Set<string>())
const groups = computed(() => groupByCategory(controls.value, search.value))
const toggleGroup = (category: string): void => {
  const next = new Set(closed.value)
  if (!next.delete(category)) next.add(category)
  closed.value = next
}
const isOpen = (category: string): boolean => !!search.value.trim() || !closed.value.has(category)

const { controls: controlGroups } = useControls()
const groupName = (id: string): string => controlGroups.value.find((group) => group.id === id)?.name ?? ''
const questions = computed(() =>
  controls.value.flatMap((control) => {
    const question = questionFor(control)

    return question ? [{ control, question }] : []
  })
)

const tries = computed(() => examples(controls.value, settings.value?.language ?? 'english'))
</script>

<template>
  <PageLayout>
    <template #header>
      <PageHeader
        title="Voice commands"
        meta="Change your avatar by talking. Your voice stays on this PC."
      >
        <template
          v-if="settings?.talk"
          #actions
        >
          <UButton
            icon="i-lucide-mic"
            size="lg"
            class="touch-none select-none"
            :disabled="state.phase !== 'ready'"
            @pointerdown="hold(true)"
            @pointerup="hold(false)"
            @pointerleave="hold(false)"
            @pointercancel="hold(false)"
            @keydown.space.prevent="hold(true)"
            @keyup.space.prevent="hold(false)"
            @blur="hold(false)"
          >
            {{ holding ? 'Listening…' : 'Hold to talk' }}
          </UButton>
        </template>
      </PageHeader>
    </template>

    <EmptyState
      v-if="!settings"
      icon="i-lucide-loader-circle"
      title="Loading…"
      class="[&>span:first-child]:animate-spin"
    />

    <div
      v-else
      class="@container"
    >
      <div class="grid gap-3.5">
        <SegmentedControl
          v-model="tab"
          class="w-full *:flex-1 @4xl:max-w-4xl"
          :items="TABS"
          accent
          aria-label="Voice commands sections"
        />

        <UAlert
          v-if="state.error"
          color="warning"
          variant="subtle"
          icon="i-lucide-triangle-alert"
          :title="state.error"
          description="It keeps trying by itself."
        />
        <UAlert
          v-if="!settings.wake && !settings.talk"
          color="warning"
          variant="subtle"
          icon="i-lucide-triangle-alert"
          title="Nothing can start a command"
          description="Turn on the wake word or push to talk."
        />

        <CardColumns
          v-if="tab === 'listening'"
          :one="['now', 'wake', 'talk', 'mic', 'tell', 'sounds', 'parameters']"
          :two="[['now', 'tell', 'mic'], ['wake', 'talk', 'sounds', 'parameters']]"
          :three="[['now', 'tell'], ['wake', 'talk', 'parameters'], ['mic', 'sounds']]"
        >
          <template #now>
            <FormSection title="Right now">
              <div class="flex items-center gap-4">
                <span
                  class="grid size-16 shrink-0 place-items-center rounded-field border"
                  :class="state.phase === 'ready' ? 'border-primary/55 bg-primary/15 text-primary' : 'border-default bg-(--aurora-well) text-muted'"
                >
                  <UIcon
                    name="i-lucide-mic"
                    class="size-8"
                  />
                </span>
                <span class="grid min-w-0 flex-1 gap-1">
                  <b class="text-[22px] leading-tight font-semibold wrap-break-word text-highlighted">{{ headline }}</b>
                  <span
                    v-if="state.mic"
                    class="text-[13px] text-muted"
                  >Hearing <b class="font-medium text-default">{{ state.mic }}</b></span>
                </span>
              </div>

              <div class="flex items-center gap-3">
                <span class="text-[13px] text-toned">Your voice</span>
                <div
                  class="h-3 flex-1 overflow-hidden rounded-full bg-(--aurora-well)"
                  role="meter"
                  aria-label="Microphone level"
                  :aria-valuenow="Math.round(level * 100)"
                  aria-valuemin="0"
                  aria-valuemax="100"
                >
                  <div
                    class="h-full rounded-full bg-secondary transition-[width] duration-100"
                    :style="{ width: `${state.phase === 'ready' ? Math.min(100, level * 140) : 0}%` }"
                  />
                </div>
              </div>
              <p
                v-if="state.silent"
                class="text-[13px] text-warning"
              >
                No sound from this microphone yet. Check that it isn't muted, or pick another one below.
              </p>

              <div class="grid gap-2">
                <span class="text-[13px] text-toned">Last heard</span>
                <div
                  v-for="item in state.recent"
                  :key="item.at"
                  class="flex min-h-15 items-center gap-3 rounded-field bg-(--aurora-well) px-3.5 py-2"
                >
                  <UIcon
                    :name="OUTCOMES[item.outcome].icon"
                    class="size-5 shrink-0"
                    :class="OUTCOMES[item.outcome].class"
                  />
                  <span class="grid min-w-0 gap-0.5">
                    <b class="text-sm font-medium wrap-break-word text-highlighted">{{ item.heard ? `“${item.heard}”` : 'Nothing' }}</b>
                    <small class="text-xs text-muted">{{ item.detail ? `${item.text}: ${item.detail}` : item.text }}</small>
                  </span>
                </div>
                <p
                  v-if="!state.recent.length"
                  class="text-[13px] text-muted"
                >
                  Nothing yet. Try “{{ settings.wake ? `${settings.wakeWord}, ` : '' }}{{ tries[0] ?? 'turn on glasses' }}”.
                </p>
              </div>
            </FormSection>
          </template>

          <template #sounds>
            <FormSection
              title="Short sounds"
              description="Know what happened without looking. Press one to hear it."
            >
              <template #actions>
                <USwitch
                  :model-value="settings.sounds"
                  size="xl"
                  aria-label="Short sounds"
                  @update:model-value="save({ sounds: $event })"
                />
              </template>
              <template v-if="settings.sounds">
                <div class="grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-2">
                  <button
                    v-for="pack in SOUND_PACKS"
                    :key="pack.value"
                    type="button"
                    class="grid min-h-15 content-center gap-0.5 rounded-field border px-3.5 py-2 text-left"
                    :class="settings.soundPack === pack.value ? 'border-primary bg-primary/15' : 'border-default bg-(--aurora-well)'"
                    :aria-pressed="settings.soundPack === pack.value"
                    @click="pickSoundPack(pack.value)"
                  >
                    <b class="text-sm font-medium text-highlighted">{{ pack.label }}</b>
                    <small class="text-xs text-muted">{{ pack.text }}</small>
                  </button>
                </div>
                <div class="grid gap-1.5">
                  <span class="text-[13px] text-toned">Test them</span>
                  <div class="flex flex-wrap gap-2">
                    <UButton
                      v-for="sound in SOUNDS"
                      :key="sound.value"
                      icon="i-lucide-play"
                      size="lg"
                      color="neutral"
                      variant="subtle"
                      class="min-h-11"
                      @click="trySound(settings.soundPack, sound.value)"
                    >
                      {{ sound.label }}
                    </UButton>
                  </div>
                </div>
                <p class="text-[13px] text-muted">
                  They play on your default output, never into the Voice effects cable.
                </p>
              </template>
            </FormSection>
          </template>

          <template #wake>
            <FormSection
              title="Wake word"
              description="Say it first, then the command, in one breath."
            >
              <template #actions>
                <USwitch
                  :model-value="settings.wake"
                  size="xl"
                  aria-label="Wake word"
                  @update:model-value="save({ wake: $event })"
                />
              </template>
              <template v-if="settings.wake">
                <div class="flex flex-wrap gap-2">
                  <UButton
                    v-for="word in WAKE_WORDS"
                    :key="word"
                    size="lg"
                    class="min-h-11"
                    :color="!ownWord && settings.wakeWord === word ? 'primary' : 'neutral'"
                    :variant="!ownWord && settings.wakeWord === word ? 'solid' : 'subtle'"
                    :aria-pressed="!ownWord && settings.wakeWord === word"
                    @click="pickWakeWord(word)"
                  >
                    {{ word }}
                  </UButton>
                  <UButton
                    size="lg"
                    class="min-h-11"
                    :color="ownWord ? 'primary' : 'neutral'"
                    :variant="ownWord ? 'solid' : 'subtle'"
                    :aria-pressed="ownWord"
                    @click="writingOwn = true"
                  >
                    My own…
                  </UButton>
                </div>
                <label
                  v-if="ownWord"
                  class="grid gap-1.5"
                >
                  <span class="text-[13px] text-toned">Your wake word</span>
                  <UInput
                    :default-value="WAKE_WORDS.includes(settings.wakeWord) ? '' : settings.wakeWord"
                    size="lg"
                    maxlength="40"
                    placeholder="hey kitty"
                    class="w-full"
                    @change="saveOwnWord"
                  />
                  <small class="text-xs text-muted">Two or three real words work best. Press Enter to save.</small>
                </label>
                <p
                  v-if="state.unknownWakeWords.length"
                  class="text-[13px] text-warning"
                >
                  “{{ state.unknownWakeWords.join('”, “') }}” can't be recognized in this language, so the wake word doesn't work. Pick another one.
                </p>
                <p
                  v-else-if="settings.wakeWord === 'claude'"
                  class="text-[13px] text-warning"
                >
                  Short word: it can go off by accident while you talk. “hey claude” is safer.
                </p>
              </template>
              <p
                v-else
                class="text-[13px] text-muted"
              >
                Off. Nothing you say does anything until you push to talk.
              </p>
            </FormSection>
          </template>

          <template #talk>
            <FormSection
              title="Push to talk"
              description="Hold, say the command without the wake word, let go."
            >
              <template #actions>
                <USwitch
                  :model-value="settings.talk"
                  size="xl"
                  aria-label="Push to talk"
                  @update:model-value="save({ talk: $event })"
                />
              </template>
              <template v-if="settings.talk">
                <div class="grid gap-1.5">
                  <span class="text-[13px] text-toned">Hotkey</span>
                  <div class="flex flex-wrap items-center gap-2">
                    <HotkeyButton
                      :model-value="settings.hotkey"
                      @update:model-value="save({ hotkey: $event })"
                    />
                    <UButton
                      v-if="settings.hotkey"
                      size="lg"
                      color="neutral"
                      variant="ghost"
                      icon="i-lucide-x"
                      @click="save({ hotkey: '' })"
                    >
                      Turn off
                    </UButton>
                  </div>
                  <small
                    v-if="hotkeyError"
                    class="text-xs text-error"
                  >{{ hotkeyError }}</small>
                  <small
                    v-else
                    class="text-xs text-muted"
                  >Works from any app, VRChat included.</small>
                </div>
                <p class="text-[13px] text-muted">
                  In VR, use <code class="font-mono text-[12.5px] text-toned">TKOSC/VoiceCommands/Talk</code> from a gesture or your menu.
                </p>
              </template>
            </FormSection>
          </template>

          <template #parameters>
            <FormSection
              title="Avatar parameters"
              description="Optional. Add them to your avatar to talk from a gesture or a menu."
            >
              <div class="grid gap-1.5">
                <div
                  v-for="parameter in PARAMETERS"
                  :key="parameter.name"
                  class="flex min-h-11 items-center gap-2.5"
                >
                  <UBadge
                    :color="parameter.way === 'OUT' ? 'primary' : 'secondary'"
                    variant="outline"
                    class="w-11 justify-center"
                  >
                    {{ parameter.way }}
                  </UBadge>
                  <span class="grid min-w-0 flex-1 gap-0.5">
                    <code class="font-mono text-[12.5px] break-all text-toned">{{ parameter.name }}</code>
                    <small class="text-xs text-muted">{{ parameter.text }}</small>
                  </span>
                  <span class="text-xs text-muted">Bool</span>
                </div>
              </div>
            </FormSection>
          </template>

          <template #mic>
            <FormSection
              title="Microphone and language"
              description="Everything is understood on this PC. Your voice is never sent or saved."
            >
              <template #actions>
                <UButton
                  icon="i-lucide-refresh-cw"
                  color="neutral"
                  variant="ghost"
                  aria-label="Look for microphones again"
                  :loading="loadingMicrophones"
                  @click="loadMicrophones"
                />
              </template>
              <label class="grid gap-1.5">
                <span class="text-[13px] text-toned">Microphone</span>
                <USelect
                  :model-value="settings.mic ?? DEFAULT_MIC"
                  :items="microphoneItems"
                  size="lg"
                  class="w-full"
                  @update:model-value="save({ mic: !$event || $event === DEFAULT_MIC ? null : $event })"
                />
                <small class="text-xs text-muted">Use your real mic, not the cable Voice effects plays into.</small>
              </label>
              <div class="grid gap-1.5">
                <span class="text-[13px] text-toned">I speak</span>
                <SegmentedControl
                  :model-value="settings.language"
                  class="w-full *:flex-1"
                  :items="LANGUAGES"
                  aria-label="Language"
                  @update:model-value="save({ language: $event })"
                />
                <small class="text-xs text-muted">English only for now. French comes later.</small>
              </div>
            </FormSection>
          </template>

          <template #tell>
            <FormSection
              title="Tell me what happened"
              description="So you know it heard you without looking at this page."
            >
              <div class="grid gap-3">
                <label
                  v-for="way in FEEDBACK"
                  :key="way.key"
                  class="flex min-h-11 items-center gap-3"
                >
                  <span class="grid min-w-0 flex-1 gap-0.5">
                    <span class="text-sm font-medium text-highlighted">{{ way.label }}</span>
                    <small class="text-xs wrap-anywhere text-muted">{{ way.text }}</small>
                  </span>
                  <USwitch
                    :model-value="settings[way.key]"
                    size="xl"
                    :aria-label="way.label"
                    @update:model-value="save({ [way.key]: $event })"
                  />
                </label>
              </div>
              <div
                v-if="settings.messages && !isOn('overlay')"
                class="flex flex-wrap items-center gap-2"
              >
                <p class="min-w-0 flex-1 text-[13px] text-warning">
                  Messages need the VR overlay add-on, which is off.
                </p>
                <UButton
                  to="/settings/addons"
                  size="lg"
                  color="neutral"
                  variant="subtle"
                >
                  Open Add-ons
                </UButton>
              </div>
            </FormSection>
          </template>
        </CardColumns>

        <VoiceUndressing
          v-else-if="tab === 'undressing'"
          @change="save({ undress: $event })"
          @list="tab = 'phrases'"
        />

        <VoiceDevices
          v-else-if="tab === 'devices'"
          @change="save({ devices: $event })"
          @list="tab = 'phrases'"
        />

        <template v-else>
          <FormSection
            title="Stop everything"
            :description="`Say “${settings.wake ? `${settings.wakeWord}, ` : ''}stop everything”.`"
          >
            <p class="text-[13px] text-muted">
              Same as the red Stop button, and it never asks for a “yes”. Your voice can't resume: do that in the app. Keep the button, its hotkey or <code class="font-mono text-[12.5px] text-toned">TKOSC/Panic</code> within reach too, as a microphone can miss you.
            </p>
          </FormSection>
          <FormSection
            v-if="isOn('intiface') && toySharing.oneAtATime && toySharing.asks"
            title="When someone asks for a toy"
            :description="settings.language === 'french' ? 'Say “accepte” or “refuse”.' : 'Say “accept” or “refuse”.'"
          >
            <p class="text-[13px] text-muted">
              Answers whoever asked first. Say nothing after “accept”, or it doesn't count.
            </p>
          </FormSection>
          <EmptyState
            v-if="!controls.length"
            icon="i-lucide-message-square"
            title="Nothing to say yet"
            description="Your avatar's controls and presets show up here once they're on the Controls page and Voice commands is ready."
          />
          <template v-else>
            <FormSection
              v-if="tries.length"
              title="Try these"
              description="Made from the avatar you're wearing. Small words like “my” or “the” don't matter."
            >
              <div class="flex flex-wrap gap-2">
                <span
                  v-for="line in tries"
                  :key="line"
                  class="rounded-field bg-(--aurora-well) px-3.5 py-2.5 text-sm text-toned"
                >“{{ line }}”</span>
              </div>
            </FormSection>

            <FormSection
              v-if="questions.length"
              title="Needs a look"
              description="Names it isn't sure about. The rest was named automatically."
            >
              <template #actions>
                <UBadge
                  variant="subtle"
                  size="lg"
                >
                  {{ questions.length }}
                </UBadge>
              </template>
              <div class="grid grid-cols-[repeat(auto-fill,minmax(min(24rem,100%),1fr))] gap-2">
                <div
                  v-for="{ control, question } in questions"
                  :key="`${control.groupId}/${control.controlId}`"
                  class="grid min-w-0 content-between gap-3 rounded-field bg-(--aurora-well) p-3.5"
                >
                  <span class="grid min-w-0 gap-0.5">
                    <small class="truncate text-xs text-muted">{{ groupName(control.groupId) }}</small>
                    <b class="text-sm font-medium wrap-break-word text-highlighted">{{ control.name }}</b>
                    <span class="mt-1 text-sm text-default">{{ question.title }}</span>
                    <small class="text-xs text-muted">{{ question.why }}</small>
                  </span>
                  <span class="flex flex-wrap gap-2">
                    <template v-if="question.yes && question.no">
                      <UButton
                        icon="i-lucide-check"
                        class="min-h-11"
                        @click="correct(control, question.yes)"
                      >
                        Yes
                      </UButton>
                      <UButton
                        color="neutral"
                        variant="subtle"
                        class="min-h-11"
                        @click="correct(control, question.no)"
                      >
                        No
                      </UButton>
                    </template>
                    <UButton
                      :to="`/voice-commands/${control.groupId}/${control.controlId}`"
                      :color="question.yes ? 'neutral' : 'primary'"
                      :variant="question.yes ? 'ghost' : 'solid'"
                      class="min-h-11"
                    >
                      {{ question.yes ? 'Change' : 'Name it' }}
                    </UButton>
                    <UButton
                      v-if="!question.yes"
                      color="neutral"
                      variant="subtle"
                      class="min-h-11"
                      @click="correct(control, { ignored: true })"
                    >
                      Leave out
                    </UButton>
                  </span>
                </div>
              </div>
            </FormSection>

            <FormSection
              title="Your controls"
              :description="`Press one to change what you call it. ${settings.undress.allow ? 'Clothes only come off where you allowed it.' : 'Anything that would undress you is refused.'}`"
            >
              <UInput
                v-model="search"
                icon="i-lucide-search"
                size="lg"
                :placeholder="`Search ${controls.length} controls`"
                aria-label="Search your controls"
                class="w-full"
              />
              <div class="grid gap-2">
                <div
                  v-for="group in groups"
                  :key="group.category"
                  class="grid gap-2"
                >
                  <button
                    type="button"
                    class="flex min-h-13 cursor-pointer items-center gap-3 rounded-field glass px-3.5 text-left"
                    :aria-expanded="isOpen(group.category)"
                    @click="toggleGroup(group.category)"
                  >
                    <b class="flex-1 text-sm font-medium text-highlighted">{{ group.label }}</b>
                    <span class="text-xs text-muted">{{ group.controls.length }}</span>
                    <UIcon
                      name="i-lucide-chevron-down"
                      class="size-4.5 text-muted transition-transform"
                      :class="{ 'rotate-180': isOpen(group.category) }"
                    />
                  </button>
                  <div
                    v-if="isOpen(group.category)"
                    class="grid grid-cols-[repeat(auto-fill,minmax(min(17rem,100%),1fr))] gap-2"
                  >
                    <RouterLink
                      v-for="control in group.controls"
                      :key="`${control.groupId}/${control.controlId}`"
                      :to="`/voice-commands/${control.groupId}/${control.controlId}`"
                      class="grid min-h-13 min-w-0 content-center gap-0.5 rounded-field border border-transparent bg-(--aurora-well) px-3.5 py-2 hover:border-accented"
                    >
                      <b class="text-sm font-medium wrap-break-word text-highlighted">{{ control.name }}</b>
                      <span
                        v-if="control.choice?.ignored"
                        class="text-[13px] text-muted"
                      >Left out</span>
                      <span
                        v-else-if="control.phrases.length"
                        class="text-[13px] wrap-break-word text-muted"
                      >“{{ control.phrases.join('”, “') }}”<template v-if="control.kind === 'slider'">, 0 to 100 percent</template><template v-else-if="control.options.length">: {{ control.options.filter(Boolean).slice(0, 4).join(', ') }}{{ control.options.length > 4 ? '…' : '' }}</template></span>
                      <span
                        v-else
                        class="text-[13px] text-warning"
                      >No words it can recognize yet</span>
                    </RouterLink>
                  </div>
                </div>
                <p
                  v-if="!groups.length"
                  class="text-[13px] text-muted"
                >
                  No control matches “{{ search }}”.
                </p>
              </div>
            </FormSection>
          </template>
        </template>
      </div>
    </div>
  </PageLayout>
</template>
