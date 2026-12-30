// Control-definition domain model, shared by the desktop client (authoring) and the server's
// viewer page (read-only rendering) and Nitro relay routes.
//
// Bug fix vs. the two previously-duplicated `controls.d.ts` copies: 'boolean-enum' was missing
// from `ControlTypes`/implied by `ControlType`, even though `BooleanEnumControl` and every
// dispatcher (`Control.vue`) already handled it at runtime.
export type ControlTypes =
  | 'boolean'
  | 'boolean-group'
  | 'boolean-enum'
  | 'enum'
  | 'slider'
  | 'step-enum'
  | 'button'
  | 'open-shock-shocker'
  | 'open-shock-fixed'
  | 'open-shock-choice'
  | 'open-shock-hold'
  | 'intiface-toy'
  | 'intiface-pattern'
  | 'preset'
  | 'bhaptics'
  | 'owo'
  | 'voice-fx'

// Nuxt UI's default semantic color palette - Badge/etc. accept any of these as `color`.
export type UiColor = 'primary' | 'secondary' | 'success' | 'info' | 'warning' | 'error' | 'neutral'

// Single source of truth for how a control type is presented outside its own editor - the type
// picker (ControlModal's "Type" select) and the client logs viewer (ClientLogsModal) both read
// from this instead of keeping their own copies, so a badge always matches the name the control
// was created under. One color per type used to mean every badge was distinguishable at a glance,
// but all 7 of Nuxt UI's semantic colors are already spoken for - 'intiface-toy' reuses 'slider''s
// 'success' since it's functionally a slider under the hood, rather than adding a non-semantic
// color just to stay unique.
export const CONTROL_TYPE_LABELS: Record<ControlTypes, string> = {
  boolean: 'Toggle',
  'boolean-group': 'Toggle Group',
  'boolean-enum': 'Toggle Logic',
  enum: 'Enum',
  slider: 'Slider',
  'step-enum': 'Step Enum',
  button: 'Button',
  // Named for what each one does rather than the integration it belongs to - the type picker
  // already groups these under an "OpenShock"/"Intiface" heading (see ControlModal.vue), so
  // repeating the brand name in the label itself was redundant there.
  'open-shock-shocker': 'Shocker',
  'open-shock-fixed': 'Fixed Shocker',
  'open-shock-choice': 'Viewer Shocker',
  'open-shock-hold': 'Hold to Vibrate',
  'intiface-toy': 'Toy',
  'intiface-pattern': 'Toy Pattern',
  preset: 'Preset',
  bhaptics: 'bHaptics',
  owo: 'OWO',
  'voice-fx': 'Voice Effect'
}

export const CONTROL_TYPE_COLORS: Record<ControlTypes, UiColor> = {
  boolean: 'primary',
  'boolean-group': 'secondary',
  'boolean-enum': 'info',
  enum: 'warning',
  slider: 'success',
  'step-enum': 'neutral',
  // A toggle that switches itself back.
  button: 'primary',
  'open-shock-shocker': 'error',
  'open-shock-fixed': 'error',
  'open-shock-choice': 'error',
  'open-shock-hold': 'info',
  'intiface-toy': 'success',
  // Reuses 'enum''s 'warning' - it's a chip-picker built on the exact same UX, and we're already
  // out of unique semantic colors (see the comment above).
  'intiface-pattern': 'warning',
  // Reuses 'boolean-group''s 'secondary' - same reasoning, every semantic color is already spoken
  // for by something functionally closer to it than anything left over.
  preset: 'secondary',
  // A body to touch, like the toy it shares a color with.
  bhaptics: 'success',
  // Electrical, like the shocker.
  owo: 'error',
  // A switch with something to say about it, like Toggle Logic.
  'voice-fx': 'info'
}

// Every control type this build of shared-ui's Control.vue can render - derived from
// CONTROL_TYPE_LABELS (which the compiler already requires to have one entry per ControlTypes
// member) instead of a separately hand-maintained list, so it can't silently drift from what
// Control.vue's dispatch actually implements. The server reports this back to the desktop client
// on auth-success (see AuthSuccessMessage in protocol.ts) so the client can warn when a control
// type it just created is one the server (and therefore anyone on the browser viewer page, which
// renders using the server's own bundled shared-ui build) can't display yet.
export const KNOWN_CONTROL_TYPES: ControlTypes[] = Object.keys(CONTROL_TYPE_LABELS) as ControlTypes[]

