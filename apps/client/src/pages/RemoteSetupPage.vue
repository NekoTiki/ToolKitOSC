<script setup lang="ts">
import PageHeader from '@renderer/components/layout/PageHeader.vue'
import PageLayout from '@renderer/components/layout/PageLayout.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import type { RadialView } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { computed, ref } from 'vue'

const LISTING_URL = 'https://nekotiki.github.io/ToolKitOSC-Remote/index.json'
const RELEASE_URL = 'https://github.com/NekoTiki/ToolKitOSC-Remote/releases/latest'
const VRCFURY_URL = 'https://vrcfury.com/download'

const LAYOUTS = [
  { name: 'Typed', menu: 'A folder for each kind of slot', slots: '8 toggles, 8 sliders, 8 buttons, 4 options' },
  { name: 'Mixed', menu: 'Everything on one page', slots: '4 toggles, 2 sliders, 1 button, 1 option' }
]

const toast = useToast()
const view = ref<RadialView | null>(null)

api.onRemoteRadial((value) => (view.value = value))
void api.remotesRadial().then((value) => (view.value = value))

const check = computed(() => {
  if (!view.value?.avatarId) return { color: 'neutral' as const, icon: 'i-lucide-person-standing', title: 'No avatar loaded', description: 'Put on your avatar in VRChat with OSC on.' }
  if (!view.value.slots.length)
    return { color: 'warning' as const, icon: 'i-lucide-circle-dashed', title: `No menu found on ${view.value.avatarName}`, description: 'This updates by itself once you wear an avatar that has it.' }

  return { color: 'success' as const, icon: 'i-lucide-circle-check', title: `Menu found on ${view.value.avatarName}`, description: `${view.value.slots.length} slots, ready to bind.` }
})

const copyListing = async (): Promise<void> => {
  try {
    await navigator.clipboard.writeText(LISTING_URL)
    toast.add({ title: 'Link copied', icon: 'i-lucide-clipboard-check', color: 'success' })
  } catch (error) {
    toast.add({ title: "Couldn't copy the link", description: String(error), color: 'error' })
  }
}
</script>

<template>
  <PageLayout>
    <template #header>
      <PageHeader
        title="Avatar menu setup"
        :crumbs="[{ label: 'Remotes', to: '/remotes' }, { label: 'Avatar menu setup' }]"
      />
    </template>

    <div class="grid items-start gap-3.5 xl:grid-cols-2">
      <p class="max-w-3xl text-sm text-muted xl:col-span-2">
        Add a radial menu to your own avatar, to use other people's controls from inside VRChat. You need the avatar's Unity project. The people you control don't need any of this.
      </p>

      <FormSection
        title="1. Get the package"
        description="It uses VRCFury to build the menu, so your project needs both."
        class="xl:col-span-2"
      >
        <template #actions>
          <UButton
            icon="i-lucide-external-link"
            color="neutral"
            variant="subtle"
            @click="api.openUrl(VRCFURY_URL)"
          >
            Get VRCFury
          </UButton>
        </template>
        <div class="grid gap-3 sm:grid-cols-2">
          <div class="grid content-start gap-2.5 rounded-field well px-3.5 py-3">
            <b class="text-sm font-semibold text-highlighted">With Creator Companion (recommended)</b>
            <ol class="grid list-decimal gap-2 pl-5 text-sm text-muted marker:text-dimmed">
              <li>If you don't have VRCFury in Creator Companion yet, get it first.</li>
              <li>Add the ToolKitOSC listing with the button below.</li>
              <li>Open your project's packages and add <b class="text-highlighted">ToolKitOSC Remote</b>.</li>
            </ol>
            <div class="flex flex-wrap gap-2">
              <UButton
                icon="i-lucide-plus"
                @click="api.openUrl(`vcc://vpm/addRepo?url=${encodeURIComponent(LISTING_URL)}`)"
              >
                Add to Creator Companion
              </UButton>
              <UButton
                icon="i-lucide-clipboard-copy"
                color="neutral"
                variant="subtle"
                @click="copyListing"
              >
                Copy the link
              </UButton>
            </div>
            <p class="text-[13px] text-muted">
              If the button does nothing, copy the link and paste it in Creator Companion under Settings > Packages > Add Repository.
            </p>
          </div>
          <div class="grid content-start gap-2.5 rounded-field well px-3.5 py-3">
            <b class="text-sm font-semibold text-highlighted">With a .unitypackage</b>
            <ol class="grid list-decimal gap-2 pl-5 text-sm text-muted marker:text-dimmed">
              <li>Install VRCFury in your project first.</li>
              <li>Download <b class="text-highlighted">ToolKitOSC-Remote-….unitypackage</b> from the latest release.</li>
              <li>With your project open in Unity, double-click the file and press <b class="text-highlighted">Import</b>.</li>
            </ol>
            <div>
              <UButton
                icon="i-lucide-external-link"
                color="neutral"
                variant="subtle"
                @click="api.openUrl(RELEASE_URL)"
              >
                Open the download page
              </UButton>
            </div>
          </div>
        </div>
      </FormSection>

      <FormSection
        title="2. Put it on your avatar"
        description="It costs no synced bits, and your own menus and controllers aren't changed."
      >
        <ol class="grid list-decimal gap-2 pl-5 text-sm text-muted marker:text-dimmed">
          <li>In Unity's Project window, open <b class="text-highlighted">Packages > ToolKitOSC Remote</b>.</li>
          <li>Drag the <b class="text-highlighted">ToolKitOSC Remote</b> prefab onto your avatar in the Hierarchy, so it sits inside it.</li>
          <li>Click it, then pick a <b class="text-highlighted">Layout</b> and how many <b class="text-highlighted">People</b> you want to control, up to 4.</li>
          <li>Upload your avatar as usual.</li>
        </ol>
        <dl class="grid gap-2 sm:grid-cols-2">
          <div
            v-for="layout in LAYOUTS"
            :key="layout.name"
            class="grid content-start gap-0.5 rounded-field well px-3.5 py-2.5 text-[13px] text-muted"
          >
            <dt class="text-sm font-semibold text-highlighted">
              {{ layout.name }}
            </dt>
            <dd>{{ layout.menu }}</dd>
            <dd>Per person: {{ layout.slots }}. You can change the counts.</dd>
          </div>
        </dl>
      </FormSection>

      <div class="grid gap-3.5">
        <FormSection
          title="3. Check it in VRChat"
          description="Wear the avatar. ToolKitOSC looks for the menu by itself."
        >
          <UAlert
            :color="check.color"
            :icon="check.icon"
            :title="check.title"
            :description="check.description"
            variant="subtle"
          />
          <p class="text-[13px] text-muted">
            Uploaded it but nothing is found? In VRChat's radial menu, use Options > OSC > Reset Config, then change avatar and back.
          </p>
        </FormSection>

        <FormSection
          title="4. Choose what each slot does"
          description="Add a person with their share link, pick them for a folder (P1 to P4), then bind the slots to their controls. Toys fit sliders and patterns fit options. On a button, you hold toys, patterns, shocks, bHaptics and OWO for 1 second."
        >
          <div class="flex flex-wrap gap-2">
            <UButton
              icon="i-lucide-gamepad-2"
              to="/remotes/radial"
            >
              Radial bindings
            </UButton>
            <UButton
              icon="i-lucide-plus"
              color="neutral"
              variant="subtle"
              to="/remotes/add"
            >
              Add a remote
            </UButton>
          </div>
        </FormSection>
      </div>
    </div>
  </PageLayout>
</template>
