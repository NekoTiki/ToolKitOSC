<script setup lang="ts">
import SyncRequest from '@renderer/components/notifications/SyncRequest.vue'
import type { StatusInfo } from '@renderer/components/settings/StatusLine.vue'
import StatusLine from '@renderer/components/settings/StatusLine.vue'
import ToySyncLinks from '@renderer/components/settings/ToySyncLinks.vue'
import ToySyncMax from '@renderer/components/settings/ToySyncMax.vue'
import ToySyncPeople from '@renderer/components/settings/ToySyncPeople.vue'
import ChoiceCard from '@renderer/components/ui/ChoiceCard.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useStopEverything } from '@renderer/composables/useStopEverything'
import { toySync, tryToySync } from '@renderer/composables/useToySync'
import { api } from '@renderer/lib/tauri-bridge'
import { timeLeft } from '@renderer/utils/syncTime'
import { useNow } from '@vueuse/core'
import { computed, ref } from 'vue'

const toast = useToast()
const { paused: appPaused } = useStopEverything()
const now = useNow({ interval: 1000 })

const TIMES = [
  { label: '30 minutes', value: 30 },
  { label: '1 hour', value: 60 },
  { label: '2 hours', value: 120 },
  { label: '4 hours', value: 240 },
  { label: 'Until everyone leaves', value: 0 }
]

const ENDED: Record<string, string> = {
  time: "The group's time ran out.",
  removed: 'You were removed from the group.',
  declined: "They didn't let you in.",
  'not-found': "That group doesn't exist any more.",
  full: 'That group is full.',
  elsewhere: 'You went to a group from another ToolKitOSC.',
  left: 'The group ended: everyone left.',
  'signed-out': 'The server refused your sign-in. Sign in with Discord again.',
  unreachable: "Couldn't open sync groups on that server. It may be offline or need an update."
}

const minutes = ref(60)
const link = ref('')
const busy = ref(false)

const phase = computed(() => toySync.value?.phase ?? 'off')
const group = computed(() => toySync.value?.state ?? null)
const isCreator = computed(() => !!group.value && group.value.creator === group.value.you)
const left = computed(() => (toySync.value?.endsAt ? timeLeft(toySync.value.endsAt - now.value.getTime()) : null))

const status = computed<StatusInfo>(() => {
  switch (phase.value) {
    case 'in':
      return { icon: 'i-lucide-circle-check', class: 'text-success', label: 'Connected' }
    case 'waiting':
      return { icon: 'i-lucide-hourglass', class: 'text-warning', label: 'Waiting for the creator to let you in' }
    case 'lost':
      return { icon: 'i-lucide-circle-dashed', class: 'text-warning animate-pulse', label: 'Connection lost, trying again…' }
    default:
      return { icon: 'i-lucide-circle-dashed', class: 'text-muted animate-pulse', label: 'Connecting…' }
  }
})

const run = async (action: Promise<void>): Promise<boolean> => {
  busy.value = true
  try {
    return await tryToySync(action)
  } finally {
    busy.value = false
  }
}

const join = async (): Promise<void> => {
  if (link.value.trim() && (await run(api.syncJoin(link.value)))) link.value = ''
}

const copy = async (): Promise<void> => {
  try {
    await navigator.clipboard.writeText(toySync.value?.link ?? '')
    toast.add({ title: 'Link copied', icon: 'i-lucide-check', color: 'success' })
  } catch {
    toast.add({ title: 'Could not copy the link', color: 'error' })
  }
}

const extend = (value: unknown): void => {
  if (typeof value === 'number') void tryToySync(api.syncExtend(value || null))
}
</script>

