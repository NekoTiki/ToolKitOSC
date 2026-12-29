// Automations - src-tauri/src/automations/.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { BhapticsPosition, CreatedBy, IntifaceActuatorRef, OwoMuscle, VoiceFxEffect } from '@toolkitosc/shared-ui'

// Automations - mirrors src-tauri/src/automations/model.rs. "When" and "do" are tagged on `kind`
// so other kinds (app events, chatbox...) can be added next to these.
export type ParameterValueType = 'Bool' | 'Int' | 'Float'

export type ParameterCondition =
  | { type: 'turns-on' }
  | { type: 'turns-off' }
  | { type: 'is-on' }
  | { type: 'becomes'; value: number }
  | { type: 'is'; value: number }
  | { type: 'rises-above'; value: number }
  | { type: 'is-above'; value: number }
  | { type: 'any' }
  | { type: 'falls-below'; value: number }
  | { type: 'is-between'; min: number; max: number }
  // A Bool turns on `count` times within `withinMs`.
  | { type: 'taps'; count: number; withinMs: number }
  // A Float hasn't changed for `ms`.
  | { type: 'stops-changing'; ms: number }

export type AvatarParameterTrigger = {
  kind: 'avatar-parameter'
  avatarId: string
  avatarName: string
  // Full OSC address, e.g. /avatar/parameters/Boop.
  parameter: string
  valueType: ParameterValueType
  condition: ParameterCondition
  // Runs on any avatar with a parameter of this name.
  anyAvatar: boolean
  // A state only counts once it has held this long, 0 = at once.
  heldMs: number
  // More parameters of the same type that start it too. Moments only.
  also?: string[]
}

// You start wearing an avatar: this one, or any (null). Also when the app first sees it.
export type AvatarChangedTrigger = {
  kind: 'avatar-changed'
  avatarId: string | null
  avatarName: string | null
}

export type AppEvent =
  // A viewer uses a control: this one, any of this type (e.g. a shocker), or any.
  | { type: 'viewer-command'; controlId?: string | null; controlType?: string | null }
  | { type: 'viewer-joined' }
  // The share page goes from no viewers to some.
  | { type: 'first-viewer' }
  | { type: 'last-viewer-left' }
  // Stop everything is turned off.
  | { type: 'resumed' }
  // Stop everything is turned on: only chatbox steps run, right away.
  | { type: 'stopped' }
  // A lock, a limit or a cooldown held a viewer's command back.
  | { type: 'viewer-held-back' }

export type AppEventTrigger = { kind: 'app-event'; event: AppEvent }

// The avatar leash (its add-on): grabbed, pulled past the run point, let go.
export type LeashEvent = 'grabbed' | 'running' | 'released'
export type LeashTrigger = { kind: 'leash'; event: LeashEvent }

// Voice effects (its add-on): an effect goes on your voice, comes off or changes. `source` null:
// whoever started it.
export type VoiceFxEvent = 'on' | 'off' | 'changed'
export type VoiceFxStarter = 'you' | 'avatar' | 'viewer' | 'automation' | 'mouth'
export type VoiceFxTrigger = { kind: 'voice-fx'; event: VoiceFxEvent; source: VoiceFxStarter | null }

// Every `minutes` while the app is open, counted from when it starts or is saved.
export type EveryTrigger = { kind: 'every'; minutes: number }

// Add-on events: a toy connects, disconnects or runs low; a board comes online or goes offline
// (boardId null: any); a shock actually goes out; avatar touch starts or stops.
export type ToyEvent = 'connected' | 'disconnected' | 'battery-low'
export type ToyEventTrigger = { kind: 'toy-event'; event: ToyEvent }
export type BoardEventTrigger = { kind: 'board-event'; event: 'online' | 'offline'; boardId: string | null }
export type ShockSentTrigger = { kind: 'shock-sent' }
export type ShockReceivedTrigger = { kind: 'shock-received' }
export type TouchTrigger = { kind: 'touch'; event: 'starts' | 'stops' }
// Another automation starts, or with `whenStops`, stops running.
export type AfterAutomationTrigger = { kind: 'after-automation'; automationId: string; whenStops: boolean }

export type AutomationTrigger =
  | AvatarParameterTrigger
  | AvatarChangedTrigger
  | AppEventTrigger
  | LeashTrigger
  | VoiceFxTrigger
  | EveryTrigger
  | ToyEventTrigger
  | BoardEventTrigger
  | ShockSentTrigger
  | ShockReceivedTrigger
  | TouchTrigger
  | AfterAutomationTrigger

