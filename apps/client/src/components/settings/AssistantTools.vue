<script setup lang="ts">
import FormSection from '@renderer/components/ui/FormSection.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import type { McpLevels, McpPermission, McpSettings, McpTool } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { computed, ref } from 'vue'

const props = defineProps<{ settings: McpSettings }>()

const emit = defineEmits<{ save: [edit: (settings: McpSettings) => void] }>()

const toast = useToast()
const tools = ref<McpTool[]>([])

void api
  .mcpTools()
  .then((value) => (tools.value = value))
  .catch((error) => toast.add({ title: 'Could not list the tools', description: String(error), color: 'error' }))

const PERMISSIONS: { value: McpPermission; title: string; icon: string; description: string }[] = [
  { value: 'on', title: 'Always allow', icon: 'i-lucide-check', description: 'Runs right away, without asking you.' },
  { value: 'ask', title: 'Needs approval', icon: 'i-lucide-hand', description: 'Waits until you allow it, once or for 10 minutes. In auto mode it runs right away.' },
  { value: 'always-ask', title: 'Always ask', icon: 'i-lucide-bell-ring', description: 'Waits until you allow it, every time, even in auto mode.' },
  { value: 'off', title: 'Blocked', icon: 'i-lucide-ban', description: 'Assistants don\'t see it and can\'t use it.' }
]

const LEVELS: { key: keyof McpLevels; label: string; icon: string; description: string }[] = [
  { key: 'read', label: 'Read', icon: 'i-lucide-eye', description: 'Your avatar, controls, presets and Activity' },
  { key: 'play', label: 'Play', icon: 'i-lucide-gamepad-2', description: 'Controls, toys and the chatbox, like a viewer' },
  { key: 'edit', label: 'Edit', icon: 'i-lucide-pencil', description: 'Drafts of controls, profiles, automations and patterns' },
  { key: 'shock', label: 'Shock', icon: 'i-lucide-zap', description: 'OpenShock controls, with their usual limits' }
]

const groups = computed(() => LEVELS.map((level) => ({ ...level, tools: tools.value.filter((tool) => tool.level === level.key) })))

const permissionOf = (tool: McpTool, level: keyof McpLevels): McpPermission => {
  const group = props.settings.levels[level]

  return props.settings.tools[tool.name] ?? (tool.asksByDefault && group !== 'off' ? 'always-ask' : group)
}

const setLevel = (level: keyof McpLevels, permission: McpPermission): void => emit('save', (s) => (s.levels[level] = permission))
const setTool = (tool: string, permission: McpPermission): void => emit('save', (s) => (s.tools[tool] = permission))
const resetTool = (tool: string): void => emit('save', (s) => delete s.tools[tool])
</script>

<template>
  <FormSection
    title="What assistants may do"
    description="Set a whole group, or give a tool its own permission. Stop everything always works for them, and only you can resume."
  >
    <USwitch
      :model-value="settings.autoMode"
      label="Auto mode"
      description="Tools on Needs approval run without asking you."
      @update:model-value="emit('save', (s) => (s.autoMode = !!$event))"
    />

    <section
      v-for="group in groups"
      :key="group.key"
      class="overflow-hidden rounded-field bg-(--aurora-well)"
    >
      <div class="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-primary/30 bg-primary/12 p-3">
        <span class="grid size-10 shrink-0 place-items-center rounded-xl bg-primary/20 text-primary">
          <UIcon
            :name="group.icon"
            class="size-5"
          />
        </span>
        <div class="grid min-w-0 flex-1 basis-48">
          <h3 class="text-lg leading-tight font-bold text-highlighted">
            {{ group.label }}
          </h3>
          <small class="text-muted">{{ group.description }}</small>
        </div>
        <SegmentedControl
          :model-value="settings.levels[group.key]"
          :items="PERMISSIONS"
          :aria-label="`${group.label} permission`"
          accent
          @update:model-value="setLevel(group.key, $event)"
        />
      </div>
      <ul class="divide-y divide-default px-3">
        <li
          v-for="tool in group.tools"
          :key="tool.name"
          class="flex flex-wrap items-center gap-x-3 gap-y-2 py-2"
        >
          <div class="grid min-w-0 flex-1 basis-48">
            <span class="text-sm text-highlighted">{{ tool.title }}</span>
            <code class="truncate font-mono text-xs text-muted">{{ tool.name }}</code>
          </div>
          <div class="ml-auto flex items-center gap-1">
            <UButton
              v-if="settings.tools[tool.name]"
              icon="i-lucide-rotate-ccw"
              color="neutral"
              variant="ghost"
              title="Back to its default"
              :aria-label="`${tool.title}: back to its default permission`"
              @click="resetTool(tool.name)"
            />
            <SegmentedControl
              :model-value="permissionOf(tool, group.key)"
              :items="PERMISSIONS"
              :aria-label="`${tool.title} permission`"
              @update:model-value="setTool(tool.name, $event)"
            />
          </div>
        </li>
      </ul>
    </section>
  </FormSection>
</template>
