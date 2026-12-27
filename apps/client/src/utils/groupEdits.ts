import type { ControlGroup } from '@toolkitosc/shared-ui'

export const withoutControls = (groups: ControlGroup[], ids: string[]): ControlGroup[] =>
  groups.map((group) => ({ ...group, controls: group.controls.filter((control) => !ids.includes(control.id)) }))

export const withControlsMoved = (groups: ControlGroup[], ids: string[], groupId: string): ControlGroup[] => {
  const moved = groups.flatMap((group) => group.controls.filter((control) => ids.includes(control.id)))

  return withoutControls(groups, ids).map((group) => (group.id === groupId ? { ...group, controls: [...group.controls, ...moved] } : group))
}

export const withControlsRestored = (groups: ControlGroup[], before: ControlGroup[], ids: string[]): ControlGroup[] => {
  const current = new Map(groups.flatMap((group) => group.controls.map((control) => [control.id, control])))

  return withoutControls(groups, ids).map((group) => {
    const controls = [...group.controls]

    before.find((old) => old.id === group.id)?.controls.forEach((control, index) => {
      if (ids.includes(control.id)) controls.splice(index, 0, current.get(control.id) ?? control)
    })

    return { ...group, controls }
  })
}
