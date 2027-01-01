<script setup lang="ts">
import ChoiceCard from '@renderer/components/ui/ChoiceCard.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useToySharing } from '@renderer/composables/useToySharing'
import { computed } from 'vue'

const { toySharing } = useToySharing()

const IDLE = [
  { label: '15 seconds', value: 15 },
  { label: '30 seconds', value: 30 },
  { label: '1 minute', value: 60 },
  { label: '2 minutes', value: 120 }
]

const PATTERN = [
  { label: '1 minute', value: 60 },
  { label: '2 minutes', value: 120 },
  { label: '5 minutes', value: 300 },
  { label: "Until it's stopped", value: 0 }
]

const patternSecs = computed({
  get: () => toySharing.value.patternSecs ?? 0,
  set: (value) => (toySharing.value.patternSecs = value || null)
})
</script>

<template>
  <FormSection
    title="When several people want the same toy"
    description="Counts for every control the toy is on. You can always take over."
  >
    <div class="grid gap-2.5 sm:grid-cols-2">
      <ChoiceCard
        title="One at a time"
        description="Whoever uses a toy keeps it until they stop."
        icon="i-lucide-user-round-check"
        :selected="toySharing.oneAtATime"
        @click="toySharing.oneAtATime = true"
      />
      <ChoiceCard
        title="Free for all"
        description="Anyone can take over at any time. The last one wins."
        icon="i-lucide-users"
        :selected="!toySharing.oneAtATime"
        @click="toySharing.oneAtATime = false"
      />
    </div>
    <div
      v-if="toySharing.oneAtATime"
      class="grid gap-3.5 sm:grid-cols-2"
    >
      <UFormField
        label="Free it after no use for"
        description="Since they last moved the slider."
      >
        <USelect
          v-model="toySharing.idleSecs"
          :items="IDLE"
          size="xl"
          class="w-full"
        />
      </UFormField>
      <UFormField
        label="Free it after a pattern plays for"
        description="A viewer's own pattern keeps the toy until its own stop time, if it has one."
      >
        <USelect
          v-model="patternSecs"
          :items="PATTERN"
          size="xl"
          class="w-full"
        />
      </UFormField>
    </div>
    <USwitch
      v-if="toySharing.oneAtATime"
      v-model="toySharing.asks"
      label="Let viewers ask you for a toy in use"
      description="Only you see who asks. Say yes and it's theirs; say no and they can ask again after a minute."
    />
    <p
      v-if="toySharing.oneAtATime"
      class="text-[13px] text-muted"
    >
      A freed toy keeps playing until someone else uses it.
    </p>
  </FormSection>
</template>
