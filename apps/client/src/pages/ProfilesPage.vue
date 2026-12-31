<script lang="ts">
const reordering = ref(false)
</script>

<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import DraftNotice from '@renderer/components/DraftNotice.vue'
import SameInstanceStatus from '@renderer/components/settings/SameInstanceStatus.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { useControls } from '@renderer/composables/useControls'
import type { GroupOverrides, LockedControlGroup } from '@renderer/composables/useLockedControls'
import { groupOverrideCounts, profileCounts, profileSummary, SAME_INSTANCE_PROFILE, useLockedControls } from '@renderer/composables/useLockedControls'
import { useSameInstance } from '@renderer/composables/useSameInstance'
import { useViewerGroups } from '@renderer/composables/useViewerGroups'
import type { ControlLimits, ControlType, ViewerGroupRule } from '@toolkitosc/shared-ui'
import { CONTROL_TYPE_LABELS, isOpenShockControl, isOptionDisabled, LIMITABLE_CONTROL_TYPES, limitRange, normalizeLimits, optionLabel, SHOCK_MODES } from '@toolkitosc/shared-ui'
import _ from 'lodash'
import { computed, nextTick, onMounted, ref, useTemplateRef, watch } from 'vue'
import { VueDraggable } from 'vue-draggable-plus'
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router'

// Profiles: named sets of rules for viewers while the profile is on (a "stream safe" or "public
// world" mode, say). Each control can be locked, or - for pickers, sliders and toys - limited to
// some options or a range. The list, with "No profile" first, lives in the sidebar; the selected
// profile opens in an editor with a switch per control, an Allow all switch per group, and a Limits
// panel under each control that supports them. Replaces the two locked-control-group modals.
const route = useRoute()
const router = useRouter()
const toast = useToast()
const { avatarDetails } = useAvatarDetails()
const { controls } = useControls()
const {
  lockedControlGroups,
  currentLockedControlsGroup,
  defaultLockedControlsGroup,
  setDefaultLockedControlGroup,
  getLockedControlGroup,
  addLockedControlGroup,
  updateLockedControlGroup,
  removeLockedControlGroup,
  setLockedControlGroups
} = useLockedControls()
const { openModal: confirm } = useAreYouSureModal()
const { viewerGroups } = useViewerGroups()
const { sameInstance: sameInstanceEverywhere } = useSameInstance()

const isNew = route.name === 'profile-new'
const profileId = computed(() => (typeof route.params.profileId === 'string' ? route.params.profileId : null))
const builtIn = computed(() => profileId.value === SAME_INSTANCE_PROFILE)
const profile = computed(() => (profileId.value ? getLockedControlGroup(profileId.value) : undefined))

const ownProfiles = computed(() => lockedControlGroups.value.filter((item) => item.id !== SAME_INSTANCE_PROFILE))

const listed = computed<LockedControlGroup[]>({
  get: () => lockedControlGroups.value,
  set: (list) => setLockedControlGroups(list)
})
const belowBuiltIn = (event: { related: HTMLElement }): boolean => event.related.dataset.profileId !== SAME_INSTANCE_PROFILE

const move = (id: string, by: -1 | 1): void => {
  const list = [...lockedControlGroups.value]
  const from = list.findIndex((item) => item.id === id)

  list.splice(from + by, 0, ...list.splice(from, 1))
  setLockedControlGroups(list)
}

// /profiles alone opens the first profile, if any.
watch(
  lockedControlGroups,
  (list) => {
    if (route.name === 'profiles' && list.length) void router.replace(`/profiles/${list[0]!.id}`)
  },
  { immediate: true }
)

interface Draft {
  name: string
  lockedControls: Record<string, boolean>
  limits: Record<string, ControlLimits>
  groupOverrides: Record<string, GroupOverrides>
  sameInstance: boolean
}

const initial = (): Draft | null => {
  if (isNew) return { name: '', lockedControls: {}, limits: {}, groupOverrides: {}, sameInstance: false }
  if (!profile.value) return null

  return {
    name: profile.value.name,
    lockedControls: _.cloneDeep(profile.value.lockedControls),
    limits: _.cloneDeep(profile.value.limits ?? {}),
    groupOverrides: _.cloneDeep(profile.value.groupOverrides ?? {}),
    sameInstance: !!profile.value.sameInstance
  }
}

const draft = ref<Draft | null>(initial())
let snapshot = JSON.stringify(draft.value)

watch(profile, (value) => {
  if (!draft.value && value) {
    draft.value = initial()
    snapshot = JSON.stringify(draft.value)
  }
})

const dirty = computed(() => !!draft.value && JSON.stringify(draft.value) !== snapshot)
const nameError = ref<string>()
const saved = ref(false)