// An AI assistant on the host's PC made it (the desktop app's MCP server), and the host hasn't
// kept or edited it yet: a draft.
export interface CreatedBy {
  assistant: string
  // Unix ms.
  at: number
}

export interface AiMark extends CreatedBy {
  action: 'created' | 'edited'
}

export interface BaseControl {
  id: string
  name: string
  icon?: string
  locked?: boolean
  // Distinct from `locked` (an admin choosing to lock a control): set when the control depends on
  // an external service (currently only OpenShock) that isn't configured/reachable, so it isn't
  // usable regardless of any lock group. Computed client-side (see useControls.ts) and enforced
  // host-side the same way `locked` is (see useWebsocketHost.ts).
  unavailable?: boolean
  // Why, when it's more specific than the control type's usual reason (see Control.vue), e.g. an
  // OpenShock control whose shocker hubs are all offline. Computed client-side like `unavailable`.
  unavailableReason?: string
  // A toy or pattern control whose toy avatar touch is driving right now: it still takes commands,
  // but the toy waits until touch lets go. Only this flag is sent on, never why. Computed
  // client-side like `unavailable`.
  paused?: boolean
  // Set by the host's active profile, like `locked`: narrows what viewers may do with a control
  // that is still usable. Worked out by the desktop app, never saved, and enforced there
  // (src-tauri/src/server/limits.rs).
  limits?: ControlLimits
  // Set by the host's active profile next to `limits`: what each viewer group gets instead of the
  // rules above, keyed by group id. Never saved, and never sent on to viewers: the relay resolves it
  // per viewer (see resolveControlForViewer in utils/controlLimits.ts) and strips it.
  groupRules?: Record<string, ViewerGroupRule>
  // Set by the relay on a viewer's own copy: the group that gives this viewer more than everyone
  // else gets on this control. The share page shows it as a badge.
  viaGroup?: Pick<ViewerGroupInfo, 'name' | 'color'>
  type: ControlTypes
  // Tile width in a tile grid. Left unset, the width is automatic (see utils/tiles.ts'
  // controlTileSpan): one cell for most types, two for option pickers. 'wide' asks for two cells.
  size?: ControlSize
  // Listed under Pinned at the top of the desktop client's Controls page. Viewers ignore it.
  pinned?: boolean
  // Set while it's an assistant's draft. Viewers never see drafts: they sit in a hidden group.
  createdBy?: CreatedBy
  ai?: AiMark
}

export type ControlSize = 'normal' | 'wide'

// What a profile allows viewers to do with one control. Every field is optional; absent = no limit.
// Options are keyed by something stable rather than their index, so reordering them in the editor
// doesn't change which ones are blocked, and a disabled list (not an allowed one) means an option
// added later starts out allowed.
export interface ControlLimits {
  // Slider and Toy: the range a viewer can set, 0-1.
  min?: number
  max?: number
  // Enum: option `value`s. Toggle Logic: input `id`s. Toy Pattern: pattern `id`s - never 'off',
  // which stays available so a viewer can always stop a toy.
  disabledOptions?: (string | number)[]
  maxDurationMs?: number
  minCooldownMs?: number
  stopsAfterMs?: number
  noViewerPatterns?: boolean
  signedInOnly?: boolean
}

// A viewer group's rule for one control in a profile. A field left out means "same as everyone".
// `limits: {}` means no limits for the group, even when everyone else has some.
export interface ViewerGroupRule {
  locked?: boolean
  limits?: ControlLimits
}

// A group of viewers the host made (Friends, Mods...). `color` is a CSS color.
export interface ViewerGroupInfo {
  id: string
  name: string
  color: string
}

// The control types a profile can set limits on.
export const LIMITABLE_CONTROL_TYPES = ['boolean-enum', 'enum', 'slider', 'intiface-toy', 'intiface-pattern'] as const satisfies ControlTypes[]

export interface BooleanControl extends BaseControl {
  type: 'boolean'
  reverse?: boolean
  inputAddress: string
}

export interface BooleanGroupControl extends BaseControl {
  type: 'boolean-group'
  inputs: {
    name?: string
    inputAddress: string
  }[]
}

export interface BooleanEnumControl extends BaseControl {
  type: 'boolean-enum'
  inputs: {
    id: string
    name: string
    icon?: string
    inputAddress: {
      false: string[]
      true: string[]
    }
  }[]
}

