<script lang="ts">
const reordering = ref(false)
</script>

<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import IconSelectMenu from '@renderer/components/IconSelectMenu.vue'
import AvailableParametersList from '@renderer/components/preset-modal/AvailableParametersList.vue'
import CoverageBanner from '@renderer/components/preset-modal/CoverageBanner.vue'
import ParameterRow from '@renderer/components/preset-modal/ParameterRow.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { ORIGINAL_STATE_ID, usePresets } from '@renderer/composables/usePresets'
import { api } from '@renderer/lib/tauri-bridge'
import { isNoisyAddress } from '@renderer/utils/addressFilter'
import { timeAgo } from '@renderer/utils/time'
import type { Preset, PresetParameter } from '@toolkitosc/shared-ui'
import { useElementSize } from '@vueuse/core'
import _ from 'lodash'
import { computed, nextTick, onMounted, ref, useTemplateRef, watch } from 'vue'
import { VueDraggable } from 'vue-draggable-plus'
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router'

// Presets: saved snapshots of parameter values, applied in one tap (from here or from a Preset
// control). The list lives in the sidebar; the selected preset opens in the main pane as an
// editor. "New from current state" pulls every value from VRChat first, so a new preset starts
// complete. Replaces the preset list and preset modals. "Original state" is the avatar's values from
// its first load this session: listed first, unsaved, and saved as a new preset rather than edited.
const route = useRoute()
const router = useRouter()
const toast = useToast()
const { avatarDetails } = useAvatarDetails()
const { presets, worldPresetId, originalState, getPreset, addPreset, updatePreset, deletePreset, setPresets, setWorldPreset, applyPreset, captureParameters, coverage, includedParameters } = usePresets()
const { openModal: confirm } = useAreYouSureModal()

const isNew = route.name === 'preset-new'
const presetId = computed(() => (typeof route.params.presetId === 'string' ? route.params.presetId : null))
const isOriginal = computed(() => presetId.value === ORIGINAL_STATE_ID)
const listed = computed<Preset[]>({
  get: () => (originalState.value ? [originalState.value, ...presets.value] : presets.value),
  set: (list) => setPresets(list.filter((item) => item.id !== ORIGINAL_STATE_ID))
})
const belowOriginal = (event: { related: HTMLElement }): boolean => event.related.dataset.presetId !== ORIGINAL_STATE_ID
const preset = computed(() => (presetId.value ? getPreset(presetId.value) : undefined))

// /presets alone opens the first preset, if any.
watch(
  [listed, presetId],
  () => {
    if (route.name !== 'presets') return
    if (presetId.value && !preset.value && presets.value.length) void router.replace(`/presets/${presets.value[0]!.id}`)
    else if (!presetId.value && listed.value.length) void router.replace(`/presets/${listed.value[0]!.id}`)
  },
  { immediate: true }
)

interface Draft {
  name: string
  icon?: string
  parameters: PresetParameter[]
  sharedWith: string[]
}

const initial = (): Draft | null => {
  if (isNew) return { name: '', icon: '', parameters: captureParameters(), sharedWith: [] }
  if (!preset.value) return null

  return { name: preset.value.name, icon: preset.value.icon, parameters: _.cloneDeep(preset.value.parameters), sharedWith: [...(preset.value.sharedWith ?? [])] }
}

const draft = ref<Draft | null>(initial())
const snapshot = ref(JSON.stringify(draft.value))

const avatars = ref<{ id: string; name: string; matches: number }[]>([])

watch(
  () => draft.value?.parameters.length,
  _.debounce(() => {
    if (draft.value) void api.listAvatars(draft.value.parameters.map((param) => param.address)).then((list) => (avatars.value = list))
  }, 300),
  { immediate: true }
)

const avatarItems = computed(() => {
  const others = avatars.value.filter((avatar) => avatar.id !== avatarDetails.value?.id)
  const missing = (draft.value?.sharedWith ?? [])
    .filter((id) => id !== avatarDetails.value?.id && !others.some((avatar) => avatar.id === id))
    .map((id) => ({ id, name: 'Unknown avatar', matches: 0 }))
  const total = draft.value?.parameters.length ?? 0

  return [...others, ...missing].map((avatar) => ({
    value: avatar.id,
    label: avatar.name,
    description: avatar.matches ? `${avatar.matches} of ${total} parameters` : undefined
  }))
})