// --- Editing for -------------------------------------------------------------------------------
// The editor shows the rules for everyone, or for one viewer group: what the group gets instead. In
// a group's view every control starts as "same as everyone", and only what's changed is saved.

// The viewer group being edited, or null for everyone.
const editingFor = ref<string | null>(typeof route.query.group === 'string' ? route.query.group : null)
const editingGroup = computed(() => viewerGroups.value.find((group) => group.id === editingFor.value) ?? null)

watch(viewerGroups, () => {
  if (editingFor.value && !editingGroup.value) editingFor.value = null
})

watch(() => route.query.group, (group) => {
  if (typeof group === 'string') editingFor.value = group
})

const ruleOf = (control: ControlType): ViewerGroupRule | undefined =>
  editingFor.value ? draft.value?.groupOverrides[editingFor.value]?.[control.id] : undefined

// Changes the edited group's rule for a control. A rule left with nothing in it is removed, and so
// is a group left with no rules.
const changeRule = (control: ControlType, change: (rule: ViewerGroupRule) => void): void => {
  if (!draft.value || !editingFor.value) return

  const rules = (draft.value.groupOverrides[editingFor.value] ??= {})
  const rule = (rules[control.id] ??= {})

  change(rule)
  if (rule.locked === undefined && rule.limits === undefined) delete rules[control.id]
  if (!Object.keys(rules).length) delete draft.value.groupOverrides[editingFor.value]
}

const isOverridden = (control: ControlType): boolean => !!ruleOf(control)

const resetToEveryone = (control: ControlType): void =>
  changeRule(control, (rule) => {
    delete rule.locked
    delete rule.limits
  })

const lockedForEveryone = (control: ControlType): boolean => !!draft.value?.lockedControls[control.id]

const isLocked = (control: ControlType): boolean => ruleOf(control)?.locked ?? lockedForEveryone(control)

const setAllowed = (control: ControlType, allowed: boolean): void => {
  if (!draft.value) return

  if (editingFor.value) {
    changeRule(control, (rule) => {
      if (allowed === !lockedForEveryone(control)) delete rule.locked
      else rule.locked = !allowed
    })
  } else if (allowed) delete draft.value.lockedControls[control.id]
  else draft.value.lockedControls[control.id] = true
}

const allowedCount = (controlsList: ControlType[]): number => controlsList.filter((control) => !isLocked(control)).length

const setGroupAllowed = (controlsList: ControlType[], allowed: boolean): void => controlsList.forEach((control) => setAllowed(control, allowed))

const allControls = computed(() => controls.value.flatMap((group) => group.controls))
const controlIds = computed(() => new Set(allControls.value.map((control) => control.id)))
const controlTotal = computed(() => allControls.value.length)

const draftCounts = computed(() => profileCounts(draft.value ?? { lockedControls: {} }, controlIds.value))

const draftGroupCounts = computed(() => groupOverrideCounts(draft.value ?? {}, controlIds.value))

const summary = (item: LockedControlGroup): string => profileSummary({ ...item, sameInstance: false }, controlIds.value, viewerGroups.value)

// Other profiles of this avatar with rules for the group being edited, to copy them from.
const copySources = computed(() =>
  lockedControlGroups.value.filter((item) => item.id !== profileId.value && !!editingFor.value && !!item.groupOverrides?.[editingFor.value])
)

const copyRulesFrom = (source: LockedControlGroup): void => {
  if (!draft.value || !editingFor.value) return

  draft.value.groupOverrides[editingFor.value] = _.cloneDeep(source.groupOverrides![editingFor.value]!)
  toast.add({ title: `Copied the ${editingGroup.value?.name} rules from "${source.name}"`, icon: 'i-lucide-copy' })
}

const copyItems = computed<DropdownMenuItem[]>(() =>
  copySources.value.map((source) => ({ label: source.name, icon: 'i-lucide-lock', onSelect: () => copyRulesFrom(source) }))
)

const defaultProfile = computed(() => lockedControlGroups.value.find((g) => g.id === defaultLockedControlsGroup.value) ?? null)
const isDefault = computed(() => !!profileId.value && defaultLockedControlsGroup.value === profileId.value)

const headerMeta = computed(() => {
  const { locked, limited } = draftCounts.value

  const forGroups = viewerGroups.value
    .filter((group) => draftGroupCounts.value[group.id])
    .map((group) => `${group.name} +${draftGroupCounts.value[group.id]}`)

  return [builtIn.value ? 'Built in' : '', `${locked} of ${controlTotal.value} controls locked`, limited ? `${limited} limited` : '', ...forGroups, draft.value?.sameInstance ? 'Same instance' : '', isDefault.value ? 'Default' : '']
    .filter(Boolean)
    .join(' · ')
})

// --- Limits -------------------------------------------------------------------------------------

