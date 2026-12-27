<script setup lang="ts">
import ReadableValue from '@renderer/components/ReadableValue.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { logRetentionDays } from '@renderer/composables/useCommandsDb'
import { useLiveQuery } from '@renderer/composables/useLiveQuery'
import { useToolRecap } from '@renderer/composables/useToolRecap'
import type { AssistantCall } from '@renderer/db/assistantCalls.db'
import { db } from '@renderer/db/assistantCalls.db'
import { parseAnswer } from '@renderer/utils/readable'
import { timeAgo } from '@renderer/utils/time'
import { useNow } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

const props = defineProps<{ name: string }>()

const PAGE = 50

const OUTCOMES: { value: AssistantCall['outcome']; label: string; icon: string; class: string }[] = [
  { value: 'done', label: 'Done', icon: 'i-lucide-check', class: 'bg-success/15 text-success' },
  { value: 'failed', label: 'Failed', icon: 'i-lucide-x', class: 'bg-error/15 text-error' },
  { value: 'refused', label: 'Refused', icon: 'i-lucide-ban', class: 'bg-warning/15 text-warning' }
]

const outcomeOf = (call: AssistantCall): (typeof OUTCOMES)[number] => OUTCOMES.find(({ value }) => value === call.outcome)!

const { names } = useToolRecap()
const now = useNow({ interval: 30_000 })
const limit = ref(PAGE)

watch(
  () => props.name,
  () => (limit.value = PAGE)
)

const calls = useLiveQuery(
  () => ({ name: props.name, limit: limit.value }),
  ({ name, limit }) => db.calls.where('[client+createdAt]').between([name, 0], [name, Infinity]).reverse().limit(limit).toArray(),
  [] as AssistantCall[]
)

const counts = useLiveQuery(
  () => props.name,
  (name) => Promise.all(OUTCOMES.map(({ value }) => db.calls.where('[client+outcome]').equals([name, value]).count())),
  OUTCOMES.map(() => 0)
)

const total = computed(() => counts.value.reduce((a, b) => a + b, 0))
</script>

<template>
  <div class="grid grid-cols-1 gap-3.5">
    <dl class="grid grid-cols-2 gap-3.5 @2xl:grid-cols-4">
      <div class="grid gap-0.5 rounded-panel glass px-4.5 py-3.5">
        <dt class="text-[13px] text-muted">
          Calls
        </dt>
        <dd class="text-2xl font-semibold text-highlighted tabular-nums">
          {{ total.toLocaleString() }}
        </dd>
      </div>
      <div
        v-for="(outcome, index) in OUTCOMES"
        :key="outcome.value"
        class="grid gap-0.5 rounded-panel glass px-4.5 py-3.5"
      >
        <dt class="text-[13px] text-muted">
          {{ outcome.label }}
        </dt>
        <dd class="text-2xl font-semibold text-highlighted tabular-nums">
          {{ (counts[index] ?? 0).toLocaleString() }}
        </dd>
      </div>
    </dl>

    <FormSection
      title="Past calls"
      :description="`Kept for ${logRetentionDays} ${logRetentionDays === 1 ? 'day' : 'days'}, like the activity log. Change it in Settings > Data & logs.`"
    >
      <div
        v-if="calls.length"
        class="grid grid-cols-1 divide-y divide-(--ui-border)"
      >
        <UCollapsible
          v-for="call in calls"
          :key="call.id"
        >
          <button
            type="button"
            class="group flex min-h-14 w-full cursor-pointer items-center gap-3 py-2 text-left"
          >
            <span
              class="grid size-9 shrink-0 place-items-center rounded-full"
              :class="outcomeOf(call).class"
            >
              <UIcon
                :name="outcomeOf(call).icon"
                class="size-4.5"
              />
              <span class="sr-only">{{ outcomeOf(call).label }}</span>
            </span>
            <span class="grid min-w-0 flex-1">
              <b class="truncate font-medium text-highlighted">{{ call.recap }}</b>
              <small
                class="truncate text-xs"
                :class="call.outcome === 'done' ? 'text-muted' : 'text-default'"
              >{{ call.outcome === 'done' ? call.tool : `${outcomeOf(call).label}: ${call.answer}` }}</small>
            </span>
            <span class="shrink-0 font-mono text-xs text-muted">{{ timeAgo(call.createdAt, now) }}</span>
            <UIcon
              name="i-lucide-chevron-down"
              class="size-5 shrink-0 text-muted transition-transform group-data-[state=open]:rotate-180"
            />
          </button>
          <template #content>
            <dl class="grid grid-cols-1 gap-3 pb-3.5 text-[13px]">
              <div class="flex flex-wrap gap-x-6 gap-y-1">
                <div class="flex gap-2">
                  <dt class="text-muted">
                    Tool
                  </dt>
                  <dd class="font-mono">
                    {{ call.tool }}
                  </dd>
                </div>
                <div class="flex gap-2">
                  <dt class="text-muted">
                    When
                  </dt>
                  <dd>{{ new Date(call.createdAt).toLocaleString() }}</dd>
                </div>
              </div>
              <div
                v-if="call.arguments && Object.keys(call.arguments).length"
                class="grid grid-cols-1 gap-1"
              >
                <dt class="text-muted">
                  What it sent
                </dt>
                <dd>
                  <div class="max-h-80 overflow-auto rounded-field bg-(--aurora-well) p-3">
                    <ReadableValue
                      :value="call.arguments"
                      :names="names"
                    />
                  </div>
                </dd>
              </div>
              <div
                v-if="call.answer && call.answer !== 'null'"
                class="grid grid-cols-1 gap-1"
              >
                <dt class="text-muted">
                  What it got back
                </dt>
                <dd>
                  <div class="max-h-80 overflow-auto rounded-field bg-(--aurora-well) p-3">
                    <ReadableValue
                      :value="parseAnswer(call.answer).value"
                      :names="names"
                    />
                  </div>
                  <p
                    v-if="parseAnswer(call.answer).cut"
                    class="mt-1 text-xs text-muted"
                  >
                    The answer was longer. Only its start is kept.
                  </p>
                </dd>
              </div>
            </dl>
          </template>
        </UCollapsible>
      </div>
      <p
        v-else
        class="text-sm text-muted"
      >
        No calls recorded.
      </p>
      <UButton
        v-if="calls.length < total"
        color="neutral"
        variant="subtle"
        class="w-fit"
        @click="limit += PAGE"
      >
        Show more
      </UButton>
    </FormSection>
  </div>
</template>