const otherAvatars = computed(() => draft.value?.sharedWith.filter((id) => id !== avatarDetails.value?.id) ?? [])
const sharedItems = computed(() => avatarItems.value.filter((item) => otherAvatars.value.includes(item.value)))
const addableItems = computed(() => avatarItems.value.filter((item) => !otherAvatars.value.includes(item.value)))

const setOtherAvatars = (ids: string[]): void => {
  if (draft.value && avatarDetails.value) draft.value.sharedWith = ids.length ? [avatarDetails.value.id, ...ids] : []
}

const adding = ref<string>()

watch(adding, (id) => {
  if (!id) return

  setOtherAvatars([...otherAvatars.value, id])
  void nextTick(() => (adding.value = undefined))
})

const removeAvatar = (id: string): void => setOtherAvatars(otherAvatars.value.filter((other) => other !== id))

// The preset list loads asynchronously per avatar, so a direct link can arrive before it does.
watch(preset, (value) => {
  if (!draft.value && value) {
    draft.value = initial()
    snapshot.value = JSON.stringify(draft.value)
  }
})

const dirty = computed(() => !!draft.value && JSON.stringify(draft.value) !== snapshot.value)
const nameError = ref<string>()
const saved = ref(false)

// Merge freshly captured values in: adds new parameters and refreshes values, but never drops ones
// the user added by hand.
const captureIntoDraft = (): void => {
  if (!draft.value) return

  const byAddress = new Map(draft.value.parameters.map((param) => [param.address, param]))

  captureParameters().forEach((param) => byAddress.set(param.address, param))
  draft.value.parameters = Array.from(byAddress.values())
}

const pulling = ref(false)

// Best effort: if VRChat doesn't answer OSCQuery, the preset just starts from what's already
// been received.
const pullAndCapture = async (): Promise<void> => {
  pulling.value = true

  try {
    await api.forcePullParameters(false)
  } catch {
    // ignored, see above
  } finally {
    captureIntoDraft()
    pulling.value = false
  }
}

onMounted(() => {
  if (isNew) {
    void pullAndCapture().then(() => (snapshot.value = JSON.stringify(draft.value)))
  }
})

const tab = ref<'in' | 'available'>('in')
const { width } = useElementSize(useTemplateRef<InstanceType<typeof FormSection>>('parameterCard'))
const painted = ref(false)

onMounted(() => requestAnimationFrame(() => setTimeout(() => (painted.value = true))))

const lanes = computed(() => Math.min(3, Math.max(1, Math.floor(width.value / 420))))

const availableCount = computed(() => {
  const inPreset = new Set(draft.value?.parameters.map((param) => param.address) ?? [])

  return includedParameters.value.filter((param) => !inPreset.has(param.address)).length
})

const removeParameter = (address: string): void => {
  if (draft.value) draft.value.parameters = draft.value.parameters.filter((param) => param.address !== address)
}

const noisyCount = computed(() => draft.value?.parameters.filter((param) => isNoisyAddress(param.name)).length ?? 0)

const clean = async (): Promise<void> => {
  const count = noisyCount.value
  const parameters = count === 1 ? '1 parameter' : `${count} parameters`
  const ok = await confirm({
    title: 'Clean this preset?',
    message: `Remove **${parameters}** that new presets leave out, like VRCFury's (VF_…), PhysBone states and face tracking? VRCFury also names some toggles this way, so check the list first if you added any by hand. Nothing is saved until you press **Save changes**.`,
    confirmText: `Remove ${parameters}`
  })

  if (ok && draft.value) draft.value.parameters = draft.value.parameters.filter((param) => !isNoisyAddress(param.name))
}

const save = (): void => {
  if (!draft.value) return

  const name = draft.value.name.trim()

  if (!name) {
    nameError.value = 'Give the preset a name.'

    return
  }

  saved.value = true

  if (isNew || isOriginal.value) {
    const id = addPreset(name, draft.value.icon, draft.value.parameters, draft.value.sharedWith)

    toast.add({ title: `Created "${name}"`, icon: 'i-lucide-check', color: 'success' })
    void router.push(id ? `/presets/${id}` : '/presets')

    return
  }

  updatePreset(presetId.value!, { name, icon: draft.value.icon, parameters: _.cloneDeep(draft.value.parameters), sharedWith: [...draft.value.sharedWith] })
  snapshot.value = JSON.stringify(draft.value)
  saved.value = false
  toast.add({ title: `Saved "${name}"`, icon: 'i-lucide-check', color: 'success' })
}

