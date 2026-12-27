<script setup lang="ts">
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import type { ControlGroup } from '@toolkitosc/shared-ui'

defineProps<{ count: number; groups: ControlGroup[]; pinned: boolean }>()
const emit = defineEmits<{ close: []; move: [groupId: string]; moveNew: []; pin: []; duplicate: []; delete: [] }>()
</script>

<template>
  <SidePanel
    :title="`${count} controls`"
    close-label="Done"
    @close="emit('close')"
  >
    <div class="grid gap-2">
      <span class="text-[13px] font-medium">Move them to</span>
      <UButton
        v-for="group in groups"
        :key="group.id"
        icon="i-lucide-folder"
        color="neutral"
        variant="outline"
        block
        class="min-h-11 justify-start"
        @click="emit('move', group.id)"
      >
        <span class="truncate">{{ group.name }}</span>
      </UButton>
      <UButton
        icon="i-lucide-folder-plus"
        color="neutral"
        variant="outline"
        block
        class="min-h-11 justify-start"
        @click="emit('moveNew')"
      >
        A new group
      </UButton>
    </div>
    <div class="h-px bg-(--ui-border)" />
    <UButton
      icon="i-lucide-pin"
      color="neutral"
      variant="outline"
      block
      class="min-h-11"
      @click="emit('pin')"
    >
      {{ pinned ? 'Unpin them' : 'Pin them' }}
    </UButton>
    <UButton
      icon="i-lucide-copy"
      color="neutral"
      variant="outline"
      block
      class="min-h-11"
      @click="emit('duplicate')"
    >
      Duplicate them
    </UButton>
    <UButton
      icon="i-lucide-trash-2"
      color="error"
      variant="outline"
      block
      class="min-h-11"
      @click="emit('delete')"
    >
      Delete them
    </UButton>
  </SidePanel>
</template>
