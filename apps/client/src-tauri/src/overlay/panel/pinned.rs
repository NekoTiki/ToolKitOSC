//! The panel's Controls page: every control of the avatar you're wearing, by group, as tiles. Their state
//! comes from the controls in `setup` (with the active profile's locks) and the live
//! OSC values; a press runs through `controls::run` as you, like a click in the app.
//!
//! A pressed tile shows its new state right away and keeps it until VRChat reports a value for
//! that parameter (see `Panel::expected`): VRChat may not echo what it receives over OSC.
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::{overlay, store};
use crate::bhaptics::model::Position;
use crate::owo::model::Muscle;
use crate::server::limits::{HOST_PATTERN_ID, OFF_ID, PATTERN_MAX_MS, PATTERN_MIN_MS, PATTERN_SAMPLE_MS, VIEWER_LIVE_ID, VIEWER_PATTERN_ID};
use crate::state::AppState;
use crate::types::{OscArg, OscMessage};
use crate::voicefx::model::Effect;
use crate::wrist::protocol::{Group, Part, Pattern, ShockMode, Tile, TileKind};

pub struct Playing {
    pub id: String,
    pub recording: Option<String>,
    pub mine: bool
}

pub trait Live {
    fn value(&self, address: &str) -> Option<f64>;
    fn toy(&self, id: &str, control: &Value) -> f64;
    fn pattern(&self, id: &str) -> Playing;
    fn shape(&self, pattern: &str) -> Vec<u8>;
    fn longest_recording(&self, control: &Value) -> u64;
    fn voice(&self, id: &str) -> (Option<(Effect, f64)>, u64);
    fn shock_wait(&self, id: &str) -> u64;
    fn owo_wait(&self, id: &str) -> u64;
}

struct Here<'a>(&'a AppHandle);

impl Live for Here<'_> {
    fn value(&self, address: &str) -> Option<f64> {
        value(self.0, address)
    }

    fn toy(&self, id: &str, control: &Value) -> f64 {
        crate::toys::only_toy(self.0, &crate::controls::actuators(control)).unwrap_or_else(|| crate::controls::toy_level(id))
    }

    fn pattern(&self, id: &str) -> Playing {
        let id = crate::toys::patterns::value(self.0, id);
        let recording = match id.as_str() {
            HOST_PATTERN_ID => Some("Your recording".to_owned()),
            VIEWER_PATTERN_ID => Some("A viewer's pattern".to_owned()),
            _ => None
        };
        Playing { mine: id == HOST_PATTERN_ID, id, recording }
    }

    fn shape(&self, pattern: &str) -> Vec<u8> {
        crate::toys::patterns::shape(self.0, pattern)
    }

    fn longest_recording(&self, _control: &Value) -> u64 {
        PATTERN_MAX_MS as u64
    }

    fn voice(&self, id: &str) -> (Option<(Effect, f64)>, u64) {
        crate::voicefx::control_now(self.0, id)
    }

    fn shock_wait(&self, id: &str) -> u64 {
        crate::openshock::cooldown_left(self.0, id)
    }

    fn owo_wait(&self, id: &str) -> u64 {
        crate::owo::control::cooldown_left(self.0, id)
    }
}

/// The parameters a control sets.
fn addresses(control: &Value) -> Vec<String> {
    let inputs = || control.get("inputs").and_then(Value::as_array).into_iter().flatten();
    match text(control, "type") {
        Some("boolean-group") => inputs().filter_map(|input| text(input, "inputAddress")).map(str::to_owned).collect(),
        Some("boolean-enum") => inputs()
            .flat_map(|input| ["true", "false"].map(|side| input.pointer(&format!("/inputAddress/{side}")).and_then(Value::as_array).cloned().unwrap_or_default()))
            .flatten()
            .filter_map(|address| address.as_str().map(str::to_owned))
            .collect(),
        _ => text(control, "inputAddress").map(str::to_owned).into_iter().collect()
    }
}

fn snapshot(app: &AppHandle, control: &Value) -> Vec<Option<OscMessage>> {
    let state = app.state::<AppState>();
    let messages = state.messages.lock().unwrap();
    addresses(control).iter().map(|address| messages.get(address).cloned()).collect()
}

