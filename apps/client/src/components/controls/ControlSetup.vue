<script setup lang="ts">
import ControlSettings from '@renderer/components/controls/ControlSettings.vue'
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import { useControlEditor } from '@renderer/composables/useControlEditor'
import type { ControlType } from '@toolkitosc/shared-ui'

const props = defineProps<{ type: ControlType['type']; title: string; groupName?: string }>()
const emit = defineEmits<{ add: [control: ControlType]; back: []; close: [] }>()

const editor = useControlEditor(props.type)
const { model, problem } = editor
if (props.type !== 'preset') model.value.name = props.title

const add = (): void => {
  const control = editor.finished()
  if (control) emit('add', control)
}
</script>

<template>
  <SidePanel
    :title="title"
    back
    @back="emit('back')"
    @close="emit('close')"
  >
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
