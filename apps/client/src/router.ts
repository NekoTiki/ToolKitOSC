import { createRouter, createWebHashHistory } from 'vue-router'

declare module 'vue-router' {
  interface RouteMeta {
    // The add-on this page belongs to. While it's off, App.vue shows AddonOff instead.
    addon?: string
    // Routes with the same `instance` share one page instance, so its sidebar (search, scroll)
    // stays put while you move between them. Without it, every path gets a fresh instance.
    instance?: string
  }
}

// Hash history, not HTML5 history: the packaged app is served from Tauri's custom asset protocol,
// which has no SPA fallback - a reload on `/controls` would look for a real file there. Hash URLs
// always load index.html.
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/controls' },
    {
      path: '/controls/:groupId?',
      name: 'controls',
      component: () => import('@renderer/pages/ControlsPage.vue'),
      meta: { instance: 'controls' }
    },
    { path: '/presets', name: 'presets', component: () => import('@renderer/pages/PresetsPage.vue') },
    { path: '/presets/new', name: 'preset-new', component: () => import('@renderer/pages/PresetsPage.vue') },
    { path: '/presets/:presetId', name: 'preset', component: () => import('@renderer/pages/PresetsPage.vue') },
    { path: '/patterns', name: 'patterns', component: () => import('@renderer/pages/PatternsPage.vue'), meta: { addon: 'intiface' } },
    {
      path: '/patterns/new',
      name: 'pattern-new',
      component: () => import('@renderer/pages/PatternsPage.vue'),
      meta: { addon: 'intiface' }
    },
    {
      path: '/patterns/:patternId',
      name: 'pattern',
      component: () => import('@renderer/pages/PatternsPage.vue'),
      meta: { addon: 'intiface' }
    },
    { path: '/haptics', name: 'haptics', component: () => import('@renderer/pages/HapticsPage.vue'), meta: { addon: 'haptics', instance: 'haptics' } },
    {
      path: '/haptics/priority',
      name: 'haptics-priority',
      component: () => import('@renderer/pages/HapticsPage.vue'),
      meta: { addon: 'haptics', instance: 'haptics' }
    },
    {
      path: '/haptics/:actuator',
      name: 'haptics-toy',
      component: () => import('@renderer/pages/HapticsPage.vue'),
      meta: { addon: 'haptics', instance: 'haptics' }
    },
    {
      path: '/haptics/:actuator/sources/:index',
      name: 'haptics-source',
      component: () => import('@renderer/pages/HapticsPage.vue'),
      meta: { addon: 'haptics', instance: 'haptics' }
    },
    {
      path: '/avatars/:folder?',
      name: 'avatars',
      component: () => import('@renderer/pages/AvatarsPage.vue'),
      meta: { addon: 'wardrobe', instance: 'avatars' }
    },
    { path: '/voicefx', name: 'voicefx', component: () => import('@renderer/pages/VoiceFxPage.vue'), meta: { addon: 'voicefx' } },
    { path: '/voice-commands', name: 'voicecommands', component: () => import('@renderer/pages/VoiceCommandsPage.vue'), meta: { addon: 'voicecommands' } },
    {
      path: '/voice-commands/:groupId/:controlId',
      name: 'voicecommands-control',
      component: () => import('@renderer/pages/VoiceCommandPage.vue'),
      meta: { addon: 'voicecommands' }
    },
    { path: '/leash', name: 'leash', component: () => import('@renderer/pages/LeashPage.vue'), meta: { addon: 'leash' } },
    {
      path: '/leash/setup',
      name: 'leash-setup',
      component: () => import('@renderer/pages/LeashSetupPage.vue'),
      meta: { addon: 'leash' }
    },
    {
      path: '/remotes/radial',
      name: 'remote-radial',
      component: () => import('@renderer/pages/RadialPage.vue'),
      meta: { addon: 'remotes', instance: 'remote-radial' }
    },
    { path: '/remotes/setup', name: 'remote-setup', component: () => import('@renderer/pages/RemoteSetupPage.vue'), meta: { addon: 'remotes' } },
    { path: '/remotes/add', name: 'remote-add', component: () => import('@renderer/pages/RemotesPage.vue'), meta: { addon: 'remotes', instance: 'remotes' } },
    {
      path: '/remotes/:id?/:group?',
      name: 'remotes',
      component: () => import('@renderer/pages/RemotesPage.vue'),
      meta: { addon: 'remotes', instance: 'remotes' }
    },
    { path: '/automations', name: 'automations', component: () => import('@renderer/pages/AutomationsPage.vue') },
    { path: '/automations/new', name: 'automation-new', component: () => import('@renderer/pages/AutomationEditorPage.vue') },
    {
      path: '/automations/:automationId',
      name: 'automation',
      component: () => import('@renderer/pages/AutomationEditorPage.vue')
    },
    { path: '/parameters', name: 'parameters', component: () => import('@renderer/pages/ParametersPage.vue') },
    { path: '/parameters/log', name: 'parameter-log', component: () => import('@renderer/pages/ParameterLogPage.vue') },
    { path: '/profiles', name: 'profiles', component: () => import('@renderer/pages/ProfilesPage.vue') },
    { path: '/profiles/new', name: 'profile-new', component: () => import('@renderer/pages/ProfilesPage.vue') },
    { path: '/profiles/:profileId', name: 'profile', component: () => import('@renderer/pages/ProfilesPage.vue') },
    { path: '/viewers/groups', name: 'viewer-groups', component: () => import('@renderer/pages/ViewerGroupsPage.vue') },
    {
      path: '/viewers/assistant/:assistant',
      name: 'viewer-assistant',
      component: () => import('@renderer/pages/ViewersPage.vue'),
      meta: { instance: 'viewers' }
    },
    {
      path: '/viewers/:clientId?',
      name: 'viewers',
      component: () => import('@renderer/pages/ViewersPage.vue'),
      meta: { instance: 'viewers' }
    },
    { path: '/activity', name: 'activity', component: () => import('@renderer/pages/ActivityPage.vue') },
    { path: '/ai', name: 'ai', component: () => import('@renderer/pages/AiPage.vue') },
    // `:sub` is a section's sub-page (About › Credits). The board route below still wins for
    // `/settings/esp32/<id>`: a static segment ranks above a param.
    {
      path: '/settings/:section?/:sub?',
      name: 'settings',
      component: () => import('@renderer/pages/SettingsPage.vue'),
      meta: { instance: 'settings' }
    },
    {
      path: '/settings/esp32/:boardId',
      name: 'board',
      component: () => import('@renderer/pages/BoardEditorPage.vue'),
      meta: { addon: 'boards' }
    },
    { path: '/:pathMatch(.*)*', redirect: '/controls' }
  ]
})
