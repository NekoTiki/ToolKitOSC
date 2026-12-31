<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import ConfirmDialog from '@renderer/components/ui/ConfirmDialog.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import AvatarItem from '@renderer/components/wardrobe/AvatarItem.vue'
import FolderItem from '@renderer/components/wardrobe/FolderItem.vue'
import FolderTree from '@renderer/components/wardrobe/FolderTree.vue'
import MoveDialog from '@renderer/components/wardrobe/MoveDialog.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import { useWardrobe } from '@renderer/composables/useWardrobe'
import type { WardrobeAvatar, WardrobeFolder } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { searchAvatars, suggestSearches } from '@renderer/utils/avatarSearch'
import type { Dragged, DropTarget, FolderPlace, FolderRow, WardrobeSort } from '@renderer/utils/wardrobe'
import { EVERYTHING, folderRows, placeAvatars, sortAvatars, startDrag, UNSORTED } from '@renderer/utils/wardrobe'
import { useEventListener, useIntervalFn, useLocalStorage, useTimeoutFn } from '@vueuse/core'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const CONFIRM_FOR_MS = 5000
const DOUBLE_CLICK_MS = 400
const OWNER_CHECK_MS = 60_000

const route = useRoute()
const router = useRouter()
const toast = useToast()
const { openModal: confirm } = useAreYouSureModal()
const { avatars, library, failed, changing, wornId, load, wear } = useWardrobe()

const view = useLocalStorage<'cards' | 'list'>('avatarsView', 'cards')
const sort = useLocalStorage<WardrobeSort>('avatarsSort', 'name')
const owner = useLocalStorage<'all' | 'mine'>('avatarsOwner', 'all')
const pictureOffer = useLocalStorage('avatarsPictureOffer', true)
const expanded = useLocalStorage<string[]>('avatarsExpandedFolders', [])
const search = ref('')
const canAskVrcx = ref(false)
const vrcxAllowed = ref(false)

const refresh = async (): Promise<void> => {
  const [available, allowed] = await Promise.all([api.vrcxAvailable(), api.vrcxGetReadData(), load()])
  vrcxAllowed.value = allowed === true
  canAskVrcx.value = available === 'available' && allowed !== true
}

void refresh()

useEventListener(window, 'focus', () => void load())

useIntervalFn(() => {
  if (vrcxAllowed.value && avatars.value?.some((avatar) => avatar.id === wornId.value && avatar.mine === null)) void load()
}, OWNER_CHECK_MS)

const tryTo = async (title: string, action: () => Promise<unknown>): Promise<boolean> => {
  try {
    await action()

    return true
  } catch (error) {
    toast.add({ title, description: String(error), color: 'error' })

    return false
  }
}

const allowVrcx = async (): Promise<void> => {
  const ok = await confirm({
    title: 'Permission to read VRCX data',
    message:
      'To show **pictures** and tell which avatars are yours, ToolKitOSC reads the avatars VRCX saved on this PC. The pictures are downloaded from VRChat. The HUD can also count friends in your instance. You can change this in Settings > Data.',
    confirmText: 'Allow',
    cancelText: 'Not now',
    danger: false
  })

  if (ok && (await tryTo('Could not save the VRCX permission', () => api.vrcxSetReadData(true)))) await refresh()
}

const rows = computed(() => folderRows(library.value.folders))
const current = computed(() => rows.value.find((row) => row.folder.id === route.params.folder))
const unsorted = computed(() => route.params.folder === UNSORTED)
const paths = computed(() => new Map(rows.value.map((row) => [row.folder.id, row.path])))

watch([current, () => route.params.folder, avatars], () => {
  if (route.name === 'avatars' && avatars.value && route.params.folder && !unsorted.value && !current.value) void router.replace('/avatars')
})

const owned = computed(() => (avatars.value ?? []).filter((avatar) => !vrcxAllowed.value || owner.value === 'all' || avatar.mine))
const foldersOf = (avatar: WardrobeAvatar): string[] => library.value.placed[avatar.id] ?? []
const folderNames = (avatar: WardrobeAvatar): string =>
  foldersOf(avatar)
    .map((id) => paths.value.get(id))
    .filter(Boolean)
    .join(', ')