const isLimitable = (control: ControlType): boolean => (LIMITABLE_CONTROL_TYPES as readonly string[]).includes(control.type)
const limitsForEveryone = (control: ControlType): ControlLimits | undefined => draft.value?.limits[control.id]

const limitsOf = (control: ControlType): ControlLimits | undefined => {
  const rule = ruleOf(control)

  return rule?.limits ? normalizeLimits(rule.limits) : limitsForEveryone(control)
}

const isLimited = (control: ControlType): boolean => !isLocked(control) && !!limitsOf(control)

// Stored normalized, so a range dragged back to 0-100 % or a chip turned back on leaves no entry.
// For a group, limits that match everyone's leave no entry either, and "no limits" while everyone
// has some is stored as `{}`.
const setLimits = (control: ControlType, limits: ControlLimits | undefined): void => {
  if (!draft.value) return

  const normalized = normalizeLimits(limits)

  if (editingFor.value) {
    changeRule(control, (rule) => {
      if (_.isEqual(normalized, limitsForEveryone(control))) delete rule.limits
      else rule.limits = normalized ?? {}
    })
  } else if (normalized) draft.value.limits[control.id] = normalized
  else delete draft.value.limits[control.id]
}

const hasRange = (control: ControlType): boolean =>
  control.type === 'slider' || control.type === 'intiface-toy' || (control.type === 'voice-fx' && control.kind === 'pick')

const rangeOf = (control: ControlType): number[] => {
  const { min, max } = limitRange(limitsOf(control))

  return [Math.round(min * 100), Math.round(max * 100)]
}

const setRange = (control: ControlType, value: number | number[] | undefined): void => {
  if (!Array.isArray(value) || value.length < 2) return

  const [min, max] = [Math.min(value[0]!, value[1]!), Math.max(value[0]!, value[1]!)]

  setLimits(control, { ...limitsOf(control), min: min / 100, max: max / 100 })
}

interface LimitOption {
  key: string | number
  name: string
  icon?: string
}

// The choices a viewer sees on the tile, keyed the way ControlLimits.disabledOptions stores them.
// A Toy Pattern's "Off" isn't listed: it can't be blocked.
const optionsOf = (control: ControlType): LimitOption[] => {
  if (control.type === 'enum') return control.options.map((option) => ({ key: option.value, name: optionLabel(option), icon: option.icon }))
  if (control.type === 'boolean-enum') return control.inputs.map((input) => ({ key: input.id, name: input.name, icon: input.icon }))
  if (control.type === 'intiface-pattern') return control.allowedPatterns.map((pattern) => ({ key: pattern.id, name: pattern.name, icon: pattern.icon }))

  return []
}

const isBlocked = (control: ControlType, key: string | number): boolean => isOptionDisabled(limitsOf(control), key)

// Enum and Toggle Logic keep at least one option: blocking every one is what Locked is for. A Toy
// Pattern always keeps "Off", so all of its patterns can be blocked.
const isLastAllowed = (control: ControlType, key: string | number): boolean =>
  control.type !== 'intiface-pattern' &&
  !isBlocked(control, key) &&
  optionsOf(control).filter((option) => !isBlocked(control, option.key)).length === 1

const toggleOption = (control: ControlType, key: string | number): void => {
  if (isLastAllowed(control, key)) return

  const disabled = limitsOf(control)?.disabledOptions ?? []

  setLimits(control, {
    ...limitsOf(control),
    disabledOptions: disabled.includes(key) ? disabled.filter((k) => k !== key) : [...disabled, key]
  })
}

// Which controls have their Limits panel open. Not part of the draft.
const expanded = ref(new Set<string>())

const toggleExpanded = (control: ControlType): void => {
  const next = new Set(expanded.value)

  if (!next.delete(control.id)) next.add(control.id)
  expanded.value = next
}

// Leaves out entries for controls that no longer exist. Skipped while no controls are loaded, so a
// profile is never emptied just because the avatar's controls aren't there yet.
const pruned = <T,>(record: Record<string, T>): Record<string, T> =>
  controlTotal.value ? _.pickBy(record, (_value, id) => controlIds.value.has(id)) : record

const isActive = computed(() => !!profileId.value && currentLockedControlsGroup.value === profileId.value)

// Shockers show their mode (shock, vibrate or beep) rather than a generic icon.
const controlIcon = (control: ControlType): string =>
  isOpenShockControl(control) ? SHOCK_MODES[control.mode].icon : control.icon || 'i-lucide-square'

