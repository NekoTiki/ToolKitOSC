<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import type { Dragged, DropTarget, FolderPlace, FolderRow, Spot } from '@renderer/utils/wardrobe'
import { allowDrop, canDrop, folderPlace, keepsFolders, spotAt, startDrag, visibleRows } from '@renderer/utils/wardrobe'
import { useTimeoutFn } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

const OPEN_AFTER_MS = 600

const props = defineProps<{
  rows: FolderRow[]
  places: { to: string; active: boolean; icon: string; label: string; count: number; target: DropTarget }[]
  current?: FolderRow
  countIn: (inside: Set<string>) => number
  menu: (row: FolderRow) => DropdownMenuItem[][]
}>()

const emit = defineEmits<{ drop: [target: DropTarget, keep: boolean]; arrange: [place: FolderPlace] }>()

const expanded = defineModel<string[]>('expanded', { required: true })
const dragged = defineModel<Dragged | null>('dragged', { required: true })

const visible = computed(() => visibleRows(props.rows, expanded.value))
const over = ref<DropTarget | null>(null)
const spot = ref<Spot>('inside')

const toggle = (id: string): void => {
  expanded.value = expanded.value.includes(id) ? expanded.value.filter((item) => item !== id) : [...expanded.value, id]
}

const { start: openSoon, stop: dontOpen } = useTimeoutFn(
  () => {
    if (over.value && !expanded.value.includes(over.value)) toggle(over.value)
  },
  OPEN_AFTER_MS,
  { immediate: false }
)

watch([over, spot], () => {
  dontOpen()
  if (spot.value === 'inside' && props.rows.some((row) => row.folder.id === over.value && row.inside.size > 1)) openSoon()
})
watch(dragged, () => (over.value = null))

const hover = (event: DragEvent, target: DropTarget): void => {
  if (!dragged.value) return
  over.value = target
  spot.value = 'inside'
  if (canDrop(dragged.value, target)) allowDrop(event, dragged.value, target)
}

const placeAt = (row: FolderRow, where: Spot): FolderPlace | null =>
  dragged.value?.kind === 'folder' ? folderPlace(props.rows, dragged.value, row.folder, where) : null

const hoverRow = (event: DragEvent, row: FolderRow): void => {
  if (dragged.value?.kind !== 'folder') return hover(event, row.folder.id)

  const box = (event.currentTarget as Element).getBoundingClientRect()

  over.value = row.folder.id
  spot.value = spotAt((event.clientY - box.top) / box.height, row.inside.size > 1 && expanded.value.includes(row.folder.id))
  if (placeAt(row, spot.value)) event.preventDefault()
}

const leave = (event: DragEvent): void => {
  if (!(event.currentTarget as Element).contains(event.relatedTarget as Node | null)) over.value = null
}

const drop = (event: DragEvent, target: DropTarget): void => {
  event.preventDefault()
  if (dragged.value && canDrop(dragged.value, target)) emit('drop', target, keepsFolders(event, dragged.value))
}

const dropRow = (event: DragEvent, row: FolderRow): void => {
  if (dragged.value?.kind !== 'folder') return drop(event, row.folder.id)

  const place = placeAt(row, spot.value)

  event.preventDefault()
  if (place) emit('arrange', place)
}

const drag = (event: DragEvent, row: FolderRow): void => {
  startDrag(event, row.folder.name)
  dragged.value = { kind: 'folder', id: row.folder.id, parent: row.folder.parent, inside: row.inside }
}

const lookRow = (row: FolderRow): string => {
  const active = row === props.current

  if (dragged.value?.kind !== 'folder') return look(row.folder.id, active)
  if (over.value === row.folder.id && spot.value === 'inside' && placeAt(row, 'inside')) return 'border-primary border-dashed bg-primary/20'

  return active ? 'border-primary/50 bg-primary/14' : 'border-transparent'
}

const lineAt = (row: FolderRow): Spot | null =>
  dragged.value?.kind === 'folder' && over.value === row.folder.id && spot.value !== 'inside' && placeAt(row, spot.value) ? spot.value : null

