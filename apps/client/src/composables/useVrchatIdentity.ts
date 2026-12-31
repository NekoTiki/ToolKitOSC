import { api } from '@renderer/lib/tauri-bridge'
import type { VrchatIdentity } from '@toolkitosc/shared-ui'
import type { Ref } from 'vue'
import { ref } from 'vue'

const identity = ref<VrchatIdentity | null>(null)

api.onVrchatIdentity((value) => (identity.value = value))
void api.vrchatIdentity().then((value) => (identity.value ??= value))

export function useVrchatIdentity(): Ref<VrchatIdentity | null> {
  return identity
}
