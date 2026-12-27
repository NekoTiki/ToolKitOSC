<script setup lang="ts">
import { useAutomations } from '@renderer/composables/useAutomations'
import { useControls } from '@renderer/composables/useControls'
import { useLockedControls } from '@renderer/composables/useLockedControls'
import type { Approval, ApprovalAnswer } from '@renderer/composables/useMcpBridge'
import { useSavedPatterns } from '@renderer/composables/useSavedPatterns'
import { computed } from 'vue'

const ALWAYS_ASK = ['show_groups', 'keep_drafts']

const props = defineProps<{ approval: Approval }>()

const emit = defineEmits<{ answer: [answer: ApprovalAnswer] }>()

const { controls, getControl } = useControls()
const { automations } = useAutomations()
const { getLockedControlGroup } = useLockedControls()
const { getSavedPattern } = useSavedPatterns()

const args = computed(() => props.approval.arguments ?? {})

const details = computed(() => (props.approval.arguments ? JSON.stringify(props.approval.arguments, null, 2) : null))

const show = (value: unknown): string => {
  if (value === true) return 'On'
  if (value === false) return 'Off'
  if (value === undefined || value === null) return 'nothing'

  return typeof value === 'string' || typeof value === 'number' ? String(value) : JSON.stringify(value)
}

const controlName = (): string => getControl(String(args.value.groupId), String(args.value.controlId))?.name ?? String(args.value.controlId)
const automationName = (id: unknown): string => automations.value.find((automation) => automation.id === id)?.name ?? String(id)
const profileName = (id: unknown): string => getLockedControlGroup(String(id))?.name ?? String(id)
const patternName = (id: unknown): string => getSavedPattern(String(id))?.name ?? String(id)

const draftName = (): string => {
  const { kind, id, groupId } = args.value
  if (kind === 'control') return getControl(String(groupId), String(id))?.name ?? String(id)
  if (kind === 'profile') return profileName(id)
  if (kind === 'automation') return automationName(id)
  if (kind === 'pattern') return patternName(id)

  return String(id)
}

const findControlName = (id: string): string => controls.value.flatMap((group) => group.controls).find((control) => control.id === id)?.name ?? id

const sections = computed((): { name: string; items: string[] }[] => {
  const { tool } = props.approval
  if ((tool === 'show_groups' || tool === 'keep_drafts') && Array.isArray(args.value.groupIds)) {
    const draftsOnly = tool === 'keep_drafts' && !args.value.show

    return args.value.groupIds.map((id) => {
      const group = controls.value.find((entry) => entry.id === id)

      return { name: group?.name ?? String(id), items: group?.controls.filter((control) => !draftsOnly || control.createdBy).map((control) => control.name) ?? [] }
    })
  }
  if ((tool !== 'create_controls' && tool !== 'move_drafts') || !Array.isArray(args.value.groups)) return []

  return (args.value.groups as { name?: unknown; controls?: { name?: unknown }[]; controlIds?: unknown[] }[]).map((group) => ({
    name: String(group?.name ?? 'Unnamed'),
    items: tool === 'move_drafts' ? (group?.controlIds ?? []).map((id) => findControlName(String(id))) : (group?.controls ?? []).map((control) => String(control?.name ?? 'Unnamed'))
  }))
})

const groupedCount = (what: string): string => {
  const count = sections.value.reduce((total, section) => total + section.items.length, 0)
  const groups = sections.value.length

  return `${count} ${what}${count === 1 ? '' : 's'} in ${groups} ${groups === 1 ? 'group' : 'groups'}`
}

const summary = computed((): { before: string; name: string; after?: string } => {
  const a = args.value
  switch (props.approval.tool) {
    case 'run_control':
      return { before: 'Use', name: controlName(), after: a.value === undefined || a.value === null ? undefined : `, set to ${show(a.value)}` }
    case 'fire_shocker':
      return { before: 'Fire the shocker', name: controlName() }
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
      return { before: 'Add', name: groupedCount('draft control') }
    case 'move_drafts':
      return { before: 'Sort', name: groupedCount('draft control') }
    case 'show_groups':
      return { before: 'Let viewers see and use', name: groupedCount('control') }
    case 'keep_drafts':
      return a.show ? { before: 'Keep its drafts, and let viewers see and use', name: groupedCount('control') } : { before: 'Keep', name: groupedCount('draft control') }
    case 'update_control':
      return { before: 'Change', name: controlName() }
    case 'delete_draft':
      return { before: `Delete your draft ${String(a.kind)}`, name: draftName() }
    default:
      return { before: 'It wants to use', name: props.approval.tool }
  }
})

const lines = computed((): string[] => {
  const a = args.value
  if (props.approval.tool === 'update_control' && a.changes && typeof a.changes === 'object') {
    const control = getControl(String(a.groupId), String(a.controlId)) as Record<string, unknown> | undefined
    return Object.entries(a.changes).map(([key, value]) => `${key}: ${show(control?.[key])} → ${show(value)}`)
  }

  return []
})
</script>

<template>
  <div
    class="grid gap-3 rounded-field border p-3"
    :class="approval.tool === 'fire_shocker' ? 'border-error/40 bg-error/8' : 'border-primary/30 bg-primary/8'"
  >
    <div class="flex items-center gap-3">
      <span class="grid size-10 shrink-0 place-items-center rounded-full bg-primary/15 text-primary">
        <UIcon
          name="i-lucide-bot"
          class="size-5"
        />
      </span>
      <div class="grid min-w-0 flex-1">
        <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ approval.client }} asks</b>
        <span class="text-xs text-muted">No answer within a minute counts as Deny.</span>
      </div>
    </div>
    <p class="text-sm wrap-anywhere text-muted">
      {{ summary.before }} <strong class="font-semibold text-highlighted">{{ summary.name }}</strong>{{ summary.after ?? '' }}
    </p>
    <ul
      v-if="lines.length"
      class="max-h-60 list-disc overflow-auto ps-5 text-sm text-default"
    >
      <li
        v-for="line in lines"
        :key="line"
      >
        {{ line }}
      </li>
    </ul>
    <dl
      v-if="sections.length"
      class="grid max-h-60 gap-2 overflow-auto text-sm"
    >
      <div
        v-for="(section, index) in sections"
        :key="index"
      >
        <dt class="font-semibold text-highlighted">
          {{ section.name }} ({{ section.items.length }})
        </dt>
        <dd class="wrap-anywhere text-muted">
          {{ section.items.join(', ') }}
        </dd>
      </div>
    </dl>
    <UAccordion
      v-if="details"
      :items="[{ label: 'Show details', slot: 'json' }]"
      :ui="{ trigger: 'min-h-9 py-1 text-sm text-muted' }"
    >
      <template #json-body>
        <pre class="max-h-60 overflow-auto rounded-field bg-(--aurora-well) p-3 font-mono text-xs whitespace-pre-wrap text-default">{{ details }}</pre>
      </template>
    </UAccordion>
    <div class="flex gap-2">
      <UButton
        icon="i-lucide-check"
        :color="approval.tool === 'fire_shocker' ? 'error' : 'primary'"
        class="flex-1 justify-center"
        @click="emit('answer', 'allow')"
      >
        Allow
      </UButton>
      <UButton
        v-if="!ALWAYS_ASK.includes(approval.tool)"
        color="neutral"
        variant="subtle"
        title="Allow this tool for 10 minutes"
        @click="emit('answer', 'allow-10-min')"
      >
        For 10 minutes
      </UButton>
      <UButton
        color="neutral"
        variant="subtle"
        @click="emit('answer', 'deny')"
      >
        Deny
      </UButton>
    </div>
  </div>
</template>
