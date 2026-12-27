<script setup lang="ts">
import PageHeader from '@renderer/components/layout/PageHeader.vue'
import PageLayout from '@renderer/components/layout/PageLayout.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import { useRemotes } from '@renderer/composables/useRemotes'
import type { RadialBound, RadialKind, RadialSlot, RadialView, Remote } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { SLOT_INK, slotColor } from '@renderer/utils/slotColors'
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const route = useRoute()
const router = useRouter()
const toast = useToast()
const { remotes } = useRemotes()
const { openModal: confirm } = useAreYouSureModal()

const view = ref<RadialView | null>(null)
const moved = ref<Record<string, number>>({})

api.onRemoteRadial((value) => (view.value = value))
api.onRemoteSlot(({ key, value }) => (moved.value = { ...moved.value, [key]: value }))
void api.remotesRadial().then((value) => (view.value = value))

const NONE = 'none'

const KINDS: { kind: RadialKind; label: string; hint: string }[] = [
  { kind: 'Toggle', label: 'Toggles', hint: 'On/off controls and voice effects' },
  { kind: 'Slider', label: 'Sliders', hint: 'Slider controls and toys' },
  { kind: 'Button', label: 'Buttons', hint: 'Buttons and presets. Hold 1 s for shocks, toys, patterns, bHaptics and OWO' },
  { kind: 'Option', label: 'Options', hint: 'Option, Toggle Logic and pattern controls: option N picks their Nth choice' }
]

const accepts = (kind: RadialKind, type: string): boolean => {
  if (kind === 'Toggle') return ['boolean', 'boolean-group', 'voice-fx'].includes(type)
  if (kind === 'Slider') return type === 'slider' || type === 'intiface-toy'
  if (kind === 'Option') return ['enum', 'step-enum', 'boolean-enum', 'intiface-pattern'].includes(type)

  return ['button', 'preset', 'intiface-toy', 'intiface-pattern', 'bhaptics', 'owo'].includes(type) || type.startsWith('open-shock')
}

const people = computed(() => [...new Set(view.value?.slots.map((slot) => slot.person) ?? [])].sort())
const person = computed(() => {
  const asked = Number(route.query.p)

  return people.value.includes(asked) ? asked : (people.value[0] ?? 1)
})
const folders = computed(() => view.value?.folders ?? {})
const remoteOf = (p: number) => remotes.value.find((remote) => remote.id === folders.value[String(p)]) ?? null
const remote = computed(() => remoteOf(person.value))
const slotsOf = (kind: RadialKind): RadialSlot[] => view.value?.slots.filter((slot) => slot.person === person.value && slot.kind === kind) ?? []

const remoteItems = computed(() => [{ label: 'Nobody', value: NONE }, ...remotes.value.map((r) => ({ label: r.name ?? r.code, value: r.id }))])

const controls = computed<NonNullable<Remote['controls']>>((old) => {
  const next = remote.value?.controls ?? []

  return old && JSON.stringify(old) === JSON.stringify(next) ? old : next
})

const itemsFor = (kind: RadialKind) => [
  { label: 'Not bound', value: NONE },
  ...controls.value.flatMap((group) =>
    group.controls.filter((control) => accepts(kind, control.type)).map((control) => ({ label: `${group.name} › ${control.name}`, value: `${group.id}/${control.id}` }))
  )
]
const controlItems = computed(() => ({ Toggle: itemsFor('Toggle'), Slider: itemsFor('Slider'), Button: itemsFor('Button'), Option: itemsFor('Option') }))

const boundOf = (slot: RadialSlot): RadialBound | null => view.value?.bound[slot.key] ?? null

const boundValue = (slot: RadialSlot): string => {
  const bound = boundOf(slot)

  return bound?.here ? `${bound.groupId}/${bound.controlId}` : NONE
}

const noteFor = (slot: RadialSlot): string | null => {
  const bound = boundOf(slot)

  if (!bound) return null
  if (bound.byName) return 'Matched by name on this avatar'

  return bound.here ? null : `${bound.name ? `“${bound.name}”` : 'Its control'} isn't shared right now`
}

const save = async (saving: Promise<void>): Promise<void> => {
  try {
    await saving
  } catch (error) {
    toast.add({ title: "Couldn't save the bindings", description: String(error), color: 'error' })
  }
}

const setRemote = (id: string): Promise<void> => save(api.remotesRadialPerson(person.value, id === NONE ? null : id))

const setSlot = (slot: RadialSlot, value: string): Promise<void> => {
  const [groupId, controlId] = value === NONE ? [] : value.split('/')

  return save(api.remotesRadialBind(slot.key, groupId ?? null, controlId ?? null))
}

const setOwn = async (own: boolean): Promise<void> => {
  if (!own && !(await confirm({ title: 'Use the shared bindings?', message: "This avatar's own bindings are deleted.", confirmText: 'Use shared' }))) return
  await save(api.remotesRadialOwn(own))
}

const copyItems = computed(() => (view.value?.others ?? []).map((other) => ({ label: other.name ?? other.id, value: other.id })))

const copyFrom = async (avatarId: string): Promise<void> => {
  try {
    await api.remotesRadialCopy(avatarId)
    toast.add({ title: 'Bindings copied', icon: 'i-lucide-check', color: 'success' })
  } catch (error) {
    toast.add({ title: "Couldn't copy the bindings", description: String(error), color: 'error' })
  }
}

const shownValue = (slot: RadialSlot): string | null => {
  const value = moved.value[slot.key]

  if (value === undefined) return null
  if (slot.kind === 'Slider') return `${Math.round(value * 100)}%`
  if (slot.kind === 'Option') return value ? `#${value}` : 'none'

  return value > 0.5 ? 'on' : 'off'
}
</script>

