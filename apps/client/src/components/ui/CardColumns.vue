<script setup lang="ts">
import { useElementSize } from '@vueuse/core'
import { computed, useSlots, useTemplateRef } from 'vue'

const props = defineProps<{ one: string[]; two: string[][]; three: string[][] }>()

defineSlots<Record<string, () => unknown>>()

const TWO_FROM = 768
const THREE_FROM = 1280

const slots = useSlots()
const { width } = useElementSize(useTemplateRef('root'))

const layout = computed(() => (width.value >= THREE_FROM ? props.three : width.value >= TWO_FROM ? props.two : [props.one]))
const columns = (): string[][] => layout.value.map((cards) => cards.filter((card) => slots[card])).filter((cards) => cards.length)
</script>

<template>
  <div
    ref="root"
    class="flex items-start gap-3.5"
  >
    <div
      v-for="(cards, at) in columns()"
      :key="at"
      class="flex min-w-0 flex-1 basis-0 flex-col gap-3.5"
    >
      <slot
        v-for="card in cards"
        :key="card"
        :name="card"
      />
    </div>
  </div>
</template>
