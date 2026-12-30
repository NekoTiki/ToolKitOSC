<script setup lang="ts">
import ControlSettings from '@renderer/components/controls/ControlSettings.vue'
import NameValuesPanel from '@renderer/components/controls/NameValuesPanel.vue'
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import TryControl from '@renderer/components/controls/TryControl.vue'
import DraftNotice from '@renderer/components/DraftNotice.vue'
import IconSelectMenu from '@renderer/components/IconSelectMenu.vue'
import VoiceNameFields from '@renderer/components/VoiceNameFields.vue'
import { useControlEditor } from '@renderer/composables/useControlEditor'
import { useControls } from '@renderer/composables/useControls'
import { useLockedControls } from '@renderer/composables/useLockedControls'
import { useViewerGroups } from '@renderer/composables/useViewerGroups'
import { useVoiceCommands } from '@renderer/composables/useVoiceCommands'
import { aiMarkOf, keptControl } from '@renderer/utils/aiMark'
import { profileRulesFor } from '@renderer/utils/profileRules'
import { canTry } from '@renderer/utils/tryControl'
import type { ControlType, EnumControl } from '@toolkitosc/shared-ui'
import { isOpenShockType, isUnnamed } from '@toolkitosc/shared-ui'
import _ from 'lodash'
import { computed, onBeforeUnmount, ref, watch } from 'vue'

const SAVE_AFTER_MS = 400

const props = defineProps<{ control: ControlType; groupId: string }>()
const emit = defineEmits<{ close: []; move: [groupId: string]; shift: [by: -1 | 1]; duplicate: []; delete: []; activity: [] }>()

const { controls, updateControl } = useControls()

const editor = useControlEditor(props.control)
const { model, type, problem } = editor
const controlId = props.control.id

const options = computed<EnumControl['options']>({
  get: () => model.value.options ?? [],
  set: (value) => (model.value.options = value)
})
const naming = ref((type.value === 'enum' || type.value === 'step-enum') && !!model.value.inputAddress && options.value.every(isUnnamed))

const save = (): void => {
  const control = editor.finished()
  const group = controls.value.find((g) => g.controls.some((c) => c.id === controlId))
  const live = group?.controls.find((c) => c.id === controlId)

  if (control && group) updateControl(group.id, { ...control, pinned: live?.pinned })
}
const saveSoon = _.debounce(save, SAVE_AFTER_MS)

watch(model, () => saveSoon(), { deep: true })
onBeforeUnmount(() => saveSoon.flush())

const duplicate = (): void => {
  saveSoon.flush()
  emit('duplicate')
}

const keep = (): void => {
  model.value = keptControl(model.value)
}

const { controls: spoken } = useVoiceCommands()
const voice = computed(() => spoken.value.find((entry) => entry.groupId === props.groupId && entry.controlId === controlId))
const voiceOpen = ref(false)

const { lockedControlGroups } = useLockedControls()
const { viewerGroups } = useViewerGroups()
const profileRules = computed(() => profileRulesFor(controlId, lockedControlGroups.value, viewerGroups.value))

const mark = computed(() => aiMarkOf(model.value))
const groupItems = computed(() => controls.value.map((group) => ({ label: group.name, value: group.id })))
const index = computed(() => controls.value.find((group) => group.id === props.groupId)?.controls.findIndex((c) => c.id === controlId) ?? 0)
const count = computed(() => controls.value.find((group) => group.id === props.groupId)?.controls.length ?? 0)
</script>

