<script setup lang="ts">
import HudLayout from '@renderer/components/settings/HudLayout.vue'
import SettingsColumns from '@renderer/components/settings/SettingsColumns.vue'
import type { StatusInfo } from '@renderer/components/settings/StatusLine.vue'
import StatusLine from '@renderer/components/settings/StatusLine.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useAddons } from '@renderer/composables/useAddons'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import type { OverlayHud, OverlayNotify, OverlaySettings, OverlayStatus, OverlayTarget } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { HudArrangement } from '@renderer/utils/hudLayout'
import { computed, onBeforeUnmount, ref, watch } from 'vue'

// Settings > VR overlay, in three tabs: the panel on your wrist in SteamVR, the HUD at the edges of
// your view, and toasts in XSOverlay or OVR Toolkit when viewers do something. Only you see them,
// unlike the chatbox.
const { getAddon } = useAddons()
const toast = useToast()
const { openModal: confirm } = useAreYouSureModal()
const settings = ref<OverlaySettings | null>(null)
const dev = import.meta.env.DEV

void api.overlaySettings().then((value) => (settings.value = value))

type Category = 'wrist' | 'hud' | 'toasts'

const category = ref<Category>('wrist')

const CATEGORIES: { value: Category; label: string; icon: string }[] = [
  { value: 'wrist', label: 'Wrist panel', icon: 'i-lucide-watch' },
  { value: 'hud', label: 'HUD', icon: 'i-lucide-scan' },
  { value: 'toasts', label: 'Toasts', icon: 'i-lucide-bell' }
]

const TARGETS: { value: OverlayTarget; label: string }[] = [
  { value: 'auto', label: 'Auto' },
  { value: 'xsoverlay', label: 'XSOverlay' },
  { value: 'ovrtoolkit', label: 'OVR Toolkit' },
  { value: 'off', label: 'Off' }
]

const HANDS: { value: 'left' | 'right'; label: string }[] = [
  { value: 'left', label: 'Left' },
  { value: 'right', label: 'Right' }
]

const FOLLOWS: { value: OverlayHud['follow']; label: string }[] = [
  { value: 'lazy', label: 'Lazy' },
  { value: 'glued', label: 'Glued' }
]

const EVENTS: { key: Exclude<keyof OverlayNotify, 'to' | 'headsetCharge'>; label: string; description: string }[] = [
  { key: 'shocks', label: 'Shocks and OWO', description: '"Sam fired Shocker · 40 % · 1s". Never merged with anything else.' },
  { key: 'toys', label: 'Toys', description: '"Sam set Lush to 80 %"' },
  { key: 'controls', label: 'Other controls', description: '"Alex turned on Ears"' },
  { key: 'viewers', label: 'Viewers joining', description: '"Mika joined · 4 watching"' },
  { key: 'requests', label: 'Toy requests', description: '"Kim wants a turn on Lush". Never merged with anything else.' },
  { key: 'stop', label: 'Stop everything', description: '"Everything stopped" and "Controls resumed"' },
  { key: 'automations', label: 'Automations', description: '"Automation Headpat ran"' }
]

// Fetched again whenever the add-on's status changes: SteamVR, XSOverlay or OVR Toolkit came or went.
const live = ref<OverlayStatus | null>(null)

watch(
  () => getAddon('overlay')?.status.text,
  () => void api.overlayStatus().then((value) => (live.value = value)),
  { immediate: true }
)

// The wrist panel's or the HUD's line, while it's on.
const vrStatus = (where: string): StatusInfo | null => {
  if (!live.value) return null
  if (live.value.gaveUp) return { icon: 'i-lucide-circle-x', class: 'text-error', label: 'Stopped after crashing 3 times. Change a setting to try again.' }

  if (live.value.inWindows) return { icon: 'i-lucide-app-window', class: 'text-warning', label: 'In a test window' }

  return live.value.inVr
    ? { icon: 'i-lucide-circle-check', class: 'text-success', label: where }
    : { icon: 'i-lucide-circle-dashed', class: 'text-warning', label: 'Waits for SteamVR' }
}

