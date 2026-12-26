import { useAddons } from '@renderer/composables/useAddons'
import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import type { WardrobeAvatar, WardrobeLibrary } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import type { ComputedRef, Ref } from 'vue'
import { computed, ref } from 'vue'

const avatars = ref<WardrobeAvatar[] | null>(null)
const library = ref<WardrobeLibrary>({ folders: [], placed: {}, wears: {} })
const failed = ref<string | null>(null)
const changing = ref<string | null>(null)
const pictures = new Map<string, Promise<string | null>>()

const { isOn } = useAddons()

const load = async (): Promise<void> => {
  try {
    const [list, saved] = await Promise.all([api.wardrobeAvatars(), api.wardrobeLibrary()])
    avatars.value = list
    library.value = saved
    failed.value = null
  } catch (error) {
    failed.value = String(error)
  }
}

api.onWardrobeLibrary((value) => (library.value = value))

const { avatarDetails } = useAvatarDetails((details) => {
  if (isOn('wardrobe') && avatars.value && !avatars.value.some((avatar) => avatar.id === details.id)) void load()
})

const picture = (id: string): Promise<string | null> => {
  let loading = pictures.get(id)

  if (!loading) {
    loading = api.wardrobePicture(id).catch(() => {
      pictures.delete(id)

      return null
    })
    pictures.set(id, loading)
  }

  return loading
}

const wear = async (id: string): Promise<void> => {
  if (changing.value) return
  changing.value = id
  try {
    await api.wardrobeWear(id)
  } finally {
    changing.value = null
  }
}

export function useWardrobe(): {
  avatars: Ref<WardrobeAvatar[] | null>
  library: Ref<WardrobeLibrary>
  failed: Ref<string | null>
  changing: Ref<string | null>
  wornId: ComputedRef<string | undefined>
  load: () => Promise<void>
  picture: (id: string) => Promise<string | null>
  wear: (id: string) => Promise<void>
} {
  return { avatars, library, failed, changing, wornId: computed(() => avatarDetails.value?.id), load, picture, wear }
}