export interface EnumControl extends BaseControl {
  type: 'enum'
  inputAddress: string
  options: {
    name: string
    icon?: string
    value: number
  }[]
}

export interface SliderControl extends BaseControl {
  type: 'slider'
  inputAddress: string
}

export interface StepEnumControl extends BaseControl {
  type: 'step-enum'
  inputAddress: string
  options: {
    name: string
    icon?: string
    value: number
  }[]
}

// A press sets the parameter on for a moment, then back off (off then on with `reverse`), for
// one-shot actions like a quick change.
export interface ButtonControl extends BaseControl {
  type: 'button'
  reverse?: boolean
  inputAddress: string
}

// The three Shocker types share one shape and differ in how a press picks the intensity and
// duration. 'open-shock-shocker' rolls within the ranges behind a slot-machine animation.
// 'open-shock-fixed' always sends the minimums (the editor keeps each range's min and max equal).
// 'open-shock-choice' lets whoever presses choose within the ranges; a press that doesn't choose
// (an automation, the overlay, an assistant) rolls.
export const OPEN_SHOCK_TYPES = ['open-shock-shocker', 'open-shock-fixed', 'open-shock-choice'] as const

export const OPEN_SHOCK_MAX_COOLDOWN_MS = 5 * 60_000

export type OpenShockType = (typeof OPEN_SHOCK_TYPES)[number]

export const isOpenShockType = (type: string | null | undefined): type is OpenShockType => OPEN_SHOCK_TYPES.includes(type as OpenShockType)

export interface OpenShockControl extends BaseControl {
  type: OpenShockType
  mode: 'Shock' | 'Vibrate' | 'Sound'
  warn?: boolean
  shockers: string[]
  intensity: {
    min: number
    max: number
  }
  duration: {
    min: number
    max: number
  }
  cooldown: number
  animationDuration: 3000
}

export interface OpenShockHoldControl extends BaseControl {
  type: 'open-shock-hold'
  shockers: string[]
  maxIntensity: number
  maxHoldMs: number
}

// One entry per selected Buttplug actuator, not per toy - a toy with more than one motor is asked
// about independently (see IntifaceFields.vue), so the same control can drive several actuators
// - of any kind (vibrate, rotate, oscillate, ...), not just vibration - across several toys with
// a single value. `deviceName`/`actuatorDescription` are display names captured at selection time
// (mirrors OpenShockControl's use of ids alone, resolved to a name at command time instead - here
// there's no equivalent lookup available once a toy is unplugged, so the label is kept on the
// control itself). `actuatorType` (Buttplug's "Vibrate"/"Rotate"/"Oscillate"/...) is likewise kept
// on the control - it has to be sent back verbatim in the ScalarCmd for this actuator.
export interface IntifaceActuatorRef {
  // The Intiface server the toy is on (toy indexes are only unique within one server). Missing on
  // controls saved before there were several: "this-pc".
  server?: string
  deviceIndex: number
  deviceName: string
  actuatorIndex: number
  actuatorDescription: string
  actuatorType: string
}

// Named 'intiface-toy' (not '...vibrator') and `actuators` (not `vibrators`) since a control can
// target any mix of actuator types across one or more toys, not just vibration motors - see
// IntifaceActuatorRef above.
export interface IntifaceToyControl extends BaseControl {
  type: 'intiface-toy'
  actuators: IntifaceActuatorRef[]
}

// The implicit pattern-command value meaning "stop playing, drive nothing" - never itself one of a
// control's configurable `allowedPatterns` (see below), always available regardless of them.
export const INTIFACE_PATTERN_OFF_ID = 'off'

// Pattern-command values for a viewer's own recorded pattern (see IntifacePatternControl's
// `viewerPatterns`). 'viewer' carries the whole recording in `samples` and loops it; 'viewer-live'
// carries one `level` while the viewer is still recording, so the toy follows them live. Neither is
// ever one of `allowedPatterns`.
export const VIEWER_PATTERN_ID = 'viewer'
export const VIEWER_LIVE_ID = 'viewer-live'
export const HOST_PATTERN_ID = 'host'

// A recorded pattern is a list of intensities (0-100), one every PATTERN_SAMPLE_MS, played in a loop.
export const PATTERN_SAMPLE_MS = 50
export const PATTERN_MAX_MS = 30_000
// Anything shorter is thrown away: it's almost always a slip, not a pattern.
export const PATTERN_MIN_MS = 1000

