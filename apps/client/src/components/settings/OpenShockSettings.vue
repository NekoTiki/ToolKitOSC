<script setup lang="ts">
import OpenShockKeyDetails from '@renderer/components/settings/OpenShockKeyDetails.vue'
import OpenShockLog from '@renderer/components/settings/OpenShockLog.vue'
import OpenShockShockers from '@renderer/components/settings/OpenShockShockers.vue'
import OpenShockStats from '@renderer/components/settings/OpenShockStats.vue'
import SettingsColumns from '@renderer/components/settings/SettingsColumns.vue'
import type { StatusInfo } from '@renderer/components/settings/StatusLine.vue'
import StatusLine from '@renderer/components/settings/StatusLine.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useOpenShock } from '@renderer/composables/useOpenShock'
import { api } from '@renderer/lib/tauri-bridge'
import { computed, onMounted, ref } from 'vue'

const { hasToken, status, setToken, state } = useOpenShock()
const toast = useToast()

// The saved key stays in the app (the system's password store), so this field only ever holds a
// new one being pasted in.
const draft = ref('')
const visible = ref(false)
const replacing = ref(false)
const saving = ref(false)

const save = async (value: string): Promise<void> => {
  saving.value = true
  try {
    await setToken(value)
    draft.value = ''
    replacing.value = false
  } catch (error) {
    toast.add({ title: 'Could not save the API key', description: String(error), color: 'error' })
  } finally {
    saving.value = false
  }
}

// Committing re-validates the key against OpenShock, so it only happens on change/Enter/blur.
const commit = (): void => {
  if (draft.value.trim() && !saving.value) void save(draft.value)
}

const keyDescription = computed(() => {
  if (!hasToken.value || replacing.value) return 'Create one in your OpenShock account settings.'

  return state.value?.secretStore === 'file' ? 'Saved in a file, no password store found.' : "Saved in your system's password store."
})

const statusInfo = computed<StatusInfo>(() => {
  switch (status.value) {
    case 'checking':
      return { icon: 'i-lucide-circle-dashed', class: 'text-muted animate-pulse', label: 'Checking key…' }
    case 'valid':
      return { icon: 'i-lucide-circle-check', class: 'text-success', label: 'Connected' }
    case 'invalid':
      return { icon: 'i-lucide-circle-x', class: 'text-error', label: 'Invalid key' }
    case 'unreachable':
      return { icon: 'i-lucide-cloud-off', class: 'text-warning', label: "Can't reach OpenShock, trying again" }
    case 'disabled':
      return { icon: 'i-lucide-circle-dashed', class: 'text-muted', label: 'Disabled' }
    default:
      return { icon: 'i-lucide-circle-dashed', class: 'text-muted', label: 'Not configured' }
  }
})

const refreshing = ref(false)

const refresh = async (): Promise<void> => {
  refreshing.value = true
  try {
    await api.openShockRefresh()
  } catch (error) {
    toast.add({ title: 'Could not refresh the API key', description: String(error), color: 'error' })
  } finally {
    refreshing.value = false
  }
}

onMounted(() => {
  if (status.value === 'valid') void refresh()
})
</script>

<template>
  <SettingsColumns>
    <template #left>
      <FormSection title="API key">
        <template
          v-if="status === 'valid'"
          #actions
        >
          <UTooltip text="Read the key's permissions, limits and expiry again, and your shockers">
            <UButton
              class="min-h-10"
              label="Refresh"
              icon="i-lucide-refresh-cw"
              color="neutral"
              variant="ghost"
              :loading="refreshing"
              @click="refresh"
            />
          </UTooltip>
        </template>
        <UFormField
          label="API key"
          :ui="{ label: 'sr-only' }"
          :description="keyDescription"
        >
          <div
            v-if="hasToken && !replacing"
            class="flex gap-2"
          >
            <UButton
              label="Replace"
              icon="i-lucide-key-round"
              color="neutral"
              variant="outline"
              @click="replacing = true"
            />
            <UButton
              label="Remove"
              icon="i-lucide-trash-2"
              color="error"
              variant="soft"
              :loading="saving"
              @click="save('')"
            />
          </div>
          <UInput
            v-else
            v-model="draft"
            :type="visible ? 'text' : 'password'"
            placeholder="Paste your OpenShock API key"
            class="w-full"
            autocomplete="off"
            :disabled="saving"
            :ui="{ base: 'font-mono' }"
            @change="commit"
            @keyup.enter="commit"
            @blur="commit"
          >
            <template #trailing>
              <UButton
                :icon="visible ? 'i-lucide-eye-off' : 'i-lucide-eye'"
                color="neutral"
                variant="link"
                size="sm"
                :aria-label="visible ? 'Hide API key' : 'Show API key'"
                @click="visible = !visible"
              />
            </template>
          </UInput>
        </UFormField>
        <StatusLine :status="statusInfo" />
        <OpenShockKeyDetails
          v-if="state?.key && status === 'valid'"
          :api-key="state.key"
          :warning="state.keyWarning"
        />
      </FormSection>
      <OpenShockShockers
        v-if="state && status === 'valid'"
        :state="state"
      />
    </template>
    <template
      v-if="status === 'valid'"
      #right
    >
      <OpenShockLog :live="state?.live ?? false" />
      <OpenShockStats />
    </template>
  </SettingsColumns>
</template>