const wristStatus = computed(() => (settings.value?.panel.enabled ? vrStatus('On your wrist') : null))
const hudStatus = computed(() => (settings.value?.hud.enabled ? vrStatus('In your view') : null))

const toastsStatus = computed<StatusInfo | null>(() => {
  if (!live.value || settings.value?.notify.to === 'off') return null
  if (live.value.toastsTo === 'xsoverlay') return { icon: 'i-lucide-circle-check', class: 'text-success', label: 'Going to XSOverlay' }
  if (live.value.toastsTo === 'ovrtoolkit') return { icon: 'i-lucide-circle-check', class: 'text-success', label: 'Going to OVR Toolkit' }

  return { icon: 'i-lucide-circle-dashed', class: 'text-warning', label: 'Waiting for XSOverlay or OVR Toolkit' }
})

// Saved a moment after the last change, so a dragged slider isn't written on every step.
// USlider can emit its value as a one-item array; Rust wants the number.
const slider = (value: number | number[] | undefined, fallback: number): number => (Array.isArray(value) ? value[0] : value) ?? fallback

let saveTimer: ReturnType<typeof setTimeout> | undefined

const askVrcx = async (): Promise<void> => {
  if ((await api.vrcxAvailable()) !== 'available' || (await api.vrcxGetReadData()) !== null) return
  const allow = await confirm({
    title: 'Permission to read VRCX data',
    message:
      'To count your **friends** in the instance, ToolKitOSC reads your friends list from VRCX on this PC. It only reads, and your friends list stays on this PC. With the Avatar change add-on on, it also shows your avatars\' pictures, downloaded from VRChat. You can change this in Settings > Data.',
    confirmText: 'Allow',
    cancelText: 'Not now',
    danger: false
  })
  await api.vrcxSetReadData(allow)
}

const arrangeHud = (arrangement: HudArrangement): void => {
  const locationAdded = arrangement.location && !settings.value?.hud.location

  change((s) => Object.assign(s.hud, arrangement))
  if (locationAdded) void askVrcx()
}

const change = (edit: (settings: OverlaySettings) => void): void => {
  if (!settings.value) return
  edit(settings.value)
  clearTimeout(saveTimer)
  saveTimer = setTimeout(() => {
    saveTimer = undefined
    void api.overlaySave(JSON.parse(JSON.stringify(settings.value))).catch((error) =>
      toast.add({ title: 'Could not save the VR overlay settings', description: String(error), color: 'error' })
    )
  }, 250)
}

const unlisten = api.onOverlaySettings((value) => {
  if (saveTimer === undefined) settings.value = value
})

onBeforeUnmount(() => void unlisten.then((stop) => stop()))

const setWindows = (on: boolean): void => {
  api.overlaySetWindows(on).catch((error) => toast.add({ title: 'Could not switch the test windows', description: String(error), color: 'error' }))
}

const calibrating = ref(false)

const calibrate = async (): Promise<void> => {
  calibrating.value = true
  try {
    await api.overlayCalibrateEyes()
    toast.add({ title: 'Eye tracking calibrated', color: 'success' })
  } catch (error) {
    toast.add({ title: 'Could not calibrate eye tracking', description: String(error), color: 'error' })
  } finally {
    calibrating.value = false
  }
}

const sendTest = (): void => {
  api.overlayTestToast().catch((error) => toast.add({ title: 'Could not send a test toast', description: String(error), color: 'error' }))
}
</script>

