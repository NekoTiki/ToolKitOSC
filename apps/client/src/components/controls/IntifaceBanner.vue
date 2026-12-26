<script setup lang="ts">
import { useControls } from '@renderer/composables/useControls'
import { useIntiface } from '@renderer/composables/useIntiface'
import { computed } from 'vue'

const { launch, launchBanner, dismissLaunchBanner } = useIntiface()
const { controls } = useControls()

const hasToyControls = computed(() => controls.value.some((group) => group.controls.some((control) => control.type === 'intiface-toy' || control.type === 'intiface-pattern')))
</script>

<template>
  <UAlert
    v-if="launchBanner && hasToyControls"
    color="warning"
    variant="subtle"
    icon="mdi:vibrate"
    orientation="horizontal"
    class="mb-3.5"
    :title="launchBanner === 'starting' ? 'Starting Intiface Central…' : 'Intiface Central isn\'t running'"
    description="Your toy controls work once it's open."
    :actions="[{ label: 'Launch it', icon: 'i-lucide-rocket', size: 'md', color: 'warning', variant: 'solid', class: 'min-h-11', loading: launchBanner === 'starting', onClick: () => void launch() }]"
    :close="{ color: 'neutral', variant: 'ghost', class: 'size-11 justify-center' }"
    @update:open="dismissLaunchBanner"
  />
</template>