<template>
  <NameValuesPanel
    v-if="naming"
    v-model="options"
    :name="model.name ?? ''"
    :address="model.inputAddress ?? ''"
    @back="naming = false"
    @close="emit('close')"
  />
  <SidePanel
    v-else
    title="Control"
    close-label="Done"
    @close="emit('close')"
  >
    <template
      v-if="canTry(type)"
      #top
    >
      <TryControl :editor="editor" />
    </template>
    <DraftNotice
      v-if="model.createdBy"
      :created-by="model.createdBy"
      @keep="keep"
      @discard="emit('delete')"
    />
    <p
      v-else-if="mark"
      class="flex items-center gap-2 text-[13px] text-muted"
    >
      <UIcon
        name="i-lucide-bot"
        class="size-4 shrink-0 text-primary"
      />
      <span>{{ mark.action === 'created' ? 'Created' : 'Edited' }} with {{ mark.assistant }}, {{ new Date(mark.at).toLocaleDateString() }}</span>
    </p>
    <UFormField label="Name">
      <UInput
        v-model="model.name"
        placeholder="Name this control"
        class="w-full"
      />
    </UFormField>
    <UFormField
      v-if="!isOpenShockType(type) && type !== 'open-shock-hold'"
      label="Icon"
    >
      <IconSelectMenu
        v-model="model.icon"
        class="w-full"
        @keyup.backspace="model.icon = ''"
      />
    </UFormField>

    <ControlSettings
      :editor="editor"
      @name-values="naming = true"
    />

    <div
      v-if="voice"
      class="grid gap-3.5 rounded-field bg-(--aurora-well) px-3.5 py-1.5"
    >
      <button
        type="button"
        class="flex min-h-11 cursor-pointer items-center gap-3 text-left"
        :aria-expanded="voiceOpen"
        @click="voiceOpen = !voiceOpen"
      >
        <UIcon
          name="i-lucide-mic"
          class="size-4.5 shrink-0 text-primary"
        />
        <span class="grid min-w-0 flex-1">
          <b class="text-sm font-medium text-highlighted">By voice</b>
          <small class="truncate text-xs text-muted">{{ voice.choice?.ignored ? 'Left out' : voice.phrases.length ? `“${voice.phrases.join('”, “')}”` : 'Needs a name' }}</small>
        </span>
        <UIcon
          name="i-lucide-chevron-down"
          class="size-4.5 shrink-0 text-muted transition-transform"
          :class="{ 'rotate-180': voiceOpen }"
        />
      </button>
      <VoiceNameFields
        v-if="voiceOpen"
        class="pb-2"
        :control="voice"
      />
    </div>

    <UFormField
      v-if="profileRules.length"
      label="In your profiles"
      description="These change what viewers can do with it."
    >
      <div class="grid gap-2">
        <RouterLink
          v-for="rule in profileRules"
          :key="rule.id"
          :to="rule.link"
          class="flex min-h-14 items-center gap-3 rounded-field bg-(--aurora-well) px-3.5 py-2"
        >
          <UIcon
            name="i-lucide-lock"
            class="size-4.5 shrink-0 text-primary"
          />
          <span class="grid min-w-0 flex-1">
            <b class="truncate text-sm font-medium text-highlighted">{{ rule.name }}</b>
            <small class="truncate text-xs text-muted">{{ rule.summary }}</small>
          </span>
          <UIcon
            name="i-lucide-chevron-right"
            class="size-4.5 shrink-0 text-muted"
          />
        </RouterLink>
      </div>
    </UFormField>

    <UFormField label="Group">
      <USelect
        :model-value="groupId"
        :items="groupItems"
        class="w-full"
        @update:model-value="emit('move', $event)"
      />
    </UFormField>
    <UFormField label="Place in the group">
      <div class="grid grid-cols-2 gap-2">
        <UButton
          icon="i-lucide-chevron-left"
          color="neutral"
          variant="outline"
          block
          class="min-h-11"
          :disabled="index <= 0"
          @click="emit('shift', -1)"
        >
          Earlier
        </UButton>
        <UButton
          trailing-icon="i-lucide-chevron-right"
          :ui="{ trailingIcon: 'ms-0' }"
          color="neutral"
          variant="outline"
          block
          class="min-h-11"
          :disabled="index >= count - 1"
          @click="emit('shift', 1)"
        >
          Later
        </UButton>
      </div>
    </UFormField>
    <UButton
      icon="i-lucide-history"
      color="neutral"
      variant="outline"
      block
      class="min-h-11"
      @click="emit('activity')"
    >
      Activity
    </UButton>
    <div class="grid grid-cols-2 gap-2">
      <UButton
        icon="i-lucide-copy"
        color="neutral"
        variant="outline"
        block
        class="min-h-11"
        @click="duplicate"
      >
        Duplicate
      </UButton>
      <UButton
        icon="i-lucide-trash-2"
        color="error"
        variant="outline"
        block
        class="min-h-11"
        @click="emit('delete')"
      >
        Delete
      </UButton>
    </div>

    <template #footer>
      <p
        class="text-[13px]"
        :class="problem ? 'text-warning' : 'text-muted'"
        role="status"
      >
        {{ problem ? `Not saved yet. ${problem}` : 'Changes save as you make them.' }}
      </p>
    </template>
  </SidePanel>
</template>
