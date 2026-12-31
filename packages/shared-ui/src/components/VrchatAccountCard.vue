<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

import type { VrchatAccountRequest, VrchatAccountState, VrchatIdentity } from '../types/vrchatAccount'

const props = defineProps<{
  request: VrchatAccountRequest
  openUrl: (url: string) => void
  detected?: VrchatIdentity | null
}>()

const PATH = '/api/me/vrchat'
const VRCHAT_HOME = 'https://vrchat.com/home'

const state = ref<VrchatAccountState | null>(null)
const profile = ref('')
const error = ref<string>()
const busy = ref<string>()
const copied = ref(false)

const account = computed(() => state.value?.account ?? null)
const other = computed(() => (account.value && props.detected && props.detected.id !== account.value.vrchatId ? props.detected : null))
const expires = computed(() =>
  account.value?.codeExpiresAt ? new Date(account.value.codeExpiresAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : null
)

const run = async (action: string, ...args: Parameters<VrchatAccountRequest>): Promise<void> => {
  if (busy.value) return

  busy.value = action
  error.value = undefined
  copied.value = false

  try {
    state.value = await props.request(...args)
    if (action === 'link') profile.value = ''
  } catch (err) {
    error.value = (err as Error).message
  } finally {
    busy.value = undefined
  }
}

const load = (): Promise<void> => run('load', 'GET', PATH)
const link = (value: string): Promise<void> => run('link', 'PUT', PATH, { profile: value })
const unlink = (): Promise<void> => run('unlink', 'DELETE', PATH)
const newCode = (): Promise<void> => run('code', 'POST', `${PATH}/code`)
const verify = (): Promise<void> => run('verify', 'POST', `${PATH}/verify`)

const refresh = async (): Promise<void> => {
  if (busy.value || !state.value) return

  const before = state.value
  const latest = await props.request('GET', PATH).catch(() => null)

  if (latest && !busy.value && state.value === before) state.value = latest
}

const copyCode = async (): Promise<boolean> => {
  try {
    await navigator.clipboard.writeText(account.value!.code!)
    copied.value = true
  } catch {
    copied.value = false
    error.value = 'Could not copy the code'
  }

  return copied.value
}

const copyAndOpen = async (): Promise<void> => {
  if (await copyCode()) props.openUrl(`${VRCHAT_HOME}/user/${account.value!.vrchatId}`)
}

onMounted(() => {
  void load()
  window.addEventListener('focus', refresh)
})
onBeforeUnmount(() => window.removeEventListener('focus', refresh))
</script>

<template>
  <div class="grid gap-3.5">
    <p
      v-if="!state && !error"
      class="text-[13px] text-muted"
    >
      Loading…
    </p>

    <template v-else-if="account">
      <div class="flex flex-wrap items-center gap-3">
        <div class="grid min-w-0 flex-1">
          <b class="truncate text-[15px] font-semibold text-highlighted">{{ account.displayName }}</b>
          <small class="truncate font-mono text-xs text-muted">{{ account.vrchatId }}</small>
        </div>
        <span
          class="flex items-center gap-1.5 text-[13px]"
          :class="account.verified ? 'text-success' : 'text-muted'"
        >
          <UIcon
            :name="account.verified ? 'i-lucide-badge-check' : 'i-lucide-circle-dashed'"
            class="size-4.5"
          />
          {{ account.verified ? 'Verified' : 'Not verified' }}
        </span>
        <UButton
          icon="i-lucide-unlink"
          color="neutral"
          variant="soft"
          :loading="busy === 'unlink'"
          @click="unlink"
        >
          Unlink
        </UButton>
      </div>

      <div
        v-if="other"
        class="flex flex-wrap items-center justify-between gap-3 rounded-field well px-3.5 py-2.5"
      >
        <p class="text-[13px] text-muted">
          VRChat is signed in as <b class="font-semibold text-default">{{ other.name }}</b> on this PC.
        </p>
        <UButton
          color="neutral"
          variant="subtle"
          :loading="busy === 'link'"
          @click="link(other.id)"
        >
          Link this one instead
        </UButton>
      </div>

      <template v-if="!account.verified">
        <p
          v-if="!state?.canVerify"
          class="text-[13px] text-muted"
        >
          This server can't verify VRChat accounts yet.
        </p>
        <template v-else-if="account.code">
          <p class="text-[13px] text-muted">
            Put this code in your VRChat status or bio, save, then press <b class="font-semibold text-default">Verify</b>.
            It works until {{ expires }}, and you can remove it afterwards.
          </p>
          <div class="flex min-h-13.5 flex-wrap items-center gap-2 rounded-field well py-1.5 pr-1.5 pl-3.5">
            <span class="min-w-40 flex-1 font-mono text-base text-highlighted select-all">{{ account.code }}</span>
            <UButton
              :icon="copied ? 'i-lucide-check' : 'i-lucide-copy'"
              color="neutral"
              variant="ghost"
              :aria-label="copied ? 'Code copied' : 'Copy the code'"
              @click="copyCode"
            />
            <UButton
              icon="i-lucide-external-link"
              color="neutral"
              variant="subtle"
              @click="copyAndOpen"
            >
              Copy and open VRChat
            </UButton>
            <UButton
              icon="i-lucide-badge-check"
              :loading="busy === 'verify'"
              @click="verify"
            >
              Verify
            </UButton>
          </div>
        </template>
        <div
          v-else
          class="flex flex-wrap items-center justify-between gap-3"
        >
          <p class="text-[13px] text-muted">
            Prove this account is yours with a code in your VRChat status or bio.
          </p>
          <UButton
            icon="i-lucide-badge-check"
            :loading="busy === 'code'"
            @click="newCode"
          >
            Start verification
          </UButton>
        </div>
      </template>
    </template>

    <template v-else-if="state">
      <div
        v-if="detected"
        class="flex flex-wrap items-center gap-3"
      >
        <div class="grid min-w-0 flex-1">
          <b class="truncate text-[15px] font-semibold text-highlighted">{{ detected.name }}</b>
          <small class="text-[13px] text-muted">Signed in to VRChat on this PC</small>
        </div>
        <UButton
          icon="i-lucide-link"
          :loading="busy === 'link'"
          @click="link(detected.id)"
        >
          Link this account
        </UButton>
      </div>
      <form
        v-else
        class="grid gap-2"
        @submit.prevent="link(profile)"
      >
        <label
          for="vrchat-profile"
          class="text-[13px] text-muted"
        >Open your profile on vrchat.com and paste its link here. The ToolKitOSC app can also find your account when VRChat runs on the same PC.</label>
        <div class="flex flex-wrap gap-2">
          <UInput
            id="vrchat-profile"
            v-model="profile"
            placeholder="https://vrchat.com/home/user/usr_…"
            class="min-w-56 flex-1"
          />
          <UButton
            icon="i-lucide-external-link"
            color="neutral"
            variant="subtle"
            @click="openUrl(VRCHAT_HOME)"
          >
            Open VRChat
          </UButton>
          <UButton
            type="submit"
            icon="i-lucide-link"
            :disabled="!profile.trim()"
            :loading="busy === 'link'"
          >
            Link
          </UButton>
        </div>
      </form>
    </template>

    <p
      v-if="state"
      class="text-[13px] text-muted"
    >
      Some people only share their controls with their VRChat instance. While they do, their app sees your verified VRChat name when you open their share link.
    </p>

    <div
      v-if="error"
      role="alert"
      class="flex flex-wrap items-center gap-3 text-[13px] text-error"
    >
      <span class="min-w-0 flex-1">{{ error }}</span>
      <UButton
        v-if="!state"
        color="neutral"
        variant="subtle"
        @click="load"
      >
        Try again
      </UButton>
    </div>
  </div>
</template>
