<script setup lang="ts">
import SidePanel from '@renderer/components/controls/SidePanel.vue'
import IconSelectMenu from '@renderer/components/IconSelectMenu.vue'
import SegmentedControl from '@renderer/components/ui/SegmentedControl.vue'
import { useAvatarDetails } from '@renderer/composables/useAvatarDetails'
import { useOscMessages } from '@renderer/composables/useOscMessages'
import { usePickableParameters } from '@renderer/composables/usePickableParameters'
import { api } from '@renderer/lib/tauri-bridge'
import { firstToName, LAST_VALUE, upToLast, withOption } from '@renderer/utils/valueNames'
import type { EnumControl } from '@toolkitosc/shared-ui'
import { isUnnamed } from '@toolkitosc/shared-ui'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

type Mode = 'step' | 'pick'

const props = defineProps<{ name: string; address: string }>()
const options = defineModel<EnumControl['options']>({ required: true })
const emit = defineEmits<{ back: []; close: [] }>()

const { get } = useOscMessages()
const { send } = usePickableParameters()
const { avatarDetails } = useAvatarDetails()

const wearing = computed(() => {
  const value = get<number | null>(props.address, null)

  return value === null ? null : Math.trunc(Number(value))
})

const mode = ref<Mode>('step')
const at = ref(firstToName(options.value) ?? wearing.value ?? 0)
const before = ref<{ avatarId?: string; value: number | null } | null>(null)
const stepping = computed(() => mode.value === 'step' && !!before.value)

const input = ref<{ inputRef?: HTMLInputElement | null } | null>(null)

const go = async (value: number): Promise<void> => {
  at.value = value
  if (mode.value === 'pick') return

  before.value ??= { avatarId: avatarDetails.value?.id, value: wearing.value }
  send(props.address, value)
  await nextTick()
  input.value?.inputRef?.focus()
}

const restore = (): void => {
  const was = before.value

  before.value = null
  if (was && was.value !== null && was.avatarId === avatarDetails.value?.id) send(props.address, was.value)
}

const setMode = (value: Mode): void => {
  if (value === mode.value) return

  restore()
  mode.value = value
  at.value = (value === 'pick' ? wearing.value : firstToName(options.value)) ?? at.value
}

onMounted(() => {
  void api
    .overlayStatus()
    .then(({ inVr }) => inVr && !before.value && setMode('pick'))
    .catch(() => {})
})
onBeforeUnmount(restore)

watch(wearing, (value) => {
  if (mode.value !== 'pick' || value === null) return

  at.value = value
  options.value = withOption(options.value, value)
})

const current = computed(() => options.value.find((option) => option.value === at.value))
const currentName = computed({
  get: () => current.value?.name ?? '',
  set: (name: string) => (options.value = withOption(options.value, at.value, { name }))
})
const currentIcon = computed({
  get: () => current.value?.icon ?? '',
  set: (icon: string) => (options.value = withOption(options.value, at.value, { icon }))
})
const named = computed(() => !!currentName.value.trim())

const sorted = computed(() => [...options.value].sort((a, b) => a.value - b.value))
const unnamed = computed(() => options.value.filter(isUnnamed).length)

const next = (): void => {
  if (stepping.value && at.value < LAST_VALUE) void go(at.value + 1)
}

const finish = (): void => {
  options.value = upToLast(options.value, at.value)
  emit('back')
}
</script>

<template>
  <SidePanel
    :title="`Name ${name || 'the values'}`"
    back
    close-label="Done"
    @back="emit('back')"
    @close="emit('close')"
  >
    <template #top>
      <SegmentedControl
        :model-value="mode"
        aria-label="How to go through the values"
        :items="[
          { value: 'step', label: 'Step through' },
          { value: 'pick', label: 'Pick in VRChat' }
        ]"
        class="w-full *:flex-1"
        @update:model-value="setMode($event as Mode)"
      />
    </template>

    <div
      v-if="mode === 'step' && !stepping"
      class="grid gap-3"
    >
      <p class="text-[13px] text-muted">
        The app puts on one value at a time. Look at your avatar, type what it is and press Enter. What you wear now comes back at the end.
      </p>
      <UAlert
        color="warning"
        variant="subtle"
        icon="i-lucide-eye"
        title="Everyone around you sees it"
        description="Some values may show more than you want. Do this somewhere private."
      />
      <UButton
        block
        size="lg"
        class="min-h-12"
        @click="go(at)"
      >
        Start at {{ at }}
      </UButton>
    </div>

    <template v-else>
      <p
        v-if="mode === 'pick'"
        class="text-[13px] text-muted"
      >
        Change it in your avatar's menu in VRChat. Each value you wear shows up here to name.
      </p>
      <div class="grid gap-2.5 rounded-field well p-3">
        <div class="flex items-baseline justify-between gap-2">
          <b class="font-mono text-2xl text-secondary">{{ at }}</b>
          <span
            class="text-[13px] text-muted"
            role="status"
          >{{ wearing === at ? 'Wearing it now' : `Wearing ${wearing ?? 'an unknown value'}` }}</span>
        </div>
        <UInput
          ref="input"
          v-model="currentName"
          size="lg"
          class="w-full"
          placeholder="What is it?"
          :aria-label="`Name for value ${at}`"
          @keydown.enter="next"
        />
        <IconSelectMenu
          v-model="currentIcon"
          class="w-full"
          @keyup.backspace="currentIcon = ''"
        />
      </div>
      <template v-if="stepping">
        <div class="grid grid-cols-2 gap-2">
          <UButton
            icon="i-lucide-chevron-left"
            color="neutral"
            variant="outline"
            block
            class="min-h-11"
            :disabled="at <= 0"
            @click="go(at - 1)"
          >
            Back
          </UButton>
          <UButton
            trailing-icon="i-lucide-chevron-right"
            :ui="{ trailingIcon: 'ms-0' }"
            block
            class="min-h-11"
            :disabled="at >= LAST_VALUE"
            @click="next"
          >
            {{ named ? 'Next' : 'Skip' }}
          </UButton>
        </div>
        <UButton
          icon="i-lucide-flag"
          color="neutral"
          variant="outline"
          block
          class="min-h-11"
          @click="finish"
        >
          {{ named ? "That's the last one" : 'There are no more' }}
        </UButton>
      </template>
    </template>

    <div
      v-if="sorted.length"
      class="grid gap-1"
    >
      <button
        v-for="option in sorted"
        :key="option.value"
        type="button"
        class="flex min-h-11 cursor-pointer items-center gap-3 rounded-field border px-3 text-left"
        :class="option.value === at ? 'border-primary/40 bg-primary/12' : 'border-transparent hover:bg-elevated'"
        :aria-current="option.value === at || undefined"
        @click="go(option.value)"
      >
        <span class="min-w-6 text-center font-mono text-sm text-secondary">{{ option.value }}</span>
        <span
          class="min-w-0 flex-1 truncate text-sm"
          :class="isUnnamed(option) ? 'text-muted' : 'text-highlighted'"
        >{{ isUnnamed(option) ? 'No name yet' : option.name }}</span>
        <UIcon
          v-if="!isUnnamed(option)"
          :name="option.icon || 'i-lucide-check'"
          class="size-4.5 shrink-0 text-primary"
        />
      </button>
    </div>

    <template #footer>
      <p
        class="text-[13px]"
        :class="unnamed ? 'text-warning' : 'text-muted'"
        role="status"
      >
        {{ unnamed ? `${unnamed} without a name. Viewers don't see ${unnamed === 1 ? 'it' : 'them'}.` : 'Every value has a name.' }}
      </p>
    </template>
  </SidePanel>
</template>
