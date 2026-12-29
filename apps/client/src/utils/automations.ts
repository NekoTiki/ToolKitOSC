import type {
  AppEvent,
  Automation,
  AutomationAction,
  AutomationGuard,
  AutomationStep,
  AutomationTrigger,
  AvatarParameterAction,
  Board,
  BoardOutputAction,
  ControlRun,
  LeashEvent,
  OutputAction,
  ParameterAction,
  ParameterCondition,
  ParameterValueType,
  ToyEvent,
  ToyRun,
  VoiceFxAction,
  VoiceFxEvent,
  VoiceFxStarter,
  VoiceFxTrigger
} from '@renderer/lib/tauri-bridge'
import type { ControlType, ControlTypes } from '@toolkitosc/shared-ui'
import { BHAPTICS_EFFECTS, BHAPTICS_LAYOUT, OWO_SENSATIONS, voiceFxEffect } from '@toolkitosc/shared-ui'

// What each kind of "when" and "do" means, for the editor and the list. The backend checks the
// same rules (src-tauri/src/automations/model.rs `validate`); this only keeps the editor from
// offering pairs it would refuse.

export type ConditionType = ParameterCondition['type']
export type OutputActionType = OutputAction['type']

export const CONDITIONS: Record<
  ConditionType,
  {
    label: string
    valueType: ParameterValueType
    // A moment (an edge) rather than a state (a level).
    moment: boolean
    needsValue: boolean
  }
> = {
  'turns-on': { label: 'Turns on', valueType: 'Bool', moment: true, needsValue: false },
  'turns-off': { label: 'Turns off', valueType: 'Bool', moment: true, needsValue: false },
  'is-on': { label: 'Is on', valueType: 'Bool', moment: false, needsValue: false },
  becomes: { label: 'Becomes', valueType: 'Int', moment: true, needsValue: true },
  is: { label: 'Is', valueType: 'Int', moment: false, needsValue: true },
  'rises-above': { label: 'Rises above', valueType: 'Float', moment: true, needsValue: true },
  'is-above': { label: 'Is above', valueType: 'Float', moment: false, needsValue: true },
  any: { label: 'Any change', valueType: 'Float', moment: false, needsValue: false },
  'falls-below': { label: 'Falls below', valueType: 'Float', moment: true, needsValue: true },
  'is-between': { label: 'Is between', valueType: 'Float', moment: false, needsValue: false },
  taps: { label: 'Taps', valueType: 'Bool', moment: true, needsValue: false },
  'stops-changing': { label: 'Stops changing', valueType: 'Float', moment: true, needsValue: false }
}

// model.rs MAX_TAPS, MAX_TAP_WINDOW_MS, MAX_ALSO.
export const MAX_TAPS = 10
export const MAX_TAP_WINDOW_MS = 10_000
export const MAX_ALSO = 8

export const OUTPUT_ACTIONS: Record<
  OutputActionType,
  {
    label: string
    description: string
    fits: (condition: ConditionType) => boolean
    needsPwm: boolean
  }
> = {
  pulse: {
    label: 'Pulse',
    description: 'On for a moment, optionally repeated.',
    fits: (c) => CONDITIONS[c].moment,
    needsPwm: false
  },
  toggle: {
    label: 'Toggle',
    description: 'Flips it on or off, never past its max on-time.',
    fits: (c) => CONDITIONS[c].moment,
    needsPwm: false
  },
  off: {
    label: 'Off',
    description: 'Switches it off.',
    fits: (c) => CONDITIONS[c].moment,
    needsPwm: false
  },
  hold: {
    label: 'Hold',
    description: 'On for as long as the condition is true.',
    fits: (c) => !CONDITIONS[c].moment && c !== 'any',
    needsPwm: false
  },
  follow: {
    label: 'Follow',
    description: 'Dims it with the value.',
    fits: (c) => c === 'any',
    needsPwm: true
  }
}

export type ParameterActionType = ParameterAction['type']

export const PARAMETER_ACTIONS: Record<
  ParameterActionType,
  {
    label: string
    description: string
    fits: (condition: ConditionType) => boolean
    // Which parameter types it can set.
    valueTypes: ParameterValueType[]
  }
> = {
  set: {
    label: 'Set',
    description: 'Sets it to a value.',
    fits: (c) => CONDITIONS[c].moment,
    valueTypes: ['Bool', 'Int', 'Float']
  },
  toggle: {
    label: 'Toggle',
    description: 'Flips it on or off.',
    fits: (c) => CONDITIONS[c].moment,
    valueTypes: ['Bool']
  },
  hold: {
    label: 'Hold',
    description: 'This value while the condition is true, then back to what it was.',
    fits: (c) => !CONDITIONS[c].moment && c !== 'any',
    valueTypes: ['Bool', 'Int', 'Float']
  },
  follow: {
    label: 'Follow',
    description: 'Follows the value, mapped onto a range.',
    fits: (c) => c === 'any',
    valueTypes: ['Float']
  },
  add: {
    label: 'Add',
    description: 'Adds to it, or takes away with a negative amount, within its range.',
    fits: (c) => CONDITIONS[c].moment,
    valueTypes: ['Int', 'Float']
  }
}

// Most steps one automation can run, and the longest "after" delay (model.rs MAX_STEPS, MAX_DELAY_MS).
export const MAX_STEPS = 8
export const MAX_DELAY_MS = 300_000
// model.rs CHATBOX_MAX, MAX_TOY_PULSE_MS.
export const CHATBOX_MAX = 144
export const MAX_TOY_PULSE_MS = 60_000
// model.rs MAX_TOY_PATTERN_MS: a pattern step that isn't held.
export const MAX_TOY_PATTERN_MS = 600_000

