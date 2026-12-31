import type { LockedControlGroup } from '@renderer/lib/tauri-bridge'

export interface ProfileRule {
  id: string
  name: string
  summary: string
  link: string
}

export const profileRulesFor = (controlId: string, profiles: LockedControlGroup[], groups: { id: string; name: string }[]): ProfileRule[] =>
  profiles.flatMap((profile) => {
    const everyone = profile.lockedControls[controlId] ? 'Locked' : profile.limits?.[controlId] ? 'Limited' : ''
    const changed = groups.filter((group) => profile.groupOverrides?.[group.id]?.[controlId])

    if (!everyone && !changed.length) return []

    const summary = [everyone, changed.length ? `Different for ${changed.map((group) => group.name).join(', ')}` : ''].filter(Boolean).join(' · ')
    const query = new URLSearchParams({ control: controlId, ...(everyone ? {} : { group: changed[0]!.id }) })

    return [{ id: profile.id, name: profile.name, summary, link: `/profiles/${profile.id}?${query}` }]
  })
