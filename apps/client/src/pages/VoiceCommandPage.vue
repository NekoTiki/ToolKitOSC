<script setup lang="ts">
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import VoiceNameFields from '@renderer/components/VoiceNameFields.vue'
import { useControls } from '@renderer/composables/useControls'
import { useVoiceCommands } from '@renderer/composables/useVoiceCommands'
import { computed } from 'vue'
import { useRoute } from 'vue-router'

const LIST = '/voice-commands?tab=phrases'

const route = useRoute()
const { controls } = useVoiceCommands()
const { controls: groups } = useControls()

const control = computed(() => controls.value.find((entry) => entry.groupId === route.params.groupId && entry.controlId === route.params.controlId))
const group = computed(() => (control.value?.kind === 'preset' ? 'Presets' : groups.value.find((entry) => entry.id === route.params.groupId)?.name))
</script>

<template>
  <PageLayout>
    <template #header>
      <PageHeader
        :title="control?.name ?? 'Control'"
        :meta="group"
        :crumbs="[{ label: 'Voice commands', to: '/voice-commands' }, { label: 'What you can say', to: LIST }, { label: control?.name ?? 'Control' }]"
      >
        <template #actions>
          <UButton
            :to="LIST"
            size="lg"
            class="min-h-11"
          >
            Done
          </UButton>
        </template>
      </PageHeader>
    </template>

    <div
      v-if="control"
      class="grid gap-3.5 rounded-panel glass p-4.5"
    >
      <VoiceNameFields
        :key="`${control.groupId}/${control.controlId}`"
        :control="control"
      />
      <p class="text-[13px] text-muted">
        Changes save as you make them.
      </p>
    </div>
    <EmptyState
      v-else
      icon="i-lucide-mic"
      title="Not on this avatar"
      description="This control isn't on the avatar you're wearing, or Voice commands is still starting."
    />
  </PageLayout>
</template>
