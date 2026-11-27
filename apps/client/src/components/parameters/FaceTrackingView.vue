<script setup lang="ts">
import FacePreview from '@renderer/components/parameters/FacePreview.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { FACE_GROUPS, faceParameters, faceValue, FT_PREFIX, isTrackingStatus } from '@renderer/utils/faceTracking'
import { computed, ref, watch } from 'vue'

const props = defineProps<{ search: string; frozen: boolean; showFace: boolean }>()

const { avatarDetails } = useAvatarDetails()
const { args } = useOscMessages()

const snapshot = ref<typeof args.value>({})
watch(
  () => props.frozen,
  (frozen) => {
    if (frozen) snapshot.value = { ...args.value }
  },
  { immediate: true }
)
const source = computed(() => (props.frozen ? snapshot.value : args.value))
const read = (address: string): unknown => source.value[address]?.[0]

const addresses = computed(() => {
  const set = new Set(Object.keys(args.value).filter((address) => address.startsWith(FT_PREFIX)))
  for (const param of avatarDetails.value?.parameters ?? []) {
    for (const address of [param.output?.address, param.input?.address]) if (address?.startsWith(FT_PREFIX)) set.add(address)
  }
  return set
})

const params = computed(() => faceParameters(addresses.value))

const statuses = computed(() =>
  [...addresses.value]
    .map((address) => address.slice(FT_PREFIX.length))
    .filter(isTrackingStatus)
    .sort()
    .map((name) => ({ name, label: name.replace('TrackingActive', ' tracking'), on: read(FT_PREFIX + name) === true }))
)

const values = computed(() => Object.fromEntries(params.value.map((param) => [param.name, faceValue(param, read)])))

const received = computed(() => Object.values(values.value).filter((value) => value !== undefined).length)

const collator = new Intl.Collator(undefined, { sensitivity: 'base', numeric: true })

const groups = computed(() => {
  const query = props.search.trim().toLowerCase()

  return FACE_GROUPS.map((title) => ({
    title,
    rows: params.value
      .filter((param) => param.group === title && (!query || param.name.toLowerCase().includes(query)))
      .sort((a, b) => collator.compare(a.name, b.name))
      .map((param) => {
        const value = values.value[param.name]
        const signed = param.signed || (value ?? 0) < 0
        const clamped = value === undefined ? 0 : clamp(value, signed ? -1 : 0, 1)
        const n = Math.round(Math.abs(clamped) * (2 ** param.bits.length - 1))

        return {
          name: param.name,
          value,
          signed,
          text: value === undefined ? '' : `${signed && clamped > 0.005 ? '+' : ''}${clamped < -0.005 ? '−' : ''}${Math.abs(clamped).toFixed(2)}`,
          left: signed ? (clamped < 0 ? 50 + clamped * 50 : 50) : 0,
          width: signed ? Math.abs(clamped) * 50 : clamped * 100,
          bits: [...param.bits].reverse().map((bit) => (n & bit.weight) !== 0)
        }
      })
  })).filter((group) => group.rows.length)
})

function clamp(v: number, lo: number, hi: number): number {
  return Math.min(Math.max(v, lo), hi)
}

defineExpose({
  total: computed(() => params.value.length),
  received
})
</script>

<template>
  <EmptyState
    v-if="!params.length"
    icon="i-lucide-scan-face"
    title="No face tracking on this avatar"
    description="This avatar has no VRCFaceTracking parameters (FT/v2/…). Switch to an avatar with face tracking to see them here."
  />

  <EmptyState
    v-else-if="!received && !frozen"
    icon="i-lucide-scan-face"
    title="Waiting for VRCFaceTracking"
    description="Your avatar has face tracking parameters, but no values arrived yet. Check that VRCFaceTracking is running and your tracker is connected."
  />

  <div
    v-else
    class="flex flex-wrap items-start gap-4"
  >
    <section
      v-if="showFace"
      aria-label="Live face"
      class="flex max-w-110 min-w-0 flex-[1_1_20rem] flex-col gap-3.5 rounded-panel glass p-4.5"
    >
      <div
        v-if="statuses.length"
        class="flex flex-wrap gap-2"
      >
        <span
          v-for="status in statuses"
          :key="status.name"
          class="flex h-9 items-center gap-2 rounded-full glass px-3 text-sm font-medium"
        >
          <span
            class="size-2 rounded-full"
            :class="status.on ? 'bg-success' : 'bg-(--ui-text-dimmed)'"
          />
          {{ status.label }}
        </span>
      </div>
      <div class="flex flex-col items-center rounded-field border border-default bg-(--aurora-well) px-0 pt-2 pb-1">
        <FacePreview :values="values" />
        <div class="flex w-full max-w-85 justify-between px-16 text-xs text-muted">
          <span>Left</span>
          <span>Right</span>
        </div>
      </div>
      <p class="text-xs text-muted">
        A drawing of what VRCFaceTracking sends, seen like a mirror. It's not your avatar: use it to check that each part of your face moves the right value.
      </p>
    </section>

    <div class="grid min-w-0 flex-[999_1_32rem] grid-cols-[repeat(auto-fill,minmax(18rem,1fr))] items-start gap-3">
      <section
        v-for="group in groups"
        :key="group.title"
        class="flex flex-col rounded-panel glass px-4 pt-3.5 pb-2.5"
      >
        <header class="flex items-baseline gap-2 pb-1.5">
          <h2 class="flex-1 text-[17px] font-semibold text-highlighted">
            {{ group.title }}
          </h2>
          <small class="text-xs text-muted">{{ group.rows.length }}</small>
        </header>
        <div
          v-for="row in group.rows"
          :key="row.name"
          class="flex flex-col gap-1.75 border-t border-muted py-2.5"
        >
          <div class="flex min-w-0 items-center gap-1.5">
            <b class="min-w-0 flex-1 truncate font-medium text-highlighted">{{ row.name }}</b>
            <span
              v-if="row.bits.length"
              class="flex shrink-0 items-center gap-0.75 rounded-full bg-(--aurora-well) px-1.5 py-0.5 text-[11px] text-muted"
            >
              {{ row.bits.length }} bits
              <span
                v-for="(on, i) in row.bits"
                :key="i"
                class="size-1.25 rounded-full"
                :class="on ? 'bg-secondary' : 'bg-(--ui-border-accented)'"
              />
            </span>
            <span
              v-if="row.value === undefined"
              class="shrink-0 text-sm text-dimmed"
            >Not received</span>
            <span
              v-else
              class="min-w-11.5 shrink-0 text-right font-mono text-sm tabular-nums"
            >{{ row.text }}</span>
          </div>
          <span
            v-if="row.value !== undefined"
            class="relative block h-1.5 w-full overflow-hidden rounded-full bg-(--aurora-well)"
            role="meter"
            :aria-label="row.name"
            :aria-valuenow="row.value"
            :aria-valuemin="row.signed ? -1 : 0"
            :aria-valuemax="1"
          >
            <span
              v-if="row.signed"
              class="absolute inset-y-0 left-1/2 w-px bg-(--ui-border-accented)"
            />
            <span
              class="absolute inset-y-0 rounded-full bg-secondary"
              :style="{ left: `${row.left}%`, width: `${row.width}%` }"
            />
          </span>
        </div>
      </section>
    </div>
  </div>
</template>
