// The app itself: opening links, the tray, and the SteamVR and VRCX auto-launch integrations -
// src-tauri/src/app.rs, steamvr/ and vrcx/.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { Update } from '@tauri-apps/plugin-updater'
import type { VrchatIdentity } from '@toolkitosc/shared-ui'

// Whether an optional integration (SteamVR, VRCX) can be offered here - mirrors `Availability` in
// src-tauri/src/app.rs. 'unsupported' means it can't work on this OS at all, 'not-installed'
// that it could but the app it hooks into wasn't found.
export type IntegrationAvailability = 'available' | 'not-installed' | 'unsupported'

export const appApi = {
  openUrl: (url: string): void => {
    void invoke('open_url', { url })
  },
  steamVrAvailable: (): Promise<IntegrationAvailability> => invoke('steamvr_available'),
  steamVrSetAutoLaunch: (enable: boolean): Promise<void> =>
    invoke('steamvr_set_auto_launch', { enable }),
  steamVrGetAutoLaunch: (): Promise<boolean> => invoke('steamvr_get_auto_launch'),
  vrcxAvailable: (): Promise<IntegrationAvailability> => invoke('vrcx_available'),
  vrcxSetAutoLaunch: (enable: boolean): Promise<void> => invoke('vrcx_set_auto_launch', { enable }),
  vrcxGetAutoLaunch: (): Promise<boolean> => invoke('vrcx_get_auto_launch'),
  vrcxGetReadData: (): Promise<boolean | null> => invoke('vrcx_get_read_data'),
  vrcxSetReadData: (allow: boolean): Promise<void> => invoke('vrcx_set_read_data', { allow }),
  vrchatIdentity: (): Promise<VrchatIdentity | null> => invoke('vrchat_identity'),
  onVrchatIdentity: (callback: (identity: VrchatIdentity) => void): void => {
    void listen<VrchatIdentity>('vrchat-identity', (event) => callback(event.payload))
  },
  setMinimizeToTray: (enabled: boolean): void => {
    void invoke('set_minimize_to_tray', { enabled })
  },
  // The update in one release's latest.json (Beta updates), as `new Update(...)` takes it.
  updaterCheckTag: (tag: string): Promise<ConstructorParameters<typeof Update>[0] | null> =>
    invoke('updater_check_tag', { tag }),
  saveWindowState: (): Promise<void> => invoke('save_window_state')
}
