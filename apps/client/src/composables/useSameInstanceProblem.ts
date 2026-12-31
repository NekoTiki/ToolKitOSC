import { useAuth } from '@renderer/composables/useAuth'
import { useLockedControls } from '@renderer/composables/useLockedControls'
import { notify } from '@renderer/composables/useNotifications'
import { hostVrchat, useSameInstance } from '@renderer/composables/useSameInstance'
import { useVrchatIdentity } from '@renderer/composables/useVrchatIdentity'
import { hostStatus } from '@renderer/composables/useWebsocketHost'
import { watchDebounced } from '@vueuse/core'
import type { ComputedRef } from 'vue'
import { computed } from 'vue'

export interface SameInstanceProblem {
  title: string
  description: string
  account?: boolean
}

const { loggedIn } = useAuth()
const { sameInstance } = useSameInstance()
const { lockedControlGroups, currentLockedControlsGroup } = useLockedControls()
const playing = useVrchatIdentity()

const active = computed(() => sameInstance.value || !!lockedControlGroups.value.find((profile) => profile.id === currentLockedControlsGroup.value)?.sameInstance)

const problem = computed<SameInstanceProblem | null>(() => {
  if (!loggedIn.value) return { title: 'Sign in first', description: 'Sign in with Discord and verify your VRChat account to use this.', account: true }
  if (hostStatus.value !== 'OPEN') return { title: 'Not connected', description: 'This needs a connection to the server.' }
  if (hostVrchat.value === undefined) return { title: 'This server is too old', description: 'It can’t tell who is in your instance, so nobody can use your controls with this on.' }
  if (!hostVrchat.value) return { title: 'Verify your VRChat account first', description: 'Until your own account is verified, nobody can use your controls with this on.', account: true }
  if (playing.value && playing.value.id !== hostVrchat.value.id) {
    return {
      title: `You're playing as ${playing.value.name}`,
      description: `Your verified account is ${hostVrchat.value.name}. Nobody can use your controls with this on until you play on that account or verify this one.`,
      account: true
    }
  }

  return null
})

export const announceSameInstanceProblem = (): void => {
  watchDebounced(
    () => (active.value && hostStatus.value === 'OPEN' ? problem.value : null),
    (value, before) => {
      if (!value || value.title === before?.title) return

      notify({
        key: 'same-instance-problem',
        title: 'Nobody can use your controls right now',
        description: `“Only people in my VRChat instance” is on. ${value.description}`,
        icon: 'i-lucide-map-pin-off',
        color: 'warning',
        to: value.account ? '/settings/account' : '/settings/sharing'
      })
    },
    { debounce: 3000, immediate: true }
  )
}

export function useSameInstanceProblem(): { problem: ComputedRef<SameInstanceProblem | null> } {
  return { problem }
}
