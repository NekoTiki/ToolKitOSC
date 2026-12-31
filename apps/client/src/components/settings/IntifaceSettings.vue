<script setup lang="ts">
import IntifaceServerForm from '@renderer/components/settings/IntifaceServerForm.vue'
import type { StatusInfo } from '@renderer/components/settings/StatusLine.vue'
import StatusLine from '@renderer/components/settings/StatusLine.vue'
import ToySyncLinks from '@renderer/components/settings/ToySyncLinks.vue'
import ToySyncSettings from '@renderer/components/settings/ToySyncSettings.vue'
import ToySyncToys from '@renderer/components/settings/ToySyncToys.vue'
import CardColumns from '@renderer/components/ui/CardColumns.vue'
import FormSection from '@renderer/components/ui/FormSection.vue'
import { useAreYouSureModal } from '@renderer/composables/useAreYouSureModal'
import type { IntifaceNetworkDevice, IntifaceServer } from '@renderer/composables/useIntiface'
import { serverName, useIntiface } from '@renderer/composables/useIntiface'
import { toySync } from '@renderer/composables/useToySync'
import { computed, ref } from 'vue'

const {
  enabled,
  servers,
  defaultPort,
  addServer,
  updateServer,
  removeServer,
  networkDevices,
  discoverOnly,
  setDiscoverOnly,
  found,
  addFound,
  renameDevice,
  removeDevice,
  devices,
  showServers,
  toyServerName,
  installed,
  launch,
  autoLaunch,
  setAutoLaunch,
  maxLaunchAttempts
} = useIntiface()
const { openModal: confirm } = useAreYouSureModal()

// Which form is open: 'add', a server's id while editing it, or none.
const editing = ref<string | null>(null)

const hasLocal = computed(() => servers.value.some((server) => server.local))

// Renaming a device in place: its id and the name being typed.
const renaming = ref<{ id: string; label: string } | null>(null)

const saveName = async (): Promise<void> => {
  if (!renaming.value) return
  await renameDevice(renaming.value.id, renaming.value.label)
  renaming.value = null
}

const forget = async (device: IntifaceNetworkDevice): Promise<void> => {
  const ok = await confirm({
    title: `Remove ${serverName(device)}?`,
    message: "Its toys stop, and controls and automations on them show as unavailable. It won't be added again on its own: it shows under Found on your network, where you can add it back.",
    confirmText: 'Remove'
  })

  if (ok) await removeDevice(device.id)
}

const adding = ref<string | null>(null)

const add = async (hostname: string): Promise<void> => {
  adding.value = hostname
  try {
    await addFound(hostname)
  } finally {
    adding.value = null
  }
}

const remove = async (server: IntifaceServer): Promise<void> => {
  const ok = await confirm({
    title: `Remove ${serverName(server)}?`,
    message: 'Its toys stop, and controls and automations on them show as unavailable until you add it again.',
    confirmText: 'Remove'
  })

  if (ok) await removeServer(server.id)
}

const launching = ref(false)

const launchCentral = async (): Promise<void> => {
  launching.value = true

  try {
    await launch()
  } finally {
    launching.value = false
  }
}

const toyCount = (server: IntifaceServer): string =>
  server.devices.length === 1 ? '1 toy' : server.devices.length ? `${server.devices.length} toys` : 'no toys yet'

const statusInfo = (server: IntifaceServer): StatusInfo => {
  switch (server.status) {
    case 'connecting':
      return { icon: 'i-lucide-circle-dashed', class: 'text-muted animate-pulse', label: 'Connecting…' }
    case 'launching':
      return {
        icon: 'i-lucide-rocket',
        class: 'text-muted animate-pulse',
        label: server.launchAttempts ? `Launching Intiface Central (try ${server.launchAttempts} of ${maxLaunchAttempts})…` : 'Launching Intiface Central…'
      }
    case 'connected':
      return { icon: 'i-lucide-circle-check', class: 'text-success', label: `Connected · ${toyCount(server)}` }
    case 'error':
      return { icon: 'i-lucide-circle-x', class: 'text-error', label: server.local ? 'Connection failed' : 'Not reachable. Is Intiface running there, on the same network?' }
    case 'refused':
      return { icon: 'i-lucide-ban', class: 'text-error', label: 'Intiface refused the connection' }
    case 'busy':
      return { icon: 'i-lucide-ban', class: 'text-error', label: 'Intiface Central isn\'t accepting connections' }
    default:
      return { icon: 'i-lucide-circle-dashed', class: 'text-muted', label: 'Disabled' }
  }
}

