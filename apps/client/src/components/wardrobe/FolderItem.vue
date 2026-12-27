<script setup lang="ts">
import type { Dragged, FolderRow } from '@renderer/utils/wardrobe'
import { allowDrop, canDrop, keepsFolders } from '@renderer/utils/wardrobe'
import { computed, ref } from 'vue'

const props = defineProps<{
  row: FolderRow
  view: 'cards' | 'list'
  pictures: boolean
  count: number
  dragged: Dragged | null
}>()

const emit = defineEmits<{ drop: [keep: boolean] }>()

const over = ref(false)
const cards = computed(() => props.view === 'cards')
const accepts = computed(() => props.dragged?.kind === 'avatars' && canDrop(props.dragged, props.row.folder.id))
const subfolders = computed(() => props.row.inside.size - 1)

const hover = (event: DragEvent): void => {
  if (!accepts.value) return
  allowDrop(event, props.dragged, props.row.folder.id)
  over.value = true
}

const leave = (event: DragEvent): void => {
  if (!(event.currentTarget as Element).contains(event.relatedTarget as Node | null)) over.value = false
}

const drop = (event: DragEvent): void => {
  event.preventDefault()
  over.value = false
  if (accepts.value) emit('drop', keepsFolders(event, props.dragged))
}
</script>

<template>
  <RouterLink
    :to="`/avatars/${row.folder.id}`"
    draggable="false"
    class="min-w-0 overflow-hidden border transition-colors select-none"
    :class="[
      cards ? 'flex flex-col rounded-panel' : 'flex min-h-16 items-center gap-3 rounded-sm py-2 pr-4 pl-2',
      over && accepts ? 'border-dashed border-primary bg-primary/20' : 'border-transparent glass hover:bg-(--aurora-glass-strong)'
    ]"
    :title="row.path"
    @dragover="hover"
    @dragleave="leave"
    @drop="drop"
  >
    <span
      v-if="pictures || !cards"
      class="grid place-items-center bg-primary/10 text-primary"
      :class="cards ? 'aspect-4/3 w-full' : 'h-12 w-16 shrink-0 rounded-xs'"
    >
      <UIcon
        name="i-lucide-folder"
        :class="cards ? 'size-12' : 'size-6'"
      />
    </span>
    <span
      class="grid min-w-0 gap-0.5"
      :class="cards ? 'w-full px-3.5 py-3' : 'flex-1'"
    >
      <span class="flex min-w-0 items-center gap-2">
        <UIcon
          v-if="cards && !pictures"
          name="i-lucide-folder"
          class="size-4.5 shrink-0 text-primary"
        />
        <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ row.folder.name }}</b>
      </span>
      <small class="truncate text-xs text-muted">{{ count }} {{ count === 1 ? 'avatar' : 'avatars' }}{{ subfolders ? ` · ${subfolders} ${subfolders === 1 ? 'subfolder' : 'subfolders'}` : '' }}</small>
    </span>
    <UIcon
      v-if="!cards"
      name="i-lucide-chevron-right"
      class="size-4 shrink-0 text-muted"
    />
  </RouterLink>
</template>
