<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import type { OverlayHud, OverlayHudCard } from '@renderer/lib/tauri-bridge'
import type { HudArrangement, HudPlace } from '@renderer/utils/hudLayout'
import { arrangementOf, DEFAULT_ARRANGEMENT, HUD_SPOTS, hudLists, moveCard, placeOf } from '@renderer/utils/hudLayout'
import { computed, ref, watch } from 'vue'
import { VueDraggable } from 'vue-draggable-plus'

export type HudMode = 'arrange' | 'preview'

const props = defineProps<{ hud: OverlayHud }>()
const emit = defineEmits<{ arrange: [arrangement: HudArrangement]; viewers: [on: boolean] }>()
const mode = defineModel<HudMode>('mode', { required: true })

const { openModal: confirm } = useAreYouSureModal()

const MODES: { value: HudMode; label: string }[] = [
  { value: 'arrange', label: 'Arrange' },
  { value: 'preview', label: 'Preview' }
]

interface CardInfo {
  name: string
  title: string
  note: string
  about: string
  icon: string
  tint: string
  event?: string
}

const CARDS: Record<OverlayHudCard, CardInfo> = {
  status: { name: 'Sharing', title: 'Sharing', note: '4 watching', about: 'Whether viewers can use your controls right now', icon: 'i-lucide-radio', tint: 'bg-green-400/20 text-green-300' },
  location: { name: 'Location', title: '1 h 15', note: '8 here · 3 friends', about: 'Time in this instance, how many people and friends are here', icon: 'i-lucide-map-pin', tint: 'bg-orange-400/20 text-orange-300' },
  lastAction: { name: 'Last action', title: 'Sam', note: 'set Lush to 60 %', about: 'What a viewer just did, for a few seconds, then it fades', event: 'A viewer uses a control', icon: 'i-lucide-history', tint: 'bg-indigo-300/20 text-indigo-200' },
  radialHelper: { name: 'Radial helper', title: 'P1 Toggle 3', note: 'Glasses on', about: 'The avatar remote slot you just touched and what it does, for a few seconds', event: 'You touch a radial slot', icon: 'i-lucide-chart-pie', tint: 'bg-yellow-300/20 text-yellow-200' },
  remotes: { name: 'Remotes', title: 'P2 Kuro', note: 'Connecting', about: "A person in your radial who isn't connected right now", event: 'A remote is away', icon: 'i-lucide-gamepad-2', tint: 'bg-amber-400/20 text-amber-300' },
  controlledBy: { name: 'Requests', title: 'Kim', note: 'wants to join', about: 'Who asks to join your share page or to control you. Answer on your wrist.', event: 'Someone asks to join', icon: 'i-lucide-user-plus', tint: 'bg-teal-300/20 text-teal-200' },
  leash: { name: 'Leash', title: 'Mika', note: 'pulls', about: 'Who pulls, where and how hard. Only while someone pulls.', event: 'Someone pulls your leash', icon: 'i-tkosc-collar', tint: 'bg-pink-400/20 text-pink-300' },
  toys: { name: 'Toys', title: 'Lush 60 %', note: 'Hush 25 %', about: "Each toy's level, amber while touch drives it", event: 'A toy is connected', icon: 'i-lucide-vibrate', tint: 'bg-orange-400/20 text-orange-300' },
  warnings: { name: 'Warnings', title: 'OpenShock', note: 'Not connected', about: 'An add-on that needs you. Only while there is one.', event: 'An add-on needs you', icon: 'i-lucide-triangle-alert', tint: 'bg-red-400/20 text-red-300' }
}

const COLUMNS = [
  { side: 'items-start', spots: [HUD_SPOTS[0]!, HUD_SPOTS[3]!] },
  { side: 'items-center', spots: [HUD_SPOTS[1]!, HUD_SPOTS[4]!] },
  { side: 'items-end', spots: [HUD_SPOTS[2]!, HUD_SPOTS[5]!] }
]

