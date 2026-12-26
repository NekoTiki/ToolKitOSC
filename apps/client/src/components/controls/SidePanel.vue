<script setup lang="ts">
defineProps<{ title: string; back?: boolean; closeLabel?: string }>()
const emit = defineEmits<{ close: []; back: [] }>()
defineSlots<{ default(): unknown; top?(): unknown; footer?(): unknown }>()
</script>

<template>
  <section
    :aria-label="title"
    class="flex min-h-0 flex-1 flex-col"
  >
    <header class="flex shrink-0 items-center gap-2 px-4.5 pt-3.5 pb-2.5">
      <UButton
        v-if="back"
        icon="i-lucide-chevron-left"
        color="neutral"
        variant="ghost"
        class="size-11 justify-center"
        aria-label="Back to the list"
        @click="emit('back')"
      />
      <h2 class="min-w-0 flex-1 truncate text-[17px] font-semibold text-highlighted">
        {{ title }}
      </h2>
      <UButton
        color="neutral"
        variant="ghost"
        class="min-h-11"
        @click="emit('close')"
      >
        {{ closeLabel ?? 'Close' }}
      </UButton>
    </header>
    <div
      v-if="$slots.top"
      class="grid shrink-0 gap-2 px-4.5 pb-2.5"
    >
      <slot name="top" />
    </div>
    <div class="grid min-h-0 flex-1 auto-rows-max grid-cols-[minmax(0,1fr)] content-start gap-4 overflow-y-auto px-4.5 pt-1 pb-4.5">
      <slot />
    </div>
    <footer
      v-if="$slots.footer"
      class="grid shrink-0 gap-2.5 border-t border-default px-4.5 py-3.5"
    >
      <slot name="footer" />
    </footer>
  </section>
</template>