const apply = (): void => {
  if (!presetId.value) return

  applyPreset(presetId.value)
  toast.add({ title: 'Preset applied', icon: 'i-lucide-play', color: 'success' })
}

const applyItem = (item: Preset): void => {
  applyPreset(item.id)
  toast.add({ title: `Applied "${item.name}"`, icon: 'i-lucide-play', color: 'success' })
}

const deleteMessage = (item: Preset): string =>
  item.sharedWith?.length
    ? `Remove **${item.name}** from this avatar? The other avatars it's shared with keep it. To delete it everywhere, stop sharing it first.`
    : `Delete **${item.name}**? Preset controls that use it become unavailable.`

const remove = async (): Promise<void> => {
  if (!preset.value) return

  const ok = await confirm({
    title: 'Delete preset?',
    message: deleteMessage(preset.value),
    confirmText: 'Delete'
  })

  if (!ok) return

  deletePreset(preset.value.id)
  saved.value = true
  void router.push('/presets')
}

// The name field, focused by the Rename menu item (directly, or after opening the preset with
// ?rename=1).
const nameInput = useTemplateRef<{ inputRef?: HTMLInputElement }>('nameInput')

const focusName = async (): Promise<void> => {
  await nextTick()
  nameInput.value?.inputRef?.focus()
  nameInput.value?.inputRef?.select()
}

onMounted(() => {
  if (route.query.rename) void focusName()
})

const duplicate = (item: Preset): void => {
  const id = addPreset(item.id === ORIGINAL_STATE_ID ? item.name : `${item.name} copy`, item.icon, _.cloneDeep(item.parameters))

  if (!id) return

  toast.add({ title: `Duplicated "${item.name}"`, icon: 'i-lucide-copy' })
  void router.push(`/presets/${id}`)
}

const removeFromMenu = async (item: Preset): Promise<void> => {
  if (item.id === presetId.value) return remove()

  const ok = await confirm({
    title: 'Delete preset?',
    message: deleteMessage(item),
    confirmText: 'Delete'
  })

  if (ok) deletePreset(item.id)
}

const move = (id: string, by: -1 | 1): void => {
  const list = [...presets.value]
  const from = list.findIndex((item) => item.id === id)

  list.splice(from + by, 0, ...list.splice(from, 1))
  setPresets(list)
}

// A preset's actions, from its row in the sidebar: right-click it, or press "⋯" on the open one
// (VR pointers have no right-click).
const presetMenu = (item: Preset): DropdownMenuItem[][] => item.id === ORIGINAL_STATE_ID ? [
  [
    { label: 'Apply now', icon: 'i-lucide-play', onSelect: () => applyItem(item) },
    { label: 'Save as preset', icon: 'i-lucide-copy', onSelect: () => duplicate(item) }
  ]
] : [
  [
    { label: 'Apply now', icon: 'i-lucide-play', onSelect: () => applyItem(item) },
    {
      label: 'Rename',
      icon: 'i-lucide-pen',
      onSelect: () => (item.id === presetId.value ? void focusName() : void router.push({ path: `/presets/${item.id}`, query: { rename: '1' } }))
    },
    { label: 'Duplicate', icon: 'i-lucide-copy', onSelect: () => duplicate(item) },
    worldPresetId.value === item.id
      ? {
          label: 'Stop applying on world change',
          icon: 'i-lucide-globe-off',
          onSelect: () => {
            setWorldPreset(undefined)
            toast.add({ title: 'No preset is applied on world change now', icon: 'i-lucide-globe-off' })
          }
        }
      : {
          label: 'Apply on world change',
          icon: 'i-lucide-globe',
          onSelect: () => {
            setWorldPreset(item.id)
            toast.add({ title: `"${item.name}" is now applied when you change world`, icon: 'i-lucide-globe' })
          }
        }
  ],
  [
    { label: 'Move up', icon: 'i-lucide-arrow-up', disabled: presets.value[0]?.id === item.id, onSelect: () => move(item.id, -1) },
    { label: 'Move down', icon: 'i-lucide-arrow-down', disabled: presets.value.at(-1)?.id === item.id, onSelect: () => move(item.id, 1) }
  ],
  [{ label: 'Delete', icon: 'i-lucide-trash-2', color: 'error', onSelect: () => void removeFromMenu(item) }]
]

const menuPreset = ref<Preset>()

const pickPreset = (event: MouseEvent): void => {
  const id = (event.target as Element).closest<HTMLElement>('[data-preset-id]')?.dataset.presetId
  menuPreset.value = listed.value.find((item) => item.id === id)
}

