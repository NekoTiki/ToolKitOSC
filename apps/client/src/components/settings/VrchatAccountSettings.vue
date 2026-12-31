<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useVrchatIdentity } from '@renderer/composables/useVrchatIdentity'
import { serverWsUrl } from '@renderer/composables/useWebsocketSettings'
import { api } from '@renderer/lib/tauri-bridge'
import type { VrchatAccountRequest, VrchatAccountState } from '@toolkitosc/shared-ui'
import { VrchatAccountCard } from '@toolkitosc/shared-ui'
import { ref } from 'vue'

const detected = useVrchatIdentity()
const supported = ref(true)

const request: VrchatAccountRequest = async (method, path, body) => {
  const response = await api.serverRequest(serverWsUrl.value, method, path, body)

  if (method === 'GET' && response.status === 404) supported.value = false
  if (response.status >= 400) throw new Error((response.body as { statusMessage?: string } | null)?.statusMessage ?? `The server answered ${response.status}`)

  return response.body as VrchatAccountState
}
</script>

<template>
  <FormSection
    v-if="supported"
    title="VRChat account"
  >
    <VrchatAccountCard
      :request="request"
      :open-url="api.openUrl"
      :detected="detected"
    />
  </FormSection>
</template>