const look = (target: DropTarget, active: boolean): string => {
  if (dragged.value && over.value === target && canDrop(dragged.value, target)) return 'border-primary border-dashed bg-primary/20'

  return active ? 'border-primary/50 bg-primary/14' : 'border-transparent hover:bg-(--aurora-glass)'
}
</script>

<template>
  <nav
    aria-label="Avatar folders"
    class="-mr-1.5 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto pr-1.5"
  >
    <RouterLink
      v-for="item in places"
      :key="item.to"
      :to="item.to"
      draggable="false"
      class="flex min-h-11 shrink-0 items-center gap-2.5 rounded-2xl border px-2.5 text-sm transition-colors"
      :class="look(item.target, item.active)"
      @dragover="hover($event, item.target)"
      @dragleave="leave"
      @drop="drop($event, item.target)"
    >
      <UIcon
        :name="item.icon"
        class="size-4.5 shrink-0"
        :class="item.active ? 'text-primary' : 'text-muted'"
      />
      <span class="min-w-0 flex-1 truncate text-highlighted">{{ item.label }}</span>
      <small class="text-xs text-muted">{{ item.count }}</small>
    </RouterLink>

    <USeparator
      v-if="rows.length"
      class="shrink-0 px-2.5 py-1.5"
    />

    <UContextMenu
      v-for="row in visible"
      :key="row.folder.id"
      :items="menu(row)"
    >
      <RouterLink
        :to="`/avatars/${row.folder.id}`"
        draggable="true"
        class="group/row relative isolate flex min-h-11 shrink-0 items-center gap-2.5 rounded-2xl border px-2.5 text-sm transition-colors before:absolute before:inset-x-0 before:-inset-y-1 before:-z-10"
        :class="[lookRow(row), dragged?.kind === 'folder' && dragged.id === row.folder.id && 'opacity-50']"
        :style="{ marginLeft: `${Math.min(row.depth, 5) * 14}px` }"
        :title="row.path"
        @click="row === current && row.inside.size > 1 && toggle(row.folder.id)"
        @dragstart="drag($event, row)"
        @dragend="dragged = null"
        @dragover="hoverRow($event, row)"
        @dragleave="leave"
        @drop="dropRow($event, row)"
      >
        <span class="relative grid size-4.5 shrink-0">
          <button
            v-if="row.inside.size > 1"
            type="button"
            class="peer absolute -inset-1.5 z-10 grid cursor-pointer place-items-center rounded-full bg-(--aurora-glass-strong) text-highlighted opacity-0 transition-opacity group-hover/row:opacity-100 before:absolute before:-inset-1.5 hover:bg-primary/25 focus-visible:opacity-100 pointer-coarse:opacity-100"
            :aria-expanded="expanded.includes(row.folder.id)"
            :aria-label="`Subfolders of ${row.folder.name}`"
            @click.prevent.stop="toggle(row.folder.id)"
          >
            <UIcon
              name="i-lucide-chevron-right"
              class="size-4.5 transition-transform"
              :class="expanded.includes(row.folder.id) && 'rotate-90'"
            />
          </button>
          <UIcon
            :name="row === current ? 'i-lucide-folder-open' : 'i-lucide-folder'"
            class="size-4.5 transition-opacity"
            :class="[
              row === current ? 'text-primary' : 'text-muted',
              row.inside.size > 1 && 'group-hover/row:opacity-0 peer-focus-visible:opacity-0 pointer-coarse:opacity-0'
            ]"
          />
        </span>
        <span class="min-w-0 flex-1 truncate text-highlighted">{{ row.folder.name }}</span>
        <small class="min-w-6 text-right text-xs text-muted tabular-nums">{{ countIn(row.inside) }}</small>
        <span
          v-if="lineAt(row)"
          class="pointer-events-none absolute inset-x-1 h-0.5 rounded-full bg-primary"
          :class="lineAt(row) === 'before' ? '-top-1' : '-bottom-1'"
        />
      </RouterLink>
    </UContextMenu>
  </nav>
</template>
