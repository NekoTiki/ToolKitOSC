<script setup lang="ts">
import ReadableValue from '@renderer/components/ReadableValue.vue'
import { useControls } from '@renderer/composables/useControls'
import type { Approval, ApprovalAnswer } from '@renderer/composables/useMcpBridge'
import type { Summary } from '@renderer/composables/useToolRecap'
import { useToolRecap } from '@renderer/composables/useToolRecap'
import { computed } from 'vue'

const props = defineProps<{ approval: Approval }>()

const emit = defineEmits<{ answer: [answer: ApprovalAnswer] }>()

const { getControl } = useControls()
const { names, show, sectionsOf, summaryOf } = useToolRecap()

const args = computed(() => props.approval.arguments ?? {})

const sections = computed(() => sectionsOf(props.approval.tool, args.value))
const summary = computed((): Summary => summaryOf(props.approval.tool, args.value) ?? { before: 'It wants to use', name: props.approval.tool })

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
      v-if="Object.keys(args).length"
      :items="[{ label: 'Show details', slot: 'details' }]"
      :ui="{ trigger: 'min-h-9 py-1 text-sm text-muted' }"
    >
      <template #details-body>
        <div class="max-h-60 overflow-auto rounded-field bg-(--aurora-well) p-3 text-[13px] text-default">
          <ReadableValue
            :value="args"
            :names="names"
          />
        </div>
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
        v-if="!approval.alwaysAsk"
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
