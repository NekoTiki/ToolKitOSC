<script setup lang="ts">
import type { VrchatAccountRequest, VrchatAccountState } from '@toolkitosc/shared-ui'
import { VrchatAccountCard } from '@toolkitosc/shared-ui'

const { loggedIn, user, clear } = useUserSession()
const toast = useToast()

useHead({ title: 'Your account' })

const route = useRoute()
const from = computed(() => (typeof route.query.from === 'string' && /^[\w-]{1,64}$/.test(route.query.from) ? route.query.from : null))

const messageOf = (error: unknown): string => {
  const { data, message } = error as { data?: { statusMessage?: string }; message: string }

  return data?.statusMessage ?? message
}

const request: VrchatAccountRequest = async (method, path, body) => {
  try {
    return await $fetch<VrchatAccountState>(path, { method, body })
  } catch (error) {
    throw new Error(messageOf(error), { cause: error })
  }
}

const openUrl = (url: string): void => {
  window.open(url, '_blank', 'noopener')
}

const signOut = async (): Promise<void> => {
  await clear()
  await navigateTo('/')
}

const confirmDelete = ref(false)
const deleting = ref(false)

const deleteData = async (): Promise<void> => {
  deleting.value = true

  try {
    await $fetch('/api/me', { method: 'DELETE' })
    confirmDelete.value = false
    toast.add({ title: 'Your data was deleted from the server', icon: 'i-lucide-check', color: 'success' })
    await signOut()
  } catch (error) {
    toast.add({ title: 'Could not delete your data', description: messageOf(error), color: 'error' })
  } finally {
    deleting.value = false
  }
}
</script>

<template>
  <div class="mx-auto grid w-full max-w-3xl gap-4 px-4 py-8 sm:px-7">
    <UButton
      v-if="from"
      :to="`/share/${from}`"
      icon="i-lucide-arrow-left"
      color="neutral"
      variant="subtle"
      size="lg"
      class="justify-self-start"
    >
      Back to the controls
    </UButton>
    <div
      v-if="!loggedIn || !user?.discord"
      class="mx-auto mt-10 grid w-full max-w-md justify-items-center gap-3.5 rounded-panel glass-strong p-7 text-center"
    >
      <UIcon
        name="i-lucide-user-round"
        class="size-12 text-muted"
      />
      <h1 class="text-[26px] font-semibold text-highlighted">
        Sign in to manage your account
      </h1>
      <UButton
        size="xl"
        block
        icon="ic:baseline-discord"
        target="_top"
        href="/auth/discord"
        class="bg-[#5865f2] text-white hover:bg-[#4752c4]"
      >
        Sign in with Discord
      </UButton>
    </div>

    <template v-else>
      <h1 class="text-[26px] font-semibold text-highlighted">
        Your account
      </h1>

      <section class="flex flex-wrap items-center gap-4 rounded-panel glass p-4.5">
        <UAvatar
          :src="user.discord.avatar"
          :alt="user.discord.name"
          size="3xl"
        />
        <div class="grid min-w-0 flex-1">
          <b class="truncate text-xl font-semibold text-highlighted">{{ user.discord.name }}</b>
          <small class="text-muted">Signed in with Discord</small>
        </div>
        <UButton
          icon="i-lucide-log-out"
          color="error"
          variant="soft"
          @click="signOut"
        >
          Sign out
        </UButton>
      </section>

      <section class="grid gap-3.5 rounded-panel glass p-4.5">
        <h2 class="text-[17px] font-semibold text-highlighted">
          VRChat account
        </h2>
        <VrchatAccountCard
          :request="request"
          :open-url="openUrl"
        />
      </section>

      <section class="flex flex-wrap items-center justify-between gap-3 rounded-panel glass p-4.5">
        <div>
          <h2 class="text-[17px] font-semibold text-highlighted">
            Your data
          </h2>
          <p class="text-[13px] text-muted">
            Want this server to forget you? Your share link stops working.
          </p>
        </div>
        <UModal
          v-model:open="confirmDelete"
          title="Delete your data on this server?"
          description="The server forgets your account: your share link and custom name stop working, and your linked VRChat account, AI access, credits and stats are deleted. You can sign in again later as a new account."
        >
          <UButton
            icon="i-lucide-trash-2"
            color="error"
            variant="ghost"
          >
            Delete my data
          </UButton>
          <template #footer>
            <UButton
              color="neutral"
              variant="subtle"
              @click="confirmDelete = false"
            >
              Cancel
            </UButton>
            <UButton
              color="error"
              :loading="deleting"
              @click="deleteData"
            >
              Delete my data
            </UButton>
          </template>
        </UModal>
      </section>
    </template>
  </div>
</template>
