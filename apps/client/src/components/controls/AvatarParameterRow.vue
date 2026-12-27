<script setup lang="ts">
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import type { ParameterControlType } from '@renderer/utils/parameterControls'
import { PARAMETER_CONTROL_TYPES } from '@renderer/utils/parameterControls'
import type { PickableParameter } from '@renderer/utils/pickableParameters'
import { computed } from 'vue'

const props = defineProps<{ param: PickableParameter; usedIn?: string; open?: boolean }>()
const picked = defineModel<boolean>('picked', { required: true })
const name = defineModel<string>('name', { required: true })
const type = defineModel<ParameterControlType>('type', { required: true })

const { get } = useOscMessages()
const { tryNext } = usePickableParameters()

const ICONS = { Bool: 'i-lucide-toggle-right', Int: 'i-lucide-list', Float: 'i-lucide-sliders-horizontal' }

const value = computed(() => {
  const current = get<boolean | number | null>(props.param.address, null)

  if (current === null) return '?'
  if (props.param.kind === 'Bool') return current ? 'On' : 'Off'

  return props.param.kind === 'Float' ? `${Math.round(Number(current) * 100)}%` : String(current)
})
</script>

<template>
  <div
    class="rounded-field border px-2.5 py-1.5"
    :class="picked ? 'border-primary/40 bg-primary/12' : 'border-transparent'"
  >
    <div class="flex items-center gap-3">
      <button
        type="button"
        class="flex min-h-11 min-w-0 flex-1 cursor-pointer items-center gap-3 text-left disabled:cursor-default disabled:opacity-55"
        :disabled="!!usedIn"
        :aria-pressed="picked"
        :title="param.name"
        @click="picked = !picked"
      >
        <span
          class="grid size-6 shrink-0 place-items-center rounded-lg border-2"
          :class="picked ? 'border-primary bg-primary text-inverted' : 'border-(--ui-border-accented) text-transparent'"
        >
          <UIcon
            name="i-lucide-check"
            class="size-4"
          />
        </span>
        <span class="grid min-w-0 flex-1">
          <b class="truncate text-[14.5px] font-medium text-highlighted">{{ name || param.label }}</b>
          <span class="truncate font-mono text-[11.5px] text-muted">{{ param.name }}</span>
        </span>
      </button>
      <span
        v-if="usedIn"
        class="max-w-28 truncate text-[13px] text-muted"
      >In {{ usedIn }}</span>
      <UButton
        v-else
        :icon="ICONS[param.kind]"
        color="neutral"
        variant="outline"
        class="min-h-11 min-w-20 justify-center"
        :aria-label="`Try ${param.label}, now ${value}`"
        title="Press to try it on your avatar"
        @click="tryNext(param)"
      >
        {{ value }}
      </UButton>
    </div>
    <div
      v-if="open && picked"
      class="grid gap-2 py-1"
    >
      <UInput
        v-model="name"
        :aria-label="`Name for ${param.name}`"
        :placeholder="param.label"
        class="w-full"
      />
      <SegmentedControl
        v-if="PARAMETER_CONTROL_TYPES[param.kind].length > 1"
        v-model="type"
        aria-label="Shown as"
        :items="PARAMETER_CONTROL_TYPES[param.kind]"
        class="w-fit"
      />
    </div>
  </div>
</template>