// Lets viewers record their own pattern on the share page. It plays right away and isn't saved.
// Absent (or `enabled: false`): viewers can only pick from `allowedPatterns`.
export interface ViewerPatternOptions {
  enabled: boolean
  // The top of the viewer's slider, 0-1. The active profile's max for the control applies on top.
  maxIntensity: number
  // Longest recording, in ms (up to PATTERN_MAX_MS).
  maxMs: number
  // How long a viewer's pattern loops before it stops by itself; null: until someone stops it.
  stopsAfterMs: number | null
  // Only viewers signed in with Discord can make one.
  signedInOnly: boolean
}

export const DEFAULT_VIEWER_PATTERN_OPTIONS: ViewerPatternOptions = {
  enabled: true,
  maxIntensity: 0.7,
  maxMs: 10_000,
  stopsAfterMs: 5 * 60_000,
  signedInOnly: true
}

// One entry per pattern the control's author has chosen to allow, in the order they should be
// offered. `name`/`icon` are captured at authoring time from whatever pattern registry defines
// them (currently only apps/client's built-in one - see useIntifacePatterns.ts) rather than
// looked up live by `id`, the same denormalization IntifaceActuatorRef above already does for a
// toy's name - this control's data stays fully self-describing even if the registry entry it came
// from is later renamed or removed. A future custom/user-authored pattern only needs to add itself
// to that registry and it can be picked the same way as any built-in one; nothing here has to
// change to accommodate it.
export interface IntifacePatternRef {
  id: string
  name: string
  icon?: string
}

// A chip-picker (see ControlIntifacePattern.vue), same shape of UI as EnumControl, but playing a
// named, time-varying pattern against a set of Intiface actuators instead of setting one static
// OSC value - always includes an implicit "Off" choice on top of `allowedPatterns` (stopping
// playback), which isn't itself one of the configurable patterns.
export interface IntifacePatternControl extends BaseControl {
  type: 'intiface-pattern'
  actuators: IntifaceActuatorRef[]
  allowedPatterns: IntifacePatternRef[]
  viewerPatterns?: ViewerPatternOptions
}

// A control that applies a preset's captured parameter values in one activation - shares/exports
// a preset the same way every other control shares/exports: it just rides along inside a
// ControlGroup, over whatever transport already carries those (see useWebsocketHost.ts), rather
// than needing any server-side persistence of its own. Unlike IntifaceActuatorRef above, this
// doesn't denormalize the preset's own data onto the control: a command is only ever executed by
// the host app that owns both the control and its avatar-scoped preset store (see
// useControls.ts's handleCommand), so `presetId` can always be resolved live against the current
// preset list at activation time - which also means editing the preset is instantly reflected by
// every control pointing at it, with nothing to go stale or need re-syncing. The same live lookup
// is what marks the control `unavailable` (see useControls.ts) once its preset no longer exists
// for the currently loaded avatar - deleted, or the avatar was switched - the same way an
// OpenShock/Intiface control is marked unavailable while its dependency isn't reachable.
export interface PresetControl extends BaseControl {
  type: 'preset'
  presetId: string
}

// A place on the body bHaptics Player drives, named as Player names it (see the client's
// src-tauri/src/bhaptics/model.rs).
export type BhapticsPosition =
  | 'Head'
  | 'VestFront'
  | 'VestBack'
  | 'ForearmL'
  | 'ForearmR'
  | 'HandL'
  | 'HandR'
  | 'GloveL'
  | 'GloveR'
  | 'FootL'
  | 'FootR'

// How each position's motors are laid out, numbered left to right, top to bottom, as you'd see them
// facing the wearer (or from behind, for the back).
export const BHAPTICS_LAYOUT: Record<BhapticsPosition, { motors: number; columns: number; label: string }> = {
  Head: { motors: 6, columns: 6, label: 'Head' },
  VestFront: { motors: 20, columns: 4, label: 'Front' },
  VestBack: { motors: 20, columns: 4, label: 'Back' },
  ForearmL: { motors: 6, columns: 3, label: 'Left arm' },
  ForearmR: { motors: 6, columns: 3, label: 'Right arm' },
  HandL: { motors: 3, columns: 3, label: 'Left hand' },
  HandR: { motors: 3, columns: 3, label: 'Right hand' },
  GloveL: { motors: 8, columns: 4, label: 'Left glove' },
  GloveR: { motors: 8, columns: 4, label: 'Right glove' },
  FootL: { motors: 3, columns: 3, label: 'Left foot' },
  FootR: { motors: 3, columns: 3, label: 'Right foot' }
}

