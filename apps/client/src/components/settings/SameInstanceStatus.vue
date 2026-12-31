<script setup lang="ts">
import { useAuth } from '@renderer/composables/useAuth'
import { hostVrchat } from '@renderer/composables/useSameInstance'
import { useVrchatIdentity } from '@renderer/composables/useVrchatIdentity'
import { hostStatus } from '@renderer/composables/useWebsocketHost'
import { computed } from 'vue'

const props = defineProps<{ on: boolean }>()

const { loggedIn } = useAuth()
const playing = useVrchatIdentity()

const problem = computed<{ title: string; description: string; verify?: boolean } | null>(() => {
  if (hostStatus.value !== 'OPEN') return props.on ? null : { title: 'Not connected', description: 'Connect to the server to turn this on.' }
  if (!loggedIn.value) return { title: 'Sign in first', description: 'Sign in with Discord to use this.', verify: true }
  if (hostVrchat.value === undefined) return { title: 'This server is too old', description: 'It can’t tell who is in your instance yet, so nobody can use your controls while this is on.' }
  if (!hostVrchat.value) return { title: 'Verify your VRChat account first', description: 'Nobody can use your controls with this on until your own account is verified.', verify: true }
  if (playing.value && playing.value.id !== hostVrchat.value.id) {
    return {
      title: `You're playing as ${playing.value.name}`,
      description: `Your verified account is ${hostVrchat.value.name}. Nobody can use your controls with this on until you play on that account or verify this one.`,
      verify: true
    }
  }

  return null
})
</script>

<template>
  <UAlert
    v-if="problem"
    :color="on ? 'warning' : 'neutral'"
    variant="subtle"
    icon="i-lucide-map-pin-off"
    :title="problem.title"
    :description="problem.description"
    :actions="problem.verify ? [{ label: 'Open account settings', to: '/settings/account', color: 'neutral', variant: 'subtle' }] : []"
  />
</template>
