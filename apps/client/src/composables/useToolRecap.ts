import { useAutomations } from '@renderer/composables/useAutomations'
import { useControls } from '@renderer/composables/useControls'
import { useLockedControls } from '@renderer/composables/useLockedControls'
import { useSavedPatterns } from '@renderer/composables/useSavedPatterns'
import { useViewerGroups } from '@renderer/composables/useViewerGroups'
import type { ComputedRef } from 'vue'
import { computed } from 'vue'

type Args = Record<string, unknown>

export interface Summary {
  before: string
  name: string
  after?: string
}

export function useToolRecap(): {
  names: ComputedRef<Map<string, string>>
  show: (value: unknown) => string
  sectionsOf: (tool: string, args: Args) => { name: string; items: string[] }[]
  summaryOf: (tool: string, args: Args) => Summary | null
} {
  const { controls, getControl } = useControls()
  const { automations } = useAutomations()
  const { getLockedControlGroup, lockedControlGroups } = useLockedControls()
  const { getSavedPattern, savedPatterns } = useSavedPatterns()
  const { viewerGroups } = useViewerGroups()

  const names = computed(
    () =>
      new Map(
        [
          ...controls.value,
          ...controls.value.flatMap((group) => group.controls),
          ...lockedControlGroups.value,
          ...automations.value,
          ...savedPatterns.value,
          ...viewerGroups.value
        ].map(({ id, name }) => [id, name] as const)
      )
  )

  const show = (value: unknown): string => {
    if (value === true) return 'On'
    if (value === false) return 'Off'
    if (value === undefined || value === null) return 'nothing'

    return typeof value === 'string' || typeof value === 'number' ? String(value) : JSON.stringify(value)
  }

  const controlName = (args: Args): string => getControl(String(args.groupId), String(args.controlId))?.name ?? String(args.controlId)
  const automationName = (id: unknown): string => automations.value.find((automation) => automation.id === id)?.name ?? String(id)
  const profileName = (id: unknown): string => getLockedControlGroup(String(id))?.name ?? String(id)
  const patternName = (id: unknown): string => getSavedPattern(String(id))?.name ?? String(id)

  const draftName = ({ kind, id, groupId }: Args): string => {
    if (kind === 'control') return getControl(String(groupId), String(id))?.name ?? String(id)
    if (kind === 'profile') return profileName(id)
    if (kind === 'automation') return automationName(id)
    if (kind === 'pattern') return patternName(id)

    return String(id)
  }

  const findControlName = (id: string): string => controls.value.flatMap((group) => group.controls).find((control) => control.id === id)?.name ?? id

  const sectionsOf = (tool: string, args: Args): { name: string; items: string[] }[] => {
    if ((tool === 'show_groups' || tool === 'keep_drafts') && Array.isArray(args.groupIds)) {
      const draftsOnly = tool === 'keep_drafts' && !args.show

      return args.groupIds.map((id) => {
        const group = controls.value.find((entry) => entry.id === id)

        return { name: group?.name ?? String(id), items: group?.controls.filter((control) => !draftsOnly || control.createdBy).map((control) => control.name) ?? [] }
      })
    }
    if (tool === 'move_to_shown_groups' && Array.isArray(args.groups)) {
      return (args.groups as { groupId?: unknown; controlIds?: unknown[] }[]).map((group) => ({
        name: controls.value.find((entry) => entry.id === group?.groupId)?.name ?? String(group?.groupId),
        items: (group?.controlIds ?? []).map((id) => findControlName(String(id)))
      }))
    }
    if ((tool !== 'create_controls' && tool !== 'move_drafts') || !Array.isArray(args.groups)) return []

    return (args.groups as { name?: unknown; controls?: { name?: unknown }[]; controlIds?: unknown[] }[]).map((group) => ({
      name: String(group?.name ?? 'Unnamed'),
      items: tool === 'move_drafts' ? (group?.controlIds ?? []).map((id) => findControlName(String(id))) : (group?.controls ?? []).map((control) => String(control?.name ?? 'Unnamed'))
    }))
  }

  const groupedCount = (tool: string, args: Args, what: string): string => {
    const sections = sectionsOf(tool, args)
    const count = sections.reduce((total, section) => total + section.items.length, 0)
    const groups = sections.length

    return `${count} ${what}${count === 1 ? '' : 's'} in ${groups} ${groups === 1 ? 'group' : 'groups'}`
  }

  const summaryOf = (tool: string, a: Args): Summary | null => {
    switch (tool) {
      case 'run_control':
        return { before: 'Use', name: controlName(a), after: a.value === undefined || a.value === null ? undefined : `, set to ${show(a.value)}` }
      case 'fire_shocker':
        return { before: 'Fire the shocker', name: controlName(a) }
      case 'send_chatbox':
        return { before: 'Post to your chatbox:', name: `“${String(a.text)}”` }
      case 'set_parameter':
        return { before: 'Set the parameter', name: String(a.name), after: ` to ${show(a.value)}` }
      case 'switch_profile':
        return { before: 'Switch to the profile', name: profileName(a.id) }
      case 'save_automation':
        return { before: 'Save the automation', name: String(a.name), after: ' as a draft, turned off' }
      case 'test_automation':
        return { before: 'Test the draft automation', name: automationName(a.id) }
      case 'save_pattern':
        return { before: 'Save the toy pattern', name: String(a.name), after: ' as a draft' }
      case 'save_profile':
        return { before: 'Save the profile', name: String(a.name), after: ' as a draft' }
      case 'create_controls':
        return { before: 'Add', name: groupedCount(tool, a, 'draft control') }
      case 'move_drafts':
        return { before: 'Sort', name: groupedCount(tool, a, 'draft control') }
      case 'move_to_shown_groups':
        return { before: 'Move to groups viewers can use:', name: groupedCount(tool, a, 'control') }
      case 'show_groups':
        return { before: 'Let viewers see and use', name: groupedCount(tool, a, 'control') }
      case 'keep_drafts':
        return a.show ? { before: 'Keep its drafts, and let viewers see and use', name: groupedCount(tool, a, 'control') } : { before: 'Keep', name: groupedCount(tool, a, 'draft control') }
      case 'update_control':
        return { before: 'Change', name: controlName(a) }
      case 'delete_draft':
        return { before: `Delete your draft ${String(a.kind)}`, name: draftName(a) }
      default:
        return null
    }
  }

  return { names, show, sectionsOf, summaryOf }
}