// A body on the share page: viewers hold and drag across the motors of `positions` (a vest's front
// and back, say) and the wearer feels it there. Every hold, tap and effect plays at most at
// `maxIntensity`, and the active profile's max for the control applies on top.
export interface BhapticsControl extends BaseControl {
  type: 'bhaptics'
  // The positions the tile switches between, in order.
  positions: BhapticsPosition[]
  // 'motors': every motor is a target. 'coarse': blocks of 2×2, easier with a VR pointer. 'side':
  // the whole position at once.
  grid: 'motors' | 'coarse' | 'side'
  // How much the motors next to the one under the finger play too.
  spread: 'off' | 'soft' | 'wide'
  maxIntensity: number
  // How long a quick tap plays.
  pulseMs: number
  // A single hold is cut off after this long, and needs a new press.
  maxHoldMs: number
  // The built-in effects (BHAPTICS_EFFECTS ids) viewers get a button for. Missing: none.
  effects?: string[]
}

// The built-in effects, played by the app across the control's positions (see the client's
// src-tauri/src/bhaptics/effects.rs).
export const BHAPTICS_EFFECTS: { id: string; label: string }[] = [
  { id: 'heartbeat', label: 'Heartbeat' },
  { id: 'rain', label: 'Rain' },
  { id: 'sweep', label: 'Sweep up' }
]

export const BHAPTICS_HOLD_TICK_MS = 100

// The OWO Skin's muscle groups, as the client's src-tauri/src/owo/model.rs names them, in the order
// of OWO's protocol: the front first, then the back.
export type OwoMuscle =
  | 'PectoralR'
  | 'PectoralL'
  | 'AbdominalR'
  | 'AbdominalL'
  | 'ArmR'
  | 'ArmL'
  | 'DorsalR'
  | 'DorsalL'
  | 'LumbarR'
  | 'LumbarL'

export const OWO_MUSCLES: Record<OwoMuscle, { label: string; short: string; side: 'front' | 'back' }> = {
  PectoralR: { label: 'Right chest', short: 'Chest R', side: 'front' },
  PectoralL: { label: 'Left chest', short: 'Chest L', side: 'front' },
  AbdominalR: { label: 'Right belly', short: 'Belly R', side: 'front' },
  AbdominalL: { label: 'Left belly', short: 'Belly L', side: 'front' },
  ArmR: { label: 'Right arm', short: 'Arm R', side: 'front' },
  ArmL: { label: 'Left arm', short: 'Arm L', side: 'front' },
  DorsalR: { label: 'Right upper back', short: 'Upper R', side: 'back' },
  DorsalL: { label: 'Left upper back', short: 'Upper L', side: 'back' },
  LumbarR: { label: 'Right lower back', short: 'Lower R', side: 'back' },
  LumbarL: { label: 'Left lower back', short: 'Lower L', side: 'back' }
}

// The built-in sensations (see the client's src-tauri/src/owo/sensations.rs).
export const OWO_SENSATIONS: { id: string; label: string }[] = [
  { id: 'tap', label: 'Tap' },
  { id: 'pulse', label: 'Pulse' },
  { id: 'punch', label: 'Punch' },
  { id: 'heartbeat', label: 'Heartbeat' }
]

// No viewer tap comes sooner than this after the last one on the same control.
export const OWO_MIN_COOLDOWN_MS = 2000
export const OWO_MAX_COOLDOWN_MS = 5 * 60_000

// The OWO Skin on the share page: viewers pick muscles and play a sensation there. It's electrical,
// so it's kept like a shocker: a low cap, a cooldown and signed-in viewers by default. The active
// profile's max for the control applies on top of `maxIntensity`.
export interface OwoControl extends BaseControl {
  type: 'owo'
  // The muscles viewers can reach. The tile shows the side switch only when both sides have some.
  muscles: OwoMuscle[]
  maxIntensity: number
  // Longer sensations are cut short.
  maxDurationMs: number
  // OWO_SENSATIONS ids viewers get a button for.
  sensations: string[]
  // At least OWO_MIN_COOLDOWN_MS.
  cooldown: number
  // Only viewers signed in with Discord can use it.
  signedInOnly: boolean
}

