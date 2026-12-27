<script setup lang="ts">
import AvatarPicture from '@renderer/components/wardrobe/AvatarPicture.vue'
import type { WardrobeAvatar, WardrobeWears } from '@renderer/lib/tauri-bridge'
import { descriptionOf } from '@renderer/utils/avatarSearch'
import { timeAgo } from '@renderer/utils/time'
import { wornFor } from '@renderer/utils/wardrobe'
import { computed } from 'vue'

const props = defineProps<{
  avatar: WardrobeAvatar
  view: 'cards' | 'list'
  pictures: boolean
  wears?: WardrobeWears
  folder?: string
  worn: boolean
  armed: boolean
  changing: boolean
  organizing: boolean
  selected: boolean
}>()

const cards = computed(() => props.view === 'cards')
const description = computed(() => descriptionOf(props.avatar))

const status = computed(() => {
  if (props.changing) return { text: 'Changing…', class: 'text-warning' }
  if (props.armed) return { text: 'Click again to change', class: 'text-primary' }
  if (props.worn) return { text: 'Wearing now', class: 'text-success' }

  return null
})

const history = computed(() =>
  props.wears ? `${props.wears.count}× · ${wornFor(props.wears.timeMs)} · ${timeAgo(props.wears.lastAt)}` : 'No wear time yet'
)
</script>

<template>
  <button
    type="button"
    draggable="true"
    class="relative min-w-0 cursor-pointer overflow-hidden border text-left transition-colors select-none [content-visibility:auto]"
    :class="[
      cards ? 'flex flex-col rounded-panel' : ['flex min-h-16 items-center gap-3 rounded-sm py-2 pr-4', pictures ? 'pl-2' : 'pl-4'],
      armed || selected ? 'border-primary bg-primary/14' : worn ? 'border-success/50 glass' : 'border-transparent glass hover:bg-(--aurora-glass-strong)'
    ]"
    :aria-pressed="organizing ? selected : undefined"
    :aria-current="worn || undefined"
    :title="description ? `${avatar.name}\n${description}` : avatar.name"
  >
    <AvatarPicture
      v-if="pictures"
      :avatar="avatar"
      :class="cards ? 'aspect-4/3 w-full' : 'h-12 w-16 shrink-0 rounded-xs'"
    />
    <span
      class="grid min-w-0 gap-0.5"
      :class="cards ? 'w-full px-3.5 py-3' : 'flex-1'"
    >
      <span
        class="grid min-w-0"
        :class="!cards && 'grid-cols-[auto_minmax(0,1fr)] items-baseline gap-x-2.5'"
      >
        <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ avatar.name || 'Unnamed avatar' }}</b>
        <small
          v-if="description"
          class="truncate text-xs text-toned"
        >{{ description }}</small>
      </span>
      <small
        class="truncate text-xs"
        :class="status?.class ?? 'text-muted'"
        aria-live="polite"
      >{{ status?.text ?? history }}</small>
      <small
        v-if="cards && folder"
        class="truncate text-xs text-dimmed"
      >{{ folder }}</small>
    </span>
    <small
      v-if="!cards && folder"
      class="max-w-1/3 truncate text-xs text-dimmed"
    >{{ folder }}</small>
    <small
      v-if="!cards"
      class="w-22 shrink-0 text-right text-xs text-muted tabular-nums"
    >{{ avatar.controls ? `${avatar.controls} ${avatar.controls === 1 ? 'control' : 'controls'}` : '' }}</small>
    <span
      v-if="organizing || changing"
      class="grid size-7 shrink-0 place-items-center rounded-full"
      :class="[cards && 'absolute top-2.5 right-2.5', selected ? 'bg-primary text-inverted' : 'border-2 border-accented bg-default/80 text-muted']"
    >
      <UIcon
        v-if="changing || selected"
        :name="changing ? 'i-lucide-loader-circle' : 'i-lucide-check'"
        class="size-4"
        :class="changing && 'animate-spin'"
      />
    </span>
  </button>
</template>
