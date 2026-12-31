<script setup lang="ts">
import ToySyncMax from '@renderer/components/settings/ToySyncMax.vue'
import ChoiceCard from '@renderer/components/ui/ChoiceCard.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { toySync, tryToySync } from '@renderer/composables/useToySync'
import { api } from '@renderer/lib/tauri-bridge'
</script>

<template>
  <FormSection
    title="Your toys in sync groups"
    description="What the others can link, and how strong they can go."
  >
    <div class="grid gap-2.5">
      <h3 class="text-sm font-medium text-highlighted">
        When someone links one of your toys
      </h3>
      <div class="grid gap-2.5 sm:grid-cols-2">
        <ChoiceCard
          title="Ask me first"
          description="Nothing plays until you say yes, for each link."
          icon="i-lucide-hand"
          :selected="!toySync?.trust"
          @click="tryToySync(api.syncTrust(false))"
        />
        <ChoiceCard
          title="Trust the group"
          description="Anyone in the group can link your toys right away."
          icon="i-lucide-handshake"
          :selected="toySync?.trust"
          @click="tryToySync(api.syncTrust(true))"
        />
      </div>
    </div>

    <USwitch
      :model-value="toySync?.shareAll ?? true"
      label="Bring every toy"
      description="Off: pick the toys the others can see and link."
      @update:model-value="tryToySync(api.syncShareAll(!!$event))"
    />
    <div
      v-for="toy in toySync?.toys"
      :key="toy.key"
      class="grid gap-2 rounded-field well px-3 py-2.5"
    >
      <b
        v-if="toySync?.shareAll"
        class="truncate text-[14.5px] font-semibold text-highlighted"
      >{{ toy.name }}</b>
      <USwitch
        v-else
        :model-value="toy.shared"
        :label="toy.name"
        @update:model-value="tryToySync(api.syncShare(toy.key, !!$event))"
      />
      <ToySyncMax
        v-if="toy.shared"
        :toy="toy.key"
        :name="toy.name"
        :max="toy.max"
      />
    </div>
    <p
      v-if="!toySync?.toys.length"
      class="text-[13px] text-muted"
    >
      No toys connected.
    </p>
  </FormSection>
</template>