onBeforeRouteLeave(async (to) => {
  const leave = saved.value || !dirty.value || (await confirm({ title: 'Discard changes?', message: 'Your changes to this preset will be lost.', confirmText: 'Discard' }))

  if (leave && !to.path.startsWith('/presets')) reordering.value = false

  return leave
})
</script>

<template>
  <PageLayout>
    <template #sidebar>
      <div class="flex min-h-9 shrink-0 items-center justify-between gap-2">
        <b class="text-xl font-semibold text-highlighted">Presets</b>
        <UButton
          v-if="reordering || presets.length > 1"
          :icon="reordering ? 'i-lucide-check' : 'i-lucide-arrow-up-down'"
          :color="reordering ? 'primary' : 'neutral'"
          variant="subtle"
          @click="reordering = !reordering"
        >
          {{ reordering ? 'Done' : 'Reorder' }}
        </UButton>
      </div>
      <UButton
        icon="i-lucide-camera"
        block
        :disabled="!avatarDetails"
        to="/presets/new"
      >
        New from current state
      </UButton>

      <nav
        aria-label="Presets"
        class="-mr-1.5 flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto pr-1.5"
      >
        <UContextMenu
          :items="menuPreset ? presetMenu(menuPreset) : []"
          :disabled="!menuPreset"
        >
          <div @contextmenu.capture="pickPreset">
            <VueDraggable
              v-model="listed"
              handle=".preset-handle"
              :disabled="!reordering"
              :on-move="belowOriginal"
              :animation="200"
              :force-fallback="true"
              class="flex flex-col gap-1.5"
            >
              <RouterLink
                v-for="item in listed"
                :key="item.id"
                :data-preset-id="item.id"
                draggable="false"
                :to="`/presets/${item.id}`"
                class="group grid min-h-14.5 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2.5 gap-y-0.5 rounded-2xl border px-2.5 py-2 transition-colors"
                :class="[
                  item.id === presetId ? 'border-primary/50 bg-primary/14' : 'hover:bg-(--aurora-glass)',
                  item.id === ORIGINAL_STATE_ID ? 'border-dashed border-secondary/60' : item.id !== presetId && 'border-transparent'
                ]"
              >
                <span
                  class="relative row-span-2 grid size-8.5 place-items-center rounded-xl bg-(--aurora-well)"
                  :class="item.id === ORIGINAL_STATE_ID ? 'text-secondary' : item.id === presetId ? 'text-primary' : 'text-muted'"
                >
                  <UIcon
                    :name="item.icon || 'i-lucide-layers'"
                    class="size-4.5"
                    :class="{ 'group-hover:invisible group-has-focus-visible:invisible': !reordering }"
                  />
                  <!-- Shown on hover (or keyboard focus): applies the preset without opening it. -->
                  <UButton
                    v-if="!reordering"
                    icon="i-lucide-play"
                    variant="solid"
                    class="pointer-events-none absolute inset-0 justify-center rounded-xl opacity-0 group-hover:pointer-events-auto group-hover:opacity-100 focus-visible:pointer-events-auto focus-visible:opacity-100"
                    :aria-label="`Apply ${item.name}`"
                    @click.prevent.stop="applyItem(item)"
                  />
                </span>
                <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ item.name }}</b>
                <span class="row-span-2 flex items-center gap-1">
                  <UTooltip
                    v-if="item.id === worldPresetId"
                    text="Applied each time you change world"
                  >
                    <span
                      class="grid size-6 place-items-center rounded-full bg-primary/15 text-primary"
                      aria-label="Applied on world change"
                    >
                      <UIcon
                        name="i-lucide-globe"
                        class="size-3.5"
                      />
                    </span>
                  </UTooltip>
                  <!-- .prevent: the menu button sits inside the link, and must not follow it. -->
                  <span
                    v-if="reordering && item.id !== ORIGINAL_STATE_ID"
                    class="preset-handle grid size-9 cursor-grab place-items-center rounded-xl bg-(--aurora-well) text-muted active:cursor-grabbing"
                    title="Drag to reorder"
                    @click.prevent.stop
                  >
                    <UIcon
                      name="i-lucide-grip-vertical"
                      class="size-4"
                    />
                  </span>
                  <UDropdownMenu
                    v-else-if="item.id === presetId"
                    :items="presetMenu(item)"
                    :content="{ align: 'start', side: 'right' }"
                  >
                    <UButton
                      icon="i-lucide-ellipsis"
                      color="neutral"
                      variant="ghost"
                      size="md"
                      :aria-label="`${item.name} actions`"
                      @click.prevent.stop
                    />
                  </UDropdownMenu>
                </span>
                <small class="col-start-2 truncate text-xs text-muted">{{ item.parameters.length }} parameters · {{ item.sharedWith?.length ? `Shared with ${item.sharedWith.length - 1} more · ` : '' }}{{ item.id === ORIGINAL_STATE_ID ? 'This session' : timeAgo(item.updatedAt) }}</small>
              </RouterLink>
            </VueDraggable>
          </div>
        </UContextMenu>
        <p
          v-if="!listed.length"
          class="px-1 text-sm text-muted"
        >
          No presets for this avatar yet.
        </p>
      </nav>

      <RouterLink
        to="/parameters?filter=excluded"
        class="flex min-h-14 shrink-0 items-center gap-2.5 rounded-2xl px-2.5 text-sm transition-colors hover:bg-(--aurora-glass)"
      >
        <span class="grid size-8.5 place-items-center rounded-xl bg-(--aurora-well) text-muted">
          <UIcon
            name="i-lucide-eye-off"
            class="size-4.5"
          />
        </span>
        <span class="grid min-w-0">
          <b class="font-semibold text-highlighted">Excluded parameters</b>
          <small class="text-xs text-muted">Hidden from new presets</small>
        </span>
      </RouterLink>
    </template>

    <template
      v-if="draft"
      #header
    >
      <PageHeader
        :title="isNew ? 'New preset' : preset?.name ?? 'Preset'"
        :meta="isNew ? 'Captured from your avatar just now' : isOriginal ? 'When this avatar first loaded this session · not saved' : preset ? `Updated ${timeAgo(preset.updatedAt)}` : undefined"
        :crumbs="[{ label: 'Presets', to: '/presets' }, { label: isNew ? 'New' : preset?.name ?? '' }]"
      >
        <template
          v-if="!isNew"
          #actions
        >
          <UButton
            v-if="!isOriginal"
            icon="i-lucide-trash-2"
            color="error"
            variant="soft"
            @click="remove"
          >
            Delete
          </UButton>
          <UButton
            icon="i-lucide-play"
            @click="apply"
          >
            Apply now
          </UButton>
        </template>
      </PageHeader>
    </template>

    <EmptyState
      v-if="!avatarDetails"
      icon="i-lucide-radio-tower"
      title="VRChat not detected"
      description="Presets belong to an avatar. Load into VRChat with OSC on and your avatar's presets show up here."
    />

    <EmptyState
      v-else-if="isNew && pulling"
      icon="i-lucide-loader-circle"
      title="Fetching current values from VRChat…"
      description="Reading every parameter so the preset starts complete."
      class="[&>span:first-child]:animate-spin"
    />

    <div
      v-else-if="draft"
      class="@container h-full"
    >
      <div class="grid grid-cols-1 gap-3.5 @4xl:h-full @4xl:min-h-120 @4xl:grid-cols-[minmax(19rem,26rem)_minmax(0,1fr)]">
        <div class="grid min-w-0 grid-cols-1 content-start gap-3.5 @4xl:min-h-0 @4xl:overflow-y-auto">
          <FormSection>
            <div class="grid gap-3 sm:grid-cols-2 @4xl:grid-cols-1">
              <UFormField
                label="Name"
                required
                :error="nameError"
              >
                <UInput
                  ref="nameInput"
                  v-model="draft.name"
                  placeholder="Default look, Party mode…"
                  class="w-full"
                  @update:model-value="nameError = undefined"
                />
              </UFormField>
              <UFormField label="Icon">
                <IconSelectMenu
                  v-model="draft.icon"
                  class="w-full"
                  @keyup.backspace="draft.icon = ''"
                />
              </UFormField>
            </div>
          </FormSection>

          <FormSection
            v-if="!isOriginal"
            title="Shared with"
            description="Other avatars that have this preset too. Editing it here changes it for all of them. Applying it only sets the parameters an avatar has."
          >
            <div
              v-if="sharedItems.length"
              class="grid gap-2"
            >
              <div
                v-for="item in sharedItems"
                :key="item.value"
                class="flex items-center gap-2.5 rounded-2xl bg-(--aurora-well) px-3 py-2"
              >
                <span class="grid size-8.5 shrink-0 place-items-center rounded-xl bg-(--aurora-glass) text-muted">
                  <UIcon
                    name="i-lucide-user-round"
                    class="size-4.5"
                  />
                </span>
                <span class="grid min-w-0 flex-1">
                  <b class="truncate font-semibold text-highlighted">{{ item.label }}</b>
                  <small class="truncate text-xs text-muted">{{ item.description ?? 'No matching parameters' }}</small>
                </span>
                <UButton
                  icon="i-lucide-x"
                  color="neutral"
                  variant="ghost"
                  :aria-label="`Stop sharing with ${item.label}`"
                  @click="removeAvatar(item.value)"
                />
              </div>
            </div>
            <p
              v-else
              class="text-sm text-muted"
            >
              Only this avatar has this preset.
            </p>
            <USelectMenu
              v-model="adding"
              :items="addableItems"
              value-key="value"
              icon="i-lucide-plus"
              placeholder="Add an avatar…"
              class="w-full sm:w-80"
              virtualize
            />
          </FormSection>

          <CoverageBanner
            :captured="coverage.captured"
            :total="coverage.total"
          />
        </div>

        <FormSection
          ref="parameterCard"
          title="Parameters"
          class="@4xl:flex @4xl:min-h-0 @4xl:flex-col"
          :description="`${draft.parameters.length} in this preset. Capturing adds new ones and refreshes values; it never removes ones you added.`"
        >
          <template #actions>
            <div class="flex flex-wrap justify-end gap-2">
              <UButton
                v-if="!isNew && noisyCount"
                icon="i-lucide-brush-cleaning"
                color="neutral"
                variant="subtle"
                @click="clean"
              >
                Clean · {{ noisyCount }}
              </UButton>
              <UButton
                icon="i-lucide-camera"
                color="neutral"
                variant="subtle"
                :loading="pulling"
                @click="pullAndCapture"
              >
                Capture current state
              </UButton>
            </div>
          </template>

          <SegmentedControl
            v-model="tab"
            class="w-fit"
            aria-label="Parameter list"
            :items="[
              { value: 'in', label: `In preset · ${draft.parameters.length}` },
              { value: 'available', label: `Available · ${availableCount}` }
            ]"
          />

          <template v-if="tab === 'in'">
            <p
              v-if="!draft.parameters.length"
              class="text-sm text-muted"
            >
              No parameters yet. Capture the current state, or add some from Available.
            </p>
            <!-- Virtualized: a preset can hold every parameter an avatar declares. Row spacing comes
            from each item's own padding - virtualized rows are absolutely positioned, so a gap on
            the container wouldn't apply. -->
            <UScrollArea
              v-else-if="painted"
              :items="draft.parameters"
              :virtualize="{ lanes, estimateSize: 44, skipMeasurement: true, overscan: 6 }"
              class="h-104 @4xl:h-auto @4xl:min-h-0 @4xl:flex-1"
              :ui="{ item: lanes > 1 ? 'h-11 pr-6 pb-2' : 'h-11 pb-2' }"
            >
              <template #default="{ item: parameter, index }">
                <ParameterRow
                  v-model="draft.parameters[index]!"
                  @remove="removeParameter(parameter.address)"
                />
              </template>
            </UScrollArea>
          </template>

          <AvailableParametersList
            v-else
            v-model:parameters="draft.parameters"
            :lanes="lanes"
            class="@4xl:min-h-0 @4xl:flex-1"
          />
        </FormSection>
      </div>
    </div>

    <EmptyState
      v-else
      icon="i-lucide-layers"
      title="No presets yet"
      description="A preset saves the current value of your avatar's parameters, so you can bring a whole look back in one tap."
    >
      <template #actions>
        <UButton
          icon="i-lucide-camera"
          to="/presets/new"
        >
          New from current state
        </UButton>
      </template>
    </EmptyState>

    <template
      v-if="draft && avatarDetails && !(isNew && pulling)"
      #footer
    >
      <UButton
        color="neutral"
        variant="subtle"
        :disabled="!isNew && !dirty"
        @click="isNew ? router.push('/presets') : (draft = initial())"
      >
        {{ isNew ? 'Cancel' : 'Revert' }}
      </UButton>
      <UButton
        icon="i-lucide-check"
        :disabled="!isNew && !isOriginal && !dirty"
        @click="save"
      >
        {{ isNew ? 'Create preset' : isOriginal ? 'Save as preset' : 'Save changes' }}
      </UButton>
    </template>
  </PageLayout>
</template>