// Has to be true for an automation to start; checked when it starts, not while it runs.
export type AutomationGuard =
  | {
      kind: 'parameter'
      parameter: string
      valueType: ParameterValueType
      condition: ParameterCondition
      not: boolean
    }
  // profileId null: No profile.
  | { kind: 'profile'; profileId: string | null }
  // At least `atLeast` viewers (1 when left out), or with `online` false, nobody.
  | { kind: 'viewers'; online: boolean; atLeast?: number }
  // Local time from..to in minutes of the day (across midnight when to < from), on these days
  // (0 = Monday; empty = every day).
  | { kind: 'time'; from: number; to: number; days: number[] }
  | { kind: 'wearing'; avatarId: string; avatarName: string; not: boolean }
  // True `percent` times out of 100.
  | { kind: 'chance'; percent: number }
  // Whoever sent the last viewer command is in this group (or with `not`, isn't).
  | { kind: 'viewer-group'; groupId: string; not: boolean }
  | { kind: 'toys-connected'; connected: boolean }
  | { kind: 'board-online'; boardId: string; online: boolean }
  | { kind: 'automation-running'; automationId: string; running: boolean }

// What "only if" needs from the app.
// How many viewers are on, for "only if". Rust knows the active profile itself.
export interface AutomationContext {
  viewers: number
}

export type OutputAction =
  | { type: 'pulse'; onMs: number; offMs: number; count: number }
  | { type: 'hold' }
  | { type: 'toggle' }
  | { type: 'off' }
  // Duty 0-1.
  | { type: 'follow'; min: number; max: number }

export type ParameterAction =
  // Bools are 0/1.
  | { type: 'set'; value: number }
  | { type: 'toggle' }
  // The value while the condition holds, then back to what it was.
  | { type: 'hold'; value: number }
  // A Float follows the trigger, -1 to 1.
  | { type: 'follow'; min: number; max: number }
  // Adds to an Int or a Float (negative takes away), kept within its range.
  | { type: 'add'; amount: number }

export type BoardOutputAction = {
  kind: 'board-output'
  boardId: string
  pin: number
  output: OutputAction
  // Also says so in the chatbox (model.rs chatbox_text). Left out when off.
  chatbox?: boolean
}
export type AvatarParameterAction = {
  kind: 'avatar-parameter'
  // Full OSC address, e.g. /avatar/parameters/Ears.
  parameter: string
  valueType: ParameterValueType
  set: ParameterAction
}
// How a step runs a control. Values are what the control's command takes: a bool for toggles,
// an option index for enums, 0-1 for sliders and toys, a pattern id for patterns.
export type ControlRun =
  | { type: 'set'; value: boolean | number | string }
  | { type: 'toggle' }
  // A toy at `value` for `ms`, then off.
  | { type: 'pulse'; value: number; ms: number }
  // Presets and shockers.
  | { type: 'press' }
  | { type: 'hold'; value: boolean | number | string }
  | { type: 'follow'; min: number; max: number }

export type ControlAction = {
  kind: 'control'
  groupId: string
  controlId: string
  controlType: string
  run: ControlRun
}
// profileId null: No profile.
export type ProfileAction = { kind: 'profile'; profileId: string | null; whileHeld: boolean }
export type ChatboxStepAction = { kind: 'chatbox'; text: string }
export type StopEverythingAction = { kind: 'stop-everything' }
// Turns "Leash moves me" on or off (the avatar leash add-on).
export type LeashEnabledAction = { kind: 'leash-enabled'; enabled: boolean }
// Holds an effect on your voice or lets go of it (the voice effects add-on). Automations share one
// hold. `effect` null: the default effect. `level` is 0-1. `seconds` 0: until a step turns it off.
export type VoiceFxAction = { kind: 'voice-fx'; run: 'on' | 'off' | 'toggle'; effect: VoiceFxEffect | null; level: number; seconds: number }
// The bHaptics add-on: some motors of one device for `ms` (all of them when `motors` is empty), or
// a built-in effect across several. `intensity` is 0-1.
export type BhapticsPulseAction = { kind: 'bhaptics-pulse'; position: BhapticsPosition; motors: number[]; intensity: number; ms: number }
export type BhapticsEffectAction = { kind: 'bhaptics-effect'; effect: string; positions: BhapticsPosition[]; intensity: number }
// The OWO add-on: a built-in sensation (OWO_SENSATIONS id) on some muscles. `intensity` is 0-1.
export type OwoSensationAction = { kind: 'owo-sensation'; sensation: string; muscles: OwoMuscle[]; intensity: number }
// The Intiface add-on: toys driven without a control, on any avatar. `toys` empty = every toy
// connected. Levels are 0-1.
export type ToyRun =
  | { type: 'pulse'; level: number; ms: number }
  | { type: 'hold'; level: number }
  | { type: 'follow'; min: number; max: number }
  // Fades from one level to the other, and stays there.
  | { type: 'ramp'; from: number; to: number; ms: number }