// The voice effects, as the client's src-tauri/src/voicefx/model.rs names them, in the order of
// TKOSC/VoiceFXEffect (1 to 4).
export type VoiceFxEffect = 'muffled' | 'underwater' | 'radio' | 'soft-mute'

export const VOICE_FX_EFFECTS: { id: VoiceFxEffect; label: string; icon: string; description: string }[] = [
  { id: 'muffled', label: 'Muffled', icon: 'i-lucide-mic-off', description: 'Cuts the highs and lowers the volume, like through a wall or a gag.' },
  { id: 'underwater', label: 'Underwater', icon: 'i-lucide-waves', description: 'Muffled, with a slow wobble in volume and tone.' },
  { id: 'radio', label: 'Radio', icon: 'i-lucide-radio', description: 'Thin and a bit crackly, like a cheap walkie-talkie.' },
  { id: 'soft-mute', label: 'Soft mute', icon: 'i-lucide-volume-x', description: 'Fades your voice out. The strength sets how far.' }
]

export const voiceFxEffect = (id: string | undefined): (typeof VOICE_FX_EFFECTS)[number] => VOICE_FX_EFFECTS.find((effect) => effect.id === id) ?? VOICE_FX_EFFECTS[0]!

// The longest a timed Voice effects control plays, and waits before it can be used again.
export const VOICE_FX_MAX_SECONDS = 600
export const VOICE_FX_MAX_COOLDOWN_SECONDS = 5 * 60

// Puts an effect on the wearer's voice (the client's voice effects add-on). One effect plays at a
// time: the newest thing holding one on wins.
//   'toggle' - on until turned off, with `effect` and `level`.
//   'timed'  - on for `seconds`, then `cooldown` seconds before it can be used again.
//   'pick'   - all in one: whoever uses it picks one of `effects` and a strength, then turns it on
//              until turned off or for `seconds`. The profile's range applies to the strength.
export interface VoiceFxControl extends BaseControl {
  type: 'voice-fx'
  kind: 'toggle' | 'timed' | 'pick'
  effect: VoiceFxEffect
  // 0-1.
  level: number
  seconds: number
  cooldown: number
  effects: VoiceFxEffect[]
}

export type ControlType =
  | BooleanControl
  | BooleanGroupControl
  | BooleanEnumControl
  | EnumControl
  | SliderControl
  | StepEnumControl
  | ButtonControl
  | OpenShockControl
  | OpenShockHoldControl
  | IntifaceToyControl
  | IntifacePatternControl
  | PresetControl
  | BhapticsControl
  | OwoControl
  | VoiceFxControl

export const isOpenShockControl = (control: ControlType | null | undefined): control is OpenShockControl => isOpenShockType(control?.type)

export interface BaseControlCommand {
  groupId: string
  controlId: string
  type: ControlTypes
}

export interface BooleanControlCommand extends BaseControlCommand {
  type: 'boolean'
  value: boolean
}

export interface BooleanGroupControlCommand extends BaseControlCommand {
  type: 'boolean-group'
  value: boolean
}

export interface BooleanEnumControlCommand extends BaseControlCommand {
  type: 'boolean-enum'
  value: number
}

export interface EnumControlCommand extends BaseControlCommand {
  type: 'enum'
  value: number
}

export interface SliderControlCommand extends BaseControlCommand {
  type: 'slider'
  value: number
}

export interface StepEnumControlCommand extends BaseControlCommand {
  type: 'step-enum'
  value: number
}

// No `value`: a press. The control decides what it sends.
export interface ButtonControlCommand extends BaseControlCommand {
  type: 'button'
}

// `intensity` (%) and `duration` (ms) are the viewer's choice on an 'open-shock-choice' control;
// the desktop app ignores them on the others, and clamps them to the control's ranges.
export interface OpenShockControlCommand extends BaseControlCommand {
  type: OpenShockType
  intensity?: number
  duration?: number
}

export interface OpenShockHoldControlCommand extends BaseControlCommand {
  type: 'open-shock-hold'
  value: boolean
  holdId: number
  level?: number
}

export interface IntifaceToyControlCommand extends BaseControlCommand {
  type: 'intiface-toy'
  value: number
}

// `value` is a pattern id from the control's own `allowedPatterns`, the implicit 'off', or one of
// the viewer pattern values (VIEWER_PATTERN_ID with `samples`, VIEWER_LIVE_ID with `level`, 0-1).
export interface IntifacePatternControlCommand extends BaseControlCommand {
  type: 'intiface-pattern'
  value: string
  samples?: number[]
  level?: number
}

