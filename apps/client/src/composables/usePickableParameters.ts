import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { api } from '@renderer/lib/tauri-bridge'
import { noteChange } from '@renderer/utils/changedParameters'
import type { PickableParameter } from '@renderer/utils/pickableParameters'
import { pickableParameters } from '@renderer/utils/pickableParameters'
import type { OSCArg } from '@toolkitosc/shared-ui'
import type { ComputedRef, Ref } from 'vue'
import { computed, ref, watch } from 'vue'

const TRIED_FOR_MS = 2000
const LAST_INT = 15

const { avatarDetails } = useAvatarDetails()
const saved = ref<{ avatarId: string; names: string[] }>({ avatarId: '', names: [] })

const refresh = async (): Promise<void> => {
  const avatarId = avatarDetails.value?.id
  if (!avatarId) return

  const names = await api.savedParameters(avatarId).catch(() => [])
  if (avatarDetails.value?.id === avatarId) saved.value = { avatarId, names }
}

const parameters = computed(() => pickableParameters(avatarDetails.value?.parameters ?? [], saved.value.avatarId === avatarDetails.value?.id ? saved.value.names : []))
const byAddress = computed(() => new Map(parameters.value.map((param) => [param.address, param])))

const changed = ref<string[]>([])
const changes = new Map<string, number>()
const tried = new Map<string, number>()
let listening = false

const clearChanged = (): void => {
  changed.value = []
  changes.clear()
}

const listen = (on: boolean): void => {
  listening = on
  if (on) clearChanged()
}

watch(
  () => avatarDetails.value?.id,
  () => {
    clearChanged()
    void refresh()
  },
  { immediate: true }
)

api.onOscMessage(({ address }) => {
  if (!listening || Date.now() - (tried.get(address) ?? 0) < TRIED_FOR_MS) return

  const param = byAddress.value.get(address)
  if (param) changed.value = noteChange(changed.value, changes, param)
})

const { get, update } = useOscMessages()

const send = (address: string, value: OSCArg): void => {
  tried.set(address, Date.now())
  update({ address, args: [value] })
}

const tryNext = ({ address, kind }: PickableParameter): void => {
  if (kind === 'Bool') return send(address, !get<boolean>(address, false))

  const value = Number(get<number>(address, 0))

  if (kind === 'Int') send(address, value >= LAST_INT ? 0 : value + 1)
  else send(address, value >= 0.99 ? 0 : Math.min(1, value + 0.25))
}

export function usePickableParameters(): {
  parameters: ComputedRef<PickableParameter[]>
  byAddress: ComputedRef<Map<string, PickableParameter>>
  changed: Ref<string[]>
  clearChanged: () => void
  listen: (on: boolean) => void
  refresh: () => Promise<void>
  send: (address: string, value: OSCArg) => void
  tryNext: (param: PickableParameter) => void
} {
  return { parameters, byAddress, changed, clearChanged, listen, refresh, send, tryNext }
}
