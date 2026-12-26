<script setup lang="ts">
import { useWardrobe } from '@renderer/composables/useWardrobe'
import type { WardrobeAvatar } from '@renderer/lib/tauri-bridge'
import { useIntersectionObserver } from '@vueuse/core'
import { ref, useTemplateRef } from 'vue'

const props = defineProps<{ avatar: WardrobeAvatar }>()

const { picture } = useWardrobe()
const box = useTemplateRef('box')
const src = ref<string | null>(null)

const { stop } = useIntersectionObserver(
  box,
  ([entry]) => {
    if (!entry?.isIntersecting) return
    stop()
    if (props.avatar.picture) void picture(props.avatar.id).then((value) => (src.value = value))
  },
  { rootMargin: '200px' }
)
</script>

<template>
  <span
    ref="box"
    class="grid place-items-center overflow-hidden bg-(--aurora-well) text-dimmed"
  >
    <img
      v-if="src"
      :src="src"
      alt=""
      draggable="false"
      class="size-full object-cover"
    >
    <UIcon
      v-else
      name="i-lucide-user-round"
      class="size-1/3 max-w-10"
    />
  </span>
</template>