const isTop = (spot: string): boolean => spot.startsWith('top')

const lists = ref(hudLists(props.hud))
const dragging = ref(false)
const picked = ref<OverlayHudCard | null>(null)
const happening = ref(new Set<OverlayHudCard>(['lastAction', 'toys']))

watch(
  () => props.hud,
  (hud) => {
    if (!dragging.value) lists.value = hudLists(hud)
  },
  { deep: true }
)

const save = (): void => emit('arrange', arrangementOf(lists.value, props.hud))

const move = (to: HudPlace, index?: number): void => {
  if (!picked.value) return
  lists.value = moveCard(lists.value, picked.value, to, index)
  save()
}

const drop = (): void => {
  dragging.value = false
  save()
}

const place = computed<HudPlace>(() => (picked.value ? placeOf(lists.value, picked.value) : 'off'))
const at = computed(() => (picked.value ? lists.value[place.value].indexOf(picked.value) : -1))
const canMoveUp = computed(() => place.value !== 'off' && at.value > 0)
const canMoveDown = computed(() => place.value !== 'off' && at.value < lists.value[place.value].length - 1)

const show = (): void => {
  move(props.hud.cards.find(({ card }) => card === picked.value)?.spot ?? 'bottom-left')
}

const events = computed(() => HUD_SPOTS.flatMap(({ value }) => lists.value[value]).filter((card) => CARDS[card].event))

const toggleEvent = (card: OverlayHudCard): void => {
  if (!happening.value.delete(card)) happening.value.add(card)
}

const shownAt = (spot: HudPlace): OverlayHudCard[] => lists.value[spot].filter((card) => !CARDS[card].event || happening.value.has(card))

const noteOf = (card: OverlayHudCard): string => (card === 'status' && !props.hud.viewers ? '' : CARDS[card].note)

const viewStyle = computed(() => {
  const inset = mode.value === 'preview' ? props.hud.insetDeg : 0

  return { padding: `${8 + inset * 1.5}px ${12 + inset * 5}px` }
})

const reset = async (): Promise<void> => {
  const confirmed = await confirm({ title: 'Reset the HUD layout?', message: 'Every card goes back to the bottom left, and only the usual ones show.', confirmText: 'Reset' })
  if (!confirmed) return
  picked.value = null
  emit('arrange', structuredClone(DEFAULT_ARRANGEMENT))
}
</script>

