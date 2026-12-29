<script setup lang="ts">
import ControlSettings from '@renderer/components/controls/ControlSettings.vue'
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import TryControl from '@renderer/components/controls/TryControl.vue'
import { useControlEditor } from '@renderer/composables/useControlEditor'
import { useControls } from '@renderer/composables/useControls'
import { canTry, triedControl } from '@renderer/utils/tryControl'
import { getUUID } from '@renderer/utils/uuid'
import type { ControlType } from '@toolkitosc/shared-ui'
import { onBeforeUnmount } from 'vue'

const props = defineProps<{ type: ControlType['type']; title: string; groupName?: string }>()
const emit = defineEmits<{ add: [control: ControlType]; back: []; close: [] }>()

const editor = useControlEditor(props.type)
const { model, type: currentType, problem } = editor
const { handleCommand } = useControls()
model.value.id = getUUID()
if (props.type !== 'preset') model.value.name = props.title

let added = false
const add = (): void => {
  const control = editor.finished()
  if (!control) return

  added = true
  emit('add', control)
}

onBeforeUnmount(() => {
  if (!added && props.type === 'voice-fx') handleCommand(triedControl(model.value), { type: 'voice-fx', value: false })
})
</script>

<template>
  <SidePanel
    :title="title"
    back
    @back="emit('back')"
    @close="emit('close')"
  >
    <template
      v-if="canTry(currentType)"
      #top
    >
      <TryControl :editor="editor" />
    </template>
    <UFormField label="Name">
      <UInput
        v-model="model.name"
        placeholder="Name this control"
        class="w-full"
      />
    </UFormField>
    <ControlSettings :editor="editor" />

    <template #footer>
      <UButton
        block
        size="lg"
        class="min-h-12"
        :disabled="!!problem || !groupName"
        @click="add"
      >
        {{ !groupName ? 'Open a group first' : (problem ?? `Add to ${groupName}`) }}
      </UButton>
    </template>
  </SidePanel>
</template>
