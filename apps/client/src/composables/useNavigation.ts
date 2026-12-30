import { useAddons } from '@renderer/composables/useAddons'
import { useAiAccess } from '@renderer/composables/useAiAccess'
import { useAiSession } from '@renderer/composables/useAiSession'
import { uniqueClientCount } from '@renderer/composables/useWebsocketHost'
import { isOnPage, type NavPage, type NavSection } from '@renderer/utils/navigation'
import { useLocalStorage } from '@vueuse/core'
import { computed, type ComputedRef, type Ref } from 'vue'
import { useRoute } from 'vue-router'

const lastPages = useLocalStorage<Record<string, string>>('navLastPages', {})

export function useNavigation(): {
  sections: ComputedRef<NavSection[]>
  current: ComputedRef<NavSection | undefined>
  lastPages: Ref<Record<string, string>>
} {
  const route = useRoute()
  const { access: aiAccess } = useAiAccess()
  const { generating: aiGenerating, unseen: aiUnseen } = useAiSession()
  const { isOn } = useAddons()

  const addonPage = (addon: string, page: NavPage): NavPage[] => (isOn(addon) ? [{ ...page, addon: true }] : [])

  const section = (key: string, label: string, icon: string, pages: NavPage[]): NavSection[] => {
    const [only] = pages
    if (!only) return []

    return [pages.length > 1 ? { key, label, icon, pages } : { key, label: only.aloneLabel ?? only.label, icon: only.icon, pages }]
  }

  const sections = computed<NavSection[]>(() => [
    ...section('controls', 'Controls', 'i-lucide-layout-grid', [
      { key: 'controls', label: 'Controls', icon: 'i-lucide-layout-grid', to: '/controls' },
      { key: 'presets', label: 'Presets', icon: 'i-lucide-layers', to: '/presets' },
      { key: 'profiles', label: 'Profiles', icon: 'i-lucide-lock', to: '/profiles' },
      ...(aiAccess.value.hasAccess
        ? [{ key: 'ai', label: 'AI suggestions', icon: 'i-lucide-sparkles', to: '/ai', busy: aiGenerating.value, alert: aiUnseen.value }]
        : [])
    ]),
    ...section('avatars', 'Avatars', 'i-lucide-shirt', addonPage('wardrobe', { key: 'avatars', label: 'Avatars', icon: 'i-lucide-shirt', to: '/avatars' })),
    ...section('automations', 'Automations', 'i-lucide-workflow', [{ key: 'automations', label: 'Automations', icon: 'i-lucide-workflow', to: '/automations' }]),
    ...section('haptics', 'Haptics', 'i-lucide-hand-heart', [
      ...addonPage('haptics', { key: 'haptics', label: 'Touch', aloneLabel: 'Haptics', icon: 'i-lucide-hand-heart', to: '/haptics' }),
      ...addonPage('intiface', { key: 'patterns', label: 'Patterns', icon: 'i-lucide-audio-waveform', to: '/patterns' })
    ]),
    ...section('leash', 'Leash', 'i-tkosc-collar', addonPage('leash', { key: 'leash', label: 'Leash', icon: 'i-tkosc-collar', to: '/leash' })),
    ...section('voice', 'Voice', 'i-lucide-audio-lines', [
      ...addonPage('voicecommands', { key: 'voicecommands', label: 'Commands', aloneLabel: 'Voice commands', icon: 'i-lucide-mic', to: '/voice-commands' }),
      ...addonPage('voicefx', { key: 'voicefx', label: 'Effects', aloneLabel: 'Voice effects', icon: 'i-lucide-audio-lines', to: '/voicefx' })
    ]),
    ...section('viewers', 'Viewers', 'i-lucide-users', [
      { key: 'viewers', label: 'Viewers', icon: 'i-lucide-users', to: '/viewers', badge: uniqueClientCount.value },
      { key: 'activity', label: 'Activity', icon: 'i-lucide-history', to: '/activity' }
    ]),
    ...section('remotes', 'Remotes', 'i-lucide-gamepad-2', addonPage('remotes', { key: 'remotes', label: 'Remotes', icon: 'i-lucide-gamepad-2', to: '/remotes' })),
    ...section('parameters', 'Parameters', 'i-lucide-list-tree', [{ key: 'parameters', label: 'Parameters', icon: 'i-lucide-list-tree', to: '/parameters' }])
  ])

  const current = computed(() => sections.value.find((item) => item.pages.some((page) => isOnPage(page, route.path))))

  return { sections, current, lastPages }
}
