use std::collections::{HashMap, HashSet};

use serde_json::{json, Map, Value};
use tauri::AppHandle;

use super::View;
use crate::overlay::panel::pinned::{self, Live, Playing};
use crate::server::limits::{is_option_disabled, is_unnamed, limit_range, normalize_limits, toy_range, HOST_PATTERN_ID, OFF_ID, PATTERN_MAX_MS, PATTERN_SAMPLE_MS, VIEWER_PATTERN_ID};
use crate::setup::viewers::now_ms;
use crate::voicefx::model::Effect;
use crate::wrist::protocol::{Pinned, RemotePerson, Tile, ToApp};

const OWO_MIN_COOLDOWN_MS: f64 = 2000.0;

#[derive(Debug, Clone, Default)]
pub(super) struct Devices {
    pub(super) toys: HashMap<String, f64>,
    pub(super) levels: Value,
    holds: Value,
    pub(super) patterns: HashMap<String, (String, Option<String>)>,
    pub(super) voice: Value,
    shocks: HashMap<String, u64>,
    owo: HashMap<String, u64>,
    sent: HashSet<String>,
    mine: HashSet<String>
}

impl Devices {
    pub(super) fn apply(&mut self, kind: &str, message: &Value) {
        if kind == "voicefx-value-update" {
            self.voice = message.get("controls").cloned().unwrap_or(Value::Null);
            return;
        }
        if kind == "toy-levels-update" {
            self.levels = message.get("controls").cloned().unwrap_or(Value::Null);
            return;
        }
        if kind == "toy-holds" {
            self.holds = message.get("controls").cloned().unwrap_or(Value::Null);
            return;
        }
        let (Some(id), Some(value)) = (text(message, "controlId").map(str::to_owned), message.get("value")) else {
            return;
        };
        match kind {
            "intiface-value-update" => {
                self.toys.insert(id, value.as_f64().unwrap_or(0.0));
            }
            "intiface-pattern-value-update" => {
                let playing = value.as_str().unwrap_or(OFF_ID).to_owned();
                if self.sent.remove(&id) && playing == VIEWER_PATTERN_ID {
                    self.mine.insert(id.clone());
                } else {
                    self.mine.remove(&id);
                }
                self.patterns.insert(id, (playing, text(message, "by").map(str::to_owned)));
            }
            "open-shock-value-update" => {
                self.shocks.insert(id, value.get("cooldownEnd").and_then(Value::as_f64).unwrap_or(0.0) as u64);
            }
            _ => {}
        }
    }
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn left(until: Option<u64>) -> u64 {
    until.map_or(0, |until| until.saturating_sub(now_ms()).div_ceil(1000))
}

struct Room<'a> {
    shapes: &'a dyn Fn(&str) -> Vec<u8>,
    args: &'a Map<String, Value>,
    devices: &'a Devices
}

impl Live for Room<'_> {
    fn value(&self, address: &str) -> Option<f64> {
        let value = self.args.get(address)?.get(0)?;
        value.as_f64().or_else(|| value.as_bool().map(|on| if on { 1.0 } else { 0.0 }))
    }

    fn toy(&self, id: &str, _control: &Value) -> f64 {
        let only = self.devices.levels.get(id).and_then(Value::as_array).filter(|toys| toys.len() == 1).and_then(|toys| toys[0].as_f64());
        only.unwrap_or_else(|| self.devices.toys.get(id).copied().unwrap_or(0.0))
    }

    fn pattern(&self, id: &str) -> Playing {
        let mine = self.devices.mine.contains(id);
        let (playing, by) = self.devices.patterns.get(id).cloned().unwrap_or_else(|| (OFF_ID.to_owned(), None));
        let recording = match playing.as_str() {
            HOST_PATTERN_ID => Some("Their recording".to_owned()),
            VIEWER_PATTERN_ID if mine => Some("Your recording".to_owned()),
            VIEWER_PATTERN_ID => Some(by.map_or_else(|| "A viewer's pattern".to_owned(), |by| format!("{by}'s pattern"))),
            _ => None
        };
        Playing { id: playing, recording, mine }
    }

    fn shape(&self, pattern: &str) -> Vec<u8> {
        (self.shapes)(pattern)
    }

    fn longest_recording(&self, control: &Value) -> u64 {
        let options = control.get("viewerPatterns");
        let enabled = options.and_then(|options| options.get("enabled")).and_then(Value::as_bool).unwrap_or(false);
        let longest = options.and_then(|options| options.get("maxMs")).and_then(Value::as_f64).unwrap_or(0.0);
        if enabled { longest.clamp(0.0, PATTERN_MAX_MS) as u64 } else { 0 }
    }

    fn voice(&self, id: &str) -> (Option<(Effect, f64)>, u64) {
        let state = self.devices.voice.get(id).unwrap_or(&Value::Null);
        let until = |key: &str| state.get(key).and_then(Value::as_f64).map(|at| at as u64);
        if state.get("on").and_then(Value::as_bool).unwrap_or(false) {
            let effect = text(state, "effect").and_then(Effect::parse).unwrap_or(Effect::Muffled);
            return (Some((effect, state.get("level").and_then(Value::as_f64).unwrap_or(1.0))), left(until("endsAt")));
        }
        (None, left(until("cooldownUntil")))
    }

    fn shock_wait(&self, id: &str) -> u64 {
        left(self.devices.shocks.get(id).copied())
    }

    fn owo_wait(&self, id: &str) -> u64 {
        left(self.devices.owo.get(id).copied())
    }
}

