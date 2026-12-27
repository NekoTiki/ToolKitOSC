<script setup lang="ts">
import type { CommandPaletteItem } from '@nuxt/ui'
import type { FolderRow } from '@renderer/utils/wardrobe'
import { computed } from 'vue'

const props = defineProps<{
  title: string
  rows: FolderRow[]
  out?: string
  canCreate?: boolean
}>()

const emit = defineEmits<{ pick: [folder: string | null]; create: [] }>()
const open = defineModel<boolean>('open', { required: true })

const close = (then: () => void): void => {
  open.value = false
  then()
}

const groups = computed(() => {
  const others: CommandPaletteItem[] = []

  if (props.canCreate) others.push({ label: 'New folder…', icon: 'i-lucide-folder-plus', onSelect: () => close(() => emit('create')) })
  if (props.out) others.push({ label: props.out, icon: 'i-lucide-folder-x', onSelect: () => close(() => emit('pick', null)) })

  return [
    {
      id: 'folders',
      items: props.rows.map((row) => ({ label: row.path, icon: 'i-lucide-folder', onSelect: () => close(() => emit('pick', row.folder.id)) }))
    },
    { id: 'others', ignoreFilter: props.canCreate, items: others }
  ].filter((group) => group.items.length)
})
</script>

<template>
  <UModal
    v-model:open="open"
    :title="title"
    description="Pick a folder"
    :ui="{ content: 'max-w-120 rounded-panel', description: 'sr-only', body: 'p-0 sm:p-0' }"
  >
    <template #body>
      <UCommandPalette
        :groups="groups"
        :fuse="{ resultLimit: 500, fuseOptions: { ignoreLocation: true, threshold: 0.2 } }"
        placeholder="Search folders"
        class="h-96"
      />
    </template>
  </UModal>
</template>
