<script setup lang="ts">
import PageHeader from '@renderer/components/layout/PageHeader.vue'
import PageLayout from '@renderer/components/layout/PageLayout.vue'
import RemoteAddForm from '@renderer/components/remotes/RemoteAddForm.vue'
import RemoteScope from '@renderer/components/remotes/RemoteScope.vue'
import EmptyState from '@renderer/components/ui/EmptyState.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import { useControlsView } from '@renderer/composables/useControlsView'
import { useRemotes } from '@renderer/composables/useRemotes'
import type { Remote } from '@renderer/lib/tauri-bridge'
import { api } from '@renderer/lib/tauri-bridge'
import { REMOTE_STATUS, remoteAway } from '@renderer/utils/remoteStatus'
import type { CommandWithoutIds, ControlType } from '@toolkitosc/shared-ui'
import { Control, controlTileSpan } from '@toolkitosc/shared-ui'
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const route = useRoute()
const router = useRouter()
const toast = useToast()
const { remotes, lastActions, sendCommand } = useRemotes()
const { density } = useControlsView()
const { openModal: confirm } = useAreYouSureModal()

const nameOf = (remote: Remote): string => remote.name ?? remote.code

const adding = computed(() => route.name === 'remote-add')
const selected = computed(() => (adding.value ? null : (remotes.value.find((remote) => remote.id === route.params.id) ?? remotes.value[0] ?? null)))
const groups = computed(() => (selected.value?.status === 'online' ? (selected.value.controls ?? []) : []))
const group = computed(() => groups.value.find((g) => g.id === route.params.group) ?? groups.value[0] ?? null)
const status = computed(() => (selected.value ? REMOTE_STATUS[selected.value.status] : null))
const away = computed(() => (selected.value ? remoteAway(selected.value) : null))
const accountUrl = computed(() => `${selected.value?.server.replace(/^ws/, 'http').replace(/\/+$/, '')}/account`)
const lastAction = computed(() => (selected.value ? lastActions.value[selected.value.id] : undefined))

const ask = (control: ControlType): void => {
  if (!selected.value || !group.value) return

  api.remotesAsk(selected.value.id, group.value.id, control.id).catch((error) => toast.add({ title: "Couldn't ask", description: String(error), color: 'error' }))
}

const send = (control: ControlType, command: CommandWithoutIds): void => {
  if (!selected.value || !group.value) return

  sendCommand(selected.value.id, group.value.id, control, command).catch((error) =>
    toast.add({ title: "Couldn't send that", description: String(error), color: 'error' })
  )
}

const reconnect = (remote: Remote): void => void api.remotesReconnect(remote.id).catch((error) => toast.add({ title: "Couldn't reconnect", description: String(error), color: 'error' }))

const remove = async (remote: Remote): Promise<void> => {
  const ok = await confirm({ title: `Remove ${nameOf(remote)}?`, message: 'You disconnect from their share link. You can add it again later.', confirmText: 'Remove' })

  if (!ok) return
  await api.remotesRemove(remote.id)
  void router.replace('/remotes')
}

const toneClass: Record<string, string> = { success: 'bg-success', warning: 'bg-warning', error: 'bg-error', neutral: 'bg-muted' }
</script>