<template>
  <FormSection title="Where each card goes">
    <template #actions>
      <UButton
        color="neutral"
        variant="subtle"
        size="lg"
        icon="i-lucide-rotate-ccw"
        @click="reset"
      >
        Reset
      </UButton>
      <SegmentedControl
        v-model="mode"
        :items="MODES"
        aria-label="Arrange or preview"
        accent
      />
    </template>

    <p class="text-[13px] leading-snug text-muted">
      {{
        mode === 'arrange'
          ? 'This is your view in VR. Drag a card to one of the six places, and up or down to order it. Dashed cards only show when something happens.'
          : 'Turn things on and off: a card that has nothing to show takes no space, and the others close the gap.'
      }}
    </p>

    <div class="hud-view @container relative h-135 overflow-hidden rounded-panel border border-white/15">
      <div
        class="absolute inset-0 grid grid-cols-3 gap-3"
        :style="viewStyle"
      >
        <div
          v-for="column in COLUMNS"
          :key="column.side"
          class="flex min-w-0 flex-col gap-3"
        >
          <template v-if="mode === 'arrange'">
            <div
              v-for="spot in column.spots"
              :key="spot.value"
              class="flex min-h-min flex-1 basis-0 flex-col rounded-field border-[1.5px] border-dashed border-white/30 bg-black/20"
              :class="[column.side, isTop(spot.value) ? '' : 'flex-col-reverse']"
              :data-spot="spot.value"
            >
              <VueDraggable
                v-model="lists[spot.value]"
                group="hud"
                :animation="150"
                :force-fallback="true"
                :fallback-on-body="true"
                :fallback-tolerance="5"
                ghost-class="hud-ghost"
                class="flex w-full min-w-0 flex-1 flex-col gap-1.5 p-2"
                :class="[column.side, isTop(spot.value) ? 'justify-start' : 'justify-end']"
                @start="dragging = true"
                @end="drop"
              >
                <button
                  v-for="card in lists[spot.value]"
                  :key="card"
                  type="button"
                  class="hud-card cursor-grab"
                  :class="[CARDS[card].event ? 'border-dashed' : '', picked === card ? 'border-primary ring-3 ring-primary/30' : 'border-white/25']"
                  :aria-label="`${CARDS[card].name}, ${spot.label}`"
                  :aria-pressed="picked === card"
                  @click="picked = picked === card ? null : card"
                >
                  <span
                    class="flex size-6 shrink-0 items-center justify-center rounded-full"
                    :class="CARDS[card].tint"
                  ><UIcon
                    :name="CARDS[card].icon"
                    class="size-3.5"
                  /></span>
                  <b class="truncate font-semibold">{{ CARDS[card].title }}</b>
                  <span class="hidden min-w-0 truncate text-white/70 @2xl:block">{{ noteOf(card) }}</span>
                </button>
              </VueDraggable>
              <span class="pointer-events-none m-2 rounded-lg bg-black/70 px-2 py-0.5 text-xs text-white">{{ spot.label }}</span>
            </div>
          </template>
          <template v-else>
            <div
              v-for="spot in column.spots"
              :key="spot.value"
              class="flex min-h-min flex-1 basis-0 flex-col gap-1.5 p-2"
              :class="[column.side, isTop(spot.value) ? 'justify-start' : 'justify-end']"
              :data-preview="spot.value"
            >
              <div
                v-for="card in shownAt(spot.value)"
                :key="card"
                class="hud-card border-white/25"
                :style="{ zoom: hud.size, opacity: hud.opacity }"
              >
                <span
                  class="flex size-6 shrink-0 items-center justify-center rounded-full"
                  :class="CARDS[card].tint"
                ><UIcon
                  :name="CARDS[card].icon"
                  class="size-3.5"
                /></span>
                <b class="truncate font-semibold">{{ CARDS[card].title }}</b>
                <span class="hidden min-w-0 truncate text-white/70 @2xl:block">{{ noteOf(card) }}</span>
              </div>
            </div>
          </template>
        </div>
      </div>
    </div>

    <template v-if="mode === 'arrange'">
      <div class="flex min-h-28 flex-wrap items-center gap-3 rounded-field border border-default bg-black/5 p-3 dark:bg-black/25">
        <template v-if="picked">
          <div class="min-w-48 flex-1">
            <p class="text-sm font-semibold text-highlighted">
              {{ CARDS[picked].name }}
            </p>
            <p class="text-[13px] text-muted">
              {{ CARDS[picked].about }}
            </p>
          </div>
          <USwitch
            v-if="picked === 'status'"
            :model-value="hud.viewers"
            label="Viewer count"
            @update:model-value="emit('viewers', !!$event)"
          />
          <div
            class="grid grid-cols-3 gap-1"
            role="group"
            aria-label="Place"
          >
            <button
              v-for="spot in HUD_SPOTS"
              :key="spot.value"
              type="button"
              class="flex h-11 w-15 cursor-pointer rounded-lg border p-2 transition-colors"
              :class="[
                place === spot.value ? 'border-primary bg-primary/25' : 'border-default bg-elevated/50 hover:bg-elevated',
                isTop(spot.value) ? 'items-start' : 'items-end',
                spot.value.endsWith('left') ? 'justify-start' : spot.value.endsWith('right') ? 'justify-end' : 'justify-center'
              ]"
              :aria-label="spot.label"
              :aria-pressed="place === spot.value"
              :title="spot.label"
              @click="place !== spot.value && move(spot.value)"
            >
              <span
                class="h-2 w-4 rounded-full"
                :class="place === spot.value ? 'bg-primary' : 'bg-inverted/60'"
              />
            </button>
          </div>
          <UButton
            color="neutral"
            variant="subtle"
            icon="i-lucide-chevron-up"
            class="size-11 justify-center"
            aria-label="Move up"
            :disabled="!canMoveUp"
            @click="move(place, at - 1)"
          />
          <UButton
            color="neutral"
            variant="subtle"
            icon="i-lucide-chevron-down"
            class="size-11 justify-center"
            aria-label="Move down"
            :disabled="!canMoveDown"
            @click="move(place, at + 1)"
          />
          <UButton
            color="neutral"
            variant="subtle"
            class="h-11 w-18 justify-center"
            @click="place === 'off' ? show() : move('off')"
          >
            {{ place === 'off' ? 'Show' : 'Hide' }}
          </UButton>
        </template>
        <p
          v-else
          class="text-sm text-muted"
        >
          Click a card to see what it shows, or to move it with buttons instead.
        </p>
      </div>

      <div
        class="grid gap-2 rounded-field border-[1.5px] border-dashed border-accented p-3"
        data-spot="off"
      >
        <p class="text-[13px] text-muted">
          <b class="font-semibold text-highlighted">Not on the HUD</b> · drag a card here to hide it
        </p>
        <VueDraggable
          v-model="lists.off"
          group="hud"
          :animation="150"
          :force-fallback="true"
          :fallback-on-body="true"
          :fallback-tolerance="5"
          ghost-class="hud-ghost"
          class="flex min-h-12 min-w-0 flex-wrap content-start gap-2"
          @start="dragging = true"
          @end="drop"
        >
          <button
            v-for="card in lists.off"
            :key="card"
            type="button"
            class="hud-card cursor-grab"
            :class="picked === card ? 'border-primary ring-3 ring-primary/30' : 'border-white/25'"
            :aria-label="`${CARDS[card].name}, hidden`"
            :aria-pressed="picked === card"
            @click="picked = picked === card ? null : card"
          >
            <span
              class="flex size-6 shrink-0 items-center justify-center rounded-full"
              :class="CARDS[card].tint"
            ><UIcon
              :name="CARDS[card].icon"
              class="size-3.5"
            /></span>
            <b class="truncate font-semibold">{{ CARDS[card].name }}</b>
          </button>
        </VueDraggable>
      </div>
    </template>

    <div
      v-else
      class="grid gap-2"
    >
      <p class="text-sm font-semibold text-highlighted">
        What's happening
      </p>
      <div class="flex flex-wrap gap-2">
        <button
          v-for="card in events"
          :key="card"
          type="button"
          class="h-11 cursor-pointer rounded-full border px-4 text-sm font-medium text-highlighted transition-colors"
          :class="happening.has(card) ? 'border-primary bg-primary/20' : 'border-default bg-elevated/50 hover:bg-elevated'"
          :aria-pressed="happening.has(card)"
          @click="toggleEvent(card)"
        >
          {{ CARDS[card].event }}
        </button>
      </div>
    </div>
  </FormSection>
</template>

<style scoped>
.hud-view {
  background: linear-gradient(#2b3a5c 0%, #56607f 46%, #6d6a7c 54%, #2c2f3d 54.4%, #171a25 100%);
}

.hud-card {
  display: flex;
  max-width: 100%;
  height: 2.375rem;
  flex-shrink: 0;
  align-items: center;
  gap: 0.5rem;
  border-width: 1.5px;
  border-radius: 0.875rem;
  background: rgb(17 24 37 / 0.94);
  padding: 0 0.75rem 0 0.4rem;
  font-size: 0.8125rem;
  color: #eef0f7;
  touch-action: none;
  user-select: none;
}

.hud-ghost {
  border: 2px dashed var(--ui-primary);
  background: color-mix(in srgb, var(--ui-primary) 25%, transparent);
}

.hud-ghost > * {
  visibility: hidden;
}
</style>