// No `value` - same shape as OpenShockControlCommand, a fire-and-forget activation. Every
// parameter it applies is already fixed on the control itself (see PresetControl.parameters).
export interface PresetControlCommand extends BaseControlCommand {
  type: 'preset'
}

// 'hold' is sent every BHAPTICS_HOLD_TICK_MS while a viewer presses, with the motors under their
// finger: each one keeps those motors on for a moment, so a closed tab stops them by itself. An
// empty `motors` ends the hold, and `start` marks its first message (the only one logged). 'tap' plays
// `motors` once, for the control's pulse length. `level` (0-1) is filled in by the desktop app: the
// highest the control and the profile allow. 'effect' plays one of the control's `effects` across
// all its positions.
export interface BhapticsControlCommand extends BaseControlCommand {
  type: 'bhaptics'
  value: 'hold' | 'tap' | 'effect'
  position?: BhapticsPosition
  motors?: number[]
  effect?: string
  holdId?: number
  start?: boolean
  level?: number
}

// Plays the sensation `value` (an OWO_SENSATIONS id) on `muscles`. `level` (0-1) is filled in by
// the desktop app: the highest the control and the profile allow.
export interface OwoControlCommand extends BaseControlCommand {
  type: 'owo'
  value: string
  muscles: OwoMuscle[]
  level?: number
}

// Turns a Voice effects control on or off. Only 'pick' controls read `effect`, `level` (0-1) and
// `timed` (for the control's `seconds` rather than until turned off).
export interface VoiceFxControlCommand extends BaseControlCommand {
  type: 'voice-fx'
  value: boolean
  effect?: VoiceFxEffect
  level?: number
  timed?: boolean
}

export type ControlCommand =
  | BooleanControlCommand
  | BooleanGroupControlCommand
  | BooleanEnumControlCommand
  | EnumControlCommand
  | SliderControlCommand
  | StepEnumControlCommand
  | ButtonControlCommand
  | OpenShockControlCommand
  | OpenShockHoldControlCommand
  | IntifaceToyControlCommand
  | IntifacePatternControlCommand
  | PresetControlCommand
  | BhapticsControlCommand
  | OwoControlCommand
  | VoiceFxControlCommand

export type CommandWithoutIds =
  | Omit<BooleanControlCommand, 'groupId' | 'controlId'>
  | Omit<BooleanGroupControlCommand, 'groupId' | 'controlId'>
  | Omit<BooleanEnumControlCommand, 'groupId' | 'controlId'>
  | Omit<EnumControlCommand, 'groupId' | 'controlId'>
  | Omit<SliderControlCommand, 'groupId' | 'controlId'>
  | Omit<StepEnumControlCommand, 'groupId' | 'controlId'>
  | Omit<ButtonControlCommand, 'groupId' | 'controlId'>
  | Omit<OpenShockControlCommand, 'groupId' | 'controlId'>
  | Omit<OpenShockHoldControlCommand, 'groupId' | 'controlId'>
  | Omit<IntifaceToyControlCommand, 'groupId' | 'controlId'>
  | Omit<IntifacePatternControlCommand, 'groupId' | 'controlId'>
  | Omit<PresetControlCommand, 'groupId' | 'controlId'>
  | Omit<BhapticsControlCommand, 'groupId' | 'controlId'>
  | Omit<OwoControlCommand, 'groupId' | 'controlId'>
  | Omit<VoiceFxControlCommand, 'groupId' | 'controlId'>

export interface ControlGroup {
  id: string
  name: string
  // Client-side only: a hidden group is never included in the `controls-update` payload sent to
  // the server (see apps/client's useWebsocketHost.ts `sendControls`), so it stays invisible to
  // the share page and anyone viewing it - the host app itself still shows it (dimmed) so it can
  // be un-hidden later.
  hidden?: boolean
  controls: ControlType[]
}

// The prop shape Control.vue needs to render a "last used by" avatar popover. Both apps already
// produce structurally-compatible objects (the client's Dexie `Client` row is a near-superset of
// this — `discordId` is nullable there since Dexie/IndexedDB stores "none" as `null`, wherever
// the server's ephemeral version just omits the field, hence `string | null | undefined` here).
export type LastUser = {
  avatar: string
  displayName: string
  discordId?: string | null
  ip: string
}
