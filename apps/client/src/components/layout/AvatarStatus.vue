<script setup lang="ts">
import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { useControls } from '@renderer/composables/useControls'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

const { avatarDetails } = useAvatarDetails()
const { controls } = useControls()
const router = useRouter()
const toast = useToast()

const open = ref(false)
const controlCount = computed(() => controls.value.reduce((n, group) => n + group.controls.length, 0))

const copyId = async (): Promise<void> => {
  if (!avatarDetails.value) return

  try {
    await navigator.clipboard.writeText(avatarDetails.value.id)
    toast.add({ title: 'Avatar ID copied', icon: 'i-lucide-check', color: 'success' })
  } catch {
    toast.add({ title: 'Could not copy the avatar ID', color: 'error' })
  }
}

const showControls = (): void => {
  open.value = false
  void router.push('/controls')
}
</script>

<template>
  <UPopover
    v-model:open="open"
    :content="{ align: 'center', sideOffset: 4 }"
  >
    <button
      type="button"
      class="absolute top-1/2 left-1/2 flex h-7 max-w-1/2 -translate-1/2 cursor-pointer items-center gap-1.5 rounded-lg px-2 text-[13px] transition-colors hover:bg-elevated"
      :class="avatarDetails ? 'font-semibold text-highlighted' : 'text-muted'"
      :title="avatarDetails ? `Wearing ${avatarDetails.name}` : undefined"
    >
      <UIcon
        name="i-lucide-shirt"
        class="size-3.5 shrink-0"
        :class="avatarDetails && 'text-primary'"
      />
      <span class="truncate">{{ avatarDetails?.name ?? 'No avatar yet' }}</span>
    </button>

    <template #content>
      <div
        v-if="avatarDetails"
        class="grid w-88 max-w-[calc(100vw-1.5rem)] gap-1 p-2"
      >
        <div class="grid gap-0.5 px-3 pt-2 pb-1">
          <small class="text-xs text-muted">Wearing now</small>
          <b class="text-lg leading-tight font-semibold wrap-anywhere text-highlighted">{{ avatarDetails.name }}</b>
        </div>
        <button
          type="button"
          class="grid min-h-13 cursor-pointer grid-cols-[minmax(0,1fr)_auto] items-center gap-3 rounded-2xl px-3 py-2 text-left transition-colors hover:bg-elevated"
          title="Copy the avatar ID"
          @click="copyId"
        >
          <span class="grid min-w-0">
            <small class="text-xs text-muted">Avatar ID</small>
            <span class="font-mono text-[11px] break-all text-default">{{ avatarDetails.id }}</span>
          </span>
          <UIcon
            name="i-lucide-copy"
            class="size-4 text-muted"
          />
        </button>
        <button
          type="button"
          class="grid min-h-13 cursor-pointer grid-cols-[minmax(0,1fr)_auto] items-center gap-3 rounded-2xl px-3 py-2 text-left transition-colors hover:bg-elevated"
          @click="showControls"
        >
          <span class="text-sm text-default">{{ controlCount }} {{ controlCount === 1 ? 'control' : 'controls' }}</span>
          <UIcon
            name="i-lucide-chevron-right"
            class="size-4 text-muted"
          />
        </button>
      </div>
      <p
        v-else
        class="w-72 p-4 text-sm text-muted"
      >
        Waiting for VRChat OSC. Your avatar shows up here once VRChat is running with OSC on.
      </p>
    </template>
  </UPopover>
</template>