<template>
  <FormSection
    title="Sync group"
    description="Link your toys with other people's for a while: a linked toy copies what the other one gets."
  >
    <template
      v-if="phase !== 'off'"
      #actions
    >
      <UButton
        icon="i-lucide-log-out"
        color="neutral"
        variant="subtle"
        @click="api.syncLeave()"
      >
        {{ phase === 'in' || phase === 'lost' ? 'Leave' : 'Cancel' }}
      </UButton>
    </template>

    <template v-if="phase === 'off'">
      <UAlert
        v-if="toySync?.ended"
        color="warning"
        variant="subtle"
        icon="i-lucide-info"
        :title="ENDED[toySync.ended] ?? 'The group ended.'"
      />
      <UFormField
        label="Start a group"
        description="You get a link to send, and you let each person in."
      >
        <div class="flex flex-wrap gap-2">
          <USelect
            v-model="minutes"
            :items="TIMES"
            aria-label="How long the group lasts"
            class="min-w-44 flex-1"
          />
          <UButton
            icon="i-lucide-plus"
            :loading="busy"
            @click="run(api.syncCreate(minutes || null))"
          >
            Start
          </UButton>
        </div>
      </UFormField>
      <UFormField
        label="Join a group"
        description="Paste the link or code someone sent you."
      >
        <form
          class="flex flex-wrap gap-2"
          @submit.prevent="join"
        >
          <UInput
            v-model="link"
            icon="i-lucide-link"
            placeholder="https://…/sync/code"
            aria-label="Sync group link or code"
            autocomplete="off"
            class="min-w-44 flex-1"
          />
          <UButton
            type="submit"
            icon="i-lucide-log-in"
            :disabled="!link.trim()"
            :loading="busy"
          >
            Join
          </UButton>
        </form>
      </UFormField>
      <SyncRequest
        v-for="request in toySync?.requests"
        :key="request.id"
        :request="request"
        @answer="tryToySync(api.syncAnswer(request.id, $event))"
      />
      <ToySyncPeople
        v-if="toySync?.people.length"
        starts
        :people="toySync.people"
        :can-invite="toySync.canInvite"
        :minutes="minutes"
      />
    </template>

    <template v-else>
      <StatusLine :status="status" />

      <template v-if="group">
        <div class="flex flex-wrap items-center gap-2 rounded-field well px-3 py-2">
          <code class="min-w-0 flex-1 truncate font-mono text-[13px] text-highlighted">{{ toySync?.link }}</code>
          <UButton
            icon="i-lucide-copy"
            color="neutral"
            variant="subtle"
            @click="copy"
          >
            Copy link
          </UButton>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <span class="flex-1 text-sm text-muted">{{ left ? `Ends in ${left}` : 'Lasts until everyone leaves' }}</span>
          <USelect
            v-if="isCreator"
            :model-value="undefined"
            :items="TIMES"
            placeholder="Change the time"
            aria-label="Change how long the group lasts from now"
            class="w-48"
            @update:model-value="extend"
          />
        </div>

        <UAlert
          v-if="toySync?.halted || appPaused"
          color="warning"
          variant="subtle"
          icon="i-lucide-circle-pause"
          title="Your links are paused"
          :description="appPaused ? 'Stop everything is on. They start again when you resume.' : 'You stopped your toys. The others keep playing between themselves.'"
          :actions="appPaused ? [] : [{ label: 'Resume', icon: 'i-lucide-play', onClick: () => void tryToySync(api.syncResume()) }]"
        />

        <SyncRequest
          v-for="request in toySync?.requests"
          :key="request.id"
          :request="request"
          @answer="tryToySync(api.syncAnswer(request.id, $event))"
        />

        <div class="grid gap-2">
          <h3 class="text-sm font-medium text-highlighted">
            People · {{ group.members.length }} of {{ group.maxMembers }}
          </h3>
          <div
            v-for="member in group.members"
            :key="member.id"
            class="flex items-center gap-3 rounded-field well px-3 py-2"
          >
            <UAvatar
              :src="member.avatar ?? undefined"
              :alt="member.name"
              size="md"
            />
            <div class="grid min-w-0 flex-1">
              <b class="truncate text-[14.5px] font-semibold text-highlighted">
                {{ member.name }}<span
                  v-if="member.id === group.you"
                  class="font-normal text-muted"
                > (you)</span>
              </b>
              <small class="truncate text-xs text-muted">
                <template v-if="!member.online">Connection lost · </template><template v-else-if="member.paused">Paused · </template>{{ member.toys.map((toy) => toy.name).join(', ') || 'No toys' }}
              </small>
            </div>
            <UBadge
              v-if="member.id === group.creator"
              color="neutral"
              variant="subtle"
            >
              Creator
            </UBadge>
            <UButton
              v-else-if="isCreator"
              icon="i-lucide-user-minus"
              color="neutral"
              variant="subtle"
              :aria-label="`Remove ${member.name} from the group`"
              @click="tryToySync(api.syncRemove(member.id))"
            >
              Remove
            </UButton>
          </div>
        </div>

        <ToySyncLinks
          :group="group"
          :toys="toySync?.toys ?? []"
        />

        <ToySyncPeople
          v-if="toySync?.canInvite && toySync.people.length"
          :people="toySync.people"
          :can-invite="toySync.canInvite"
          :minutes="minutes"
        />
      </template>
    </template>

    <div class="grid gap-2.5">
      <h3 class="text-sm font-medium text-highlighted">
        When someone links one of your toys
      </h3>
      <div class="grid gap-2.5 sm:grid-cols-2">
        <ChoiceCard
          title="Ask me first"
          description="Nothing plays until you say yes, for each link."
          icon="i-lucide-hand"
          :selected="!toySync?.trust"
          @click="tryToySync(api.syncTrust(false))"
        />
        <ChoiceCard
          title="Trust the group"
          description="Anyone in the group can link your toys right away."
          icon="i-lucide-handshake"
          :selected="toySync?.trust"
          @click="tryToySync(api.syncTrust(true))"
        />
      </div>
    </div>

    <div class="grid gap-2.5">
      <h3 class="text-sm font-medium text-highlighted">
        Your toys in the group
      </h3>
      <USwitch
        :model-value="toySync?.shareAll ?? true"
        label="Bring every toy"
        description="Off: pick the toys the others can see and link."
        @update:model-value="tryToySync(api.syncShareAll(!!$event))"
      />
      <div
        v-for="toy in toySync?.toys"
        :key="toy.key"
        class="grid gap-2 rounded-field well px-3 py-2.5"
      >
        <b
          v-if="toySync?.shareAll"
          class="truncate text-[14.5px] font-semibold text-highlighted"
        >{{ toy.name }}</b>
        <USwitch
          v-else
          :model-value="toy.shared"
          :label="toy.name"
          @update:model-value="tryToySync(api.syncShare(toy.key, !!$event))"
        />
        <ToySyncMax
          v-if="toy.shared"
          :toy="toy.key"
          :name="toy.name"
          :max="toy.max"
        />
      </div>
      <p
        v-if="!toySync?.toys.length"
        class="text-[13px] text-muted"
      >
        No toys connected.
      </p>
    </div>
  </FormSection>
</template>
