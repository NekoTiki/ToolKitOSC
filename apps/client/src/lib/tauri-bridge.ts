// The webview's way into Rust: every Tauri command and event, split by Rust module under
// lib/tauri/ (one file each, next to its types). This file keeps them together as one `api`
// object, with the same method names the old Electron preload's `window.api` had, so the
// composables built on top of it barely had to change when the app moved to Tauri.
import { activityApi } from './tauri/activity'
import { addonsApi } from './tauri/addons'
import { appApi } from './tauri/app'
import { automationsApi } from './tauri/automations'
import { bhapticsApi } from './tauri/bhaptics'
import { boardsApi } from './tauri/boards'
import { controlsApi } from './tauri/controls'
import { hapticsApi } from './tauri/haptics'
import { leashApi } from './tauri/leash'
import { mcpApi } from './tauri/mcp'
import { microphonesApi } from './tauri/microphones'
import { openshockApi } from './tauri/openshock'
import { oscApi } from './tauri/osc'
import { overlayApi } from './tauri/overlay'
import { owoApi } from './tauri/owo'
import { remotesApi } from './tauri/remotes'
import { serverApi } from './tauri/server'
import { setupApi } from './tauri/setup'
import { syncApi } from './tauri/sync'
import { toysApi } from './tauri/toys'
import { voiceCommandsApi } from './tauri/voicecommands'
import { voicefxApi } from './tauri/voicefx'
import { wardrobeApi } from './tauri/wardrobe'

export type * from './tauri/activity'
export type * from './tauri/addons'
export type * from './tauri/app'
export type * from './tauri/automations'
export type * from './tauri/bhaptics'
export type * from './tauri/boards'
export type * from './tauri/controls'
export type * from './tauri/haptics'
export type * from './tauri/leash'
export type * from './tauri/mcp'
export type * from './tauri/microphones'
export type * from './tauri/openshock'
export type * from './tauri/osc'
export type * from './tauri/overlay'
export type * from './tauri/owo'
export type * from './tauri/remotes'
export type * from './tauri/server'
export type * from './tauri/setup'
export type * from './tauri/sync'
export type * from './tauri/toys'
export { THIS_PC } from './tauri/toys'
export type * from './tauri/voicecommands'
export type * from './tauri/voicefx'
export type * from './tauri/wardrobe'

export const api = {
  ...appApi,
  ...activityApi,
  ...addonsApi,
  ...oscApi,
  ...controlsApi,
  ...setupApi,
  ...boardsApi,
  ...automationsApi,
  ...serverApi,
  ...openshockApi,
  ...syncApi,
  ...toysApi,
  ...hapticsApi,
  ...leashApi,
  ...bhapticsApi,
  ...owoApi,
  ...overlayApi,
  ...mcpApi,
  ...voicefxApi,
  ...voiceCommandsApi,
  ...microphonesApi,
  ...remotesApi,
  ...wardrobeApi
}

export type TauriApiType = typeof api
