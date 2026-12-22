<script setup lang="ts">
import { scopeOf } from '@renderer/composables/useRemotes'
import { CONTROL_SCOPE } from '@toolkitosc/shared-ui'
import { provide } from 'vue'

const props = defineProps<{ id: string }>()

provide(CONTROL_SCOPE, scopeOf(props.id))
</script>

<template>
  <slot />
</template>
