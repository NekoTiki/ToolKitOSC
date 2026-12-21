<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import { api } from '@renderer/lib/tauri-bridge'
import { ref } from 'vue'
import { useRouter } from 'vue-router'

const router = useRouter()
const link = ref('')
const error = ref<string | null>(null)
const adding = ref(false)

const add = async (): Promise<void> => {
  if (!link.value.trim() || adding.value) return
  error.value = null
  adding.value = true
  try {
    const remote = await api.remotesAdd(link.value)

    void router.push(`/remotes/${remote.id}`)
  } catch (err) {
    error.value = String(err)
  } finally {
    adding.value = false
  }
}
</script>

<template>
  <FormSection
    class="max-w-2xl"
    title="Their share link"
    description="The link they give viewers. They need Remote access on in their app (Settings > Remote access), and you need to be signed in with Discord on their server."
  >
    <UFormField :error="error ?? undefined">
      <UInput
        v-model="link"
        icon="i-lucide-link"
        size="xl"
        placeholder="https://…/s/their-name"
        class="w-full"
        autofocus
        :ui="{ base: 'h-12 font-mono text-[13px]' }"
        @keyup.enter="add"
      />
    </UFormField>
    <div>
      <UButton
        icon="i-lucide-plus"
        :loading="adding"
        :disabled="!link.trim()"
        @click="add"
      >
        Add
      </UButton>
    </div>
  </FormSection>
</template>
