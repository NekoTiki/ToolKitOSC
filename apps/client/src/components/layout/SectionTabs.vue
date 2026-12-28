<script setup lang="ts">
import { useNavigation } from '@renderer/composables/useNavigation'
import { isOnPage } from '@renderer/utils/navigation'
import { computed, watch } from 'vue'
import { useRoute } from 'vue-router'

const route = useRoute()
const { current, lastPages } = useNavigation()

const active = computed(() => current.value?.pages.find((page) => isOnPage(page, route.path)))

watch(
  () => [current.value?.key, active.value?.key] as const,
  ([section, page]) => {
    if (section && page && lastPages.value[section] !== page) lastPages.value = { ...lastPages.value, [section]: page }
  },
  { immediate: true }
)
</script>

<template>
  <nav
    v-if="current && current.pages.length > 1"
    :aria-label="`${current.label} pages`"
    class="no-scrollbar flex shrink-0 gap-1 overflow-x-auto border-b border-default px-3.5"
  >
    <RouterLink
      v-for="page in current.pages"
      :key="page.key"
      :to="page.to"
      class="relative flex h-12 shrink-0 items-center gap-2 px-3.5 text-sm font-medium transition-colors"
      :class="page.key === active?.key ? 'text-highlighted' : 'text-muted hover:text-default'"
      :aria-current="page.key === active?.key ? 'page' : undefined"
    >
      <UIcon
        :name="page.busy ? 'i-lucide-loader-circle' : page.icon"
        class="size-4.5"
        :class="{ 'text-primary': page.key === active?.key || page.busy, 'animate-spin': page.busy }"
      />
      {{ page.label }}
      <span
        v-if="page.badge"
        class="grid h-4.5 min-w-4.5 place-items-center rounded-full bg-primary px-1 font-mono text-[10px] font-semibold text-inverted"
      >{{ page.badge }}</span>
      <span
        v-else-if="page.alert"
        role="img"
        class="size-2.5 rounded-full"
        :class="page.alert === 'error' ? 'bg-error' : 'bg-success'"
        :aria-label="page.alert === 'error' ? 'Failed' : 'Ready'"
      />
      <span
        v-if="page.key === active?.key"
        class="absolute inset-x-2 bottom-0 h-0.75 rounded-t-full bg-primary"
        aria-hidden="true"
      />
    </RouterLink>
  </nav>
</template>