export type ToyRunType = ToyRun['type']

// How a Toy step drives its toys (model.rs ToyRun).
export const TOY_RUNS: Record<ToyRunType, { label: string; description: string; runs: Runs }> = {
  pulse: { label: 'Pulse', description: 'At this level for a moment, then off.', runs: 'moment' },
  ramp: { label: 'Ramp', description: 'Fades from one level to another, and stays there.', runs: 'moment' },
  hold: { label: 'Hold', description: 'At this level while the condition is true, then off.', runs: 'state' },
  follow: { label: 'Follow', description: 'Follows the value, mapped onto a range.', runs: 'follow' }
}

export const toyRunsFor = (condition: ConditionType): ToyRunType[] =>
  (Object.keys(TOY_RUNS) as ToyRunType[]).filter((type) => TOY_RUNS[type].runs === runsFor(condition))

export const defaultToyRun = (type: ToyRunType): ToyRun => {
  switch (type) {
    case 'pulse':
      return { type, level: 0.6, ms: 2000 }
    case 'ramp':
      return { type, from: 0, to: 1, ms: 5000 }
    case 'hold':
      return { type, level: 0.6 }
    case 'follow':
      return { type, min: 0, max: 1 }
  }
}

// model.rs format_duration: 0.5s, 2s, 1m 30s.
const chatboxDuration = (ms: number): string => {
  if (ms >= 60_000) {
    const seconds = Math.round(ms / 1000)
    return seconds % 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds / 60}m`
  }
  return `${Math.round(ms / 100) / 10}s`
}

// What an output step with "Send to chatbox" posts (model.rs chatbox_text): when it starts, then
// when a toggle, hold or Off switches it off.
export const outputChatboxMessages = (output: OutputAction, label: string): string[] => {
  switch (output.type) {
    case 'pulse':
      return [
        `${label} activated for ${chatboxDuration(output.onMs)}${output.count > 1 ? `, ${output.count} times` : ''}`
      ]
    case 'hold':
    case 'toggle':
      return [`${label} activated`, `${label} turned off`]
    case 'off':
      return [`${label} turned off`]
    case 'follow':
      return []
  }
}

export const conditionsFor = (valueType: ParameterValueType): ConditionType[] =>
  (Object.keys(CONDITIONS) as ConditionType[]).filter(
    (type) => CONDITIONS[type].valueType === valueType
  )

export const actionsFor = (condition: ConditionType): OutputActionType[] =>
  (Object.keys(OUTPUT_ACTIONS) as OutputActionType[]).filter((type) =>
    OUTPUT_ACTIONS[type].fits(condition)
  )

export const parameterActionsFor = (
  condition: ConditionType,
  valueType: ParameterValueType
): ParameterActionType[] =>
  (Object.keys(PARAMETER_ACTIONS) as ParameterActionType[]).filter(
    (type) =>
      PARAMETER_ACTIONS[type].fits(condition) &&
      PARAMETER_ACTIONS[type].valueTypes.includes(valueType)
  )

export type ControlRunType = ControlRun['type']
// What kind of trigger edge a step runs on (model.rs `Runs`).
export type Runs = 'moment' | 'state' | 'follow'

export const runsFor = (condition: ConditionType): Runs =>
  CONDITIONS[condition].moment ? 'moment' : condition === 'any' ? 'follow' : 'state'

// The ways to run a control, and the control types each fits (model.rs `run_fits`).
export const CONTROL_RUNS: Record<
  ControlRunType,
  { label: string; description: string; runs: Runs; controlTypes: ControlTypes[] }
> = {
  set: {
    label: 'Set',
    description: 'Sets it, the way a viewer would.',
    runs: 'moment',
    controlTypes: [
      'boolean',
      'boolean-group',
      'boolean-enum',
      'enum',
      'step-enum',
      'slider',
      'intiface-toy',
      'intiface-pattern'
    ]
  },
  toggle: {
    label: 'Toggle',
    description: 'Flips it on or off.',
    runs: 'moment',
    controlTypes: ['boolean', 'boolean-group']
  },
  pulse: {
    label: 'Pulse',
    description: 'The toy at this intensity for a moment, then off.',
    runs: 'moment',
    controlTypes: ['intiface-toy']
  },
  press: {
    label: 'Press',
    description: 'Presses it once.',
    runs: 'moment',
    controlTypes: ['preset', 'open-shock-shocker', 'open-shock-fixed', 'open-shock-choice', 'button']
  },
  hold: {
    label: 'Hold',
    description: 'This while the condition is true, then back to what it was.',
    runs: 'state',
    controlTypes: [
      'boolean',
      'boolean-group',
      'enum',
      'step-enum',
      'slider',
      'intiface-toy',
      'intiface-pattern'
    ]
  },
  follow: {
    label: 'Follow',
    description: 'Follows the value, mapped onto a range.',
    runs: 'follow',
    controlTypes: ['slider', 'intiface-toy']
  }
}

export const controlRunsFor = (condition: ConditionType, controlType: string): ControlRunType[] =>
  (Object.keys(CONTROL_RUNS) as ControlRunType[]).filter(
    (type) =>
      CONTROL_RUNS[type].runs === runsFor(condition) &&
      CONTROL_RUNS[type].controlTypes.includes(controlType as ControlTypes)
  )

export const stepRuns = (step: AutomationAction): Runs => {
  switch (step.kind) {
    case 'board-output':
      return step.output.type === 'hold'
        ? 'state'
        : step.output.type === 'follow'
          ? 'follow'
          : 'moment'
    case 'avatar-parameter':
      return step.set.type === 'hold' ? 'state' : step.set.type === 'follow' ? 'follow' : 'moment'
    case 'control':
      return CONTROL_RUNS[step.run.type].runs
    case 'profile':
    case 'toy-pattern':
      return step.whileHeld ? 'state' : 'moment'
    case 'toy':
      return TOY_RUNS[step.run.type].runs
    default:
      return 'moment'
  }
}

// Whether a step can run on this condition: moments, states and follows each take their own.
export const stepFits = (step: AutomationAction, condition: ConditionType): boolean => {
  if (
    step.kind === 'avatar-parameter' &&
    !PARAMETER_ACTIONS[step.set.type].valueTypes.includes(step.valueType)
  )
    return false
  return stepRuns(step) === runsFor(condition)
}

// Follows run on every change, so they can't wait.
export const stepCanWait = (step: AutomationAction): boolean => stepRuns(step) !== 'follow'

// The kinds of step that have something to do on this condition.
export const STEP_KINDS: Record<
  AutomationStep['kind'],
  { label: string; description: string; icon: string; runs: Runs[] }
> = {
  'avatar-parameter': {
    label: 'Avatar parameter',
    description: "Set one of your avatar's own parameters.",
    icon: 'i-lucide-sliders-horizontal',
    runs: ['moment', 'state', 'follow']
  },
  control: {
    label: 'Control',
    description: 'Run one of your controls, toys included.',
    icon: 'i-lucide-gamepad-2',
    runs: ['moment', 'state', 'follow']
  },
  'board-output': {
    label: 'ESP32 output',
    description: 'Switch something wired to one of your boards.',
    icon: 'i-lucide-cpu',
    runs: ['moment', 'state', 'follow']
  },
  profile: {
    label: 'Profile',
    description: 'Switch to another profile.',
    icon: 'i-lucide-shield',
    runs: ['moment', 'state']
  },
  chatbox: {
    label: 'Chatbox',
    description: 'Post a message to the VRChat chatbox.',
    icon: 'i-lucide-message-square',
    runs: ['moment']
  },
  'stop-everything': {
    label: 'Stop everything',
    description: 'Same as the button in the top bar.',
    icon: 'i-lucide-octagon-x',
    runs: ['moment']
  },
  'leash-enabled': {
    label: 'Leash',
    description: 'Turn Leash moves me on or off.',
    icon: 'i-tkosc-collar',
    runs: ['moment']
  },
  'voice-fx': {
    label: 'Voice effect',
    description: 'Put an effect on your voice, or take it off.',
    icon: 'i-lucide-audio-lines',
    runs: ['moment']
  },
  'bhaptics-pulse': {
    label: 'bHaptics pulse',
    description: 'Play motors of your vest, head or arms for a moment.',
    icon: 'i-lucide-shirt',
    runs: ['moment']
  },
  'bhaptics-effect': {
    label: 'bHaptics effect',
    description: 'Play a heartbeat, rain or a sweep on your gear.',
    icon: 'i-lucide-audio-waveform',
    runs: ['moment']
  },
  'owo-sensation': {
    label: 'OWO sensation',
    description: 'Fire muscles of your OWO Skin with a tap, pulse, punch or heartbeat.',
    icon: 'i-lucide-zap',
    runs: ['moment']
  },
  toy: {
    label: 'Toy',
    description: 'Run your toys straight from Intiface, on any avatar, no control needed.',
    icon: 'i-lucide-vibrate',
    runs: ['moment', 'state', 'follow']
  },
  'toy-pattern': {
    label: 'Play pattern',
    description: 'Play a built-in or saved pattern on your toys.',
    icon: 'i-lucide-audio-lines',
    runs: ['moment', 'state']
  },
  'stop-toys': {
    label: 'Stop toys',
    description: 'Stop every toy and pattern, without pausing anything else.',
    icon: 'i-lucide-circle-stop',
    runs: ['moment']
  },
  'automation-enabled': {
    label: 'Automation on/off',
    description: 'Turn another automation on or off, e.g. for a mode.',
    icon: 'i-lucide-toggle-right',
    runs: ['moment']
  },
  'vr-toast': {
    label: 'VR message',
    description: 'Show a message in VR, through your overlay.',
    icon: 'i-lucide-message-circle',
    runs: ['moment']
  },
  'one-of': {
    label: 'One of these',
    description: 'Do one of a few things, picked at random each time.',
    icon: 'i-lucide-dices',
    runs: ['moment']
  },
  'osc-message': {
    label: 'OSC message',
    description: 'Advanced: send any OSC address to VRChat, like /input/Jump. Nothing checks it.',
    icon: 'i-lucide-terminal',
    runs: ['moment']
  }
}

// What chatbox and VR messages can fill in (model.rs PLACEHOLDERS).
export const PLACEHOLDER_HINT = 'Can say {viewer}, {control} and {value} (the last viewer command) and {avatar}.'
export const MAX_ONE_OF = 6

// What starts an automation, as an icon for the editor and the sentence.
export const triggerIcon = (when: AutomationTrigger): string => {
  switch (when.kind) {
    case 'avatar-parameter':
      return 'i-lucide-person-standing'
    case 'avatar-changed':
      return 'i-lucide-repeat'
    case 'leash':
      return 'i-tkosc-collar'
    case 'voice-fx':
      return 'i-lucide-audio-lines'
    case 'app-event':
      return when.event.type === 'resumed' ? 'i-lucide-power' : when.event.type === 'stopped' ? 'i-lucide-octagon-x' : 'i-lucide-users'
    case 'every':
      return 'i-lucide-timer'
    case 'toy-event':
      return 'i-lucide-vibrate'
    case 'board-event':
      return 'i-lucide-cpu'
    case 'shock-sent':
    case 'shock-received':
      return 'i-lucide-zap'
    case 'touch':
      return 'i-lucide-hand'
    case 'after-automation':
      return 'i-lucide-link'
  }
}

// How long a step keeps running after it starts (model.rs busy_ms), 0 for at once, null for
// holds and follows, which last until the trigger ends.
export const stepBusyMs = (step: AutomationAction): number | null => {
  if (stepRuns(step) !== 'moment') return null
  switch (step.kind) {
    case 'control':
      return step.run.type === 'pulse' ? step.run.ms : 0
    case 'board-output':
      return step.output.type === 'pulse' ? step.output.onMs * step.output.count + step.output.offMs * (step.output.count - 1) : 0
    case 'bhaptics-pulse':
      return step.ms
    case 'toy':
      return step.run.type === 'pulse' || step.run.type === 'ramp' ? step.run.ms : 0
    case 'toy-pattern':
      return step.ms
    case 'one-of':
      return Math.max(0, ...step.options.map((option) => stepBusyMs(option) ?? 0))
    default:
      return 0
  }
}

// When each step starts after the trigger (model.rs step_starts).
export const stepStarts = (steps: AutomationStep[]): number[] => {
  let previousEnd = 0
  return steps.map((step) => {
    const start = step.afterPrevious ? previousEnd + step.delayMs : step.delayMs
    previousEnd = start + (stepBusyMs(step) ?? 0)
    return start
  })
}

export const TOY_EVENTS: Record<ToyEvent, string> = {
  connected: 'A toy connects',
  disconnected: 'A toy disconnects',
  'battery-low': "A toy's battery runs low"
}

// What Stop everything turning on can still do: say so in the chatbox (model.rs validate).
export const STOPPED_STEP: AutomationStep = { kind: 'chatbox', text: 'Stop everything is on', delayMs: 0 }

// Minutes of the day as 22:00.
export const formatClock = (minute: number): string =>
  `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`

export const parseClock = (text: string): number | null => {
  const match = /^(\d{1,2}):(\d{2})$/.exec(text.trim())
  if (!match) return null
  const minute = Number(match[1]) * 60 + Number(match[2])
  return Number(match[1]) < 24 && Number(match[2]) < 60 ? minute : null
}

// 0 = Monday, as model.rs Now counts.
export const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

// Longest gap of an "every" trigger (model.rs MAX_EVERY_MINUTES).
export const MAX_EVERY_MINUTES = 24 * 60

export const formatMinutes = (minutes: number): string =>
  minutes % 60 === 0 ? `${minutes / 60} h` : minutes > 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes} min`

// `live` leaves out the kinds of an add-on that's off (see useAddons).
export const stepKindsFor = (condition: ConditionType, live: (kind: AutomationStep['kind']) => boolean = () => true): AutomationStep['kind'][] =>
  (Object.keys(STEP_KINDS) as AutomationStep['kind'][]).filter((kind) =>
    STEP_KINDS[kind].runs.includes(runsFor(condition)) && live(kind)
  )

export const defaultCondition = (type: ConditionType): ParameterCondition => {
  switch (type) {
    case 'becomes':
    case 'is':
      return { type, value: 1 }
    case 'rises-above':
    case 'is-above':
    case 'falls-below':
      return { type, value: 0.5 }
    case 'is-between':
      return { type, min: 0.25, max: 0.75 }
    case 'taps':
      return { type, count: 2, withinMs: 1000 }
    case 'stops-changing':
      return { type, ms: 1000 }
    default:
      return { type }
  }
}

export const defaultOutput = (type: OutputActionType): OutputAction => {
  switch (type) {
    case 'pulse':
      return { type, onMs: 1000, offMs: 500, count: 1 }
    case 'follow':
      return { type, min: 0, max: 1 }
    default:
      return { type }
  }
}

// A value that fits the parameter's type: Bools are 0/1, Ints 0–255, Floats -1 to 1.
export const defaultParameterAction = (
  type: ParameterActionType,
  valueType: ParameterValueType
): ParameterAction => {
  switch (type) {
    case 'set':
    case 'hold':
      return { type, value: 1 }
    case 'follow':
      return { type, min: 0, max: 1 }
    case 'add':
      return valueType === 'Float' ? { type, amount: 0.1 } : { type, amount: 1 }
    default:
      return valueType === 'Bool' ? { type } : { type: 'set', value: 1 }
  }
}

export const newBoardStep = (condition: ConditionType): AutomationStep => ({
  kind: 'board-output',
  boardId: '',
  pin: -1,
  output: defaultOutput(actionsFor(condition)[0]!),
  delayMs: 0
})

export const newParameterStep = (condition: ConditionType): AutomationStep => ({
  kind: 'avatar-parameter',
  parameter: '',
  valueType: 'Bool',
  set: defaultParameterAction(parameterActionsFor(condition, 'Bool')[0] ?? 'follow', 'Bool'),
  delayMs: 0
})

// A value that fits the control: on for toggles, the first option or pattern, half for sliders.
export const defaultControlValue = (
  control: ControlType | undefined
): boolean | number | string => {
  switch (control?.type) {
    case 'boolean':
    case 'boolean-group':
      return true
    case 'slider':
    case 'intiface-toy':
      return 0.5
    case 'intiface-pattern':
      return control.allowedPatterns[0]?.id ?? 'off'
    default:
      return 0
  }
}

export const defaultControlRun = (
  type: ControlRunType,
  control: ControlType | undefined
): ControlRun => {
  switch (type) {
    case 'set':
    case 'hold':
      return { type, value: defaultControlValue(control) }
    case 'pulse':
      return { type, value: 0.5, ms: 2000 }
    case 'follow':
      return { type, min: 0, max: 1 }
    default:
      return { type }
  }
}

export const newStep = (kind: AutomationStep['kind'], condition: ConditionType): AutomationStep => {
  switch (kind) {
    case 'board-output':
      return newBoardStep(condition)
    case 'avatar-parameter':
      return newParameterStep(condition)
    case 'control':
      return {
        kind,
        groupId: '',
        controlId: '',
        controlType: '',
        run: { type: 'press' },
        delayMs: 0
      }
    case 'profile':
      return { kind, profileId: null, whileHeld: runsFor(condition) === 'state', delayMs: 0 }
    case 'chatbox':
      return { kind, text: '', delayMs: 0 }
    case 'leash-enabled':
      return { kind, enabled: false, delayMs: 0 }
    case 'voice-fx':
      return { kind, run: 'on', effect: null, level: 0.7, seconds: 30, delayMs: 0 }
    case 'bhaptics-pulse':
      return { kind, position: 'VestFront', motors: [], intensity: 0.6, ms: 1000, delayMs: 0 }
    case 'bhaptics-effect':
      return { kind, effect: 'heartbeat', positions: ['VestFront', 'VestBack'], intensity: 0.6, delayMs: 0 }
    case 'owo-sensation':
      return { kind, sensation: 'tap', muscles: ['PectoralR', 'PectoralL'], intensity: 0.3, delayMs: 0 }
    case 'toy':
      return { kind, toys: [], run: defaultToyRun(toyRunsFor(condition)[0] ?? 'pulse'), delayMs: 0 }
    case 'toy-pattern':
      return { kind, toys: [], patternId: 'wave', ms: 10_000, whileHeld: runsFor(condition) === 'state', delayMs: 0 }
    case 'automation-enabled':
      return { kind, automationId: '', enabled: true, delayMs: 0 }
    case 'vr-toast':
      return { kind, text: '', delayMs: 0 }
    case 'one-of':
      return { kind, options: [{ kind: 'chatbox', text: '' }, { kind: 'chatbox', text: '' }], delayMs: 0 }
    case 'osc-message':
      return { kind, address: '/input/Jump', value: true, delayMs: 0 }
    default:
      return { kind, delayMs: 0 }
  }
}

// The same kind of step, changed to fit a new condition. Steps that can't fit any more are
// left as they are; the editor says what's wrong with them.
export const fitStep = (
  step: AutomationStep,
  condition: ConditionType,
  control?: ControlType
): AutomationStep => {
  const delayMs = runsFor(condition) === 'follow' ? 0 : step.delayMs
  if (stepFits(step, condition)) return { ...step, delayMs }

  switch (step.kind) {
    case 'board-output': {
      const output = defaultOutput(actionsFor(condition)[0]!)
      // Follow can't post to the chatbox.
      return { ...step, output, chatbox: output.type !== 'follow' && step.chatbox, delayMs }
    }
    case 'avatar-parameter': {
      const types = parameterActionsFor(condition, step.valueType)
      // A follow needs a Float: anything else starts over.
      if (!types.length) return newParameterStep(condition)
      return { ...step, set: defaultParameterAction(types[0]!, step.valueType), delayMs }
    }
    case 'control': {
      const types = controlRunsFor(condition, step.controlType)
      return types.length ? { ...step, run: defaultControlRun(types[0]!, control), delayMs } : step
    }
    case 'profile':
    case 'toy-pattern':
      return runsFor(condition) === 'follow'
        ? step
        : { ...step, whileHeld: runsFor(condition) === 'state', delayMs }
    case 'toy':
      return { ...step, run: defaultToyRun(toyRunsFor(condition)[0]!), delayMs }
    default:
      return step
  }
}

// Keeps every step valid after the trigger changes: a hold can't follow a moment, and so on.
export const fitStepsToTrigger = (automation: Automation): void => {
  const condition = triggerCondition(automation.when)
  automation.then = automation.then.map((step) => fitStep(step, condition))
}

// Points an avatar-parameter trigger at another parameter. A condition of the wrong type starts
// over, and an automation without a name takes the parameter's.
export const setTriggerParameter = (automation: Automation, address: string, valueType: ParameterValueType): void => {
  const { when } = automation
  if (when.kind !== 'avatar-parameter') return
  when.parameter = address
  when.valueType = valueType
  if (CONDITIONS[when.condition.type].valueType !== valueType) {
    when.condition = defaultCondition(conditionsFor(valueType)[0]!)
    when.heldMs = 0
    when.also = undefined
  }
  // It can't also listen to itself.
  if (when.also?.includes(address)) when.also = when.also.filter((a) => a !== address)
  if (!automation.name) automation.name = parameterName(address)
  fitStepsToTrigger(automation)
}

export const parameterName = (address: string): string =>
  address.replace(/^\/avatar\/parameters\//, '')

// What a parameter probably is, from the naming conventions of common avatar tools.
const PHYSBONE_SUFFIXES: Record<string, string> = {
  _IsGrabbed: 'PhysBone grabbed',
  _IsPosed: 'PhysBone posed',
  _Angle: 'PhysBone angle',
  _Stretch: 'PhysBone stretch',
  _Squish: 'PhysBone squish'
}

export const parameterFamily = (address: string): string | null => {
  const name = parameterName(address)
  if (name.startsWith('VFH/')) return 'VRCFury Haptics'
  if (name.startsWith('OGB/')) return 'OSC Goes Brrr'
  if (name.startsWith('bOSC/') || name.startsWith('bOSC_v1_') || name.startsWith('bHapticsOSC_') || name.startsWith('bHaptics_')) return 'bHaptics'
  if (name.startsWith('owo_suit_') || name === 'owo_intensity') return 'OWO'
  const suffix = Object.keys(PHYSBONE_SUFFIXES).find((s) => name.endsWith(s))
  return suffix ? PHYSBONE_SUFFIXES[suffix]! : null
}

// For a state condition: whether a value satisfies it right now (model.rs `Condition::holds`).
// Moments are edges, so they have no "right now".
export const conditionHolds = (condition: ParameterCondition, value: number): boolean | null => {
  switch (condition.type) {
    case 'is-on':
      return value >= 0.5
    case 'is':
      return Math.round(value) === Math.round(condition.value)
    case 'is-above':
      return value > condition.value
    case 'is-between':
      return value >= condition.min && value <= condition.max
    default:
      return null
  }
}

// ESP32 timings are always shown in milliseconds, like the board itself counts them.
export const formatMs = (ms: number): string => `${Math.round(ms)} ms`

const formatValue = (value: number, valueType: ParameterValueType): string =>
  valueType === 'Bool' ? (value ? 'on' : 'off') : String(value)

// Seconds when it's a round number of them, like "held for 2 s".
const formatSeconds = (ms: number): string => (ms % 1000 === 0 ? `${ms / 1000} s` : formatMs(ms))

export type AppEventType = AppEvent['type']

export const APP_EVENTS: Record<AppEventType, { label: string; description: string }> = {
  'viewer-command': {
    label: 'A viewer uses a control',
    description: 'On the share page: a control you pick, any shock, or anything.'
  },
  'viewer-joined': { label: 'A viewer joins', description: 'Someone opens your share page.' },
  'first-viewer': {
    label: 'First viewer joins',
    description: 'Your share page goes from nobody to someone.'
  },
  'last-viewer-left': {
    label: 'Last viewer leaves',
    description: 'Nobody is on your share page any more.'
  },
  resumed: { label: 'Controls resume', description: 'You turn Stop everything off again.' },
  'viewer-held-back': { label: 'A viewer is held back', description: 'A lock, a limit or a cooldown stopped their command.' },
  stopped: { label: 'Stop everything turns on', description: 'Only the chatbox can still say something.' }
}

export const LEASH_EVENTS: Record<LeashEvent, { label: string; description: string }> = {
  grabbed: { label: 'Grabbed', description: 'Someone grabs a leash that moves you.' },
  running: { label: 'Pulled to running', description: 'The leash is pulled past the run point.' },
  released: { label: 'Let go', description: 'Nobody holds the leash any more.' }
}

export const VOICE_FX_EVENTS: Record<VoiceFxEvent, { label: string; description: string }> = {
  on: { label: 'Turns on', description: 'An effect goes on your voice.' },
  off: { label: 'Turns off', description: 'Your voice is clean again.' },
  changed: { label: 'Effect changes', description: 'Another effect takes over while one plays.' }
}

export const VOICE_FX_STARTERS: Record<VoiceFxStarter, string> = {
  you: 'You',
  avatar: 'Your avatar',
  viewer: 'A viewer',
  automation: 'An automation',
  mouth: 'The mouth socket'
}

export const describeVoiceFxWhen = (when: VoiceFxTrigger): string =>
  `a voice effect ${when.event === 'on' ? 'turns on' : when.event === 'off' ? 'turns off' : 'changes'}${when.source ? `, started by ${VOICE_FX_STARTERS[when.source].toLowerCase()}` : ''}`

export const describeVoiceFxStep = (step: VoiceFxAction): string => {
  if (step.run === 'off') return 'turn the voice effect off'

  const effect = step.effect ? voiceFxEffect(step.effect).label : 'the default voice effect'

  return `${step.run === 'toggle' ? 'toggle' : 'turn on'} ${effect} at ${Math.round(step.level * 100)}%${step.seconds ? ` for ${step.seconds} s` : ''}`
}

const describeEvent = (event: AppEvent, context?: DescribeContext): string => {
  if (event.type !== 'viewer-command') return APP_EVENTS[event.type].label.toLowerCase()
  if (event.controlType === 'open-shock-shocker' && !event.controlId)
    return 'a viewer sends a shock'
  if (!event.controlId) return 'a viewer uses a control'
  return `a viewer uses ${context?.controlName?.(event.controlId) ?? 'a control'}`
}

export const describeWhen = (when: AutomationTrigger, context?: DescribeContext): string => {
  if (when.kind === 'app-event') return describeEvent(when.event, context)
  if (when.kind === 'leash') return `the leash is ${when.event === 'running' ? 'pulled to running' : when.event === 'released' ? 'let go' : 'grabbed'}`
  if (when.kind === 'voice-fx') return describeVoiceFxWhen(when)
  if (when.kind === 'every') return `every ${formatMinutes(when.minutes)}`
  if (when.kind === 'toy-event') return TOY_EVENTS[when.event].toLowerCase()
  if (when.kind === 'board-event') return `${when.boardId ? (context?.boards.find((b) => b.id === when.boardId)?.name ?? 'a board') : 'a board'} goes ${when.event}`
  if (when.kind === 'shock-sent') return 'a shock goes out'
  if (when.kind === 'shock-received') return 'another app sends a shock'
  if (when.kind === 'touch') return `avatar touch ${when.event === 'starts' ? 'starts' : 'stops'}`
  if (when.kind === 'after-automation') return `${context?.automationName?.(when.automationId) ?? 'another automation'} ${when.whenStops ? 'stops' : 'runs'}`
  if (when.kind === 'avatar-changed')
    return when.avatarId ? `you wear ${when.avatarName ?? 'an avatar'}` : 'you change avatar'
  const condition = CONDITIONS[when.condition.type]
  const c = when.condition
  const value =
    'value' in c
      ? ` ${c.value}`
      : c.type === 'is-between'
        ? ` ${c.min}–${c.max}`
        : c.type === 'taps'
          ? ` ${c.count}× in ${formatMs(c.withinMs)}`
          : c.type === 'stops-changing'
            ? ` for ${formatMs(c.ms)}`
            : ''
  const held = when.heldMs ? ` for ${formatSeconds(when.heldMs)}` : ''
  return `${parameterName(when.parameter)} ${condition.label.toLowerCase()}${value}${held}`
}

// What the steps have to fit: an avatar change is a moment, like a parameter turning on.
// App events and avatar changes are moments.
export const triggerCondition = (when: AutomationTrigger): ConditionType =>
  when.kind === 'avatar-parameter' ? when.condition.type : 'turns-on'

// Longest "held for" (model.rs MAX_HELD_MS).
export const MAX_HELD_MS = 60_000

export const describeOutputAction = (output: OutputAction): string => {
  switch (output.type) {
    case 'pulse':
      return output.count > 1
        ? `pulse ${formatMs(output.onMs)} × ${output.count}`
        : `pulse ${formatMs(output.onMs)}`
    case 'follow':
      return `dim ${Math.round(output.min * 100)}–${Math.round(output.max * 100)} %`
    default:
      return OUTPUT_ACTIONS[output.type].label.toLowerCase()
  }
}

// "Fan (Desk board)", or what's left of it when the board or output is gone.
export const describeTarget = (action: BoardOutputAction, boards: Board[]): string => {
  const board = boards.find((b) => b.id === action.boardId)
  const output = board?.config?.find((o) => o.pin === action.pin)
  if (!board) return `GPIO ${action.pin} (removed board)`
  return output ? `${output.label} (${board.name})` : `GPIO ${action.pin} (${board.name})`
}

export const describeParameterAction = (action: AvatarParameterAction): string => {
  const name = parameterName(action.parameter)
  switch (action.set.type) {
    case 'set':
      return `${name}: set ${formatValue(action.set.value, action.valueType)}`
    case 'hold':
      return `${name}: ${formatValue(action.set.value, action.valueType)} while held`
    case 'follow':
      return `${name}: follow ${action.set.min} to ${action.set.max}`
    case 'add':
      return `${name}: ${action.set.amount > 0 ? '+' : ''}${action.set.amount}`
    default:
      return `${name}: toggle`
  }
}

// Names the steps point at. Controls and profiles are only known for the worn avatar.
export interface DescribeContext {
  boards: Board[]
  controlName?: (controlId: string) => string | undefined
  profileName?: (id: string) => string | undefined
  // For the sentence (automationSentence.ts): a control by id, and the control that drives a
  // parameter, which names it and its options.
  control?: (controlId: string) => ControlType | undefined
  controlForParameter?: (address: string) => ControlType | undefined
  // A built-in or saved toy pattern's name.
  patternName?: (id: string) => string | undefined
  automationName?: (id: string) => string | undefined
  groupName?: (id: string) => string | undefined
}

const describeControlRun = (run: ControlRun): string => {
  switch (run.type) {
    case 'pulse':
      return `pulse ${Math.round(run.value * 100)} % for ${formatMs(run.ms)}`
    case 'follow':
      return `follow ${Math.round(run.min * 100)}–${Math.round(run.max * 100)} %`
    default:
      return CONTROL_RUNS[run.type].label.toLowerCase()
  }
}

// The toys a step drives, by name; none picked means every toy connected.
export const toysLabel = (toys: { deviceName: string }[]): string =>
  toys.length ? [...new Set(toys.map((toy) => toy.deviceName))].join(', ') : 'all toys'

const describeToyRun = (run: ToyRun): string => {
  const pct = (level: number): string => `${Math.round(level * 100)} %`
  switch (run.type) {
    case 'pulse':
      return `pulse ${pct(run.level)} for ${formatMs(run.ms)}`
    case 'hold':
      return `hold ${pct(run.level)}`
    case 'follow':
      return `follow ${pct(run.min)}–${pct(run.max)}`
    case 'ramp':
      return `ramp ${pct(run.from)}–${pct(run.to)} over ${formatMs(run.ms)}`
  }
}

export const describeStep = (step: AutomationStep, context: DescribeContext): string => {
  let what: string
  switch (step.kind) {
    case 'board-output':
      what = `${describeTarget(step, context.boards)}: ${describeOutputAction(step.output)}`
      break
    case 'avatar-parameter':
      what = describeParameterAction(step)
      break
    case 'control':
      what = `${context.controlName?.(step.controlId) ?? 'a control'}: ${describeControlRun(step.run)}`
      break
    case 'profile': {
      const name = step.profileId
        ? (context.profileName?.(step.profileId) ?? 'a profile')
        : 'No profile'
      what = step.whileHeld ? `${name} while held` : `switch to ${name}`
      break
    }
    case 'chatbox':
      what = `chatbox "${step.text}"`
      break
    case 'leash-enabled':
      what = step.enabled ? 'turn the leash on' : 'turn the leash off'
      break
    case 'voice-fx':
      what = describeVoiceFxStep(step)
      break
    case 'bhaptics-pulse':
      what = `bHaptics ${BHAPTICS_LAYOUT[step.position].label.toLowerCase()} at ${Math.round(step.intensity * 100)}% for ${formatMs(step.ms)}`
      break
    case 'bhaptics-effect':
      what = `bHaptics ${BHAPTICS_EFFECTS.find((e) => e.id === step.effect)?.label.toLowerCase() ?? 'effect'}`
      break
    case 'owo-sensation':
      what = `OWO ${OWO_SENSATIONS.find((s) => s.id === step.sensation)?.label.toLowerCase() ?? 'sensation'} at ${Math.round(step.intensity * 100)}%`
      break
    case 'toy':
      what = `${toysLabel(step.toys)}: ${describeToyRun(step.run)}`
      break
    case 'toy-pattern':
      what = `${toysLabel(step.toys)}: pattern ${context.patternName?.(step.patternId) ?? step.patternId}${step.whileHeld ? ' while held' : ` for ${formatMs(step.ms)}`}`
      break
    case 'stop-toys':
      what = 'stop toys'
      break
    case 'automation-enabled':
      what = `turn ${context.automationName?.(step.automationId) ?? 'an automation'} ${step.enabled ? 'on' : 'off'}`
      break
    case 'vr-toast':
      what = `VR message "${step.text}"`
      break
    case 'one-of':
      what = `one of: ${step.options.map((option) => describeStep({ ...option, delayMs: 0 }, context)).join(' / ')}`
      break
    case 'osc-message':
      what = `OSC ${step.address} ${String(step.value)}`
      break
    default:
      what = 'stop everything'
  }
  return step.delayMs ? `after ${formatMs(step.delayMs)}, ${what}` : what
}

// Conditions an "only if" can check: states only.
export const GUARD_CONDITIONS: ConditionType[] = ['is-on', 'is', 'is-above', 'is-between']

export const MAX_GUARDS = 4

export const describeGuard = (guard: AutomationGuard, context: DescribeContext): string => {
  switch (guard.kind) {
    case 'parameter': {
      const value = 'value' in guard.condition ? ` ${guard.condition.value}` : ''
      const verb =
        guard.condition.type === 'is-on'
          ? 'is on'
          : guard.condition.type === 'is'
            ? 'is'
            : 'is above'
      return `${parameterName(guard.parameter)} ${guard.not ? verb.replace(/^is/, "isn't") : verb}${value}`
    }
    case 'profile':
      return guard.profileId
        ? `${context.profileName?.(guard.profileId) ?? 'a profile'} is active`
        : 'no profile is active'
    case 'time':
      return `it's ${formatClock(guard.from)}–${formatClock(guard.to)}${guard.days.length ? ` on ${guard.days.map((d) => WEEKDAYS[d]).join(', ')}` : ''}`
    case 'wearing':
      return `you ${guard.not ? "aren't" : 'are'} wearing ${guard.avatarName}`
    case 'chance':
      return `a ${guard.percent} % chance`
    case 'viewer-group':
      return `the viewer ${guard.not ? "isn't" : 'is'} in ${context.groupName?.(guard.groupId) ?? 'a group'}`
    case 'toys-connected':
      return guard.connected ? 'a toy is connected' : 'no toy is connected'
    case 'board-online':
      return `${context.boards.find((b) => b.id === guard.boardId)?.name ?? 'a board'} is ${guard.online ? 'online' : 'offline'}`
    case 'automation-running':
      return `${context.automationName?.(guard.automationId) ?? 'another automation'} is ${guard.running ? '' : 'not '}running`
    default:
      return !guard.online ? 'nobody is watching' : (guard.atLeast ?? 0) > 1 ? `at least ${guard.atLeast} viewers are on` : 'viewers are on'
  }
}

export const describe = (automation: Automation, context: DescribeContext): string => {
  const onlyIf = automation.onlyIf.length
    ? `, only if ${automation.onlyIf.map((g) => describeGuard(g, context)).join(automation.onlyIfAny ? ' or ' : ' and ')}`
    : ''
  return `When ${describeWhen(automation.when, context)}${onlyIf} → ${automation.then.map((step) => describeStep(step, context)).join(' · ')}`
}

export const newAutomation = (avatarId: string, avatarName: string): Automation => ({
  id: crypto.randomUUID(),
  name: '',
  enabled: true,
  when: {
    kind: 'avatar-parameter',
    avatarId,
    avatarName,
    parameter: '',
    valueType: 'Bool',
    condition: { type: 'turns-on' },
    anyAvatar: false,
    heldMs: 0
  },
  then: [newStep('avatar-parameter', 'turns-on')],
  cooldownMs: 0,
  retrigger: 'restart',
  onlyIf: []
})