const countIn = (inside: Set<string>): number => owned.value.filter((avatar) => foldersOf(avatar).some((id) => inside.has(id))).length
const unsortedCount = computed(() => owned.value.filter((avatar) => !foldersOf(avatar).length).length)

const inView = computed(() => {
  const inside = current.value?.inside

  return owned.value.filter((avatar) => {
    const folders = foldersOf(avatar)

    return inside ? folders.some((id) => inside.has(id)) : !unsorted.value || !folders.length
  })
})

const shown = computed(() => sortAvatars(searchAvatars(inView.value, search.value), sort.value, library.value.wears))
const suggestions = computed(() => suggestSearches(inView.value, search.value))

const subfolders = computed(() => {
  const text = search.value.trim().toLowerCase()

  return current.value ? rows.value.filter((row) => row.folder.parent === current.value?.folder.id && row.folder.name.toLowerCase().includes(text)) : []
})

const armed = ref<string | null>(null)
let armedAt = 0
const { start: disarmSoon, stop: keepArmed } = useTimeoutFn(() => (armed.value = null), CONFIRM_FOR_MS, { immediate: false })

const disarm = (): void => {
  keepArmed()
  armed.value = null
}

useEventListener('keydown', (event) => {
  if (event.key === 'Escape') disarm()
})

const organizing = ref(false)
const selected = ref(new Set<string>())

const stopOrganizing = (): void => {
  organizing.value = false
  selected.value.clear()
}

watch([() => route.params.folder, search, owner], () => {
  disarm()
  selected.value.clear()
})

let rangeFrom: string | null = null

const selectRange = (to: string): void => {
  const ids = shown.value.map((avatar) => avatar.id)
  const end = ids.indexOf(to)
  const start = rangeFrom && selected.value.size && ids.includes(rangeFrom) ? ids.indexOf(rangeFrom) : end

  ids.slice(Math.min(start, end), Math.max(start, end) + 1).forEach((id) => selected.value.add(id))
}

const press = async (avatar: WardrobeAvatar, shift: boolean): Promise<void> => {
  if (shift) {
    disarm()
    organizing.value = true
    selectRange(avatar.id)
    rangeFrom = avatar.id

    return
  }

  if (organizing.value) {
    if (!selected.value.delete(avatar.id)) selected.value.add(avatar.id)
    rangeFrom = avatar.id

    return
  }

  if (changing.value || avatar.id === wornId.value) return

  if (armed.value !== avatar.id) {
    armed.value = avatar.id
    armedAt = Date.now()
    disarmSoon()

    return
  }

  if (Date.now() - armedAt < DOUBLE_CLICK_MS) return

  disarm()
  if (await tryTo(`Could not change to ${avatar.name}`, () => wear(avatar.id))) toast.add({ title: `You're now ${avatar.name}`, color: 'success' })
}

const place = async (ids: string[], folder: string | null, outOf: string[]): Promise<void> => {
  if (!(await tryTo('Could not sort the avatars', () => api.wardrobePlace(ids, folder, outOf)))) return

  library.value = { ...library.value, placed: placeAvatars(library.value.placed, ids, folder, outOf) }
  selected.value.clear()

  if (shown.value.length) return
  search.value = ''
  stopOrganizing()
}

const expand = (id: string): void => {
  if (!expanded.value.includes(id)) expanded.value = [...expanded.value, id]
}

watch(
  () => current.value?.folder.id,
  (id) => rows.value.forEach((row) => id && row.folder.id !== id && row.inside.has(id) && expand(row.folder.id)),
  { immediate: true }
)

const moveFolder = async (id: string, parent: string | null, before: string | null = null): Promise<void> => {
  if ((await tryTo('Could not move the folder', () => api.wardrobeMoveFolder(id, parent, before))) && parent) expand(parent)
}

const dragged = ref<Dragged | null>(null)

const dragAvatar = (event: DragEvent, avatar: WardrobeAvatar): void => {
  disarm()

  const ids = selected.value.has(avatar.id) ? [...selected.value] : [avatar.id]

  startDrag(event, ids.length > 1 ? `${ids.length} avatars` : avatar.name)
  dragged.value = { kind: 'avatars', ids, folders: ids.map((id) => library.value.placed[id] ?? []), adds: !current.value }
}

const everyFolder = (): string[] => library.value.folders.map((folder) => folder.id)
const folderHere = (): string[] => [...(current.value?.inside ?? [])]

