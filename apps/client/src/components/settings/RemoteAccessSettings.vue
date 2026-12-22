<script setup lang="ts">
import ChoiceCard from '@renderer/components/ui/ChoiceCard.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useLiveQuery } from '@renderer/composables/useLiveQuery'
import { useRemoteAccess } from '@renderer/composables/useRemoteAccess'
import { declineWaitingViewer, remoteWaiting } from '@renderer/composables/useWebsocketHost'
import type { Client } from '@renderer/db/clients.db'
import { db as clientsDb } from '@renderer/db/clients.db'
import type { RemoteAccess } from '@toolkitosc/shared-ui'
import { computed } from 'vue'

const { remoteAccess, remoteMembers, setRemoteAccess, letIn, forget } = useRemoteAccess()
const toast = useToast()

const known = useLiveQuery(
  () => remoteMembers.value.map((id) => `discord:${id}`),
  (keys) => clientsDb.clients.where('key').anyOf(keys).toArray(),
  [] as Client[]
)

const members = computed(() =>
  remoteMembers.value.map((id) => {
    const row = known.value.find((client) => client.key === `discord:${id}`)

    return { id, name: row?.displayName ?? `Discord ${id}`, avatar: row?.avatar }
  })
)

const run = async (action: Promise<void>, failure: string): Promise<void> => {
  try {
    await action
  } catch (error) {
    toast.add({ title: failure, description: String(error), color: 'error' })
  }
}

const OPTIONS: { value: RemoteAccess; label: string; description: string; icon: string }[] = [
  { value: 'off', label: 'Off', description: 'Nobody can control you from their app. Your share link still works.', icon: 'i-lucide-power-off' },
  { value: 'discord', label: 'Anyone signed in with Discord', description: 'Anyone with your link can connect from their app.', icon: 'ic:baseline-discord' },
  { value: 'ask', label: 'Ask me first', description: 'People wait until you let them in. You only answer once.', icon: 'i-lucide-hand' }
]
</script>

<template>
  <FormSection
    title="Who can control you from their app"
    description="With ToolKitOSC, people can open your share link in their own app and use your controls from there, or from a menu on their avatar. Your profiles, limits and Stop everything apply to them as usual."
  >
    <div class="grid gap-2.5 sm:grid-cols-3">
      <ChoiceCard
        v-for="option in OPTIONS"
        :key="option.value"
        :title="option.label"
        :description="option.description"
        :icon="option.icon"
        :selected="remoteAccess === option.value"
        @click="setRemoteAccess(option.value)"
      />
    </div>
  </FormSection>

  <FormSection
    v-if="remoteWaiting.length"
    title="Asking now"
  >
    <div
      v-for="viewer in remoteWaiting"
      :key="viewer.peerId"
      class="flex items-center gap-3 rounded-field border border-primary/30 bg-primary/8 px-3 py-2"
    >
      <UAvatar
        :src="viewer.avatar"
        :alt="viewer.name"
        size="md"
      />
      <b class="min-w-0 flex-1 truncate text-[14.5px] font-semibold text-highlighted">{{ viewer.name }}</b>
      <UButton
        icon="i-lucide-check"
        @click="run(letIn(viewer.discordId), 'Could not let them in')"
      >
        Let in
      </UButton>
      <UButton
        color="neutral"
        variant="subtle"
        @click="declineWaitingViewer(viewer.peerId)"
      >
        No
      </UButton>
    </div>
  </FormSection>

  <FormSection
    title="Remote group"
    description="Everyone you let in is kept here, so they're not asked again. Forget someone and they have to ask next time. The group gets the same controls as everyone else unless you change its rights in a profile."
  >
    <div
      v-for="member in members"
      :key="member.id"
      class="flex items-center gap-3 rounded-field well px-3 py-2"
    >
      <UAvatar
        :src="member.avatar"
        :alt="member.name"
        size="md"
      />
      <span class="min-w-0 flex-1 truncate text-[14.5px] font-semibold text-highlighted">{{ member.name }}</span>
      <UButton
        icon="i-lucide-user-minus"
        color="neutral"
        variant="subtle"
        @click="run(forget(member.id), 'Could not forget them')"
      >
        Forget
      </UButton>
    </div>
    <p
      v-if="!members.length"
      class="text-[13px] text-muted"
    >
      Nobody yet.
    </p>
    <div>
      <UButton
        icon="i-lucide-sliders-horizontal"
        color="neutral"
        variant="subtle"
        :to="{ path: '/profiles', query: { group: 'remote' } }"
      >
        Edit the Remote group's rights
      </UButton>
    </div>
  </FormSection>
</template>
