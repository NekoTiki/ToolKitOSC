<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import { tryToySync } from '@renderer/composables/useToySync'
import type { SyncMyToy, SyncWay } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { SyncEnd, SyncLink, SyncState } from '@toolkitosc/shared-ui'
import { computed, ref } from 'vue'

const { group, toys } = defineProps<{ group: SyncState; toys: SyncMyToy[] }>()

const WAYS: { label: string; value: SyncWay; icon: string }[] = [
  { label: 'Both ways', value: 'both', icon: 'i-lucide-arrow-left-right' },
  { label: 'Mine drives theirs', value: 'out', icon: 'i-lucide-arrow-right' },
  { label: 'Theirs drives mine', value: 'in', icon: 'i-lucide-arrow-left' }
]

const pickedMine = ref<string>()
const pickedTheirs = ref<string>()
const way = ref<SyncWay>('both')

const mine = computed(() => toys.filter((toy) => toy.shared && toy.id).map((toy) => ({ label: toy.name, value: toy.key })))
const theirs = computed(() =>
  group.members
    .filter((member) => member.id !== group.you)
    .flatMap((member) =>
      member.toys.map((toy) => ({ label: `${member.name}: ${toy.name}`, value: `${member.id} ${toy.id}`, avatar: { src: member.avatar ?? undefined, alt: member.name } }))
    )
)

const mineKey = computed({
  get: () => mine.value.find((toy) => toy.value === pickedMine.value)?.value ?? mine.value[0]?.value,
  set: (value) => (pickedMine.value = value)
})
const theirsKey = computed({
  get: () => theirs.value.find((toy) => toy.value === pickedTheirs.value)?.value ?? theirs.value[0]?.value,
  set: (value) => (pickedTheirs.value = value)
})

const toyOf = (end: SyncEnd): { person: string; toy: string; online: boolean } => {
  const member = group.members.find((entry) => entry.id === end.member)
  const toy = member?.toys.find((entry) => entry.id === end.toy)

  return {
    person: end.member === group.you ? 'You' : (member?.name ?? 'Someone'),
    toy: toy?.name ?? 'Toy',
    online: !!member?.online && !member.paused && !!toy?.online
  }
}

const isMine = (link: SyncLink): boolean => link.from.member === group.you || link.to.member === group.you

const links = computed(() =>
  group.links
    .filter((link) => link.on || link.by === group.you)
    .map((link) => {
      const flip = link.to.member === group.you
      const [left, right] = flip ? [link.to, link.from] : [link.from, link.to]

      return {
        id: link.id,
        left: toyOf(left),
        right: toyOf(right),
        icon: link.both ? 'i-lucide-arrow-left-right' : flip ? 'i-lucide-arrow-left' : 'i-lucide-arrow-right',
        way: link.both ? 'both ways with' : flip ? 'driven by' : 'drives',
        waiting: !link.on,
        mine: isMine(link)
      }
    })
    .sort((a, b) => Number(b.mine) - Number(a.mine))
)

const alreadyLinked = computed(() => {
  const mineId = toys.find((toy) => toy.key === mineKey.value)?.id

  return group.links.some((link) =>
    [
      [link.from, link.to],
      [link.to, link.from]
    ].some(([a, b]) => a!.member === group.you && a!.toy === mineId && `${b!.member} ${b!.toy}` === theirsKey.value)
  )
})

const add = (): void => {
  const [member, toy] = theirsKey.value?.split(' ') ?? []

  if (mineKey.value && member && toy) void tryToySync(api.syncLink(mineKey.value, member, toy, way.value))
}
</script>

<template>
  <FormSection
    title="Sync links"
    description="Which toys copy each other right now."
  >
    <p
      v-if="!links.length"
      class="text-[13px] text-muted"
    >
      No toys linked yet.
    </p>
    <div
      v-for="link in links"
      :key="link.id"
      class="flex flex-wrap items-center gap-3 rounded-field well px-3 py-2"
    >
      <div class="flex min-w-0 flex-1 basis-56 items-center gap-3">
        <div
          class="grid min-w-0"
          :class="{ 'opacity-55': !link.left.online }"
        >
          <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ link.left.toy }}</b>
          <small class="truncate text-xs text-muted">{{ link.left.person }}</small>
        </div>
        <UIcon
          :name="link.icon"
          class="size-5 shrink-0 text-primary"
          aria-hidden="true"
        />
        <span class="sr-only">{{ link.way }}</span>
        <div
          class="grid min-w-0"
          :class="{ 'opacity-55': !link.right.online }"
        >
          <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ link.right.toy }}</b>
          <small class="truncate text-xs text-muted">{{ link.right.person }}</small>
        </div>
      </div>
      <UBadge
        v-if="link.waiting"
        color="warning"
        variant="subtle"
      >
        Waiting for their yes
      </UBadge>
      <UButton
        v-if="link.mine"
        icon="i-lucide-unlink"
        color="neutral"
        variant="subtle"
        :aria-label="`Unlink ${link.left.toy} and ${link.right.toy}`"
        @click="tryToySync(api.syncUnlink(link.id))"
      >
        {{ link.waiting ? 'Cancel' : 'Unlink' }}
      </UButton>
    </div>

    <div
      v-if="mine.length && theirs.length"
      class="grid gap-2 rounded-lg bg-(--aurora-well) p-3.5"
    >
      <div class="grid gap-2 sm:grid-cols-2">
        <UFormField label="Your toy">
          <USelect
            v-model="mineKey"
            :items="mine"
            class="w-full"
          />
        </UFormField>
        <UFormField label="Their toy">
          <USelect
            v-model="theirsKey"
            :items="theirs"
            class="w-full"
          />
        </UFormField>
      </div>
      <div class="flex flex-wrap gap-2">
        <USelect
          v-model="way"
          :items="WAYS"
          aria-label="Which way the link goes"
          class="min-w-48 flex-1"
        />
        <UButton
          icon="i-lucide-link-2"
          :disabled="alreadyLinked"
          @click="add"
        >
          {{ alreadyLinked ? 'Already linked' : 'Link' }}
        </UButton>
      </div>
    </div>
    <p
      v-else-if="group.members.length > 1"
      class="text-[13px] text-muted"
    >
      {{ mine.length ? 'The others have no toys in the group yet.' : 'Connect a toy to link it.' }}
    </p>
  </FormSection>
</template>