const dropOn = (target: DropTarget, keep: boolean): void => {
  const item = dragged.value

  dragged.value = null
  if (item?.kind === 'folder') void moveFolder(item.id, null)
  if (item?.kind === 'avatars') void (target === UNSORTED ? place(item.ids, null, everyFolder()) : place(item.ids, target, keep ? [] : folderHere()))
}

const arrange = (place: FolderPlace): void => {
  const item = dragged.value

  dragged.value = null
  if (item?.kind === 'folder') void moveFolder(item.id, place.parent, place.before)
}

const moving = ref<FolderRow | null>(null)
const moveOpen = ref(false)
const adding = ref(false)

const openMove = (row: FolderRow | null, add = false): void => {
  adding.value = add
  moving.value = row
  moveOpen.value = true
}

const moveTargets = computed(() => {
  const row = moving.value

  return row ? rows.value.filter((item) => !row.inside.has(item.folder.id) && item.folder.id !== row.folder.parent) : rows.value
})

const moveTo = (folder: string | null): Promise<void> => {
  if (moving.value) return moveFolder(moving.value.folder.id, folder)
  if (!folder && !current.value) return place([...selected.value], null, everyFolder())

  return place([...selected.value], folder, adding.value ? [] : folderHere())
}

const moveTitle = computed(() => {
  if (moving.value) return `Move ${moving.value.folder.name}`

  return `${adding.value ? 'Add' : 'Move'} ${selected.value.size} ${selected.value.size === 1 ? 'avatar' : 'avatars'}`
})

const outLabel = computed(() => {
  if (moving.value) return moving.value.folder.parent ? 'Top level' : undefined
  if (!current.value) return 'Take out of every folder'

  return adding.value ? undefined : `Take out of ${current.value.folder.name}`
})

const naming = ref<{ folder?: WardrobeFolder; parent: string | null; placing?: boolean } | null>(null)
const namingOpen = ref(false)
const folderName = ref('')

const openNaming = (target: NonNullable<typeof naming.value>): void => {
  naming.value = target
  folderName.value = target.folder?.name ?? ''
  namingOpen.value = true
}

const saveName = async (): Promise<void> => {
  const target = naming.value
  const name = folderName.value.trim()

  if (!target || !name || !namingOpen.value) return

  namingOpen.value = false

  const saved = await tryTo('Could not save the folder', async () => {
    if (target.folder) return api.wardrobeRenameFolder(target.folder.id, name)

    const id = await api.wardrobeAddFolder(name, target.parent)

    if (target.parent) expand(target.parent)
    if (target.placing) await moveTo(id)
  })

  if (!saved) {
    folderName.value = name
    namingOpen.value = true
  }
}

const removeFolder = async (folder: WardrobeFolder): Promise<void> => {
  const to = folder.parent ? paths.value.get(folder.parent) : undefined
  const ok = await confirm({
    title: `Delete ${folder.name}?`,
    message: to ? `Its avatars and subfolders move to ${to}.` : 'Its subfolders move to the top, and its avatars are no longer in a folder.',
    confirmText: 'Delete'
  })

  if (ok) await tryTo('Could not delete the folder', () => api.wardrobeDeleteFolder(folder.id))
}

const folderMenu = (row: FolderRow): DropdownMenuItem[][] => [
  [
    { label: 'New subfolder', icon: 'i-lucide-folder-plus', onSelect: () => openNaming({ parent: row.folder.id }) },
    { label: 'Rename', icon: 'i-lucide-pen', onSelect: () => openNaming({ folder: row.folder, parent: row.folder.parent }) },
    { label: 'Move to…', icon: 'i-lucide-folder-input', disabled: rows.value.length < 2, onSelect: () => openMove(row) }
  ],
  [{ label: 'Delete', icon: 'i-lucide-trash-2', color: 'error', onSelect: () => void removeFolder(row.folder) }]
]

const SORTS: { value: WardrobeSort; label: string; description: string }[] = [
  { value: 'name', label: 'Name', description: 'From A to Z.' },
  { value: 'count', label: 'Most often', description: 'The ones you change to most often. An avatar counts after a minute on, and changing world never counts it again.' },
  { value: 'time', label: 'Most time', description: 'The ones you spend the most time in while VRChat and ToolKitOSC are open.' },
  { value: 'recent', label: 'Recent', description: 'The last ones you wore first.' }
]