/// What the last press made it, while VRChat hasn't reported a value since.
fn expected(app: &AppHandle, control_id: &str, control: &Value) -> Option<TileKind> {
    let now = snapshot(app, control);
    let mut panel = overlay(app).panel.lock().unwrap();
    let (kind, before) = panel.expected.get(control_id)?;
    if *before == now {
        return Some(kind.clone());
    }
    panel.expected.remove(control_id);
    None
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

pub fn avatar_id(app: &AppHandle) -> Option<String> {
    app.state::<AppState>().avatar_details.lock().unwrap().as_ref().map(|details| details.id.clone())
}

/// A parameter's live value as a number.
fn value(app: &AppHandle, address: &str) -> Option<f64> {
    let state = app.state::<AppState>();
    let messages = state.messages.lock().unwrap();
    match messages.get(address)?.args.first()? {
        OscArg::Bool(on) => Some(if *on { 1.0 } else { 0.0 }),
        OscArg::Number(n) => Some(*n),
        OscArg::Str(_) => None
    }
}

fn is_on(live: &dyn Live, control: &Value) -> bool {
    match text(control, "type") {
        Some("boolean") => {
            let on = text(control, "inputAddress").and_then(|address| live.value(address)).is_some_and(|v| v >= 0.5);
            on != control.get("reverse").and_then(Value::as_bool).unwrap_or(false)
        }
        Some("boolean-group") => {
            let inputs = control.get("inputs").and_then(Value::as_array).cloned().unwrap_or_default();
            !inputs.is_empty() && inputs.iter().all(|input| text(input, "inputAddress").and_then(|address| live.value(address)).is_some_and(|v| v >= 0.5))
        }
        _ => false
    }
}

/// The option whose value the parameter has now.
fn current_option(live: &dyn Live, control: &Value) -> Option<usize> {
    let current = live.value(text(control, "inputAddress")?)?;
    control.get("options")?.as_array()?.iter().position(|option| option.get("value").and_then(Value::as_f64).is_some_and(|value| (value - current).abs() < 1e-6))
}

/// A boolean-enum's input that's on: all its `true` parameters are, and none of its `false` ones.
/// An address left blank in the editor doesn't count, as on the app's own tile.
pub fn current_input(control: &Value, is_on: impl Fn(&str) -> bool) -> Option<usize> {
    control.get("inputs")?.as_array()?.iter().position(|input| {
        [("true", true), ("false", false)].into_iter().all(|(side, wanted)| {
            let addresses = input.pointer(&format!("/inputAddress/{side}")).and_then(Value::as_array);
            addresses.into_iter().flatten().filter_map(Value::as_str).filter(|address| !address.trim().is_empty()).all(|address| is_on(address) == wanted)
        })
    })
}

/// What can be picked, by name, and which it's on now: an enum's options, or a
/// boolean-enum's inputs.
fn choices(live: &dyn Live, control: &Value) -> (Vec<String>, Option<usize>) {
    let (list, current) = match text(control, "type") {
        Some("boolean-enum") => ("inputs", current_input(control, |address| live.value(address).is_some_and(|v| v >= 0.5))),
        _ => ("options", current_option(live, control))
    };
    let name = |item: &Value| match text(item, "name").filter(|name| !name.trim().is_empty()) {
        Some(name) => name.to_owned(),
        None => item.get("value").map(Value::to_string).unwrap_or_default()
    };
    let names = control.get(list).and_then(Value::as_array).into_iter().flatten().map(name).collect();
    (names, current)
}

/// A pattern control's choices: Off, then its patterns, by id and name.
fn patterns(control: &Value) -> Vec<(String, String)> {
    let allowed = control.get("allowedPatterns").and_then(Value::as_array).into_iter().flatten();
    std::iter::once((OFF_ID.to_owned(), "Off".to_owned()))
        .chain(allowed.map(|pattern| (text(pattern, "id").unwrap_or_default().to_owned(), text(pattern, "name").unwrap_or_default().to_owned())))
        .collect()
}

/// A bHaptics control's built-in effects.
fn effects(control: &Value) -> Vec<String> {
    control.get("effects").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter(|effect| crate::bhaptics::effects::exists(effect)).map(str::to_owned).collect()
}

/// "heartbeat" -> "Heartbeat", as the app's own labels.
fn label(id: &str) -> String {
    let mut chars = id.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn sensations(control: &Value) -> Vec<String> {
    control.get("sensations").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter(|id| crate::owo::sensations::exists(id)).map(str::to_owned).collect()
}

fn list<T: serde::de::DeserializeOwned>(control: &Value, key: &str) -> Vec<T> {
    control.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|item| serde_json::from_value(item.clone()).ok()).collect()
}

fn part(position: Position, grid: Option<&str>) -> Part {
    let name = match position {
        Position::Head => "Head",
        Position::VestFront => "Front",
        Position::VestBack => "Back",
        Position::ForearmL => "Left arm",
        Position::ForearmR => "Right arm",
        Position::HandL => "Left hand",
        Position::HandR => "Right hand",
        Position::GloveL => "Left glove",
        Position::GloveR => "Right glove",
        Position::FootL => "Left foot",
        Position::FootR => "Right foot"
    };
    let (motors, across) = (position.motors(), position.columns());
    let side = match grid {
        Some("side") => motors,
        Some("motors") => 1,
        _ => 2
    };
    let columns = across.div_ceil(side);
    let mut cells = vec![Vec::new(); columns * motors.div_ceil(across).div_ceil(side)];
    for motor in 0..motors {
        cells[motor / across / side * columns + motor % across / side].push(motor);
    }
    Part { position, name: name.to_owned(), columns, cells }
}

fn number(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

fn voice_effects(control: &Value) -> Vec<Effect> {
    let offered: Vec<Effect> = control.get("effects").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter_map(Effect::parse).collect();
    let all = [Effect::Muffled, Effect::Underwater, Effect::Radio, Effect::SoftMute];
    let kept: Vec<Effect> = all.into_iter().filter(|effect| offered.contains(effect)).collect();
    if kept.is_empty() { vec![Effect::Muffled] } else { kept }
}

fn step(names: &[String], at: usize) -> TileKind {
    TileKind::Step { option: names.get(at).cloned().unwrap_or_default(), at, count: names.len() }
}

pub fn kind(live: &dyn Live, control: &Value) -> Option<TileKind> {
    Some(match text(control, "type")? {
        "boolean" | "boolean-group" => TileKind::Toggle { on: is_on(live, control) },
        "enum" | "boolean-enum" => {
            let (options, current) = choices(live, control);
            TileKind::Menu { options, current }
        }
        "step-enum" => {
            let (names, current) = choices(live, control);
            step(&names, current.unwrap_or(0))
        }
        "voice-fx" if text(control, "kind") != Some("pick") => {
            let (on, left) = live.voice(text(control, "id")?);
            let effect = text(control, "effect").and_then(Effect::parse)?;
            TileKind::Voice { effect: effect.label().to_owned(), on: on.is_some(), timed: text(control, "kind") == Some("timed"), left }
        }
        "intiface-pattern" => {
            let patterns = patterns(control);
            let playing = live.pattern(text(control, "id")?);
            let current = patterns.iter().position(|(id, _)| *id == playing.id);
            let status = playing.recording.unwrap_or_else(|| current.map_or_else(|| "Playing".to_owned(), |at| patterns[at].1.clone()));
            let patterns = patterns.into_iter().map(|(id, name)| Pattern { shape: live.shape(&id), name }).collect();
            TileKind::Pattern { patterns, current, status, mine: playing.mine, longest: live.longest_recording(control) }
        }
        "bhaptics" => TileKind::Body {
            parts: list(control, "positions").into_iter().map(|position| part(position, text(control, "grid"))).collect(),
            effects: effects(control).iter().map(|effect| label(effect)).collect(),
            longest: number(control, "maxHoldMs").unwrap_or(10_000.0).clamp(2_000.0, 30_000.0) as u64
        },
        "voice-fx" => {
            let (on, left) = live.voice(text(control, "id")?);
            let effects = voice_effects(control);
            let own = || (text(control, "effect").and_then(Effect::parse).unwrap_or(effects[0]), number(control, "level").unwrap_or(1.0));
            let (effect, level) = on.unwrap_or_else(own);
            TileKind::VoicePick {
                pick: effects.iter().position(|offered| *offered == effect).unwrap_or(0),
                effects: effects.iter().map(|effect| effect.label().to_owned()).collect(),
                level,
                on: on.is_some(),
                seconds: number(control, "seconds").unwrap_or(1.0).max(1.0) as u64,
                left
            }
        }
        "open-shock-choice" => {
            let range = |key: &str| <[f64; 2]>::from(crate::openshock::bounds(control.get(key)));
            TileKind::Shock { mode: shock_mode(control), power: range("intensity"), time: range("duration"), wait: live.shock_wait(text(control, "id")?) }
        }
        "slider" => TileKind::Level { value: text(control, "inputAddress").and_then(|address| live.value(address)).unwrap_or(0.0) },
        "intiface-toy" => TileKind::Level { value: live.toy(text(control, "id")?, control) },
        "preset" | "button" => TileKind::Press,
        "open-shock-shocker" | "open-shock-fixed" => TileKind::Hold { mode: shock_mode(control), wait: live.shock_wait(text(control, "id")?) },
        "owo" => TileKind::Muscles {
            muscles: list(control, "muscles"),
            sensations: sensations(control).iter().map(|id| label(id)).collect(),
            power: number(control, "maxIntensity").unwrap_or(0.0).clamp(0.0, 1.0),
            wait: live.owo_wait(text(control, "id")?)
        },
        _ => TileKind::AppOnly
    })
}

pub fn is_locked(control: &Value) -> bool {
    ["locked", "unavailable"].iter().any(|key| control.get(key).and_then(Value::as_bool).unwrap_or(false))
}

fn tile(app: &AppHandle, group_id: &str, control: &Value) -> Option<Tile> {
    let kind = kind(&Here(app), control)?;
    let kind = expected(app, text(control, "id")?, control).unwrap_or(kind);
    let live = crate::addons::control_type_live(app, text(control, "type")?);
    Some(Tile {
        group_id: group_id.to_owned(),
        control_id: text(control, "id")?.to_owned(),
        name: text(control, "name").unwrap_or_default().to_owned(),
        kind,
        locked: is_locked(control) || !live,
        blocked: Vec::new(),
        range: (text(control, "type") == Some("intiface-toy")).then(|| crate::server::limits::toy_max(control)).filter(|max| *max < 1.0).map(|max| [0.0, max])
    })
}

pub fn all(groups: &[Value]) -> (Vec<Group>, Vec<(String, Value)>) {
    let named = groups.iter().map(|group| Group { id: text(group, "id").unwrap_or_default().to_owned(), name: text(group, "name").unwrap_or_default().to_owned() }).collect();
    let controls = groups
        .iter()
        .flat_map(|group| {
            let group_id = text(group, "id").unwrap_or_default();
            group.get("controls").and_then(Value::as_array).into_iter().flatten().map(move |control| (group_id.to_owned(), control.clone()))
        })
        .collect();
    (named, controls)
}

pub fn tiles(app: &AppHandle) -> (Vec<Group>, Vec<Tile>) {
    // Building a tile reads the live parameters, so it happens after the server's lock is let go.
    let (groups, controls) = crate::setup::with_groups(app, all);
    let tiles: Vec<Tile> = controls.iter().filter_map(|(group_id, control)| tile(app, group_id, control)).collect();
    // What a press showed only matters while its tile is on the page.
    overlay(app).panel.lock().unwrap().expected.retain(|id, _| tiles.iter().any(|tile| &tile.control_id == id));
    (groups, tiles)
}

fn usable(app: &AppHandle, group_id: &str, control_id: &str) -> Option<(Value, Tile)> {
    let control = crate::setup::find_control(app, group_id, control_id)?;
    let tile = tile(app, group_id, &control).filter(|tile| !tile.locked)?;
    Some((control, tile))
}

fn unless_stopped(app: &AppHandle, group_id: &str, control_id: &str, kind: &str) -> Option<Value> {
    if crate::setup::stop::is_paused(app) {
        return None;
    }
    usable(app, group_id, control_id).map(|(control, _)| control).filter(|control| text(control, "type") == Some(kind))
}

pub fn touch_command(control: &Value, position: Position, motors: &[usize], hold: Option<u32>) -> Option<Value> {
    if text(control, "type") != Some("bhaptics") || !list(control, "positions").contains(&position) {
        return None;
    }
    let mut command = json!({ "type": "bhaptics", "value": "tap", "position": position, "motors": motors });
    if let Some(id) = hold {
        command["value"] = json!("hold");
        command["holdId"] = json!(id);
    }
    Some(command)
}

pub fn touch(app: &AppHandle, group_id: &str, control_id: &str, position: Position, motors: &[usize], hold: Option<u32>) {
    let control = unless_stopped(app, group_id, control_id, "bhaptics");
    if let Some((control, command)) = control.and_then(|control| touch_command(&control, position, motors, hold).map(|command| (control, command))) {
        crate::controls::run(app, &control, &command, None);
    }
}

pub fn first_haptic_command(control: &Value) -> Option<Value> {
    if let Some(effect) = effects(control).first() {
        return Some(json!({ "type": "bhaptics", "value": "effect", "effect": effect }));
    }
    let position: Position = list(control, "positions").into_iter().next()?;
    touch_command(control, position, &(0..position.motors()).collect::<Vec<_>>(), None)
}

pub fn voice_command(control: &Value, on: bool) -> Value {
    let mut command = json!({ "type": "voice-fx", "value": on });
    if on && text(control, "kind") == Some("pick") {
        let effects = voice_effects(control);
        let own = text(control, "effect").and_then(Effect::parse).filter(|effect| effects.contains(effect));
        command["effect"] = json!(own.unwrap_or(effects[0]));
        command["level"] = json!(number(control, "level").unwrap_or(1.0));
    }
    command
}

pub fn sensation_command(control: &Value, sensation: usize, muscles: &[Muscle]) -> Option<Value> {
    if text(control, "type") != Some("owo") {
        return None;
    }
    let reachable: Vec<Muscle> = list(control, "muscles");
    let muscles: Vec<Muscle> = reachable.into_iter().filter(|muscle| muscles.contains(muscle)).collect();
    let sensation = sensations(control).into_iter().nth(sensation).filter(|_| !muscles.is_empty())?;
    Some(json!({ "type": "owo", "value": sensation, "muscles": muscles }))
}

pub fn play_sensation(app: &AppHandle, group_id: &str, control_id: &str, sensation: usize, muscles: &[Muscle]) {
    let control = unless_stopped(app, group_id, control_id, "owo");
    if let Some((control, command)) = control.and_then(|control| sensation_command(&control, sensation, muscles).map(|command| (control, command))) {
        crate::controls::run(app, &control, &command, None);
    }
}

pub fn follow(app: &AppHandle, group_id: &str, control_id: &str, level: f64) -> Option<Value> {
    let control = unless_stopped(app, group_id, control_id, "intiface-pattern")?;
    drive(app, &control, level);
    Some(control)
}

pub fn let_go(app: &AppHandle, control: &Value) {
    drive(app, control, 0.0);
}

fn drive(app: &AppHandle, control: &Value, level: f64) {
    let command = live_command(level);
    crate::toys::holds::claim_as_host(app, control, &command);
    crate::controls::run(app, control, &command, None);
}

pub fn live_command(level: f64) -> Value {
    json!({ "type": "intiface-pattern", "value": VIEWER_LIVE_ID, "level": level })
}

pub fn recording(samples: &[f64]) -> Option<Vec<f64>> {
    let length = samples.len() as f64 * PATTERN_SAMPLE_MS;
    let fits = (PATTERN_MIN_MS..=PATTERN_MAX_MS).contains(&length) && samples.iter().all(|sample| sample.is_finite());
    fits.then(|| samples.iter().map(|sample| sample.clamp(0.0, 100.0)).collect())
}

pub fn play_recording(app: &AppHandle, group_id: &str, control_id: &str, samples: &[f64]) -> bool {
    let (Some(control), Some(samples)) = (unless_stopped(app, group_id, control_id, "intiface-pattern"), recording(samples)) else {
        return false;
    };
    let command = json!({ "type": "intiface-pattern", "value": HOST_PATTERN_ID, "samples": samples });
    crate::toys::holds::claim_as_host(app, &control, &command);
    crate::controls::run(app, &control, &command, None);
    true
}

fn shock_mode(control: &Value) -> ShockMode {
    match text(control, "mode") {
        Some("Vibrate") => ShockMode::Vibrate,
        Some("Sound") => ShockMode::Beep,
        _ => ShockMode::Shock
    }
}

pub fn command(control: &Value, tile: &TileKind, level: Option<f64>, pick: Option<usize>, time: Option<f64>) -> Option<Value> {
    let kind = text(control, "type")?;
    let value = match tile {
        TileKind::Toggle { on } => match kind {
            // The command carries the parameter's value, which `reverse` flips.
            "boolean" => json!(!on != control.get("reverse").and_then(Value::as_bool).unwrap_or(false)),
            _ => json!(!on)
        },
        TileKind::Menu { options, .. } if pick.is_some_and(|pick| pick < options.len()) => json!(pick),
        TileKind::Step { count, .. } if pick.is_some_and(|pick| pick < *count) => json!(pick),
        TileKind::Voice { on, timed, left, .. } if !timed || *left == 0 => json!(!on),
        TileKind::Level { .. } => json!(level.unwrap_or(0.0).clamp(0.0, 1.0)),
        TileKind::Press | TileKind::Hold { .. } => Value::Null,
        TileKind::Shock { .. } if level.is_some() && time.is_some() => Value::Null,
        TileKind::VoicePick { on: true, left, .. } if *left == 0 => json!(false),
        TileKind::VoicePick { on: false, effects, left, .. } if pick.is_some_and(|pick| pick < effects.len()) && (time.is_none() || *left == 0) => json!(true),
        TileKind::Pattern { .. } => json!(patterns(control).get(pick?)?.0),
        TileKind::Body { .. } => return Some(json!({ "type": kind, "value": "effect", "effect": effects(control).get(pick?)? })),
        // Opening the list happens on the panel; only a pick comes here.
        TileKind::Menu { .. } | TileKind::Muscles { .. } | TileKind::Step { .. } | TileKind::Voice { .. } | TileKind::VoicePick { .. } | TileKind::Shock { .. } | TileKind::AppOnly => return None
    };
    let mut command = json!({ "type": kind });
    if !value.is_null() {
        command["value"] = value;
    }
    if matches!(tile, TileKind::Shock { .. }) {
        command["intensity"] = json!(level);
        command["duration"] = json!(time);
    }
    if let (TileKind::VoicePick { .. }, Some(pick)) = (tile, pick) {
        command["effect"] = json!(voice_effects(control).get(pick));
        command["level"] = json!(level.unwrap_or(1.0).clamp(0.0, 1.0));
        command["timed"] = json!(time.is_some());
    }
    Some(command)
}

/// A tile pressed on the panel: what a click on it in the app would do. `pick` is the option
/// picked from a `TileKind::Menu` or stepped to.
pub fn press(app: &AppHandle, group_id: &str, control_id: &str, level: Option<f64>, pick: Option<usize>, time: Option<f64>) {
    let Some((control, tile)) = usable(app, group_id, control_id) else {
        return;
    };
    if matches!(tile.kind, TileKind::Body { .. }) && crate::setup::stop::is_paused(app) {
        return;
    }
    let Some(mut command) = command(&control, &tile.kind, level, pick, time) else {
        return;
    };
    command["groupId"] = json!(group_id);
    command["controlId"] = json!(control_id);
    let shown = match &tile.kind {
        TileKind::Toggle { on } => Some(TileKind::Toggle { on: !on }),
        TileKind::Menu { options, .. } => Some(TileKind::Menu { options: options.clone(), current: pick }),
        TileKind::Step { .. } => pick.map(|pick| step(&choices(&Here(app), &control).0, pick)),
        TileKind::Level { .. } if text(&control, "type") == Some("slider") => Some(TileKind::Level { value: level.unwrap_or(0.0).clamp(0.0, 1.0) }),
        _ => None
    };
    if let Some(shown) = shown {
        // The values from before, so the press shows until VRChat reports the parameter. A press
        // on a tile already showing what it expects keeps the original values.
        let now = snapshot(app, &control);
        let mut panel = overlay(app).panel.lock().unwrap();
        let before = panel.expected.remove(control_id).map_or(now, |(_, before)| before);
        panel.expected.insert(control_id.to_owned(), (shown, before));
    }
    crate::toys::holds::claim_as_host(app, &control, &command);
    crate::controls::run(app, &control, &command, None);
}

/// Pins or unpins a control of the avatar you're wearing.
pub fn set_pinned(app: &AppHandle, control_id: &str, pin: bool) -> Result<(), String> {
    let avatar = avatar_id(app).ok_or("Wear the avatar in VRChat first")?;
    store::with(app, |settings| {
        let list = settings.pinned.entry(avatar).or_default();
        let had = list.iter().any(|id| id == control_id);
        if pin == had {
            return (Ok(()), false);
        }
        if pin {
            list.push(control_id.to_owned());
        } else {
            list.retain(|id| id != control_id);
        }
        (Ok(()), true)
    })
}

/// The controls pinned on the avatar you're wearing.
pub fn pinned_ids(app: &AppHandle) -> Vec<String> {
    avatar_id(app).and_then(|avatar| store::get(app).pinned.get(&avatar).cloned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups() -> Vec<Value> {
        let controls = |ids: &[&str]| ids.iter().map(|id| json!({ "id": id, "name": id })).collect::<Vec<_>>();
        vec![json!({ "id": "a", "controls": controls(&["ears", "tail", "lush"]) }), json!({ "id": "b", "controls": controls(&["shock", "wings", "hat", "boots"]) })]
    }

    #[test]
    fn every_control_comes_with_its_group() {
        let (groups, controls) = all(&groups());
        assert_eq!(groups.iter().map(|group| group.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        let ids: Vec<(&str, &str)> = controls.iter().map(|(group, control)| (group.as_str(), text(control, "id").unwrap())).collect();
        assert_eq!(ids, [("a", "ears"), ("a", "tail"), ("a", "lush"), ("b", "shock"), ("b", "wings"), ("b", "hat"), ("b", "boots")]);
    }

    #[test]
    fn the_input_thats_on_matches_both_its_sides() {
        let input = |on: &[&str], off: &[&str]| json!({ "inputAddress": { "true": on, "false": off } });
        let control = json!({ "inputs": [input(&["hat"], &["cap"]), input(&["cap"], &["hat"]), input(&[""], &["hat", "cap"])] });
        let on = |worn: &'static [&'static str]| current_input(&control, move |address| worn.contains(&address));
        assert_eq!(on(&["hat"]), Some(0));
        assert_eq!(on(&["cap"]), Some(1));
        assert_eq!(on(&[]), Some(2));
        assert_eq!(on(&["hat", "cap"]), None);
    }

    #[test]
    fn voice_effects_come_in_the_apps_order() {
        assert_eq!(voice_effects(&json!({ "effects": ["radio", "gone", "muffled"] })), [Effect::Muffled, Effect::Radio]);
        assert_eq!(voice_effects(&json!({})), [Effect::Muffled]);
    }

    #[test]
    fn a_recording_is_kept_within_its_limits() {
        assert_eq!(recording(&[50.0; 19]), None, "under a second");
        assert_eq!(recording(&[50.0; 1201]), None, "over a minute");
        assert_eq!(recording(&[f64::NAN; 20]), None);
        assert_eq!(recording(&[140.0; 20]), Some(vec![100.0; 20]));
    }

    #[test]
    fn a_part_is_cut_into_the_controls_grid() {
        let vest = |grid| part(Position::VestFront, Some(grid));
        assert_eq!((vest("motors").columns, vest("motors").rows(), vest("motors").cells[6].clone()), (4, 5, vec![6]));
        assert_eq!((vest("coarse").columns, vest("coarse").rows()), (2, 3));
        assert_eq!(vest("coarse").cells[1], [2, 3, 6, 7]);
        assert_eq!(vest("coarse").cells[4], [16, 17], "the last row is on its own");
        assert_eq!(vest("side").cells, [(0..20).collect::<Vec<_>>()]);
        for position in Position::ALL {
            for grid in ["motors", "coarse", "side"] {
                let mut motors: Vec<usize> = part(position, Some(grid)).cells.concat();
                motors.sort_unstable();
                assert_eq!(motors, (0..position.motors()).collect::<Vec<_>>(), "{position:?} {grid}");
            }
        }
    }
}
