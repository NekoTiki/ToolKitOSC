<script setup lang="ts" generic="T extends string">
// A row of large, mutually exclusive buttons (tile size, Use/Edit...). All choices stay visible,
// which suits a VR pointer better than a dropdown.
defineProps<{
  items: { value: T; label?: string; icon?: string; title?: string; description?: string; disabled?: boolean; dot?: string }[]
  // Highlight the chosen button in the primary color instead of a neutral lift.
  accent?: boolean
  ariaLabel?: string
}>()

const model = defineModel<T>({ required: true })
</script>

<template>
  <div
    class="flex max-w-full shrink-0 flex-wrap gap-1 rounded-[calc(var(--ui-radius)*4)] glass p-1"
    role="group"
    :aria-label="ariaLabel"
  >
    <UTooltip
      v-for="item in items"
      :key="item.value"
      :disabled="!item.description"
      :delay-duration="300"
      :ui="{ content: 'h-auto max-w-64 px-3 py-2' }"
    >
      <button
        type="button"
        class="flex h-10 min-w-11 cursor-pointer items-center justify-center gap-1.5 rounded-2xl px-3.5 text-sm font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-60"
        :class="
          model === item.value
            ? accent
              ? 'bg-primary text-inverted'
              : 'bg-primary/20 text-highlighted ring-1 ring-primary/70 ring-inset'
            : 'text-muted hover:bg-black/5 hover:text-default dark:hover:bg-white/10'
        "
        :aria-pressed="model === item.value"
        :disabled="item.disabled"
        :title="item.description ? undefined : (item.title ?? item.label)"
        :aria-label="item.label ? undefined : item.title"
        @click="model = item.value"
      >
        <UIcon
          v-if="item.icon"
          :name="item.icon"
          class="size-4"
        />
        <span v-if="item.label">{{ item.label }}</span>
        <span
          v-if="item.dot"
          role="img"
          class="size-2 rounded-full bg-success"
          :aria-label="item.dot"
        />
      </button>
      <template #content>
        <div class="grid gap-0.5 text-[13px]">
          <b class="font-semibold text-highlighted">{{ item.title ?? item.label }}</b>
          <span class="text-muted">{{ item.description }}</span>
        </div>
      </template>
    </UTooltip>
  </div>
</template>