const VIEWS = [
  { value: 'cards' as const, icon: 'i-lucide-layout-grid', title: 'Cards' },
  { value: 'list' as const, icon: 'i-lucide-list', title: 'List' }
]

const title = computed(() => current.value?.folder.name ?? (unsorted.value ? 'Not in a folder' : 'All avatars'))

const places = computed(() => [
  { to: '/avatars', active: !current.value && !unsorted.value, icon: 'i-lucide-shirt', label: 'All avatars', count: owned.value.length, target: EVERYTHING },
  { to: `/avatars/${UNSORTED}`, active: unsorted.value, icon: 'i-lucide-folder-x', label: 'Not in a folder', count: unsortedCount.value, target: UNSORTED }
])
</script>

<template>
  <PageLayout>
    <template #sidebar>
      <div class="flex min-h-9 shrink-0 items-center">
        <b class="text-xl font-semibold text-highlighted">Avatars</b>
      </div>
      <UButton
        icon="i-lucide-folder-plus"
        block
        @click="openNaming({ parent: null })"
      >
        New folder
      </UButton>

      <FolderTree
        v-model:expanded="expanded"
        v-model:dragged="dragged"
        :rows="rows"
        :places="places"
        :current="current"
        :count-in="countIn"
        :menu="folderMenu"
        @drop="dropOn"
        @arrange="arrange"
      />
    </template>

    <template #header>
      <PageHeader
        :title="title"
        :meta="avatars ? `${shown.length} ${shown.length === 1 ? 'avatar' : 'avatars'} · click one twice to change to it` : undefined"
        :crumbs="current && current.depth ? [{ label: 'Avatars', to: '/avatars' }, { label: current.path }] : undefined"
      >
        <template #actions>
          <UDropdownMenu
            v-if="current"
            :items="folderMenu(current)"
            :content="{ align: 'end' }"
          >
            <UButton
              icon="i-lucide-ellipsis"
              color="neutral"
              variant="soft"
              :aria-label="`${current.folder.name} actions`"
            />
          </UDropdownMenu>
          <UButton
            v-if="!organizing"
            icon="i-lucide-folder-input"
            color="neutral"
            variant="soft"
            :disabled="!avatars?.length"
            @click="disarm(); organizing = true"
          >
            Organize
          </UButton>
        </template>
      </PageHeader>

      <div class="flex w-full flex-wrap items-center gap-2">
        <UInputMenu
          v-model="search"
          mode="autocomplete"
          :items="suggestions"
          value-key="value"
          ignore-filter
          open-on-focus
          open-on-click
          icon="i-lucide-search"
          :trailing-icon="undefined"
          :trailing="false"
          :placeholder="vrcxAllowed ? 'Search names and descriptions' : 'Search avatars'"
          aria-label="Search avatars"
          class="min-w-44 flex-1"
          :ui="{ content: suggestions.length ? undefined : 'hidden!' }"
        >
          <template #item-trailing="{ item }">
            <small class="text-xs text-muted">{{ item.count }}</small>
          </template>
        </UInputMenu>
        <SegmentedControl
          v-if="vrcxAllowed"
          v-model="owner"
          aria-label="Whose avatars"
          :items="[{ value: 'mine', label: 'Mine', description: 'Only the ones you uploaded.' }, { value: 'all', label: 'All' }]"
        />
        <SegmentedControl
          v-model="sort"
          aria-label="Sort by"
          :items="SORTS"
        />
        <SegmentedControl
          v-model="view"
          aria-label="View"
          :items="VIEWS"
        />
      </div>
    </template>

    <UAlert
      v-if="canAskVrcx && pictureOffer"
      icon="i-lucide-image"
      color="primary"
      variant="subtle"
      class="mb-3.5"
      title="Want pictures?"
      description="VRCX knows what your avatars look like, and which ones are yours."
      :actions="[{ label: 'Use VRCX data', onClick: () => void allowVrcx() }]"
      :close="{ color: 'neutral', variant: 'link' }"
      @update:open="pictureOffer = false"
    />

    <EmptyState
      v-if="failed"
      icon="i-lucide-circle-x"
      title="Could not load your avatars"
      :description="failed"
    >
      <template #actions>
        <UButton @click="refresh">
          Try again
        </UButton>
      </template>
    </EmptyState>
    <EmptyState
      v-else-if="!avatars"
      icon="i-lucide-loader-circle"
      title="Loading your avatars…"
      class="[&>span:first-child]:animate-spin"
    />
    <EmptyState
      v-else-if="!avatars.length"
      icon="i-lucide-shirt"
      title="No avatars yet"
      description="Avatars show up here once you've worn them in VRChat with OSC on."
    />
    <EmptyState
      v-else-if="!shown.length && !subfolders.length"
      icon="i-lucide-folder-open"
      :title="search ? 'No avatar matches' : 'Nothing in here yet'"
      :description="search ? undefined : 'Drag avatars onto this folder, or press Organize to move several at once.'"
    />
    <div
      v-else
      :class="view === 'cards' ? 'grid grid-cols-[repeat(auto-fill,minmax(11.5rem,1fr))] gap-3' : 'grid gap-1.5'"
    >
      <UContextMenu
        v-for="row in subfolders"
        :key="row.folder.id"
        :items="folderMenu(row)"
      >
        <FolderItem
          :row="row"
          :view="view"
          :pictures="vrcxAllowed"
          :count="countIn(row.inside)"
          :dragged="dragged"
          @drop="(keep) => dropOn(row.folder.id, keep)"
        />
      </UContextMenu>
      <AvatarItem
        v-for="avatar in shown"
        :key="`${avatar.id}-${vrcxAllowed}-${avatar.picture}`"
        :avatar="avatar"
        :view="view"
        :pictures="vrcxAllowed"
        :wears="library.wears[avatar.id]"
        :folder="folderNames(avatar)"
        :worn="avatar.id === wornId"
        :armed="avatar.id === armed"
        :changing="avatar.id === changing"
        :organizing="organizing"
        :selected="selected.has(avatar.id)"
        @click="press(avatar, $event.shiftKey)"
        @dragstart="dragAvatar($event, avatar)"
        @dragend="dragged = null"
      />
    </div>

    <MoveDialog
      v-model:open="moveOpen"
      :title="moveTitle"
      :rows="moveTargets"
      :out="outLabel"
      :can-create="!moving"
      @pick="moveTo"
      @create="openNaming({ parent: current?.folder.id ?? null, placing: true })"
    />

    <ConfirmDialog
      v-model:open="namingOpen"
      :title="naming?.folder ? 'Rename folder' : naming?.parent ? 'New subfolder' : 'New folder'"
      :confirm-text="naming?.folder ? 'Rename' : 'Create'"
      :danger="false"
      @confirm="saveName"
      @cancel="namingOpen = false"
    >
      {{ naming?.parent && !naming.folder ? `Inside ${paths.get(naming.parent) ?? 'this folder'}.` : 'Folders are only in ToolKitOSC, VRChat never sees them.' }}
      <template #fields>
        <UInput
          v-model="folderName"
          autofocus
          :maxlength="60"
          placeholder="Folder name"
          aria-label="Folder name"
          @keydown.enter.prevent="saveName"
        />
      </template>
    </ConfirmDialog>

    <template
      v-if="organizing"
      #footer
    >
      <span class="mr-auto text-sm text-muted">{{ selected.size ? `${selected.size} selected` : 'Pick some avatars. Shift+click selects a range.' }}</span>
      <UButton
        color="neutral"
        variant="ghost"
        @click="selected.size === shown.length ? selected.clear() : shown.forEach((avatar) => selected.add(avatar.id))"
      >
        {{ selected.size && selected.size === shown.length ? 'Select none' : 'Select all' }}
      </UButton>
      <UButton
        icon="i-lucide-folder-plus"
        :color="current ? 'neutral' : 'primary'"
        :variant="current ? 'soft' : 'solid'"
        :disabled="!selected.size"
        @click="openMove(null, true)"
      >
        Add to…
      </UButton>
      <UButton
        v-if="current"
        icon="i-lucide-folder-input"
        :disabled="!selected.size"
        @click="openMove(null)"
      >
        Move to…
      </UButton>
      <UButton
        color="neutral"
        variant="soft"
        @click="stopOrganizing"
      >
        Done
      </UButton>
    </template>
  </PageLayout>
</template>
