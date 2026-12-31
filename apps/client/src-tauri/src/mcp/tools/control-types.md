# Control types

Every control has a `type`, a `name` and, if you like, an `icon`. Leave out `id`: it's made for you.

- `icon`: `set:name`, e.g. `mdi:paw` or `game-icons:fox-tail`. Find them with search_icons. Any other Iconify icon works too, but a wrong name shows nothing.
- `size`: `normal` or `wide`. Leave it out and the width fits the type.
- `inputAddress`: the parameter's `address` from get_avatar, not its name.

The app sets `ai`, `createdBy`, `limits`, `groupRules`, `viaGroup`, `unavailable`, `unavailableReason` and `paused` itself: leave them out. Locks and limits go in a profile (save_profile).

If something is wrong, create_controls saves nothing and lists every problem. The full JSON Schema is at tkosc://docs/control-types/schema.

## Avatar parameters

| Parameter | Type | What it does |
|---|---|---|
| Bool | `boolean` | A toggle. `reverse: true` shows it on when the parameter is off. |
| Bool | `button` | On for a moment, then off again: one-shot actions. `reverse: true` does off, then on. |
| Several Bools | `boolean-group` | One toggle that switches all of them together. |
| Several Bools | `boolean-enum` | Pick one of several, e.g. outfits that exclude each other. Picking an input turns its `true` addresses on and its `false` ones off. Each input needs an `id`, any text that no other input of the control has. |
| Int | `enum` | Pick one of several named values. |
| Int | `step-enum` | The same, with previous and next buttons: for long lists. |
| Float | `slider` | From 0 to 1. |

`enum` and `step-enum` also take a Float that only means something at a few values.

VRChat doesn't say how many values an Int has or what they are. Don't guess: leave an option's `name` empty (`""`) until the host tells you. Viewers don't see options without a name, and the host can name them in the app. With set_parameter you can put on one value at a time and ask the host what they see. Ask first, since everyone around them sees it too, and put the first value back at the end.

```json
{ "type": "boolean", "name": "Ears", "icon": "mdi:paw", "inputAddress": "/avatar/parameters/Ears" }
{ "type": "button", "name": "Wiggle", "inputAddress": "/avatar/parameters/Ears" }
{ "type": "boolean-group", "name": "Ears and hat", "inputs": [{ "inputAddress": "/avatar/parameters/Ears" }, { "inputAddress": "/avatar/parameters/Hat" }] }
{ "type": "boolean-enum", "name": "On your head", "inputs": [{ "id": "ears", "name": "Ears", "inputAddress": { "true": ["/avatar/parameters/Ears"], "false": ["/avatar/parameters/Hat"] } }, { "id": "hat", "name": "Hat", "inputAddress": { "true": ["/avatar/parameters/Hat"], "false": ["/avatar/parameters/Ears"] } }] }
{ "type": "enum", "name": "Outfit", "inputAddress": "/avatar/parameters/Outfit", "options": [{ "name": "Casual", "value": 0 }, { "name": "Dress", "value": 1 }] }
{ "type": "step-enum", "name": "Outfit", "inputAddress": "/avatar/parameters/Outfit", "options": [{ "name": "Casual", "value": 0 }, { "name": "Dress", "value": 1 }] }
{ "type": "slider", "name": "Hair hue", "inputAddress": "/avatar/parameters/Hue" }
```

## Presets

`preset` applies one of the avatar's presets. `presetId` comes from list_presets.

```json
{ "type": "preset", "name": "Night out", "presetId": "an id from list_presets" }
```

## Devices

These need their add-on: get_status lists the add-ons. No tool lists shockers or toy motors, so copy `shockers` and `actuators` from a control the host already has (get_control), or ask the host to make the first one.

- `open-shock-shocker`: rolls within the ranges. `open-shock-fixed`: always the same, with min and max equal. `open-shock-choice`: the viewer picks within the ranges. `mode` is `Shock`, `Vibrate` or `Sound` (a beep, which ignores `intensity`), `warn` beeps before it fires, `intensity` is 0 to 100, `duration` is 300 to 10000 ms, `cooldown` is in ms, and `animationDuration` is always 3000.
- `open-shock-hold`: vibrates the shockers for as long as it's held. `maxIntensity` is 0 to 1, `maxHoldMs` is 1000 to 30000.
- `intiface-toy`: a slider for toy motors. `maxIntensity`, 0 to 1, is the highest it goes (1 when left out).
- `intiface-pattern`: plays a pattern on toy motors. `allowedPatterns` takes patterns from list_patterns.
- `bhaptics`: a body to touch. `maxIntensity` is 0 to 1, `pulseMs` is how long a tap plays, `maxHoldMs` the longest hold. `effects`: `heartbeat`, `rain`, `sweep`.
- `owo`: sensations on muscles. `maxIntensity` is 0 to 1, `cooldown` at least 2000 ms. `sensations`: `tap`, `pulse`, `punch`, `heartbeat`.
- `voice-fx`: an effect on the host's voice. `kind`: `toggle` stays on until turned off, `timed` lasts `seconds`, `pick` lets the viewer choose among `effects`. `level` is 0 to 1, `seconds` and `cooldown` are in seconds.

```json
{ "type": "open-shock-shocker", "name": "Zap", "mode": "Vibrate", "shockers": ["an id from another control"], "intensity": { "min": 5, "max": 20 }, "duration": { "min": 300, "max": 1000 }, "cooldown": 10000, "animationDuration": 3000 }
{ "type": "intiface-toy", "name": "Toy", "actuators": [{ "deviceIndex": 0, "deviceName": "Toy", "actuatorIndex": 0, "actuatorDescription": "Motor", "actuatorType": "Vibrate" }] }
{ "type": "intiface-pattern", "name": "Patterns", "actuators": [{ "deviceIndex": 0, "deviceName": "Toy", "actuatorIndex": 0, "actuatorDescription": "Motor", "actuatorType": "Vibrate" }], "allowedPatterns": [{ "id": "an id from list_patterns", "name": "Wave" }] }
{ "type": "bhaptics", "name": "Vest", "positions": ["VestFront", "VestBack"], "grid": "motors", "spread": "soft", "maxIntensity": 0.6, "pulseMs": 400, "maxHoldMs": 10000 }
{ "type": "owo", "name": "Skin", "muscles": ["ArmL", "ArmR"], "maxIntensity": 0.3, "maxDurationMs": 500, "sensations": ["tap"], "cooldown": 2000, "signedInOnly": true }
{ "type": "voice-fx", "name": "Muffle", "kind": "timed", "effect": "muffled", "effects": [], "level": 0.7, "seconds": 20, "cooldown": 30 }
```
