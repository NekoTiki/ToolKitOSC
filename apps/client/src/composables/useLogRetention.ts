import { purgeOldActivity } from '@renderer/composables/useActivity'
import { onBeforeUnmount, onMounted } from 'vue'

// This app can legitimately stay open for days at a time (see useTraySettings.ts's "keep running
// in the tray"), so a purge that only ran once at startup would miss every log that crosses the
// 7-day retention window mid-session. Six hours keeps that gap small without running the delete
// query needlessly often.
const PURGE_INTERVAL_MS = 6 * 60 * 60 * 1000

// Called once, unconditionally, from App.vue - deliberately not tied to sign-in/avatar state.
export function useLogRetention(): void {
  let intervalId: ReturnType<typeof setInterval> | undefined

  onMounted(() => {
    void purgeOldActivity()

    intervalId = setInterval(() => void purgeOldActivity(), PURGE_INTERVAL_MS)
  })

  onBeforeUnmount(() => {
    if (intervalId) clearInterval(intervalId)
  })
}