<template>
  <PageLayout>
    <template #sidebar>
      <div class="flex min-h-9 shrink-0 items-center">
        <b class="text-xl font-semibold text-highlighted">Radial</b>
      </div>
      <p
        v-if="view?.avatarName"
        class="rounded-field well px-3 py-2.5 text-[13px] wrap-anywhere text-muted"
      >
        Found on <b class="text-highlighted">{{ view.avatarName }}</b>: {{ people.length }} {{ people.length === 1 ? 'person' : 'people' }}, {{ view.slots.length }} slots.
      </p>
      <nav
        aria-label="People"
        class="flex flex-col gap-1.5"
      >
        <button
          v-for="p in people"
          :key="p"
          type="button"
          class="grid min-h-13 grid-cols-[auto_minmax(0,1fr)] items-center gap-x-2.5 rounded-2xl border px-2.5 py-2 text-left transition-colors"
          :class="p === person ? 'border-primary/50 bg-primary/14' : 'border-transparent hover:bg-(--aurora-glass)'"
          @click="router.replace({ query: { p } })"
        >
          <span
            class="grid size-9 place-items-center rounded-full font-mono text-sm font-semibold"
            :style="{ background: slotColor(p), color: SLOT_INK }"
          >P{{ p }}</span>
          <span class="grid min-w-0">
            <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ remoteOf(p)?.name ?? remoteOf(p)?.code ?? 'Nobody yet' }}</b>
            <span class="text-xs text-muted">Person {{ p }} folder</span>
          </span>
        </button>
      </nav>
      <USwitch
        v-if="people.length"
        :model-value="view?.own ?? false"
        label="Only for this avatar"
        :description="view?.own ? 'This avatar has its own bindings.' : 'All your avatars share the same bindings.'"
        @update:model-value="setOwn($event)"
      />
      <USelectMenu
        v-if="copyItems.length"
        :items="copyItems"
        value-key="value"
        placeholder="Copy from another avatar"
        icon="i-lucide-copy"
        @update:model-value="copyFrom($event as string)"
      />
    </template>

    <template #header>
      <PageHeader
        :title="`Radial bindings · P${person}`"
        :crumbs="[{ label: 'Remotes', to: '/remotes' }, { label: 'Radial bindings' }]"
      >
        <template
          v-if="people.length"
          #actions
        >
          <USelectMenu
            :model-value="remote?.id ?? NONE"
            :items="remoteItems"
            value-key="value"
            class="w-60"
            @update:model-value="setRemote($event as string)"
          />
        </template>
      </PageHeader>
    </template>

    <EmptyState
      v-if="!view?.avatarId"
      icon="i-lucide-person-standing"
      title="No avatar loaded"
      description="Put on an avatar in VRChat with OSC on."
    />
    <EmptyState
      v-else-if="!people.length"
      icon="i-lucide-circle-dashed"
      title="No radial on this avatar"
      description="Your avatar needs the ToolKitOSC Remote menu. The guide shows how to add it in Unity."
    >
      <template #actions>
        <UButton
          icon="i-lucide-book-open"
          to="/remotes/setup"
        >
          Avatar menu setup
        </UButton>
      </template>
    </EmptyState>
    <template v-else>
      <UAlert
        v-if="!remote"
        class="mb-4"
        color="neutral"
        variant="subtle"
        icon="i-lucide-user-plus"
        title="Pick who this folder controls"
        description="Choose one of your remotes at the top right, then bind each slot to one of their controls."
      />
      <UAlert
        v-else-if="remote.status !== 'online'"
        class="mb-4"
        color="warning"
        variant="subtle"
        icon="i-lucide-wifi-off"
        :title="`${remote.name ?? remote.code} isn't connected`"
        description="Their controls show up here once you're connected."
      />
      <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        <section
          v-for="column in KINDS"
          :key="column.kind"
          class="grid content-start gap-2"
        >
          <header>
            <b class="text-[15px] text-highlighted">{{ column.label }}</b>
            <p class="text-xs text-muted">
              {{ column.hint }}
            </p>
          </header>
          <div
            v-for="slot in slotsOf(column.kind)"
            :key="slot.key"
            class="grid gap-1.5 rounded-field well px-3 py-2.5"
          >
            <span class="flex items-center justify-between font-mono text-xs text-muted">
              <span class="flex items-center gap-2">
                <span
                  aria-hidden="true"
                  class="grid size-6 place-items-center rounded-full text-[13px] font-semibold"
                  :style="{ background: slotColor(slot.index), color: SLOT_INK }"
                >{{ slot.index }}</span>
                {{ slot.kind }} {{ slot.index }}
              </span>
              <span v-if="shownValue(slot)">{{ shownValue(slot) }}</span>
            </span>
            <USelectMenu
              v-if="remote?.controls"
              :model-value="boundValue(slot)"
              :items="controlItems[slot.kind]"
              value-key="value"
              class="w-full"
              @update:model-value="setSlot(slot, $event as string)"
            />
            <span
              v-else
              class="truncate text-[13px]"
            >{{ boundOf(slot)?.name || (boundOf(slot) ? 'Saved control' : 'Not bound') }}</span>
            <span
              v-if="remote?.controls && noteFor(slot)"
              class="text-xs wrap-anywhere text-muted"
            >{{ noteFor(slot) }}</span>
          </div>
          <p
            v-if="!slotsOf(column.kind).length"
            class="text-xs text-muted"
          >
            None on this avatar.
          </p>
        </section>
      </div>
    </template>
  </PageLayout>
</template>
