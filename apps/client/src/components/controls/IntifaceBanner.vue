<script setup lang="ts">
import ControlsBanner from '@renderer/components/controls/ControlsBanner.vue'
import { useControls } from '@renderer/composables/useControls'
import { useIntiface } from '@renderer/composables/useIntiface'
import { computed } from 'vue'

const { launch, launchBanner, dismissLaunchBanner } = useIntiface()
const { controls } = useControls()

const hasToyControls = computed(() => controls.value.some((group) => group.controls.some((control) => control.type === 'intiface-toy' || control.type === 'intiface-pattern')))
</script>

<template>
  <ControlsBanner
    v-if="launchBanner && hasToyControls"
    icon="mdi:vibrate"
    :title="launchBanner === 'starting' ? 'Starting Intiface Central…' : 'Intiface Central isn\'t running'"
    description="Your toy controls work once it's open."
    action="Launch it"
    action-icon="i-lucide-rocket"
    :loading="launchBanner === 'starting'"
    @action="launch"
    @close="dismissLaunchBanner"
  />
</template>