<template>
  <template v-if="settings">
    <section
      v-if="dev && live"
      class="grid max-w-3xl gap-3 rounded-panel border-2 border-dashed border-warning/60 bg-warning/8 p-4.5 @5xl:max-w-none"
    >
      <div class="flex flex-wrap items-center gap-2.5">
        <UIcon
          name="i-lucide-test-tube-diagonal"
          class="size-5 text-warning"
        />
        <h2 class="flex-1 text-[17px] font-semibold text-highlighted">
          Test windows
        </h2>
        <UBadge
          label="Dev build only"
          color="warning"
          variant="solid"
          class="rounded-full"
        />
      </div>
      <p class="text-[13px] leading-snug text-muted">
        The wrist panel and the HUD in two windows on your desktop, so you can test without a headset. What you press there really
        happens, and they don't show in VR meanwhile. Only in development builds: released versions don't include it.
      </p>
      <USwitch
        :model-value="live.inWindows"
        label="Show the panel and the HUD in windows"
        @update:model-value="setWindows(!!$event)"
      />
    </section>

    <div class="flex max-w-3xl flex-wrap items-center justify-between gap-3">
      <SegmentedControl
        v-model="category"
        :items="CATEGORIES"
        aria-label="VR overlay settings"
        accent
      />
    </div>

    <SettingsColumns
      v-if="category === 'wrist'"
      class="max-w-3xl"
      :class="{ '@5xl:max-w-none': settings.panel.enabled }"
    >
      <template #left>
        <FormSection
          title="Wrist panel"
          description="ToolKitOSC on the back of your hand, with Stop one poke away."
        >
          <template
            v-if="wristStatus"
            #actions
          >
            <StatusLine :status="wristStatus" />
          </template>
          <USwitch
            :model-value="settings.panel.enabled"
            label="Show ToolKitOSC on your wrist"
            description="While SteamVR runs. Turn the back of your hand toward you to see it, then poke it with your other hand's finger or point at it and pull the trigger. Stop is always on the right, under the page."
            @update:model-value="change((s) => (s.panel.enabled = !!$event))"
          />
          <template v-if="settings.panel.enabled">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <span class="text-sm text-highlighted">Wrist</span>
              <SegmentedControl
                :model-value="settings.panel.hand"
                :items="HANDS"
                aria-label="Wrist"
                accent
                @update:model-value="(hand) => change((s) => (s.panel.hand = hand))"
              />
            </div>
            <USwitch
              :model-value="settings.panel.vrBatteries"
              label="Headset, controller and tracker batteries"
              description="Shown on the panel with your toys' batteries."
              @update:model-value="change((s) => (s.panel.vrBatteries = !!$event))"
            />
            <USwitch
              :model-value="settings.panel.movable"
              label="Move the panel"
              description="Point at the panel and hold grip to move it. Let go near your wrist and it stays on your wrist at that spot; let go farther away and it stays in the room. The stick pushes it away or pulls it closer while you hold it. It stays where you left it next time. Turning this off stops moving, and keeps it where it is."
              @update:model-value="change((s) => (s.panel.movable = !!$event))"
            />
          </template>
        </FormSection>
      </template>
      <template
        v-if="settings.panel.enabled"
        #right
      >
        <FormSection title="Size and look">
          <UFormField :label="`Size · ${settings.panel.dockWidthCm} cm`">
            <USlider
              :model-value="settings.panel.dockWidthCm"
              :min="15"
              :max="45"
              :step="1"
              size="lg"
              aria-label="Size"
              @update:model-value="change((s) => (s.panel.dockWidthCm = slider($event, 24)))"
            />
          </UFormField>
          <UFormField
            :label="`Opacity · ${Math.round(settings.panel.opacity * 100)} %`"
            description="How solid the panel's background is. Text and controls keep their colors."
          >
            <USlider
              :model-value="Math.round(settings.panel.opacity * 100)"
              :min="30"
              :max="100"
              :step="5"
              size="lg"
              aria-label="Opacity"
              @update:model-value="change((s) => (s.panel.opacity = slider($event, 90) / 100))"
            />
          </UFormField>
          <UFormField
            :label="`Show when looking within · ${settings.panel.showWithinDeg}°`"
            description="How directly the back of your hand has to face you. It fades out over the next 15°."
          >
            <USlider
              :model-value="settings.panel.showWithinDeg"
              :min="15"
              :max="60"
              :step="5"
              size="lg"
              aria-label="Show when looking within"
              @update:model-value="change((s) => (s.panel.showWithinDeg = slider($event, 35)))"
            />
          </UFormField>
        </FormSection>
      </template>
    </SettingsColumns>

    <div
      v-if="category === 'hud'"
      class="grid grid-cols-1 items-start gap-3.5"
      :class="settings.hud.enabled ? '@5xl:grid-cols-[24rem_minmax(0,1fr)] @5xl:grid-rows-[auto_1fr]' : 'max-w-3xl'"
    >
      <FormSection
        title="HUD"
        description="Small cards at the edges of your view. Nothing on it is pressed, so it never gets in your way. Avatar parameter TKOSC/Hud (bool) and the wrist panel's Overlay page show or hide it too."
      >
        <template
          v-if="hudStatus"
          #actions
        >
          <StatusLine :status="hudStatus" />
        </template>
        <USwitch
          :model-value="settings.hud.enabled"
          label="Show the HUD"
          description="While SteamVR runs. Hidden while the SteamVR dashboard is open."
          @update:model-value="change((s) => (s.hud.enabled = !!$event))"
        />
      </FormSection>

      <template v-if="settings.hud.enabled">
        <HudLayout
          class="@5xl:col-start-2 @5xl:row-span-2 @5xl:row-start-1"
          :hud="settings.hud"
          @arrange="arrangeHud"
          @viewers="(on) => change((s) => (s.hud.viewers = on))"
        />

        <FormSection
          title="Every card"
          description="These apply to the whole HUD."
        >
          <div class="grid gap-x-6 gap-y-3.5 @2xl:grid-cols-2 @5xl:grid-cols-1">
            <UFormField
              :label="`Away from the edges · ${settings.hud.insetDeg}°`"
              description="Moves it in toward the middle of your view, if your headset cuts it off."
            >
              <USlider
                :model-value="settings.hud.insetDeg"
                :min="0"
                :max="25"
                :step="1"
                size="lg"
                aria-label="Away from the edges"
                @update:model-value="change((s) => (s.hud.insetDeg = slider($event, 0)))"
              />
            </UFormField>
            <UFormField :label="`Size · ${Math.round(settings.hud.size * 100)} %`">
              <USlider
                :model-value="Math.round(settings.hud.size * 100)"
                :min="50"
                :max="200"
                :step="10"
                size="lg"
                aria-label="Size"
                @update:model-value="change((s) => (s.hud.size = slider($event, 100) / 100))"
              />
            </UFormField>
            <UFormField :label="`Opacity · ${Math.round(settings.hud.opacity * 100)} %`">
              <USlider
                :model-value="Math.round(settings.hud.opacity * 100)"
                :min="30"
                :max="100"
                :step="5"
                size="lg"
                aria-label="Opacity"
                @update:model-value="change((s) => (s.hud.opacity = slider($event, 85) / 100))"
              />
            </UFormField>
            <UFormField
              :label="`Distance · ${settings.hud.distance} m`"
              description="It keeps the same size in your view at any distance."
            >
              <USlider
                :model-value="settings.hud.distance"
                :min="0.5"
                :max="3"
                :step="0.25"
                size="lg"
                aria-label="Distance"
                @update:model-value="change((s) => (s.hud.distance = slider($event, 1.5)))"
              />
            </UFormField>
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div>
                <p class="text-sm text-highlighted">
                  Follow
                </p>
                <p class="text-sm text-muted">
                  Lazy trails a little behind your view and glides smoothly back into place. Glued moves exactly with your view.
                </p>
              </div>
              <SegmentedControl
                :model-value="settings.hud.follow"
                :items="FOLLOWS"
                aria-label="Follow"
                accent
                @update:model-value="(follow) => change((s) => (s.hud.follow = follow))"
              />
            </div>
            <UFormField
              v-if="settings.hud.follow === 'lazy'"
              :label="`How fast it catches up · ${Math.round(settings.hud.catchUp * 100)} %`"
            >
              <USlider
                :model-value="Math.round(settings.hud.catchUp * 100)"
                :min="10"
                :max="100"
                :step="10"
                size="lg"
                aria-label="How fast it catches up"
                @update:model-value="change((s) => (s.hud.catchUp = slider($event, 50) / 100))"
              />
            </UFormField>
            <USwitch
              :model-value="settings.hud.hideWithPanel"
              label="Hide while the wrist panel shows"
              description="The panel shows the same things."
              @update:model-value="change((s) => (s.hud.hideWithPanel = !!$event))"
            />
            <USwitch
              :model-value="settings.hud.gaze"
              label="Brighten when you look at it"
              description="The HUD stays faint until you look at a part of it. Questions and warnings always stay bright. Needs a headset with eye tracking, shared with other apps on this PC in SteamVR's settings. Without it, the HUD looks the same as usual."
              @update:model-value="change((s) => (s.hud.gaze = !!$event))"
            />
            <template v-if="settings.hud.gaze">
              <UFormField :label="`Opacity when you look away · ${Math.round(settings.hud.awayOpacity * 100)} %`">
                <USlider
                  :model-value="Math.round(settings.hud.awayOpacity * 100)"
                  :min="5"
                  :max="100"
                  :step="5"
                  size="lg"
                  aria-label="Opacity when you look away"
                  @update:model-value="change((s) => (s.hud.awayOpacity = slider($event, 25) / 100))"
                />
              </UFormField>
              <div class="flex flex-wrap items-center justify-between gap-3">
                <div class="min-w-0 flex-1 basis-56">
                  <p class="text-sm text-highlighted">
                    {{ settings.hud.gazeFix ? 'Calibrated' : 'Not calibrated yet' }}
                  </p>
                  <p class="text-sm text-muted">
                    Put your headset on: after 5 seconds, rings show one by one. Look at the dot in each, moving only your eyes. It takes about 20 seconds.
                  </p>
                </div>
                <UButton
                  icon="i-lucide-eye"
                  color="neutral"
                  variant="subtle"
                  :loading="calibrating"
                  @click="calibrate"
                >
                  {{ calibrating ? 'Look at the rings' : 'Calibrate' }}
                </UButton>
              </div>
            </template>
          </div>
        </FormSection>
      </template>
    </div>

    <SettingsColumns
      v-if="category === 'toasts'"
      class="max-w-3xl"
      :class="{ '@5xl:max-w-none': settings.notify.to !== 'off' }"
    >
      <template #left>
        <FormSection
          title="Send toasts to"
          description="Auto picks XSOverlay if it runs, otherwise OVR Toolkit."
        >
          <template
            v-if="toastsStatus"
            #actions
          >
            <StatusLine :status="toastsStatus" />
          </template>
          <SegmentedControl
            :model-value="settings.notify.to"
            :items="TARGETS"
            aria-label="Send toasts to"
            accent
            @update:model-value="(to) => change((s) => (s.notify.to = to))"
          />
          <div>
            <UButton
              icon="i-lucide-send"
              color="neutral"
              variant="subtle"
              :disabled="settings.notify.to === 'off'"
              @click="sendTest"
            >
              Send a test toast
            </UButton>
          </div>
        </FormSection>
      </template>
      <template
        v-if="settings.notify.to !== 'off'"
        #right
      >
        <FormSection
          title="What sends a toast"
          description="At most one toast every 2 seconds. Actions that arrive in between are merged into one."
        >
          <USwitch
            v-for="event in EVENTS"
            :key="event.key"
            :model-value="settings.notify[event.key]"
            :label="event.label"
            :description="event.description"
            @update:model-value="change((s) => (s.notify[event.key] = !!$event))"
          />
          <USwitch
            :model-value="settings.notify.headsetCharge !== null"
            label="Headset charged"
            description="&quot;Headset charged to 80 %&quot;, once each time it charges past the level you pick. Needs SteamVR and a headset that shares its battery."
            @update:model-value="change((s) => (s.notify.headsetCharge = $event ? 80 : null))"
          />
          <UFormField
            v-if="settings.notify.headsetCharge !== null"
            :label="`Tell me at · ${settings.notify.headsetCharge} %`"
          >
            <USlider
              :model-value="settings.notify.headsetCharge"
              :min="70"
              :max="100"
              :step="5"
              size="lg"
              aria-label="Tell me at"
              @update:model-value="change((s) => (s.notify.headsetCharge = slider($event, 80)))"
            />
          </UFormField>
        </FormSection>
      </template>
    </SettingsColumns>
  </template>
</template>