<template>
  <PageLayout>
    <template #sidebar>
      <div class="flex min-h-9 shrink-0 items-center justify-between">
        <b class="text-xl font-semibold text-highlighted">Remotes</b>
        <UButton
          icon="i-lucide-plus"
          size="md"
          to="/remotes/add"
        >
          Add
        </UButton>
      </div>
      <nav
        aria-label="Remotes"
        class="-mr-1.5 flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto pr-1.5"
      >
        <template
          v-for="remote in remotes"
          :key="remote.id"
        >
          <RouterLink
            :to="`/remotes/${remote.id}`"
            class="grid min-h-14.5 grid-cols-[auto_minmax(0,1fr)] items-center gap-x-2.5 rounded-2xl border px-2.5 py-2 transition-colors"
            :class="remote.id === selected?.id ? 'border-primary/50 bg-primary/14' : 'border-transparent hover:bg-(--aurora-glass)'"
          >
            <UAvatar
              :alt="nameOf(remote)"
              size="md"
            />
            <span class="grid min-w-0">
              <b class="truncate text-[14.5px] font-semibold text-highlighted">{{ nameOf(remote) }}</b>
              <span class="flex items-center gap-1.5 text-xs text-muted">
                <span
                  class="size-2 rounded-full"
                  :class="toneClass[remoteAway(remote) ? 'warning' : REMOTE_STATUS[remote.status].tone]"
                />
                {{ remote.status === 'online' && !remote.hostOnline ? 'Their app is closed' : remoteAway(remote)?.label ?? REMOTE_STATUS[remote.status].label }}
              </span>
            </span>
          </RouterLink>
          <div
            v-if="remote.id === selected?.id && groups.length"
            class="ml-5 grid gap-1 border-l border-default pl-2.5"
          >
            <RouterLink
              v-for="g in groups"
              :key="g.id"
              :to="`/remotes/${remote.id}/${g.id}`"
              class="flex min-w-0 items-center justify-between gap-2 rounded-xl px-2.5 py-1.5 text-[13.5px]"
              :class="g.id === group?.id ? 'bg-primary/14 text-highlighted' : 'text-muted hover:bg-(--aurora-glass)'"
              :title="g.name"
            >
              <span class="truncate">{{ g.name }}</span>
              <span class="shrink-0 font-mono text-xs opacity-70">{{ g.controls.length }}</span>
            </RouterLink>
          </div>
        </template>
      </nav>
      <UButton
        icon="i-lucide-book-open"
        color="neutral"
        variant="subtle"
        to="/remotes/setup"
        class="shrink-0"
      >
        Avatar menu setup
      </UButton>
    </template>

    <template
      v-if="adding || selected"
      #header
    >
      <PageHeader
        v-if="!selected"
        title="Add a remote"
        :crumbs="[{ label: 'Remotes', to: '/remotes' }, { label: 'Add a remote' }]"
      />
      <PageHeader
        v-else
        :title="nameOf(selected)"
        :meta="away?.label ?? status?.label"
      >
        <template #actions>
          <UButton
            icon="i-lucide-gamepad-2"
            color="neutral"
            variant="subtle"
            to="/remotes/radial"
          >
            Radial bindings
          </UButton>
          <UButton
            v-if="status?.retry"
            icon="i-lucide-rotate-cw"
            color="neutral"
            variant="subtle"
            @click="reconnect(selected)"
          >
            Try again
          </UButton>
          <UButton
            icon="i-lucide-trash-2"
            color="error"
            variant="soft"
            @click="remove(selected)"
          >
            Remove
          </UButton>
        </template>
      </PageHeader>
    </template>

    <RemoteAddForm v-if="adding" />
    <EmptyState
      v-else-if="!selected"
      icon="i-lucide-gamepad-2"
      title="No remotes yet"
      description="Paste someone's share link to use their controls from here. They need Remote access on in their app."
    >
      <template #actions>
        <UButton
          icon="i-lucide-plus"
          to="/remotes/add"
        >
          Add a remote
        </UButton>
      </template>
    </EmptyState>

    <EmptyState
      v-else-if="selected.status !== 'online' && status"
      :icon="status.icon"
      :title="status.title"
      :description="status.description"
      :class="selected.status === 'connecting' ? '[&>span:first-child]:animate-spin' : undefined"
    />

    <template v-else>
      <UAlert
        v-if="!selected.hostOnline"
        class="mb-4"
        color="neutral"
        variant="subtle"
        icon="i-lucide-moon"
        title="Their app is closed"
        description="You stay connected. Their controls come back when they open ToolKitOSC."
      />
      <UAlert
        v-else-if="selected.paused"
        class="mb-4"
        color="warning"
        variant="subtle"
        icon="i-lucide-octagon-x"
        title="They stopped everything"
        description="Nothing you press reaches them until they resume."
      />
      <UAlert
        v-else-if="away"
        class="mb-4"
        color="warning"
        variant="subtle"
        icon="i-lucide-map-pin-off"
        :title="away.title"
        :description="away.description"
        :actions="away.verify ? [{ label: 'Open your account on their server', icon: 'i-lucide-external-link', color: 'neutral', variant: 'subtle', onClick: () => api.openUrl(accountUrl) }] : []"
      />
      <p
        v-if="lastAction"
        class="mb-3 text-[13px] text-muted"
      >
        Last: <b class="text-highlighted">{{ lastAction.viewer?.name ?? 'Someone' }}</b> used {{ lastAction.controlName }}
      </p>
      <RemoteScope
        v-if="group?.controls.length"
        :id="selected.id"
        :key="selected.id"
      >
        <div
          class="tile-grid"
          :data-density="density"
        >
          <div
            v-for="control in group.controls"
            :key="control.id"
            :data-span="controlTileSpan(control)"
          >
            <Control
              :control="control"
              :locked="control.locked"
              :unavailable="control.unavailable"
              :limits="control.limits"
              :via-group="control.viaGroup"
              :offline="!selected.hostOnline"
              :blocked="away?.tile"
              @command="send(control, $event)"
              @ask="ask(control)"
            />
          </div>
        </div>
      </RemoteScope>
      <EmptyState
        v-else
        icon="i-lucide-layout-grid"
        title="Nothing shared"
        description="They haven't shared any controls with you yet."
      />
    </template>
  </PageLayout>
</template>