fn no_shapes(_pattern: &str) -> Vec<u8> {
    Vec::new()
}

fn blocked(control: &Value) -> Vec<usize> {
    let (list, key, first) = match text(control, "type") {
        Some("boolean-enum") => ("inputs", "id", 0),
        Some("enum" | "step-enum") => ("options", "value", 0),
        Some("intiface-pattern") => ("allowedPatterns", "id", 1),
        _ => return Vec::new()
    };
    let items = control.get(list).and_then(Value::as_array).into_iter().flatten().enumerate();
    items.filter(|(_, item)| (list == "options" && is_unnamed(item)) || item.get(key).is_some_and(|key| is_option_disabled(control.get("limits"), key))).map(|(i, _)| i + first).collect()
}

fn tile(room: &Room, group_id: &str, control: &Value, stopped: bool) -> Option<Tile> {
    let limits = control.get("limits");
    let mut kind = pinned::kind(room, control)?;
    if let crate::wrist::protocol::TileKind::Muscles { power, .. } = &mut kind {
        *power = power.min(limit_range(limits).1);
    }
    Some(Tile {
        group_id: group_id.to_owned(),
        control_id: text(control, "id")?.to_owned(),
        name: text(control, "name").unwrap_or_default().to_owned(),
        kind,
        locked: stopped || pinned::is_locked(control) || room.devices.holds.get(text(control, "id")?).is_some(),
        blocked: blocked(control),
        range: if text(control, "type") == Some("intiface-toy") {
            Some(toy_range(control)).filter(|range| *range != (0.0, 1.0)).map(Into::into)
        } else {
            normalize_limits(limits).map(|limits| limit_range(Some(&limits)).into())
        }
    })
}

pub fn people(app: &AppHandle, remotes: &[View]) -> Vec<RemotePerson> {
    if !crate::addons::is_on(app, "remotes") {
        return Vec::new();
    }
    let stopped = crate::automations::is_paused(app);
    let shapes = |pattern: &str| crate::toys::patterns::shape(app, pattern);
    let mut people: Vec<RemotePerson> = remotes
        .iter()
        .map(|remote| {
            let connected = remote.connected();
            let blocked = remote.paused || remote.away().is_some();
            let (groups, controls) = pinned::all(remote.controls.as_array().filter(|_| connected).map_or(&[][..], Vec::as_slice));
            let room = Room { shapes: &shapes, args: &remote.args, devices: &remote.devices };
            RemotePerson {
                id: remote.record.id.clone(),
                name: remote.shown_name().to_owned(),
                status: if connected && remote.paused { "Stopped everything" } else { remote.shown_status() }.to_owned(),
                connected,
                paused: blocked,
                controls: Pinned { groups, tiles: controls.iter().filter_map(|(group_id, control)| tile(&room, group_id, control, stopped || blocked)).collect(), ..Pinned::default() }
            }
        })
        .collect();
    people.sort_by_key(|person| !person.connected);
    people
}

fn usable(app: &AppHandle, id: &str, group_id: &str, control_id: &str) -> Option<(View, Value)> {
    let remote = super::view(app, id).filter(View::connected)?;
    let control = super::avatar::find(&remote.controls, group_id, control_id).filter(|control| !pinned::is_locked(control))?.clone();
    Some((remote, control))
}

