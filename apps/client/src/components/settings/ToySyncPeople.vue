<script setup lang="ts">
import { tryToySync } from '@renderer/composables/useToySync'
import { api } from '@renderer/lib/tauri-bridge'
import type { SyncPerson } from '@toolkitosc/shared-ui'

const { minutes, starts = false } = defineProps<{ people: SyncPerson[]; canInvite: boolean; minutes: number; starts?: boolean }>()

const toast = useToast()

const invite = async ({ id, name }: SyncPerson): Promise<void> => {
  if (await tryToySync(api.syncInvite(id, minutes || null))) toast.add({ title: `Invited ${name}`, description: 'They see it if their ToolKitOSC is open.', icon: 'i-lucide-send', color: 'success' })
}
</script>

<template>
  <div class="grid grid-cols-1 gap-2">
    <h3 class="text-sm font-medium text-highlighted">
      People you synced with
    </h3>
    <p
      v-if="canInvite"
      class="text-[13px] text-muted"
    >
      {{ starts ? 'Inviting someone starts a group, and they come straight in.' : 'They come straight in when they accept.' }}
    </p>
    <div
      v-for="person in people"
      :key="person.id"
      class="flex items-center gap-3 rounded-field well px-3 py-2"
    >
      <UAvatar
        :src="person.avatar ?? undefined"
        :alt="person.name"
        size="md"
      />
      <b class="min-w-0 flex-1 truncate text-[14.5px] font-semibold text-highlighted">{{ person.name }}</b>
      <UButton
        v-if="canInvite"
        icon="i-lucide-send"
        color="neutral"
        variant="subtle"
        :aria-label="`Invite ${person.name}`"
        @click="invite(person)"
      >
        Invite
      </UButton>
      <UTooltip text="Forget">
        <UButton
          icon="i-lucide-x"
          color="neutral"
          variant="ghost"
          :aria-label="`Forget ${person.name}`"
          @click="tryToySync(api.syncForget(person.id))"
        />
      </UTooltip>
    </div>
  </div>
</template>
