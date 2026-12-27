import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type VoiceCommandsLanguage = 'english' | 'french'
export type VoiceCommandsCategory = 'clothing' | 'intimate' | 'accessory' | 'body' | 'other'

export type VoiceCommandsInstance = 'public' | 'group-public' | 'group-plus' | 'group' | 'friends-plus' | 'friends' | 'invite-plus' | 'invite'

export type VoiceCommandsSoundPack = 'beeps' | 'marbles' | 'stardust' | 'aurora' | 'wood' | 'thumb-piano' | 'felt' | 'glass'
export type VoiceCommandsSound = 'listening' | 'done' | 'not-done' | 'question'

export interface VoiceCommandsUndress {
  allow: boolean
  places: VoiceCommandsInstance[]
  ask: boolean
}

export interface VoiceCommandsDevices {
  toys: boolean
  toyLimit: number
  shocks: boolean
  ask: boolean
  shockPower: number
  shockMs: number
}

export interface VoiceCommandsSettings {
  language: VoiceCommandsLanguage
  mic: string | null
  wake: boolean
  wakeWord: string
  talk: boolean
  hotkey: string
  undress: VoiceCommandsUndress
  devices: VoiceCommandsDevices
  messages: boolean
  sounds: boolean
  soundPack: VoiceCommandsSoundPack
  listeningParameter: boolean
}

export interface VoiceCommandsHeard {
  outcome: 'done' | 'refused' | 'asking' | 'not-understood'
  heard: string
  text: string
  detail: string
  at: number
}

export interface VoiceCommandsState {
  phase: 'off' | 'downloading' | 'loading' | 'ready' | 'failed'
  progress: number
  error: string | null
  unknownWakeWords: string[]
  listening: boolean
  mic: string
  silent: boolean
  heard: string
  last: VoiceCommandsHeard | null
  recent: VoiceCommandsHeard[]
  instance: VoiceCommandsInstance | null
}

export interface VoiceCommandsControl {
  groupId: string
  controlId: string
  name: string
  kind: 'toggle' | 'options' | 'slider' | 'preset' | 'toy' | 'pattern' | 'shocker'
  options: string[]
  phrases: string[]
  category: VoiceCommandsCategory
  clue: 'name' | 'parameter' | 'icon' | 'group' | 'nothing'
  reversed: boolean
  ask: 'name' | 'shared' | 'clothing' | 'reversed' | null
  shared: string | null
  unknown: string[]
  choice: VoiceCommandsChoice | null
}

export interface VoiceCommandsChoice {
  names: string[]
  category: VoiceCommandsCategory | null
  reversed: boolean | null
  ignored: boolean
  everywhere: boolean
}

export const voiceCommandsApi = {
  voiceCommandsSettings: (): Promise<VoiceCommandsSettings> => invoke('voice_commands_settings'),
  voiceCommandsSave: (settings: VoiceCommandsSettings): Promise<void> => invoke('voice_commands_save', { settings }),
  voiceCommandsState: (): Promise<VoiceCommandsState> => invoke('voice_commands_state'),
  voiceCommandsControls: (): Promise<VoiceCommandsControl[]> => invoke('voice_commands_controls'),
  voiceCommandsCorrect: (groupId: string, controlId: string, choice: VoiceCommandsChoice): Promise<void> =>
    invoke('voice_commands_correct', { groupId, controlId, choice }),
  voiceCommandsMicrophones: (): Promise<string[]> => invoke('voice_commands_microphones'),
  voiceCommandsTrySound: (pack: VoiceCommandsSoundPack, sound: VoiceCommandsSound): Promise<void> => invoke('voice_commands_try_sound', { pack, sound }),
  voiceCommandsTalk: (on: boolean): Promise<void> => invoke('voice_commands_talk', { on }),
  onVoiceCommandsSettings: (callback: (settings: VoiceCommandsSettings) => void): void => {
    void listen<VoiceCommandsSettings>('voice-commands-settings', (event) => callback(event.payload))
  },
  onVoiceCommandsState: (callback: (state: VoiceCommandsState) => void): void => {
    void listen<VoiceCommandsState>('voice-commands-state', (event) => callback(event.payload))
  },
  onVoiceCommandsControls: (callback: (controls: VoiceCommandsControl[]) => void): void => {
    void listen<VoiceCommandsControl[]>('voice-commands-controls', (event) => callback(event.payload))
  },
  onVoiceCommandsLevel: (callback: (level: number) => void): (() => void) => {
    const stop = listen<number>('voice-commands-level', (event) => callback(event.payload))

    return () => void stop.then((unlisten) => unlisten())
  }
}
