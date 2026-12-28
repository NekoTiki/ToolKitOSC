<script setup lang="ts">
import AddonOff from '@renderer/components/AddonOff.vue'
import AddonsFirstRun from '@renderer/components/AddonsFirstRun.vue'
import AppRail from '@renderer/components/layout/AppRail.vue'
import SectionTabs from '@renderer/components/layout/SectionTabs.vue'
import TopBar from '@renderer/components/layout/TopBar.vue'
import TitleBar from '@renderer/components/TitleBar.vue'
import { useAddons } from '@renderer/composables/useAddons'
import { useAppUpdater } from '@renderer/composables/useAppUpdater'
import { useAutomationRunner } from '@renderer/composables/useAutomationRunner'
import { useLogRetention } from '@renderer/composables/useLogRetention'
import { useMcpBridge } from '@renderer/composables/useMcpBridge'
import { useStopEverythingTriggers } from '@renderer/composables/useStopEverything'
import { useTheme } from '@renderer/composables/useTheme'
import { useVoiceCommandsHotkey } from '@renderer/composables/useVoiceCommands'
import { useVrOverlay } from '@renderer/composables/useVrOverlay'
import { api } from '@renderer/lib/tauri-bridge'
import { onMounted } from 'vue'

// The app shell: title bar, global top bar, then the navigation rail beside whichever page the
// router shows. Pages bring their own context column and header (see layout/PageLayout.vue).
const { loadTheme } = useTheme()
const { isOn, loaded: addonsLoaded, state: addonsState } = useAddons()

onMounted(() => api.ready())
onMounted(() => loadTheme())
useLogRetention()
useAppUpdater()
useStopEverythingTriggers()
useVoiceCommandsHotkey()
useAutomationRunner()
useVrOverlay()
useMcpBridge()
</script>

<template>
  <UApp :toaster="{ position: 'bottom-center' }">
    <div class="flex h-dvh flex-col">
      <TitleBar />
      <TopBar />

      <!-- A new install asks "What do you use?" once, before the app itself. -->
      <AddonsFirstRun
        v-if="addonsState && !addonsState.setupDone"
        class="min-h-0 flex-1"
      />
      <div
        v-else
        class="flex min-h-0 flex-1"
      >
        <AppRail />
        <div class="flex min-w-0 flex-1 flex-col">
          <SectionTabs />
          <!-- Keyed by path, so going from one control's editor to another's starts a fresh draft,
          except routes with `meta.instance`, which share one instance across their sub-routes. -->
          <RouterView v-slot="{ Component, route }">
            <!-- A page of an add-on that's off (e.g. Patterns while Intiface toys is off). -->
            <AddonOff
              v-if="route.meta.addon && addonsLoaded && !isOn(route.meta.addon)"
              :addon-id="route.meta.addon"
              class="min-h-0 min-w-0 flex-1"
            />
            <component
              :is="Component"
              v-else
              :key="route.meta.instance ?? route.fullPath"
              class="min-h-0 min-w-0 flex-1"
            />
          </RouterView>
        </div>
      </div>
    </div>
  </UApp>
</template>
