import type { ToyAsk } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { ref } from 'vue'

export const toyAsks = ref<ToyAsk[]>([])

let heard = false

api.onToyAsks((asks) => {
  heard = true
  toyAsks.value = asks
})
void api.toyAsks().then((asks) => {
  if (!heard) toyAsks.value = asks
})