const save = (): boolean => {
  if (!draft.value) return false

  const name = draft.value.name.trim()

  if (!name) {
    nameError.value = 'Give the profile a name.'

    return false
  }

  // Rules for deleted groups are dropped, and so are groups left with none.
  const groupOverrides = _.pickBy(
    _.mapValues(_.pick(draft.value.groupOverrides, viewerGroups.value.map((group) => group.id)), (rules) => pruned(rules)),
    (rules) => !_.isEmpty(rules)
  )
  const data = { name, lockedControls: pruned(draft.value.lockedControls), limits: pruned(draft.value.limits), groupOverrides, sameInstance: draft.value.sameInstance }

  if (isNew) {
    saved.value = true
    const id = addLockedControlGroup(data)

    toast.add({ title: `Created "${name}"`, icon: 'i-lucide-check', color: 'success' })
    void router.push(`/profiles/${id}`)
  } else {
    updateLockedControlGroup(profileId.value!, data)
    draft.value = { ...draft.value, ...data }
    snapshot = JSON.stringify(draft.value)
    toast.add({ title: `Saved "${name}"`, icon: 'i-lucide-check', color: 'success' })
  }

  return true
}

// Turning a profile on saves it first, so what gets enforced is what's on screen.
const turnOn = (): void => {
  if (dirty.value && !save()) return

  currentLockedControlsGroup.value = profileId.value
  toast.add({ title: `"${profile.value?.name}" is on`, icon: 'i-lucide-play', color: 'success' })
}

const turnOnItem = (item: LockedControlGroup): void => {
  if (item.id === profileId.value) return turnOn()

  currentLockedControlsGroup.value = item.id
  toast.add({ title: `"${item.name}" is on`, icon: 'i-lucide-play', color: 'success' })
}

const remove = async (): Promise<void> => {
  if (!profile.value) return

  const ok = await confirm({
    title: 'Delete profile?',
    message: `Delete **${profile.value.name}**?${isActive.value ? ' It is on right now, so its controls unlock.' : ''}`,
    confirmText: 'Delete'
  })

  if (!ok) return

  removeLockedControlGroup(profile.value.id)
  saved.value = true
  void router.push('/profiles')
}

// The name field, focused by the Rename menu item (directly, or after opening the profile with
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

const duplicate = (item: LockedControlGroup): void => {
  const id = addLockedControlGroup({
    name: `${item.name} copy`,
    lockedControls: _.cloneDeep(item.lockedControls),
    limits: _.cloneDeep(item.limits ?? {}),
    groupOverrides: _.cloneDeep(item.groupOverrides ?? {}),
    sameInstance: !!item.sameInstance
  })

  toast.add({ title: `Duplicated "${item.name}"`, icon: 'i-lucide-copy' })
  void router.push(`/profiles/${id}`)
}

const removeFromMenu = async (item: LockedControlGroup): Promise<void> => {
  if (item.id === profileId.value) return remove()

  const ok = await confirm({
    title: 'Delete profile?',
    message: `Delete **${item.name}**?${currentLockedControlsGroup.value === item.id ? ' It is on right now, so its controls unlock.' : ''}`,
    confirmText: 'Delete'
  })

  if (ok) removeLockedControlGroup(item.id)
}

// A profile's actions, from its row in the sidebar: right-click it, or press "⋯" on the open one
// (VR pointers have no right-click). Turning on the open profile goes through turnOn(), which
// saves unsaved edits first.
const profileMenu = (item: LockedControlGroup): DropdownMenuItem[][] => {
  const on = currentLockedControlsGroup.value === item.id
  const fixed = item.id === SAME_INSTANCE_PROFILE

  return [
    [
      on
        ? { label: 'Turn off', icon: 'i-lucide-lock-open', onSelect: () => (currentLockedControlsGroup.value = null) }
        : {
            label: 'Turn on',
            icon: 'i-lucide-play',
            onSelect: () => turnOnItem(item)
          },
      {
        label: 'Rename',
        icon: 'i-lucide-pen',
        onSelect: () => (item.id === profileId.value ? void focusName() : void router.push({ path: `/profiles/${item.id}`, query: { rename: '1' } }))
      },
      { label: 'Duplicate', icon: 'i-lucide-copy', onSelect: () => duplicate(item) },
      defaultLockedControlsGroup.value === item.id
        ? {
            label: 'Remove default',
            icon: 'i-lucide-star-off',
            onSelect: () => {
              setDefaultLockedControlGroup(null)
              toast.add({ title: 'This avatar has no default profile now', icon: 'i-lucide-star-off' })
            }
          }
        : {
            label: 'Set as default',
            icon: 'i-lucide-star',
            onSelect: () => {
              setDefaultLockedControlGroup(item.id)
              toast.add({ title: `"${item.name}" is now the default for this avatar`, icon: 'i-lucide-star' })
            }
          }
    ],
    ...(fixed
      ? []
      : [
          [
            { label: 'Move up', icon: 'i-lucide-arrow-up', disabled: ownProfiles.value[0]?.id === item.id, onSelect: () => move(item.id, -1) },
            { label: 'Move down', icon: 'i-lucide-arrow-down', disabled: ownProfiles.value.at(-1)?.id === item.id, onSelect: () => move(item.id, 1) }
          ],
          [{ label: 'Delete', icon: 'i-lucide-trash-2', color: 'error' as const, onSelect: () => void removeFromMenu(item) }]
        ])
  ]
}

