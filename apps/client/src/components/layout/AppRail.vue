<script setup lang="ts">
import { useAddons } from '@renderer/composables/useAddons'
import { useNavigation } from '@renderer/composables/useNavigation'
import { type NavSection, pageToOpen, savedOrder, sortSections } from '@renderer/utils/navigation'
import { useLocalStorage } from '@vueuse/core'
import { computed, ref } from 'vue'
import { VueDraggable } from 'vue-draggable-plus'
import { useRoute, useRouter } from 'vue-router'

const route = useRoute()
const router = useRouter()
const { sections, current, lastPages } = useNavigation()
const { addons, needsSetup } = useAddons()

// Expanded shows each page's name next to its icon; collapsed is icons only.
const collapsed = useLocalStorage('railCollapsed', false)

const order = useLocalStorage<string[]>('railOrder', [])
const reordering = ref(false)

const shown = computed<NavSection[]>({
  get: () => sortSections(sections.value, order.value),
  set: (list) => {
    order.value = savedOrder(list, order.value)
  }
})

const menu = computed(() => [
  [
    { label: 'Reorder pages', icon: 'i-lucide-grip-vertical', disabled: reordering.value, onSelect: () => (reordering.value = true) },
    { label: 'Reset order', icon: 'i-lucide-rotate-ccw', disabled: !order.value.length, onSelect: () => (order.value = []) }
  ]
])

// Add-ons left for later in the welcome setup that still don't work.
const needingSetup = computed(() => addons.value.filter(needsSetup).length)

const select = (section: NavSection): void => {
  if (reordering.value) return
  const page = pageToOpen(section, route.path, lastPages.value[section.key])
  if (page) void router.push(page.to)
}
</script>

<template>
  <nav
    aria-label="Pages"
    class="flex min-h-0 shrink-0 flex-col border-r border-default"
    :class="collapsed ? 'w-17' : 'w-max min-w-50'"
  >
    <!-- The pages scroll when they don't fit, without a scrollbar; Settings stays at the bottom. -->
    <!-- Right-click opens Reorder pages / Reset order; while reordering, the pages drag instead of navigating. -->
    <UContextMenu :items="menu">
      <div class="flex min-h-0 flex-1 flex-col">
        <VueDraggable
          v-model="shown"
          :disabled="!reordering"
          :animation="200"
          :force-fallback="true"
          class="no-scrollbar flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-2"
        >
          <RailButton
            v-for="item in shown"
            :key="item.key"
            :icon="item.icon"
            :label="item.label"
            :active="item.key === current?.key"
            :badge="item.pages.find((page) => page.badge)?.badge"
            :busy="item.pages.some((page) => page.busy)"
            :alert="item.pages.find((page) => page.alert)?.alert"
            :addon="item.pages.every((page) => page.addon)"
            :collapsed="collapsed"
            :reordering="reordering"
            @click="select(item)"
          />
        </VueDraggable>
      </div>
    </UContextMenu>

    <div class="flex shrink-0 flex-col gap-1 p-2 pt-1">
      <RailButton
        icon="i-lucide-settings"
        label="Settings"
        :active="route.path.startsWith('/settings')"
        :badge="needingSetup"
        :collapsed="collapsed"
        @click="router.push('/settings')"
      />
      <RailButton
        v-if="reordering"
        icon="i-lucide-check"
        label="Done"
        active
        :collapsed="collapsed"
        @click="reordering = false"
      />
      <RailButton
        v-else
        :icon="collapsed ? 'i-lucide-panel-left-open' : 'i-lucide-panel-left-close'"
        :label="collapsed ? 'Expand' : 'Collapse'"
        :collapsed="collapsed"
        @click="collapsed = !collapsed"
      />
    </div>
  </nav>
</template>
