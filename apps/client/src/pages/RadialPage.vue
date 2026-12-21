<script setup lang="ts">
import PageHeader from '@renderer/components/layout/PageHeader.vue'
import PageLayout from '@renderer/components/layout/PageLayout.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import { useRemotes } from '@renderer/composables/useRemotes'
import type { RadialBindings, RadialKind, RadialSlot, RadialView, Remote } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { SLOT_INK, slotColor } from '@renderer/utils/slotColors'
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const route = useRoute()
const router = useRouter()
const toast = useToast()
const { remotes } = useRemotes()

const view = ref<RadialView | null>(null)
const moved = ref<Record<string, number>>({})

api.onRemoteRadial((value) => (view.value = value))
api.onRemoteSlot(({ key, value }) => (moved.value = { ...moved.value, [key]: value }))
void api.remotesRadial().then((value) => (view.value = value))

const NONE = 'none'

const KINDS: { kind: RadialKind; label: string; hint: string }[] = [
  { kind: 'Toggle', label: 'Toggles', hint: 'On/off controls' },
  { kind: 'Slider', label: 'Sliders', hint: 'Slider controls' },
  { kind: 'Button', label: 'Buttons', hint: 'Buttons, presets, shocks, toys and patterns (hold 1 s)' },
  { kind: 'Option', label: 'Options', hint: 'Option controls: option N picks their Nth choice' }
]

const accepts = (kind: RadialKind, type: string): boolean => {
  if (kind === 'Toggle') return type === 'boolean' || type === 'boolean-group'
  if (kind === 'Slider') return type === 'slider'
  if (kind === 'Option') return type === 'enum' || type === 'step-enum'

  return ['button', 'preset', 'intiface-toy', 'intiface-pattern'].includes(type) || type.startsWith('open-shock')
}

const people = computed(() => [...new Set(view.value?.slots.map((slot) => slot.person) ?? [])].sort())
const person = computed(() => {
  const asked = Number(route.query.p)

  return people.value.includes(asked) ? asked : (people.value[0] ?? 1)
})
const bindings = computed<RadialBindings>(() => view.value?.bindings ?? { folders: {}, slots: {} })
const remoteOf = (p: number) => remotes.value.find((remote) => remote.id === bindings.value.folders[String(p)]) ?? null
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

const boundValue = (slot: RadialSlot): string => {
  const binding = bindings.value.slots[slot.key]

  return binding ? `${binding.groupId}/${binding.controlId}` : NONE
}

const boundName = (slot: RadialSlot): string | null => {
  const binding = bindings.value.slots[slot.key]

  if (!binding) return null

  const group = remote.value?.controls?.find((g) => g.id === binding.groupId)

  return group?.controls.find((c) => c.id === binding.controlId)?.name ?? 'Saved control (not shared right now)'
}

const save = async (next: RadialBindings): Promise<void> => {
  try {
    await api.remotesRadialSave(next)
  } catch (error) {
    toast.add({ title: "Couldn't save the bindings", description: String(error), color: 'error' })
  }
}

const setRemote = (id: string): void => {
  const folders = { ...bindings.value.folders }

  if (id !== NONE) folders[String(person.value)] = id
  else delete folders[String(person.value)]
  const slots = Object.fromEntries(Object.entries(bindings.value.slots).filter(([key]) => !key.startsWith(`P${person.value}/`)))

  void save({ folders, slots })
}

const setSlot = (slot: RadialSlot, value: string): void => {
  const slots = { ...bindings.value.slots }
  const [groupId, controlId] = value.split('/')

  if (groupId && controlId) slots[slot.key] = { groupId, controlId }
  else delete slots[slot.key]
  void save({ folders: bindings.value.folders, slots })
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
            :model-value="bindings.folders[String(person)] ?? NONE"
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
      description="Add the ToolKitOSC Remote component to your avatar in Unity, or add TKOSC/Remote/P1/Toggle/1 style parameters by hand."
    />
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
            >{{ boundName(slot) ?? 'Not bound' }}</span>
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