export type ToyAction = { kind: 'toy'; toys: IntifaceActuatorRef[]; run: ToyRun }
// A built-in or saved pattern, for `ms` or while the condition holds.
export type ToyPatternAction = { kind: 'toy-pattern'; toys: IntifaceActuatorRef[]; patternId: string; ms: number; whileHeld: boolean }
export type StopToysAction = { kind: 'stop-toys' }
export type AutomationEnabledAction = { kind: 'automation-enabled'; automationId: string; enabled: boolean }
// The overlay add-on. Takes the chatbox's placeholders.
export type VrToastAction = { kind: 'vr-toast'; text: string }
// Runs one of these moments, picked at random each time.
export type OneOfAction = { kind: 'one-of'; options: AutomationAction[] }
// Any OSC message to VRChat, unchecked. Assistants can't add it.
export type OscMessageAction = { kind: 'osc-message'; address: string; value: boolean | number | string }

export type AutomationAction =
  | BoardOutputAction
  | AvatarParameterAction
  | ControlAction
  | ProfileAction
  | ChatboxStepAction
  | StopEverythingAction
  | LeashEnabledAction
  | VoiceFxAction
  | BhapticsPulseAction
  | BhapticsEffectAction
  | OwoSensationAction
  | ToyAction
  | ToyPatternAction
  | StopToysAction
  | AutomationEnabledAction
  | VrToastAction
  | OneOfAction
  | OscMessageAction

// The backend asking the app to carry out a step (see useAutomationRunner.ts). `start` and `stop`
// bracket a hold; `follow` carries the trigger's value, 0-1.
export type AutomationRun = { automationId: string; step: number; action: AutomationAction } & (
  { phase: 'run' | 'start' | 'stop' } | { phase: 'follow'; value: number }
)

// One thing an automation does, starting `delayMs` after the trigger, or with `afterPrevious`
// after the step before it is done.
export type AutomationStep = AutomationAction & { delayMs: number; afterPrevious?: boolean }

export interface Automation {
  id: string
  name: string
  enabled: boolean
  when: AutomationTrigger
  then: AutomationStep[]
  // Minimum gap between two runs, 0 = none.
  cooldownMs: number
  // What a moment does while the previous run is still going.
  retrigger: 'restart' | 'ignore'
  // All of these have to be true for it to start, or with `onlyIfAny` one of them.
  onlyIf: AutomationGuard[]
  onlyIfAny?: boolean
  // Set while it's an AI assistant's draft. Rust drops it when you save the automation.
  createdBy?: CreatedBy
}

export interface AutomationActivity {
  id: string
  running: boolean
}

export const automationsApi = {
  automationsList: (): Promise<Automation[]> => invoke('automations_list'),
  // Rejects with a message to show.
  automationSave: (automation: Automation): Promise<void> =>
    invoke('automation_save', { automation }),
  automationDelete: (id: string): Promise<void> => invoke('automation_delete', { id }),
  automationSetEnabled: (id: string, enabled: boolean): Promise<void> =>
    invoke('automation_set_enabled', { id, enabled }),
  automationTest: (id: string): Promise<void> => invoke('automation_test', { id }),
  automationEvent: (event: AppEvent): Promise<void> => invoke('automation_event', { event }),
  automationsSetContext: (context: AutomationContext): Promise<void> =>
    invoke('automations_set_context', { context }),
  onAutomationsChanged: (callback: (automations: Automation[]) => void): void => {
    void listen<Automation[]>('automations-changed', (event) => callback(event.payload))
  },
  onAutomationActivity: (callback: (activity: AutomationActivity) => void): void => {
    void listen<AutomationActivity>('automation-activity', (event) => callback(event.payload))
  },
  // An automation started, with its id.
  onAutomationRan: (callback: (id: string) => void): void => {
    void listen<string>('automation-ran', (event) => callback(event.payload))
  },
  onAutomationRun: (callback: (run: AutomationRun) => void): void => {
    void listen<AutomationRun>('automation-run', (event) => callback(event.payload))
  },
  // An output step with "Send to chatbox" switched its output on or off; the text to post.
  onAutomationChatbox: (callback: (text: string) => void): void => {
    void listen<string>('automation-chatbox', (event) => callback(event.payload))
  }
}
