<script setup lang="ts">
defineSlots<{ left(): unknown; right?(): unknown }>()
</script>

<template>
  <div
    class="grid grid-cols-1 items-start gap-3.5"
    :class="{ '@5xl:grid-cols-2': $slots.right }"
  >
    <div class="grid min-w-0 grid-cols-1 gap-3.5">
      <slot name="left" />
    </div>
    <div
      v-if="$slots.right"
      class="grid min-w-0 grid-cols-1 gap-3.5"
    >
      <slot name="right" />
    </div>
  </div>
</template>
