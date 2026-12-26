<script setup lang="ts">
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import type { ControlGroup } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const props = defineProps<{ group: ControlGroup; first: boolean; last: boolean }>()
const emit = defineEmits<{ close: []; toggleHidden: []; keepDrafts: []; shift: [by: -1 | 1]; selectAll: []; duplicate: []; delete: [] }>()
const name = defineModel<string>('name', { required: true })

const drafts = computed(() => props.group.controls.filter((control) => control.createdBy).length)
</script>

<template>
  <SidePanel
    title="Group"
    close-label="Done"
    @close="emit('close')"
  >
    <p class="text-[13px] text-muted">
      Tap a control to edit it. Tick several to move them together.
    </p>
    <UButton
      v-if="drafts"
      icon="i-lucide-check"
      block
      class="min-h-11"
      @click="emit('keepDrafts')"
    >
      Keep {{ drafts === 1 ? 'the draft' : `all ${drafts} drafts` }}
    </UButton>
    <UFormField label="Name">
      <UInput
        v-model.lazy="name"
        class="w-full"
      />
    </UFormField>
    <UCheckbox
      :model-value="!group.hidden"
      label="Viewers can see this group"
      size="lg"
      @update:model-value="emit('toggleHidden')"
    />
    <UFormField label="Place in the list">
      <div class="grid grid-cols-2 gap-2">
        <UButton
          icon="i-lucide-arrow-up"
          color="neutral"
          variant="outline"
          block
          class="min-h-11"
          :disabled="first"
          @click="emit('shift', -1)"
        >
          Move up
        </UButton>
        <UButton
          icon="i-lucide-arrow-down"
          color="neutral"
          variant="outline"
          block
          class="min-h-11"
          :disabled="last"
          @click="emit('shift', 1)"
        >
          Move down
        </UButton>
      </div>
    </UFormField>
    <UButton
      icon="i-lucide-square-check-big"
      color="neutral"
      variant="outline"
      block
      class="min-h-11"
      :disabled="!group.controls.length"
      @click="emit('selectAll')"
    >
      Select every control
    </UButton>
    <UButton
      icon="i-lucide-copy"
      color="neutral"
      variant="outline"
      block
      class="min-h-11"
      @click="emit('duplicate')"
    >
      Duplicate group
    </UButton>
    <UButton
      icon="i-lucide-trash-2"
      color="error"
      variant="outline"
      block
      class="min-h-11"
      @click="emit('delete')"
    >
      Delete group
    </UButton>
  </SidePanel>
</template>