fn addressed(group_id: &str, control: &Value, mut command: Value) -> Value {
    command["groupId"] = json!(group_id);
    command["controlId"] = control["id"].clone();
    command["controlName"] = control["name"].clone();
    command
}

fn send(app: &AppHandle, id: &str, group_id: &str, control: &Value, command: Option<Value>) -> bool {
    let Some(command) = command else {
        return false;
    };
    super::send_command(app, id, addressed(group_id, control, command)).inspect_err(|err| tracing::debug!("Panel: not sent to a remote: {err}")).is_ok()
}

pub fn act(app: &AppHandle, id: &str, action: &ToApp) {
    let (ToApp::Control { group_id, control_id, .. } | ToApp::Touch { group_id, control_id, .. } | ToApp::Sensation { group_id, control_id, .. }) = action else {
        return;
    };
    let Some((remote, control)) = usable(app, id, group_id, control_id) else {
        return;
    };
    match action {
        ToApp::Control { level, pick, time, .. } => {
            let room = Room { shapes: &no_shapes, args: &remote.args, devices: &remote.devices };
            let command = pinned::kind(&room, &control).and_then(|kind| pinned::command(&control, &kind, *level, *pick, *time));
            send(app, id, group_id, &control, command);
        }
        ToApp::Touch { position, motors, hold, .. } => {
            let command = pinned::touch_command(&control, *position, motors, *hold);
            if motors.is_empty() {
                release(app, id, group_id, &control, command);
            } else {
                send(app, id, group_id, &control, command);
            }
        }
        ToApp::Sensation { sensation, muscles, .. } if left(remote.devices.owo.get(control_id).copied()) == 0 => {
            if send(app, id, group_id, &control, pinned::sensation_command(&control, *sensation, muscles)) {
                let cooldown = control.get("cooldown").and_then(Value::as_f64).unwrap_or(0.0).max(OWO_MIN_COOLDOWN_MS);
                devices(app, id, |devices| devices.owo.insert(control_id.clone(), now_ms() + cooldown as u64));
            }
        }
        _ => {}
    }
}

fn release(app: &AppHandle, id: &str, group_id: &str, control: &Value, command: Option<Value>) {
    if let Some(command) = command {
        if let Err(err) = super::send_release(app, id, addressed(group_id, control, command)) {
            tracing::debug!("Panel: release not sent to a remote: {err}");
        }
    }
}

fn devices<T>(app: &AppHandle, id: &str, change: impl FnOnce(&mut Devices) -> T) {
    super::with(app, |remotes| remotes.live.get_mut(id).map(|live| change(&mut live.devices)));
}

fn recordable(app: &AppHandle, id: &str, group_id: &str, control_id: &str) -> Option<(Value, u64)> {
    let (remote, control) = usable(app, id, group_id, control_id).filter(|(_, control)| text(control, "type") == Some("intiface-pattern"))?;
    let longest = Room { shapes: &no_shapes, args: &remote.args, devices: &remote.devices }.longest_recording(&control);
    (longest > 0).then_some((control, longest))
}

pub fn follow(app: &AppHandle, id: &str, group_id: &str, control_id: &str, level: f64) -> Option<Value> {
    let (control, _) = recordable(app, id, group_id, control_id)?;
    send(app, id, group_id, &control, Some(pinned::live_command(level))).then(|| addressed(group_id, &control, pinned::live_command(0.0)))
}

pub fn let_go(app: &AppHandle, id: &str, stop: &Value) {
    if let Err(err) = super::send_release(app, id, stop.clone()) {
        tracing::warn!("Panel: couldn't stop a remote's toy: {err}");
    }
}

fn fitted(samples: &[f64], longest: u64) -> Option<Vec<f64>> {
    pinned::recording(&samples[..samples.len().min((longest as f64 / PATTERN_SAMPLE_MS) as usize)])
}

