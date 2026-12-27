<script setup lang="ts">
import ChoiceCard from '@renderer/components/ui/ChoiceCard.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { AUTOMATIC, useVoiceCommands } from '@renderer/composables/useVoiceCommands'
import type { VoiceCommandsControl } from '@renderer/lib/tauri-bridge'
import { CATEGORIES, isDevice, sayings } from '@renderer/utils/voiceCommands'
import { computed } from 'vue'

const props = defineProps<{ control: VoiceCommandsControl }>()
const { correct } = useVoiceCommands()

const choice = computed(() => props.control.choice ?? AUTOMATIC)
const wearable = computed(() => props.control.category === 'clothing' || props.control.category === 'accessory')
const meanings = computed(() => [
  { value: 'no' as const, label: wearable.value ? 'Worn' : 'Shown' },
  { value: 'yes' as const, label: wearable.value ? 'Taken off' : 'Hidden' }
])

const saveNames = (event: Event): void => {
  const names = (event.target as HTMLInputElement).value
    .split(',')
    .map((name) => name.trim())
    .filter(Boolean)

  correct(props.control, { names: [...new Set(names)] })
}
</script>

<template>
  <div class="@container">
    <div class="grid gap-x-8 gap-y-5 @3xl:grid-cols-2 @6xl:grid-cols-3">
      <div class="grid min-w-0 content-start gap-5">
        <label class="flex min-h-11 cursor-pointer items-center gap-3">
          <span class="grid min-w-0 flex-1 gap-0.5">
            <b class="text-sm font-medium text-highlighted">Use by voice</b>
            <small class="text-xs text-muted">Off: this control never reacts to your voice.</small>
          </span>
          <USwitch
            :model-value="!choice.ignored"
            size="xl"
            @update:model-value="correct(control, { ignored: !$event })"
          />
        </label>
        <div
          v-if="!choice.ignored"
          class="grid gap-1.5"
        >
          <label class="grid gap-1.5">
            <span class="text-sm font-medium text-highlighted">What you call it</span>
            <UInput
              :key="choice.names.join()"
              :default-value="choice.names.join(', ')"
              :placeholder="control.phrases.join(', ') || 'boots, shoes'"
              size="lg"
              maxlength="120"
              class="w-full"
              @change="saveNames"
            />
            <small class="text-xs text-muted">Separate several names with commas. Leave it empty for automatic names.</small>
          </label>
          <p
            v-if="control.unknown.length"
            class="text-[13px] text-warning"
          >
            It can't recognize “{{ control.unknown.join('”, “') }}”. Try a common English word that sounds the same.
          </p>
          <p
            v-if="control.shared"
            class="text-[13px] text-warning"
          >
            “{{ control.shared }}” is also another control's name. Give this one its own.
          </p>
          <p
            v-else-if="control.phrases.length"
            class="text-[13px] text-toned"
          >
            Say “{{ sayings(control).join('” or “') }}”.
          </p>
          <p
            v-else-if="!control.unknown.length"
            class="text-[13px] text-warning"
          >
            No words it can recognize yet. Give it a name you can say.
          </p>
        </div>
      </div>

      <template v-if="!choice.ignored">
        <div
          v-if="control.kind !== 'preset' && !isDevice(control)"
          class="grid min-w-0 content-start gap-2"
        >
          <span class="text-sm font-medium text-highlighted">What it is</span>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-2">
            <ChoiceCard
              v-for="entry in CATEGORIES"
              :key="entry.category"
              :title="entry.one"
              :description="entry.description"
              :selected="control.category === entry.category"
              @click="correct(control, { category: entry.category })"
            />
          </div>
        </div>

        <div
          v-if="control.kind !== 'preset' && !isDevice(control)"
          class="grid min-w-0 content-start gap-5"
        >
          <p
            v-if="control.kind === 'slider' && control.category === 'clothing'"
            class="text-[13px] text-warning"
          >
            A slider can't say which clothes it shows, so any change counts as undressing. If it never takes clothes off, pick “Something else”.
          </p>
          <div
            v-if="control.kind === 'toggle'"
            class="grid gap-1.5"
          >
            <span class="text-sm font-medium text-highlighted">When it's on, it is</span>
            <SegmentedControl
              :model-value="control.reversed ? 'yes' : 'no'"
              class="w-full *:flex-1"
              :items="meanings"
              aria-label="When it's on, it is"
              @update:model-value="correct(control, { reversed: $event === 'yes' })"
            />
            <small class="text-xs text-muted">For toggles that work backwards, like “No Shirt”.</small>
          </div>
          <label
            v-if="control.choice"
            class="flex min-h-11 cursor-pointer items-center gap-3"
          >
            <span class="grid min-w-0 flex-1 gap-0.5">
              <b class="text-sm font-medium text-highlighted">Same on your other avatars</b>
              <small class="text-xs text-muted">For a control that uses the same parameter.</small>
            </span>
            <USwitch
              :model-value="choice.everywhere"
              size="xl"
              @update:model-value="correct(control, { everywhere: $event })"
            />
          </label>
        </div>
      </template>
    </div>
    <UButton
      v-if="control.choice"
      icon="i-lucide-rotate-ccw"
      color="neutral"
      variant="subtle"
      class="mt-5 min-h-11"
      @click="correct(control, { ...AUTOMATIC, everywhere: false })"
    >
      Back to automatic
    </UButton>
  </div>
</template>