const menuProfile = ref<LockedControlGroup>()

const pickProfile = (event: MouseEvent): void => {
  const id = (event.target as Element).closest<HTMLElement>('[data-profile-id]')?.dataset.profileId
  menuProfile.value = lockedControlGroups.value.find((item) => item.id === id)
}

onBeforeRouteLeave(async (to) => {
  const leave = saved.value || !dirty.value || (await confirm({ title: 'Discard changes?', message: 'Your changes to this profile will be lost.', confirmText: 'Discard' }))

  if (leave && !to.path.startsWith('/profiles')) reordering.value = false

  return leave
})
</script>

<template>
  <PageLayout>
    <template #sidebar>
      <div class="flex min-h-9 shrink-0 items-center justify-between gap-2">
        <b class="text-xl font-semibold text-highlighted">Profiles</b>
        <UButton
          v-if="reordering || ownProfiles.length > 1"
          :icon="reordering ? 'i-lucide-check' : 'i-lucide-arrow-up-down'"
          :color="reordering ? 'primary' : 'neutral'"
          variant="subtle"
          @click="reordering = !reordering"
        >
          {{ reordering ? 'Done' : 'Reorder' }}
        </UButton>
      </div>
      <p class="shrink-0 px-0.5 text-[13px] leading-snug text-muted">
        While a profile is on, viewers can't use the controls it locks, and only get the options and ranges it allows on the rest. You can still use everything. The default profile turns on when this avatar first loads after the app starts.
      </p>

      <nav
        aria-label="Profiles"
        class="-mr-1.5 flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto pr-1.5"
      >
        <button
          type="button"
          class="group grid min-h-14.5 cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2.5 rounded-2xl border border-transparent px-2.5 py-2 text-left transition-colors hover:bg-(--aurora-glass)"
          @click="currentLockedControlsGroup = null"
        >
          <span
            class="row-span-2 grid size-8.5 place-items-center rounded-xl bg-(--aurora-well) text-muted"
            :class="{ 'group-hover:bg-primary group-hover:text-inverted group-focus-visible:bg-primary group-focus-visible:text-inverted': currentLockedControlsGroup !== null }"
          >
            <UIcon
              name="i-lucide-lock-open"
              class="size-4.5"
              :class="{ 'group-hover:hidden group-focus-visible:hidden': currentLockedControlsGroup !== null }"
            />
            <UIcon
              v-if="currentLockedControlsGroup !== null"
              name="i-lucide-play"
              class="hidden size-5 group-hover:block group-focus-visible:block"
            />
          </span>
          <b class="truncate text-[14.5px] font-semibold text-highlighted">No profile</b>
          <UTooltip
            v-if="currentLockedControlsGroup === null"
            text="On: no profile, everything is unlocked"
          >
            <span
              class="row-span-2 grid size-6 place-items-center rounded-full bg-success/15 text-success"
              aria-label="On"
            >
              <UIcon
                name="i-lucide-power"
                class="size-3.5"
              />
            </span>
          </UTooltip>
          <small class="col-start-2 truncate text-xs text-muted">{{ defaultProfile ? `Everything unlocked · Default: ${defaultProfile.name}` : 'Everything unlocked' }}</small>
        </button>
        <UContextMenu
          :items="menuProfile ? profileMenu(menuProfile) : []"
          :disabled="!menuProfile"
        >
          <div @contextmenu.capture="pickProfile">
            <VueDraggable
              v-model="listed"
              handle=".profile-handle"
              :disabled="!reordering"
              :on-move="belowBuiltIn"
              :animation="200"
              :force-fallback="true"
              class="flex flex-col gap-1.5"
            >
              <RouterLink
                v-for="item in listed"
                :key="item.id"
                :data-profile-id="item.id"
                draggable="false"
                :to="`/profiles/${item.id}`"
                class="group grid min-h-14.5 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-2.5 rounded-2xl border px-2.5 py-2 transition-colors"
                :class="[
                  item.id === profileId ? 'border-primary/50 bg-primary/14' : 'border-transparent hover:bg-(--aurora-glass)',
                  item.id === SAME_INSTANCE_PROFILE && ownProfiles.length && 'relative mb-1.75 after:absolute after:inset-x-1 after:-bottom-2 after:h-px after:bg-(--ui-border)'
                ]"
              >
                <span
                  class="relative row-span-2 grid size-8.5 place-items-center rounded-xl bg-(--aurora-well)"
                  :class="item.id === profileId ? 'text-primary' : 'text-muted'"
                >
                  <UIcon
                    :name="item.id === SAME_INSTANCE_PROFILE ? 'i-lucide-map-pin' : 'i-lucide-lock'"
                    class="size-4.5"
                    :class="{ 'group-hover:invisible group-has-focus-visible:invisible': !reordering && currentLockedControlsGroup !== item.id }"
                  />
                  <UButton
                    v-if="!reordering && currentLockedControlsGroup !== item.id"
                    icon="i-lucide-play"
                    variant="solid"
                    class="pointer-events-none absolute inset-0 justify-center rounded-xl opacity-0 group-hover:pointer-events-auto group-hover:opacity-100 focus-visible:pointer-events-auto focus-visible:opacity-100"
                    :aria-label="`Turn on ${item.name}`"
                    @click.prevent.stop="turnOnItem(item)"
                  />
                </span>
                <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ item.name }}</b>
                <span class="row-span-2 flex items-center gap-1">
                  <!-- .prevent: the menu button sits inside the link, and must not follow it. -->
                  <span
                    v-if="reordering && item.id !== SAME_INSTANCE_PROFILE"
                    class="profile-handle grid size-9 cursor-grab place-items-center rounded-xl bg-(--aurora-well) text-muted active:cursor-grabbing"
                    title="Drag to reorder"
                    @click.prevent.stop
                  >
                    <UIcon
                      name="i-lucide-grip-vertical"
                      class="size-4"
                    />
                  </span>
                  <UDropdownMenu
                    v-else-if="item.id === profileId"
                    :items="profileMenu(item)"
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
                <span class="col-start-2 flex min-w-0 items-center gap-1">
                  <UTooltip
                    v-if="item.sameInstance && item.id !== SAME_INSTANCE_PROFILE"
                    text="Same instance: only people in your VRChat instance"
                  >
                    <span
                      class="grid size-5 shrink-0 place-items-center rounded-full bg-info/15 text-info"
                      aria-label="Same instance"
                    >
                      <UIcon
                        name="i-lucide-map-pin"
                        class="size-3"
                      />
                    </span>
                  </UTooltip>
                  <UTooltip
                    v-if="defaultLockedControlsGroup === item.id"
                    text="Default: turns on when this avatar first loads"
                  >
                    <span
                      class="grid size-5 shrink-0 place-items-center rounded-full bg-primary/15 text-primary"
                      aria-label="Default"
                    >
                      <UIcon
                        name="i-lucide-star"
                        class="size-3"
                      />
                    </span>
                  </UTooltip>
                  <UTooltip
                    v-if="currentLockedControlsGroup === item.id"
                    text="On: viewers get this profile's rules"
                  >
                    <span
                      class="grid size-5 shrink-0 place-items-center rounded-full bg-warning/15 text-warning"
                      aria-label="On"
                    >
                      <UIcon
                        name="i-lucide-power"
                        class="size-3"
                      />
                    </span>
                  </UTooltip>
                  <small class="truncate text-xs text-muted">{{ summary(item) }}</small>
                </span>
              </RouterLink>
            </VueDraggable>
          </div>
        </UContextMenu>
      </nav>

      <UButton
        icon="i-lucide-plus"
        color="neutral"
        variant="subtle"
        block
        class="shrink-0"
        :disabled="!avatarDetails"
        to="/profiles/new"
      >
        New profile
      </UButton>
    </template>

    <template
      v-if="draft && avatarDetails"
      #header
    >
      <PageHeader
        :title="isNew ? 'New profile' : profile?.name ?? 'Profile'"
        :meta="headerMeta"
        :crumbs="[{ label: 'Profiles', to: '/profiles' }, { label: isNew ? 'New' : profile?.name ?? '' }]"
      >
        <template
          v-if="!isNew"
          #actions
        >
          <UButton
            v-if="!builtIn"
            icon="i-lucide-trash-2"
            color="error"
            variant="soft"
            @click="remove"
          >
            Delete
          </UButton>
          <UButton
            v-if="isActive"
            icon="i-lucide-lock-open"
            color="neutral"
            variant="subtle"
            @click="currentLockedControlsGroup = null"
          >
            Turn off
          </UButton>
          <UButton
            v-else
            icon="i-lucide-play"
            @click="turnOn"
          >
            Turn on
          </UButton>
        </template>
      </PageHeader>
      <DraftNotice
        v-if="profile?.createdBy"
        :created-by="profile.createdBy"
        @keep="save"
        @discard="remove"
      />

      <!-- Name and Editing for stay put while the control groups scroll under them. basis-full puts them on their own row under the title and actions. -->
      <div
        class="grid w-full basis-full grid-cols-1 items-start gap-3.5 lg:grid-cols-2"
      >
        <FormSection>
          <UFormField
            label="Name"
            required
            :error="nameError"
          >
            <UInput
              ref="nameInput"
              v-model="draft.name"
              placeholder="Stream safe, Public world…"
              class="w-full"
              @update:model-value="nameError = undefined"
            />
          </UFormField>
          <USwitch
            v-model="draft.sameInstance"
            label="Only people in my VRChat instance"
            :disabled="builtIn"
            :description="builtIn ? 'Always on for this profile. You and your viewers each need a verified VRChat account, and VRChat must run on this PC.' : sameInstanceEverywhere ? 'Already on for every profile in Settings > Sharing & access.' : 'While this profile is on, viewers need a verified VRChat account and to be in the same instance as you.'"
          />
          <SameInstanceStatus
            v-if="draft.sameInstance"
            :on="isActive"
          />
          <div
            v-if="isActive"
            class="flex items-center gap-3 rounded-field border border-warning/40 bg-warning/10 px-3.5 py-3 text-sm"
          >
            <UIcon
              name="i-lucide-lock"
              class="size-5 shrink-0 text-warning"
            />
            <span>This profile is on for viewers. You can still use everything.</span>
          </div>
        </FormSection>

        <FormSection
          title="Editing for"
          :description="
            editingGroup
              ? `What ${editingGroup.name} gets instead. Controls you don't change stay the same as for everyone.`
              : viewerGroups.length
                ? 'Rules for every viewer. Pick a group to change some controls just for it.'
                : 'Rules for every viewer.'
          "
        >
          <template
            v-if="editingGroup && copyItems.length"
            #actions
          >
            <UDropdownMenu
              :items="copyItems"
              :content="{ align: 'end' }"
            >
              <UButton
                icon="i-lucide-copy"
                color="neutral"
                variant="subtle"
              >
                Copy from profile…
              </UButton>
            </UDropdownMenu>
          </template>

          <div
            v-if="viewerGroups.length"
            class="flex flex-wrap gap-2"
            role="radiogroup"
            aria-label="Editing for"
          >
            <UButton
              role="radio"
              :aria-checked="editingFor === null"
              icon="i-lucide-users"
              size="lg"
              :color="editingFor === null ? 'primary' : 'neutral'"
              :variant="editingFor === null ? 'soft' : 'subtle'"
              class="rounded-full"
              @click="editingFor = null"
            >
              Everyone
            </UButton>
            <UButton
              v-for="group in viewerGroups"
              :key="group.id"
              role="radio"
              :aria-checked="editingFor === group.id"
              size="lg"
              :color="editingFor === group.id ? 'primary' : 'neutral'"
              :variant="editingFor === group.id ? 'soft' : 'subtle'"
              class="rounded-full"
              @click="editingFor = group.id"
            >
              <span
                class="size-2.5 rounded-full"
                :style="{ backgroundColor: group.color }"
              />
              {{ group.name }}
              <span
                v-if="draftGroupCounts[group.id]"
                class="font-mono text-xs opacity-70"
              >+{{ draftGroupCounts[group.id] }}</span>
            </UButton>
          </div>
          <p
            v-else
            class="text-sm text-muted"
          >
            Want friends or mods to get more than everyone else?
            <RouterLink
              to="/viewers/groups"
              class="text-primary underline underline-offset-3"
            >
              Make a viewer group
            </RouterLink>, then pick it here.
          </p>
        </FormSection>
      </div>
    </template>

    <EmptyState
      v-if="!avatarDetails"
      icon="i-lucide-radio-tower"
      title="VRChat not detected"
      description="Profiles belong to an avatar. Load into VRChat with OSC on to manage them."
    />

    <div
      v-else-if="draft"
      class="grid grid-cols-1 gap-3.5"
    >
      <FormSection
        v-for="group in controls"
        :key="group.id"
        :title="group.name"
        :description="`${allowedCount(group.controls)} of ${group.controls.length} allowed`"
      >
        <template #actions>
          <USwitch
            label="Allow all"
            :model-value="allowedCount(group.controls) === group.controls.length"
            :disabled="!group.controls.length"
            @update:model-value="setGroupAllowed(group.controls, $event)"
          />
        </template>

        <div class="grid divide-y divide-(--ui-border)">
          <div
            v-for="control in group.controls"
            :key="control.id"
            class="grid py-2"
          >
            <div class="flex min-h-14.5 items-center gap-3.5">
              <span class="grid size-10 shrink-0 place-items-center rounded-md bg-(--aurora-well) text-muted">
                <UIcon
                  :name="controlIcon(control)"
                  class="size-5"
                />
              </span>
              <div class="grid min-w-0 flex-1">
                <b class="truncate font-medium text-highlighted">{{ control.name }}</b>
                <small class="text-xs text-muted">{{ CONTROL_TYPE_LABELS[control.type] }}</small>
              </div>
              <UButton
                v-if="isLimitable(control) && !isLocked(control)"
                icon="i-lucide-sliders-horizontal"
                :trailing-icon="expanded.has(control.id) ? 'i-lucide-chevron-up' : 'i-lucide-chevron-down'"
                color="neutral"
                variant="ghost"
                :aria-expanded="expanded.has(control.id)"
                @click="toggleExpanded(control)"
              >
                Limits
              </UButton>
              <UButton
                v-if="isOverridden(control)"
                icon="i-lucide-rotate-ccw"
                color="neutral"
                variant="ghost"
                :title="`Give ${editingGroup?.name} the same as everyone on ${control.name}`"
                @click="resetToEveryone(control)"
              >
                Reset to everyone
              </UButton>
              <small
                v-else-if="editingGroup"
                class="text-xs text-muted"
              >Same as everyone</small>
              <span
                class="rounded-full px-2.5 py-0.5 text-xs font-medium"
                :class="isLocked(control) ? 'bg-warning/15 text-warning' : isLimited(control) ? 'bg-info/15 text-info' : 'bg-success/15 text-success'"
              >{{ isLocked(control) ? 'Locked' : isLimited(control) ? 'Limited' : 'Allowed' }}</span>
              <USwitch
                :model-value="!isLocked(control)"
                :aria-label="`Allow ${control.name}`"
                @update:model-value="setAllowed(control, $event)"
              />
            </div>

            <!-- Limits: what viewers may do with a control that stays allowed. Indented to line up
            with the control's name. -->
            <div
              v-if="isLimitable(control) && !isLocked(control) && expanded.has(control.id)"
              class="my-1 ml-13.5 grid gap-3 rounded-field bg-(--aurora-well) p-3.5"
            >
              <template v-if="hasRange(control)">
                <div class="flex items-center justify-between gap-3 text-sm">
                  <span class="text-muted">Viewers can set it between</span>
                  <b class="font-semibold text-highlighted tabular-nums">{{ rangeOf(control)[0] }} % – {{ rangeOf(control)[1] }} %</b>
                </div>
                <USlider
                  :model-value="rangeOf(control)"
                  :min="0"
                  :max="100"
                  :step="1"
                  size="lg"
                  :aria-label="`${control.name} range for viewers`"
                  @update:model-value="setRange(control, $event)"
                />
              </template>

              <template v-else>
                <span class="text-sm text-muted">Viewers can pick</span>
                <div class="flex flex-wrap gap-2">
                  <UButton
                    v-if="control.type === 'intiface-pattern'"
                    icon="i-lucide-power-off"
                    color="primary"
                    variant="soft"
                    disabled
                    title="Off is always available, so viewers can stop the toy"
                  >
                    Off
                  </UButton>
                  <UButton
                    v-for="option in optionsOf(control)"
                    :key="option.key"
                    :icon="isBlocked(control, option.key) ? 'i-lucide-ban' : option.icon || 'i-lucide-check'"
                    :color="isBlocked(control, option.key) ? 'neutral' : 'primary'"
                    :variant="isBlocked(control, option.key) ? 'outline' : 'soft'"
                    :class="{ 'line-through opacity-70': isBlocked(control, option.key) }"
                    :disabled="isLastAllowed(control, option.key)"
                    :title="isLastAllowed(control, option.key) ? 'At least one option stays allowed. Lock the control instead.' : undefined"
                    :aria-pressed="!isBlocked(control, option.key)"
                    @click="toggleOption(control, option.key)"
                  >
                    {{ option.name }}
                  </UButton>
                </div>
              </template>

              <div
                v-if="limitsOf(control)"
                class="flex justify-end"
              >
                <UButton
                  icon="i-lucide-rotate-ccw"
                  color="neutral"
                  variant="ghost"
                  size="sm"
                  @click="setLimits(control, undefined)"
                >
                  Remove limits
                </UButton>
              </div>
            </div>
          </div>
          <p
            v-if="!group.controls.length"
            class="py-2 text-sm text-muted"
          >
            No controls in this group.
          </p>
        </div>
      </FormSection>
    </div>

    <EmptyState
      v-else
      icon="i-lucide-lock"
      title="No profiles yet"
      description="A profile locks or limits chosen controls for viewers at once, for example while streaming or in a public world."
    >
      <template #actions>
        <UButton
          icon="i-lucide-plus"
          to="/profiles/new"
        >
          New profile
        </UButton>
      </template>
    </EmptyState>

    <template
      v-if="draft && avatarDetails"
      #footer
    >
      <UButton
        color="neutral"
        variant="subtle"
        :disabled="!isNew && !dirty"
        @click="isNew ? router.push('/profiles') : (draft = initial())"
      >
        {{ isNew ? 'Cancel' : 'Revert' }}
      </UButton>
      <UButton
        icon="i-lucide-check"
        :disabled="!isNew && !dirty"
        @click="save"
      >
        {{ isNew ? 'Create profile' : 'Save changes' }}
      </UButton>
    </template>
  </PageLayout>
</template>