pub fn play_recording(app: &AppHandle, id: &str, group_id: &str, control_id: &str, samples: &[f64]) -> bool {
    let Some((control, longest)) = recordable(app, id, group_id, control_id) else {
        return false;
    };
    let command = fitted(samples, longest).map(|samples| json!({ "type": "intiface-pattern", "value": VIEWER_PATTERN_ID, "samples": samples }));
    devices(app, id, |devices| devices.sent.insert(control_id.to_owned()));
    let sent = send(app, id, group_id, &control, command);
    if !sent {
        devices(app, id, |devices| devices.sent.remove(control_id));
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::limits::sanitize_command;
    use crate::wrist::protocol::{ShockMode, TileKind};

    fn tile_of(control: &Value, args: Value, devices: &Devices) -> Tile {
        let args = args.as_object().cloned().unwrap();
        tile(&Room { shapes: &no_shapes, args: &args, devices }, "g", control, false).unwrap()
    }

    #[test]
    fn a_toy_someone_else_uses_is_locked() {
        let toy = json!({ "id": "a", "type": "intiface-toy" });
        let mut devices = Devices::default();
        devices.apply("toy-holds", &json!({ "controls": { "a": { "by": "Kim" } } }));
        assert!(tile_of(&toy, json!({}), &devices).locked);
        devices.apply("toy-holds", &json!({ "controls": {} }));
        assert!(!tile_of(&toy, json!({}), &devices).locked);
    }

    #[test]
    fn what_a_press_sends_is_what_the_other_side_takes() {
        let none = Devices::default();
        let controls = [
            json!({ "id": "a", "type": "boolean", "inputAddress": "/a", "reverse": true }),
            json!({ "id": "a", "type": "boolean-group", "inputs": [{ "inputAddress": "/a" }] }),
            json!({ "id": "a", "type": "boolean-enum", "inputs": [{ "id": "x", "name": "X" }, { "id": "y", "name": "Y" }] }),
            json!({ "id": "a", "type": "enum", "inputAddress": "/a", "options": [{ "name": "X", "value": 4 }, { "name": "Y", "value": 9 }] }),
            json!({ "id": "a", "type": "step-enum", "inputAddress": "/a", "options": [{ "name": "X", "value": 4 }, { "name": "Y", "value": 9 }] }),
            json!({ "id": "a", "type": "slider", "inputAddress": "/a" }),
            json!({ "id": "a", "type": "intiface-toy" }),
            json!({ "id": "a", "type": "intiface-pattern", "allowedPatterns": [{ "id": "wave", "name": "Wave" }] }),
            json!({ "id": "a", "type": "open-shock-fixed" }),
            json!({ "id": "a", "type": "open-shock-choice", "intensity": { "min": 1, "max": 50 }, "duration": { "min": 300, "max": 2000 } }),
            json!({ "id": "a", "type": "preset" }),
            json!({ "id": "a", "type": "button" }),
            json!({ "id": "a", "type": "bhaptics", "maxIntensity": 1, "effects": ["rain", "heartbeat"], "positions": ["VestFront"] }),
            json!({ "id": "a", "type": "voice-fx", "kind": "toggle", "effect": "radio" }),
            json!({ "id": "a", "type": "voice-fx", "kind": "pick", "effect": "radio", "effects": ["muffled", "radio"] })
        ];
        for control in controls {
            let tile = tile_of(&control, json!({}), &none);
            let command = pinned::command(&control, &tile.kind, Some(0.5), Some(1), Some(500.0)).unwrap_or_else(|| panic!("{control}"));
            assert!(sanitize_command(&control, &command).is_some(), "{command} for {control}");
        }
        let vest = json!({ "type": "bhaptics", "maxIntensity": 1, "positions": ["VestFront"] });
        for hold in [None, Some(7)] {
            let command = pinned::touch_command(&vest, crate::bhaptics::model::Position::VestFront, &[3], hold).unwrap();
            assert!(sanitize_command(&vest, &command).is_some(), "{command}");
        }
        let owo = json!({ "type": "owo", "maxIntensity": 1, "sensations": ["tap"], "muscles": ["ArmL"] });
        let command = pinned::sensation_command(&owo, 0, &[crate::owo::model::Muscle::ArmL]).unwrap();
        assert!(sanitize_command(&owo, &command).is_some(), "{command}");
        let toy = json!({ "type": "intiface-pattern", "viewerPatterns": { "enabled": true, "maxMs": 2000, "maxIntensity": 1 } });
        let samples = fitted(&[50.0; 600], 2000).unwrap();
        assert_eq!(samples.len(), 40, "cut to what they allow");
        assert!(sanitize_command(&toy, &json!({ "type": "intiface-pattern", "value": VIEWER_PATTERN_ID, "samples": samples })).is_some());
        assert!(sanitize_command(&toy, &pinned::live_command(0.4)).is_some());
    }

    #[test]
    fn limits_block_options_and_cap_levels() {
        let none = Devices::default();
        let options = json!({ "id": "a", "type": "enum", "options": [{ "value": 4 }, { "value": 9 }], "limits": { "disabledOptions": [9] } });
        assert_eq!(tile_of(&options, json!({}), &none).blocked, [1]);
        let unnamed = json!({ "id": "a", "type": "enum", "options": [{ "name": "", "value": 4 }, { "name": "Skirt", "value": 9 }] });
        assert_eq!(tile_of(&unnamed, json!({}), &none).blocked, [0]);
        let patterns = json!({ "id": "a", "type": "intiface-pattern", "allowedPatterns": [{ "id": "wave" }, { "id": "pulse" }], "limits": { "disabledOptions": ["pulse"] } });
        let tile = tile_of(&patterns, json!({}), &none);
        assert_eq!(tile.blocked, [2], "Off comes first");
        assert!(matches!(tile.kind, TileKind::Pattern { longest: 0, .. }), "no recordings unless they allow them");
        let slider = json!({ "id": "a", "type": "slider", "inputAddress": "/s", "limits": { "max": 0.6 } });
        let tile = tile_of(&slider, json!({ "/s": [0.25] }), &none);
        assert_eq!((tile.kind, tile.range), (TileKind::Level { value: 0.25 }, Some([0.0, 0.6])));
    }

    #[test]
    fn a_recording_is_mine_until_something_else_plays() {
        let mut devices = Devices::default();
        let update = |value: &str| json!({ "controlId": "toy", "value": value, "by": "Kim" });
        let toy = json!({ "id": "toy", "type": "intiface-pattern", "allowedPatterns": [] });
        let shown = |devices: &Devices| match tile_of(&toy, json!({}), devices).kind { TileKind::Pattern { status, mine, .. } => (status, mine), other => panic!("{other:?}") };
        assert_eq!(shown(&devices), ("Off".into(), false));
        devices.sent.insert("toy".into());
        devices.apply("intiface-pattern-value-update", &update(VIEWER_PATTERN_ID));
        assert_eq!(shown(&devices), ("Your recording".into(), true));
        devices.apply("intiface-pattern-value-update", &update(VIEWER_PATTERN_ID));
        assert_eq!(shown(&devices), ("Kim's pattern".into(), false));
        devices.apply("intiface-pattern-value-update", &update(OFF_ID));
        assert_eq!(shown(&devices), ("Off".into(), false));
    }

    #[test]
    fn a_toy_follows_its_real_level_only_when_its_alone() {
        let mut devices = Devices::default();
        let toy = json!({ "id": "toy", "type": "intiface-toy" });
        let level = |devices: &Devices| match tile_of(&toy, json!({}), devices).kind { TileKind::Level { value } => value, other => panic!("{other:?}") };
        devices.apply("intiface-value-update", &json!({ "controlId": "toy", "value": 0.4 }));
        assert_eq!(level(&devices), 0.4);
        devices.apply("toy-levels-update", &json!({ "controls": { "toy": [0.7] } }));
        assert_eq!(level(&devices), 0.7);
        assert_eq!(devices.toys.get("toy"), Some(&0.4), "the avatar remote keeps the last value set");
        devices.apply("toy-levels-update", &json!({ "controls": { "toy": [0.7, 0.2] } }));
        assert_eq!(level(&devices), 0.4);
        devices.apply("toy-levels-update", &json!({ "controls": {} }));
        assert_eq!(level(&devices), 0.4);
    }

    #[test]
    fn cooldowns_count_down() {
        let mut devices = Devices::default();
        devices.apply("open-shock-value-update", &json!({ "controlId": "zap", "value": { "cooldownEnd": now_ms() + 4500 } }));
        devices.apply("voicefx-value-update", &json!({ "controls": { "gag": { "on": true, "effect": "radio", "level": 0.5, "endsAt": now_ms() + 9500 } } }));
        let zap = json!({ "id": "zap", "type": "open-shock-fixed" });
        assert_eq!(tile_of(&zap, json!({}), &devices).kind, TileKind::Hold { mode: ShockMode::Shock, wait: 5 });
        let gag = json!({ "id": "gag", "type": "voice-fx", "kind": "timed", "effect": "radio" });
        assert!(matches!(tile_of(&gag, json!({}), &devices).kind, TileKind::Voice { on: true, timed: true, left: 10, .. }));
    }
}
