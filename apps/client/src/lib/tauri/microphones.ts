import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export interface MicrophonesSettings {
  microphones: Record<string, string>
  places: Record<string, Record<string, boolean>>
}

export interface MicrophonesState {
  connected: boolean
  error: string | null
  vr: boolean | null
  source: string | null
  microphones: { id: string; name: string; muted: boolean }[]
}

export const microphonesApi = {
  microphonesSettings: (): Promise<MicrophonesSettings> => invoke('microphones_settings'),
  microphonesSave: (settings: MicrophonesSettings): Promise<void> => invoke('microphones_save', { settings }),
  microphonesState: (): Promise<MicrophonesState> => invoke('microphones_state'),
  onMicrophonesSettings: (callback: (settings: MicrophonesSettings) => void): void => {
    void listen<MicrophonesSettings>('microphones-settings', (event) => callback(event.payload))
  },
  onMicrophonesState: (callback: (state: MicrophonesState) => void): void => {
    void listen<MicrophonesState>('microphones-state', (event) => callback(event.payload))
  }
}