// Auto-launch has used all its tries and Intiface still isn't there.
const launchesUsedUp = (server: IntifaceServer): boolean =>
  server.local && autoLaunch.value && server.status === 'error' && server.launchAttempts >= maxLaunchAttempts

const deviceList = computed(() => Array.from(devices.value.values()))

const batteryTone = (level: number): string => (level <= 15 ? 'bg-error/15 text-error' : level <= 40 ? 'bg-warning/15 text-warning' : 'bg-success/15 text-success')
</script>

<template>
  <!-- Turned on and off on the Add-ons page: this section only shows while Intiface toys is on. -->
  <template v-if="enabled">
    <CardColumns
      :one="['servers', 'toys', 'sync', 'links', 'sync-toys', 'devices']"
      :two="[['servers', 'toys', 'sync-toys', 'devices'], ['sync', 'links']]"
      :three="[['servers', 'toys', 'devices'], ['sync'], ['links', 'sync-toys']]"
    >
      <template #servers>
        <FormSection
          title="Servers"
          description="Every Intiface you connect to at once: this PC, a phone running Intiface Central…"
        >
          <template #actions>
            <UButton
              icon="i-lucide-plus"
              color="neutral"
              variant="subtle"
              :disabled="editing === 'add'"
              @click="editing = 'add'"
            >
              Add a server
            </UButton>
          </template>

          <IntifaceServerForm
            v-if="editing === 'add'"
            :default-port="defaultPort"
            submit-label="Add server"
            :save="addServer"
            @done="editing = null"
          />

          <p
            v-if="!servers.length && editing !== 'add'"
            class="text-sm text-muted"
          >
            No servers. Add one to use your toys.
          </p>

          <div
            v-else
            class="grid divide-y divide-(--ui-border)"
          >
            <div
              v-for="server in servers"
              :key="server.id"
              class="grid gap-2.5 py-3 first:pt-0 last:pb-0"
            >
              <IntifaceServerForm
                v-if="editing === server.id"
                :initial="server"
                :default-port="defaultPort"
                submit-label="Save"
                :save="(label, host, port) => updateServer(server.id, label, host, port)"
                @done="editing = null"
              />
              <div
                v-else
                class="flex flex-wrap items-center gap-3"
              >
                <span class="grid size-10 shrink-0 place-items-center rounded-md bg-(--aurora-well) text-muted">
                  <UIcon
                    :name="server.local ? 'i-lucide-monitor' : 'i-lucide-server'"
                    class="size-5"
                  />
                </span>
                <div class="grid min-w-0 flex-1 basis-40 gap-0.5">
                  <b class="truncate font-medium text-highlighted">{{ serverName(server) }}</b>
                  <small class="truncate font-mono text-xs text-muted">{{ server.host }}:{{ server.port }}</small>
                  <StatusLine :status="statusInfo(server)" />
                </div>
                <UButton
                  icon="i-lucide-pencil"
                  color="neutral"
                  variant="subtle"
                  :aria-label="`Edit ${serverName(server)}`"
                  @click="editing = server.id"
                >
                  Edit
                </UButton>
                <UButton
                  icon="i-lucide-trash-2"
                  color="neutral"
                  variant="subtle"
                  :aria-label="`Remove ${serverName(server)}`"
                  @click="remove(server)"
                >
                  Remove
                </UButton>
              </div>

              <UAlert
                v-if="server.status === 'refused'"
                color="error"
                variant="subtle"
                icon="i-lucide-ban"
                title="Intiface Central is running but refused the connection"
                :description="server.refusedReason || 'Another app may already be connected to it. Disconnect it in Intiface Central.'"
              />
              <UAlert
                v-else-if="server.status === 'busy'"
                color="error"
                variant="subtle"
                icon="i-lucide-ban"
                title="Intiface Central is open but isn't accepting connections"
                description="Another app may already be connected to it, or its server is stopped. Disconnect the other app or start the server in Intiface Central."
              />
              <UAlert
                v-else-if="launchesUsedUp(server)"
                color="warning"
                variant="subtle"
                icon="i-lucide-triangle-alert"
                :title="`Couldn't start Intiface Central after ${maxLaunchAttempts} tries`"
                description="Make sure its server starts on its own in Intiface Central's settings, or start it there."
                :actions="installed ? [{ label: 'Launch Intiface Central', loading: launching, onClick: () => void launchCentral() }] : []"
              />
              <UAlert
                v-else-if="server.local && installed && !autoLaunch && server.status === 'error'"
                color="warning"
                variant="subtle"
                icon="i-lucide-triangle-alert"
                title="Intiface Central doesn't seem to be running"
                :actions="[{ label: 'Launch Intiface Central', loading: launching, onClick: () => void launchCentral() }]"
              />
            </div>
          </div>

          <USwitch
            v-if="hasLocal"
            :model-value="autoLaunch"
            :disabled="!installed"
            label="Launch Intiface Central automatically"
            :description="
              installed
                ? `Opens Intiface Central on this PC when it isn't running, up to ${maxLaunchAttempts} tries.`
                : 'Intiface Central wasn\'t found on this computer.'
            "
            @update:model-value="setAutoLaunch(!!$event)"
          />
        </FormSection>
      </template>
      <template
        v-if="[...servers, ...networkDevices].some((server) => server.status === 'connected')"
        #toys
      >
        <FormSection
          title="Toys"
          :description="`${deviceList.length} connected`"
        >
          <div class="grid divide-y divide-(--ui-border)">
            <div
              v-for="device in deviceList"
              :key="`${device.server}:${device.index}`"
              class="flex min-h-13 items-center gap-3"
            >
              <span class="grid size-10 place-items-center rounded-md bg-(--aurora-well) text-muted">
                <UIcon
                  name="mdi:vibrate"
                  class="size-5"
                />
              </span>
              <div class="grid min-w-0 flex-1">
                <b class="truncate font-medium text-highlighted">{{ device.name }}</b>
                <small class="truncate text-xs text-muted">
                  <template v-if="showServers">{{ toyServerName(device.server) }} · </template>{{ device.actuators.map((a) => a.description).join(', ') }}
                </small>
              </div>
              <span
                v-if="device.battery !== null"
                class="rounded-full px-2.5 py-0.5 text-xs font-medium tabular-nums"
                :class="batteryTone(device.battery * 100)"
              >{{ Math.round(device.battery * 100) }}%</span>
            </div>
            <p
              v-if="!deviceList.length"
              class="py-1 text-sm text-muted"
            >
              No toys connected. Pair one in Intiface Central.
            </p>
          </div>
        </FormSection>
      </template>
      <template #sync>
        <ToySyncSettings />
      </template>
      <template
        v-if="toySync?.state"
        #links
      >
        <ToySyncLinks
          :group="toySync.state"
          :toys="toySync.toys"
        />
      </template>
      <template #sync-toys>
        <ToySyncToys />
      </template>
      <template #devices>
        <FormSection
          title="Devices"
          description="Phones and PCs running Intiface that announce themselves on your network (mDNS broadcast, in Intiface Central's settings). Each is known by its name, so it's found again when its address changes."
        >
          <USwitch
            :model-value="!discoverOnly"
            label="Add devices found on your network"
            description="Off: they're listed under Found on your network, and you add the ones you want."
            @update:model-value="setDiscoverOnly(!$event)"
          />

          <div
            v-if="networkDevices.length"
            class="grid divide-y divide-(--ui-border)"
          >
            <div
              v-for="device in networkDevices"
              :key="device.id"
              class="grid gap-2.5 py-3 first:pt-0 last:pb-0"
            >
              <form
                v-if="renaming?.id === device.id"
                class="flex flex-wrap items-end gap-2 rounded-lg bg-(--aurora-well) p-3.5"
                @submit.prevent="saveName"
              >
                <UFormField
                  label="Name"
                  :description="`Leave empty to show ${device.hostname}.`"
                  class="min-w-48 flex-1"
                >
                  <UInput
                    v-model="renaming.label"
                    :placeholder="device.hostname"
                    class="w-full"
                    autocomplete="off"
                    :maxlength="60"
                    autofocus
                  />
                </UFormField>
                <UButton type="submit">
                  Save
                </UButton>
                <UButton
                  color="neutral"
                  variant="subtle"
                  @click="renaming = null"
                >
                  Cancel
                </UButton>
              </form>
              <div
                v-else
                class="flex flex-wrap items-center gap-3"
              >
                <span class="grid size-10 shrink-0 place-items-center rounded-md bg-(--aurora-well) text-muted">
                  <UIcon
                    name="i-lucide-smartphone"
                    class="size-5"
                  />
                </span>
                <div class="grid min-w-0 flex-1 basis-40 gap-0.5">
                  <b class="truncate font-medium text-highlighted">{{ serverName(device) }}</b>
                  <small class="truncate font-mono text-xs text-muted"><template v-if="device.label">{{ device.hostname }} · </template>{{ device.host }}:{{ device.port }}</small>
                  <StatusLine :status="statusInfo(device)" />
                </div>
                <UButton
                  icon="i-lucide-pencil"
                  color="neutral"
                  variant="subtle"
                  :aria-label="`Rename ${serverName(device)}`"
                  @click="renaming = { id: device.id, label: device.label }"
                >
                  Rename
                </UButton>
                <UButton
                  icon="i-lucide-trash-2"
                  color="neutral"
                  variant="subtle"
                  :aria-label="`Remove ${serverName(device)}`"
                  @click="forget(device)"
                >
                  Remove
                </UButton>
              </div>
              <UAlert
                v-if="device.status === 'refused'"
                color="error"
                variant="subtle"
                icon="i-lucide-ban"
                title="Intiface refused the connection"
                :description="device.refusedReason || 'Another app may already be connected to it. Disconnect it in Intiface.'"
              />
            </div>
          </div>

          <div class="grid gap-2">
            <h3 class="text-sm font-medium text-highlighted">
              Found on your network
            </h3>
            <p
              v-if="!found.length"
              class="text-sm text-muted"
            >
              {{ discoverOnly ? 'Looking for devices… Make sure Intiface is running there and on the same Wi-Fi as this PC.' : 'Nothing waiting to be added.' }}
            </p>
            <div
              v-else
              class="grid divide-y divide-(--ui-border)"
            >
              <div
                v-for="device in found"
                :key="device.hostname"
                class="flex min-h-13 items-center gap-3"
              >
                <span class="grid size-10 shrink-0 place-items-center rounded-md bg-(--aurora-well) text-muted">
                  <UIcon
                    name="i-lucide-smartphone"
                    class="size-5"
                  />
                </span>
                <div class="grid min-w-0 flex-1 gap-0.5">
                  <b class="truncate font-medium text-highlighted">{{ device.hostname }}</b>
                  <small class="truncate font-mono text-xs text-muted">{{ device.host }}:{{ device.port }}</small>
                </div>
                <UButton
                  icon="i-lucide-plus"
                  :loading="adding === device.hostname"
                  @click="add(device.hostname)"
                >
                  Add
                </UButton>
              </div>
            </div>
          </div>
        </FormSection>
      </template>
    </CardColumns>
  </template>
</template>
