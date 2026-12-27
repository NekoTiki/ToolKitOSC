<script setup lang="ts">
import { isFlat, isRecord, labelOf, textOf, titleKeyOf } from '@renderer/utils/readable'
import { computed } from 'vue'

const props = defineProps<{ value: unknown; names: Map<string, string> }>()

const isEmpty = computed(() => typeof props.value === 'object' && props.value !== null && !Object.keys(props.value).length)
const isPlainList = computed(() => Array.isArray(props.value) && props.value.every((item) => typeof item !== 'object' || item === null))

const titleOf = (item: unknown, index: number): string => {
  const key = titleKeyOf(item)

  return key ? textOf((item as Record<string, unknown>)[key], props.names) : `Item ${index + 1}`
}

const restOf = (item: unknown): unknown => {
  const title = titleKeyOf(item)

  return title ? Object.fromEntries(Object.entries(item as object).filter(([key]) => key !== title)) : item
}

const inline = (item: unknown): string =>
  Object.entries(restOf(item) as object)
    .map(([key, value]) => `${labelOf(key, props.names)}: ${textOf(value, props.names)}`)
    .join(' · ')
</script>

<template>
  <span
    v-if="isEmpty"
    class="text-muted"
  >Nothing</span>
  <span
    v-else-if="isPlainList"
    class="wrap-anywhere"
  >{{ (value as unknown[]).map((item) => textOf(item, names)).join(', ') }}</span>
  <ul
    v-else-if="Array.isArray(value)"
    class="grid grid-cols-1 gap-2"
  >
    <li
      v-for="(item, index) in value"
      :key="index"
      class="grid grid-cols-1 gap-0.5 border-l-2 border-primary/30 pl-3"
    >
      <template v-if="isRecord(item)">
        <b
          v-if="value.length > 1 || titleKeyOf(item)"
          class="font-medium wrap-anywhere text-highlighted"
        >{{ titleOf(item, index) }}</b>
        <span
          v-if="isFlat(item)"
          class="text-xs wrap-anywhere text-muted"
        >{{ inline(item) }}</span>
        <ReadableValue
          v-else
          :value="restOf(item)"
          :names="names"
        />
      </template>
      <ReadableValue
        v-else
        :value="item"
        :names="names"
      />
    </li>
  </ul>
  <dl
    v-else-if="isRecord(value)"
    class="grid grid-cols-1 gap-1.5"
  >
    <div
      v-for="(item, key) in value"
      :key="key"
      :class="isFlat(item) && !isRecord(item) ? 'flex gap-2' : 'grid grid-cols-1 gap-1'"
    >
      <dt class="shrink-0 text-muted">
        {{ labelOf(String(key), names) }}
      </dt>
      <dd
        class="min-w-0 text-default"
        :class="{ 'pl-3': isRecord(item) }"
      >
        <ReadableValue
          :value="item"
          :names="names"
        />
      </dd>
    </div>
  </dl>
  <span
    v-else
    class="wrap-anywhere whitespace-pre-wrap"
  >{{ textOf(value, names) }}</span>
</template>
