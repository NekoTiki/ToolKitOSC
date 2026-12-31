<script setup lang="ts">
const { href } = useRequestURL()
const toast = useToast()

useHead({
  title: 'Join a toy sync group',
  meta: [{ name: 'robots', content: 'noindex' }]
})

const copy = async (): Promise<void> => {
  try {
    await navigator.clipboard.writeText(href)
    toast.add({ title: 'Link copied', icon: 'i-lucide-check', color: 'success' })
  } catch {
    toast.add({ title: 'Could not copy the link', color: 'error' })
  }
}
</script>

<template>
  <div class="mx-auto mt-10 grid w-full max-w-md justify-items-center gap-3.5 px-4 sm:px-7">
    <div class="grid w-full justify-items-center gap-3.5 rounded-panel glass-strong p-7 text-center">
      <UIcon
        name="i-lucide-link-2"
        class="size-12 text-muted"
      />
      <h1 class="text-[26px] font-semibold text-highlighted">
        Join a toy sync group
      </h1>
      <p class="text-muted">
        You join from the ToolKitOSC app, signed in with Discord on this server. Copy this link, then paste it in Settings &gt; Intiface &gt; Sync group.
      </p>
      <UButton
        size="xl"
        block
        icon="i-lucide-copy"
        @click="copy"
      >
        Copy the link
      </UButton>
      <p class="text-[13px] text-muted">
        The person who made the group then lets you in. Nobody can link your toys unless you allow it.
      </p>
    </div>
  </div>
</template>
