<script setup lang="ts">
defineSlots<{ left(): unknown; right(): unknown }>()
</script>

<template>
  <div class="grid grid-cols-1 items-start gap-3.5 @5xl:grid-cols-2">
    <div class="grid min-w-0 grid-cols-1 gap-3.5">
      <slot name="left" />
    </div>
    <div class="grid min-w-0 grid-cols-1 gap-3.5">
      <slot name="right" />
    </div>
  </div>
</template>
