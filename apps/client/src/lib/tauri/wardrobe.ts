import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export interface WardrobeAvatar {
  id: string
  name: string
  mine: boolean | null
  picture: boolean
  description: string | null
  controls: number
}

export interface WardrobeFolder {
  id: string
  name: string
  parent: string | null
}

export interface WardrobeWears {
  count: number
  timeMs: number
  lastAt: number
}

export interface WardrobeLibrary {
  folders: WardrobeFolder[]
  placed: Record<string, string[]>
  wears: Record<string, WardrobeWears>
}

export const wardrobeApi = {
  wardrobeAvatars: (): Promise<WardrobeAvatar[]> => invoke('wardrobe_avatars'),
  wardrobeLibrary: (): Promise<WardrobeLibrary> => invoke('wardrobe_library'),
  wardrobeWear: (avatarId: string): Promise<void> => invoke('wardrobe_wear', { avatarId }),
  wardrobePicture: (avatarId: string): Promise<string | null> => invoke('wardrobe_picture', { avatarId }),
  wardrobeAddFolder: (name: string, parent: string | null): Promise<string> => invoke('wardrobe_add_folder', { name, parent }),
  wardrobeRenameFolder: (id: string, name: string): Promise<void> => invoke('wardrobe_rename_folder', { id, name }),
  wardrobeMoveFolder: (id: string, parent: string | null, before: string | null): Promise<void> => invoke('wardrobe_move_folder', { id, parent, before }),
  wardrobeDeleteFolder: (id: string): Promise<void> => invoke('wardrobe_delete_folder', { id }),
  wardrobePlace: (avatarIds: string[], folder: string | null, outOf: string[]): Promise<void> => invoke('wardrobe_place', { avatarIds, folder, outOf }),
  onWardrobeLibrary: (callback: (library: WardrobeLibrary) => void): void => {
    void listen<WardrobeLibrary>('wardrobe-library', (event) => callback(event.payload))
  }
}
