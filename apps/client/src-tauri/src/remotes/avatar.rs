use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use super::panel::Devices;
use crate::overlay::panel::pinned;
use crate::owo::model::Muscle;
use crate::server::limits::OFF_ID;
use crate::state::AppState;
use crate::types::{OscArg, OscCommand, OscMessage};

const FILE: &str = "remote-bindings.json";
const PREFIX: &str = "TKOSC/Remote/";
const HOLD: Duration = Duration::from_secs(1);
const ECHO: Duration = Duration::from_millis(500);
const SNAP_BACK: Duration = Duration::from_millis(700);
const SETTLE: Duration = Duration::from_secs(3);
const SHARED: &str = "shared";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Toggle,
    Slider,
    Button,
    Option
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub key: String,
    pub person: u8,
    pub kind: Kind,
    pub index: u32
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub group_id: String,
    pub control_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "type")]
    pub control_type: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool
}

fn one_or_many<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, Vec<Binding>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        One(Binding),
        Many(Vec<Binding>)
    }
    let slots = BTreeMap::<String, Saved>::deserialize(deserializer)?;
    Ok(slots
        .into_iter()
        .map(|(key, saved)| match saved {
            Saved::One(binding) => (key, vec![binding]),
            Saved::Many(bindings) => (key, bindings)
        })
        .collect())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AvatarBindings {
    #[serde(default)]
    pub folders: BTreeMap<String, String>,
    #[serde(default, deserialize_with = "one_or_many")]
    pub slots: BTreeMap<String, Vec<Binding>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>
}

#[derive(Debug, Clone, Serialize)]
pub struct OtherAvatar {
    pub id: String,
    pub name: Option<String>
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bound {
    pub group_id: String,
    pub control_id: String,
    pub name: String,
    pub by_name: bool,
    pub here: bool
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RadialView {
    pub avatar_id: Option<String>,
    pub avatar_name: Option<String>,
    pub slots: Vec<Slot>,
    pub own: bool,
    pub folders: BTreeMap<String, String>,
    pub bound: BTreeMap<String, Bound>,
    pub others: Vec<OtherAvatar>
}

#[derive(Default)]
struct Engine {
    file: Option<BTreeMap<String, AvatarBindings>>,
    touched: HashMap<String, Instant>,
    written: HashMap<String, f64>,
    pressed: HashMap<String, Instant>,
    fired: HashMap<String, (String, Option<Value>)>,
    recent: Vec<(String, f64, Instant)>,
    settling: Option<Instant>,
    last: Option<(String, f64, u64)>
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

pub fn parse(name: &str) -> Option<Slot> {
    let rest = name.strip_prefix(PREFIX)?;
    let mut parts = rest.split('/');
    let person: u8 = parts.next()?.strip_prefix('P')?.parse().ok().filter(|n| (1..=4).contains(n))?;
    let kind = match parts.next()? {
        "Toggle" => Kind::Toggle,
        "Slider" => Kind::Slider,
        "Button" => Kind::Button,
        "Option" => Kind::Option,
        _ => return None
    };
    let index: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Slot { key: rest.to_owned(), person, kind, index })
}

pub fn accepts(kind: Kind, control_type: &str) -> bool {
    match kind {
        Kind::Toggle => matches!(control_type, "boolean" | "boolean-group" | "voice-fx"),
        Kind::Slider => matches!(control_type, "slider" | "intiface-toy"),
        Kind::Option => matches!(control_type, "enum" | "step-enum" | "boolean-enum" | "intiface-pattern"),
        Kind::Button => matches!(control_type, "button" | "preset" | "intiface-toy" | "intiface-pattern" | "bhaptics" | "owo") || crate::openshock::is_shocker(control_type)
    }
}

fn needs_hold(control_type: &str) -> bool {
    matches!(control_type, "intiface-toy" | "intiface-pattern" | "bhaptics" | "owo") || crate::openshock::is_shocker(control_type)
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn arg(args: &Map<String, Value>, address: &str) -> Option<Value> {
    args.get(address)?.get(0).cloned()
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_bool().map(|b| if b { 1.0 } else { 0.0 }))
}

fn migrate(file: &mut BTreeMap<String, AvatarBindings>) {
    if file.contains_key(SHARED) {
        return;
    }
    let fullest = file.iter().max_by_key(|(_, saved)| saved.slots.len()).map(|(id, _)| id.clone());
    let mut shared = fullest.and_then(|id| file.remove(&id)).unwrap_or_default();
    shared.name = None;
    file.insert(SHARED.to_owned(), shared);
}

struct Match<'a> {
    group_id: &'a str,
    control: &'a Value,
    by_name: bool
}

fn each(controls: &Value) -> impl Iterator<Item = (&str, &Value)> {
    controls.as_array().into_iter().flatten().flat_map(|group| {
        let group_id = text(group, "id").unwrap_or_default();
        group.get("controls").and_then(Value::as_array).into_iter().flatten().map(move |control| (group_id, control))
    })
}

fn resolve<'a>(kind: Kind, saved: &[Binding], controls: &'a Value) -> Option<Match<'a>> {
    for binding in saved {
        if let Some((group_id, control)) = each(controls).find(|(group_id, control)| *group_id == binding.group_id && text(control, "id") == Some(&binding.control_id)) {
            return (!binding.off).then_some(Match { group_id, control, by_name: false });
        }
    }
    for binding in saved.iter().filter(|binding| !binding.off && !binding.name.is_empty() && !needs_hold(&binding.control_type)) {
        let name = binding.name.trim().to_lowercase();
        let mut same = each(controls).filter(|(_, control)| {
            let control_type = text(control, "type").unwrap_or_default();
            let fits = if kind == Kind::Button { control_type == binding.control_type } else { accepts(kind, control_type) && !needs_hold(control_type) };
            fits && text(control, "name").is_some_and(|other| other.trim().to_lowercase() == name)
        });
        if let Some((group_id, control)) = same.next() {
            return same.next().is_none().then_some(Match { group_id, control, by_name: true });
        }
    }
    None
}

fn binding_to(group_id: &str, control: &Value) -> Binding {
    let field = |key| text(control, key).unwrap_or_default().to_owned();
    Binding { group_id: group_id.to_owned(), control_id: field("id"), name: field("name"), control_type: field("type"), off: false }
}

fn rebind(kind: Kind, saved: &mut Vec<Binding>, controls: &Value, to: Option<(String, String)>) {
    saved.retain(|binding| find(controls, &binding.group_id, &binding.control_id).is_none());
    match to {
        Some((group_id, control_id)) => {
            let binding = match find(controls, &group_id, &control_id) {
                Some(control) => binding_to(&group_id, control),
                None => Binding { group_id, control_id, ..Binding::default() }
            };
            saved.insert(0, binding);
        }
        None if each(controls).next().is_none() => saved.clear(),
        None => {
            if let Some(found) = resolve(kind, saved, controls) {
                saved.insert(0, Binding { off: true, ..binding_to(found.group_id, found.control) });
            }
        }
    }
}

fn learn(saved: &mut [Binding], controls: &Value) -> bool {
    let mut changed = false;
    for binding in saved {
        let Some(control) = find(controls, &binding.group_id, &binding.control_id) else {
            continue;
        };
        let now = Binding { off: binding.off, ..binding_to(&binding.group_id, control) };
        if *binding != now {
            *binding = now;
            changed = true;
        }
    }
    changed
}

fn bound_view(kind: Kind, saved: &[Binding], controls: &Value) -> Option<Bound> {
    if let Some(found) = resolve(kind, saved, controls) {
        let Binding { group_id, control_id, name, .. } = binding_to(found.group_id, found.control);
        return Some(Bound { group_id, control_id, name, by_name: found.by_name, here: true });
    }
    if saved.iter().any(|binding| binding.off && find(controls, &binding.group_id, &binding.control_id).is_some()) {
        return None;
    }
    let last = saved.iter().find(|binding| !binding.off)?;
    Some(Bound { group_id: last.group_id.clone(), control_id: last.control_id.clone(), name: last.name.clone(), by_name: false, here: false })
}

pub fn command_for(kind: Kind, control: &Value, value: f64) -> Option<Value> {
    let control_type = text(control, "type")?;
    if !accepts(kind, control_type) {
        return None;
    }
    match kind {
        Kind::Toggle if control_type == "voice-fx" => Some(pinned::voice_command(control, value > 0.5)),
        Kind::Toggle => {
            let reverse = control_type == "boolean" && control.get("reverse").and_then(Value::as_bool).unwrap_or(false);
            Some(json!({ "type": control_type, "value": (value > 0.5) != reverse }))
        }
        Kind::Slider => Some(json!({ "type": control_type, "value": value.clamp(0.0, 1.0) })),
        Kind::Option if control_type == "intiface-pattern" => {
            let Some(index) = (value.round() as usize).checked_sub(1) else {
                return release_for(control);
            };
            Some(json!({ "type": control_type, "value": control.get("allowedPatterns")?.as_array()?.get(index)?.get("id")? }))
        }
        Kind::Option => {
            let index = (value.round() as usize).checked_sub(1)?;
            control.get(if control_type == "boolean-enum" { "inputs" } else { "options" })?.as_array()?.get(index)?;
            Some(json!({ "type": control_type, "value": index }))
        }
        Kind::Button => match control_type {
            "intiface-toy" => Some(json!({ "type": control_type, "value": 1.0 })),
            "intiface-pattern" => {
                let first = control.get("allowedPatterns")?.as_array()?.first()?.get("id")?.clone();
                Some(json!({ "type": control_type, "value": first }))
            }
            "bhaptics" => pinned::first_haptic_command(control),
            "owo" => pinned::sensation_command(control, 0, &Muscle::ALL),
            _ => Some(json!({ "type": control_type }))
        }
    }
}

fn release_for(control: &Value) -> Option<Value> {
    match text(control, "type")? {
        "intiface-toy" => Some(json!({ "type": "intiface-toy", "value": 0.0 })),
        "intiface-pattern" => Some(json!({ "type": "intiface-pattern", "value": OFF_ID })),
        _ => None
    }
}

fn value_for(kind: Kind, control: &Value, args: &Map<String, Value>, devices: &Devices) -> Option<f64> {
    let control_type = text(control, "type")?;
    if !accepts(kind, control_type) {
        return None;
    }
    match kind {
        Kind::Toggle if control_type == "voice-fx" => {
            let on = devices.voice.get(text(control, "id")?).and_then(|state| state.get("on")).and_then(Value::as_bool).unwrap_or(false);
            Some(if on { 1.0 } else { 0.0 })
        }
        Kind::Toggle => {
            let address = match control_type {
                "boolean" => text(control, "inputAddress")?,
                _ => control.pointer("/inputs/0/inputAddress")?.as_str()?
            };
            let on = arg(args, address).as_ref().and_then(number).unwrap_or(0.0) > 0.5;
            let reverse = control.get("reverse").and_then(Value::as_bool).unwrap_or(false);
            Some(if on != reverse { 1.0 } else { 0.0 })
        }
        Kind::Slider if control_type == "intiface-toy" => Some(devices.toys.get(text(control, "id")?).copied().unwrap_or(0.0)),
        Kind::Slider => arg(args, text(control, "inputAddress")?).as_ref().and_then(number).or(Some(0.0)),
        Kind::Option if control_type == "intiface-pattern" => {
            let playing = devices.patterns.get(text(control, "id")?).map(|(id, _)| id.as_str());
            let index = control.get("allowedPatterns")?.as_array()?.iter().position(|pattern| playing.is_some() && text(pattern, "id") == playing);
            Some(index.map_or(0.0, |i| (i + 1) as f64))
        }
        Kind::Option if control_type == "boolean-enum" => {
            let current = pinned::current_input(control, |address| arg(args, address).as_ref().and_then(number).is_some_and(|value| value >= 0.5));
            Some(current.map_or(0.0, |i| (i + 1) as f64))
        }
        Kind::Option => {
            let current = arg(args, text(control, "inputAddress")?).as_ref().and_then(number);
            let options = control.get("options")?.as_array()?;
            let index = current.and_then(|current| options.iter().position(|option| option.get("value").and_then(Value::as_f64) == Some(current)));
            Some(index.map_or(0.0, |i| (i + 1) as f64))
        }
        Kind::Button => None
    }
}

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(FILE))
}

fn with<T>(app: &AppHandle, f: impl FnOnce(&mut Engine) -> T) -> T {
    let mut guard = ENGINE.lock().unwrap();
    let engine = guard.get_or_insert_with(Engine::default);
    if engine.file.is_none() {
        let read = path(app).and_then(|path| std::fs::read_to_string(path).map_err(|e| e.to_string()));
        let mut file = read.ok().and_then(|data| serde_json::from_str(&data).ok()).unwrap_or_default();
        migrate(&mut file);
        engine.file = Some(file);
    }
    f(engine)
}

fn avatar(app: &AppHandle) -> Option<(String, String, Vec<Slot>)> {
    let state = app.state::<AppState>();
    let details = state.avatar_details.lock().unwrap();
    let details = details.as_ref()?;
    let mut slots: Vec<Slot> = details.parameters.iter().filter_map(|parameter| parse(&parameter.name)).collect();
    slots.sort_by_key(|slot| (slot.person, slot.kind, slot.index));
    Some((details.id.clone(), details.name.clone(), slots))
}

fn saved_for(engine: &Engine, avatar_id: &str) -> AvatarBindings {
    let file = engine.file.as_ref().unwrap();
    file.get(avatar_id).or_else(|| file.get(SHARED)).cloned().unwrap_or_default()
}

pub fn view(app: &AppHandle) -> RadialView {
    let current = avatar(app);
    let (bindings, own, others) = with(app, |engine| {
        let file = engine.file.as_ref().unwrap();
        let id = current.as_ref().map_or("", |(id, _, _)| id.as_str());
        let others = file.iter().filter(|(key, _)| *key != id && *key != SHARED).map(|(key, saved)| OtherAvatar { id: key.clone(), name: saved.name.clone() }).collect();
        (saved_for(engine, id), file.contains_key(id), others)
    });
    let (avatar_id, avatar_name, slots) = match current {
        Some((id, name, slots)) => (Some(id), Some(name), slots),
        None => (None, None, Vec::new())
    };
    let shared: HashMap<&String, Value> = bindings.folders.iter().map(|(person, remote)| (person, super::controls(app, remote))).collect();
    let bound = slots
        .iter()
        .filter_map(|slot| {
            let controls = shared.get(&slot.person.to_string())?;
            Some((slot.key.clone(), bound_view(slot.kind, bindings.slots.get(&slot.key)?, controls)?))
        })
        .collect();
    RadialView { avatar_id, avatar_name, slots, own, folders: bindings.folders, bound, others }
}

fn write(app: &AppHandle, file: &BTreeMap<String, AvatarBindings>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    let path = path(app)?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())
}

fn edit(app: &AppHandle, change: impl FnOnce(&mut BTreeMap<String, AvatarBindings>, &str, String) -> Result<(), String>) -> Result<(), String> {
    let (id, name, _) = avatar(app).ok_or("No avatar loaded")?;
    with(app, |engine| {
        let mut file = engine.file.clone().unwrap_or_default();
        change(&mut file, &id, name)?;
        write(app, &file)?;
        engine.file = Some(file);
        engine.written.clear();
        Ok::<_, String>(())
    })?;
    let _ = app.emit("remote-radial", view(app));
    crate::overlay::remotes_changed(app);
    sync_all(app);
    Ok(())
}

fn edit_set(app: &AppHandle, change: impl FnOnce(&mut AvatarBindings)) -> Result<(), String> {
    edit(app, |file, id, _| {
        let key = if file.contains_key(id) { id } else { SHARED };
        change(file.entry(key.to_owned()).or_default());
        Ok(())
    })
}

pub fn copy_from(app: &AppHandle, avatar_id: &str) -> Result<(), String> {
    edit(app, |file, id, name| {
        let from = file.get(avatar_id).cloned().ok_or("Nothing saved for that avatar")?;
        file.insert(id.to_owned(), AvatarBindings { name: Some(name), ..from });
        Ok(())
    })
}

pub fn set_own(app: &AppHandle, own: bool) -> Result<(), String> {
    edit(app, |file, id, name| {
        if !own {
            file.remove(id);
        } else if !file.contains_key(id) {
            let shared = file.get(SHARED).cloned().unwrap_or_default();
            file.insert(id.to_owned(), AvatarBindings { name: Some(name), ..shared });
        }
        Ok(())
    })
}

pub fn set_person(app: &AppHandle, person: u8, remote: Option<String>) -> Result<(), String> {
    edit_set(app, |set| {
        let person = person.to_string();
        if set.folders.get(&person) == remote.as_ref() {
            return;
        }
        let prefix = format!("P{person}/");
        set.slots.retain(|key, _| !key.starts_with(&prefix));
        match remote {
            Some(remote) => set.folders.insert(person, remote),
            None => set.folders.remove(&person)
        };
    })
}

fn rename_remote(file: &mut BTreeMap<String, AvatarBindings>, from: &str, to: &str) -> bool {
    let mut changed = false;
    for remote in file.values_mut().flat_map(|set| set.folders.values_mut()).filter(|remote| *remote == from) {
        *remote = to.to_owned();
        changed = from != to;
    }
    changed
}

pub fn removed(app: &AppHandle, id: &str, next_id: &str) {
    let saved = with(app, |engine| {
        let file = engine.file.as_mut().unwrap();
        if rename_remote(file, id, next_id) { write(app, file) } else { Ok(()) }
    });
    if let Err(err) = saved {
        tracing::error!("Couldn't save the radial bindings: {err}");
    }
    let _ = app.emit("remote-radial", view(app));
    crate::overlay::remotes_changed(app);
}

pub fn avatar_changed(app: &AppHandle) {
    let held: Vec<(String, Option<Value>)> = with(app, |engine| {
        engine.touched.clear();
        engine.written.clear();
        engine.recent.clear();
        engine.pressed.clear();
        engine.last = None;
        engine.settling = Some(Instant::now());
        engine.fired.drain().map(|(_, fired)| fired).collect()
    });
    for (remote, release) in held {
        send(app, &remote, release);
    }
    let _ = app.emit("remote-radial", view(app));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SETTLE).await;
        let settled = with(&app, |engine| {
            let settled = !settling(engine);
            if settled {
                engine.written.clear();
            }
            settled
        });
        if settled {
            sync_all(&app);
        }
    });
}

fn settling(engine: &Engine) -> bool {
    engine.settling.is_some_and(|at| at.elapsed() < SETTLE)
}

pub fn controls_changed(app: &AppHandle, remote: &str) {
    let controls = super::controls(app, remote);
    let saved = with(app, |engine| {
        let file = engine.file.as_mut().unwrap();
        let mut changed = false;
        for set in file.values_mut() {
            for (key, saved) in &mut set.slots {
                let theirs = parse(&format!("{PREFIX}{key}")).is_some_and(|slot| set.folders.get(&slot.person.to_string()).map(String::as_str) == Some(remote));
                changed |= theirs && learn(saved, &controls);
            }
        }
        if changed { write(app, file) } else { Ok(()) }
    });
    if let Err(err) = saved {
        tracing::error!("Couldn't save the radial bindings: {err}");
    }
    let _ = app.emit("remote-radial", view(app));
}

fn bound(app: &AppHandle, slot: &Slot) -> Option<(String, Vec<Binding>)> {
    let (id, _, _) = avatar(app)?;
    let mut bindings = with(app, |engine| saved_for(engine, &id));
    Some((bindings.folders.remove(&slot.person.to_string())?, bindings.slots.remove(&slot.key)?))
}

fn address(found: &Match, mut command: Value) -> Value {
    command["groupId"] = json!(found.group_id);
    command["controlId"] = found.control.get("id").cloned().unwrap_or(Value::Null);
    command["controlName"] = found.control.get("name").cloned().unwrap_or(Value::Null);
    command
}

fn send(app: &AppHandle, remote: &str, command: Option<Value>) {
    let Some(command) = command else {
        return;
    };
    if let Err(err) = super::send_command(app, remote, command) {
        tracing::debug!("Radial slot not sent: {err}");
    }
}

fn arg_value(msg: &OscMessage) -> Option<f64> {
    match msg.args.first()? {
        OscArg::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        OscArg::Number(n) => Some(*n),
        OscArg::Str(_) => None
    }
}

pub fn on_parameter(app: &AppHandle, msg: &OscMessage) {
    let Some(name) = msg.address.strip_prefix("/avatar/parameters/") else {
        return;
    };
    let Some(slot) = parse(name) else {
        return;
    };
    let Some(value) = arg_value(msg) else {
        return;
    };
    let echo = with(app, |engine| {
        if settling(engine) || engine.recent.iter().any(|(key, written, at)| *key == slot.key && at.elapsed() < ECHO && (written - value).abs() < 0.001) {
            return true;
        }
        if engine.written.get(&slot.key).is_some_and(|written| (written - value).abs() < 0.001) {
            return true;
        }
        engine.written.remove(&slot.key);
        engine.touched.insert(slot.key.clone(), Instant::now());
        engine.last = Some((slot.key.clone(), value, crate::setup::viewers::now_ms()));
        false
    });
    if echo {
        return;
    }
    let _ = app.emit("remote-slot", json!({ "key": slot.key, "value": value }));
    crate::overlay::remotes_changed(app);
    if !crate::addons::is_on(app, "remotes") {
        return;
    }
    if slot.kind == Kind::Button && value <= 0.5 {
        let fired = with(app, |engine| {
            engine.pressed.remove(&slot.key);
            engine.fired.remove(&slot.key)
        });
        if let Some((remote, Some(release))) = fired {
            if let Err(err) = super::send_release(app, &remote, release) {
                tracing::debug!("Radial release not sent: {err}");
            }
        }
        return;
    }
    let Some((remote, saved)) = bound(app, &slot) else {
        return;
    };
    let Some((controls, ..)) = super::room(app, &remote) else {
        return;
    };
    let Some(found) = resolve(slot.kind, &saved, &controls) else {
        return;
    };
    let command = command_for(slot.kind, found.control, value).map(|command| address(&found, command));

    if slot.kind != Kind::Button {
        match release_for(found.control).map(|release| address(&found, release)).filter(|release| command.as_ref() == Some(release)) {
            Some(release) => {
                if let Err(err) = super::send_release(app, &remote, release) {
                    tracing::debug!("Radial release not sent: {err}");
                }
            }
            None => send(app, &remote, command)
        }
        snap_back(app, remote);
        return;
    }
    if command.is_none() {
        return;
    }
    if !needs_hold(text(found.control, "type").unwrap_or_default()) {
        send(app, &remote, command);
        return;
    }
    let release = release_for(found.control).map(|release| address(&found, release));
    let pressed_at = Instant::now();
    with(app, |engine| engine.pressed.insert(slot.key.clone(), pressed_at));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(HOLD).await;
        let still = with(&app, |engine| {
            let still = engine.pressed.get(&slot.key) == Some(&pressed_at);
            if still {
                engine.fired.insert(slot.key.clone(), (remote.clone(), release));
            }
            still
        });
        if still {
            send(&app, &remote, command);
        }
    });
}

fn snap_back(app: &AppHandle, remote: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SNAP_BACK).await;
        sync(&app, &remote);
    });
}

fn sync_all(app: &AppHandle) {
    for id in super::ids(app) {
        sync(app, &id);
    }
}

pub fn sync(app: &AppHandle, remote: &str) {
    let Some((avatar_id, _, slots)) = avatar(app) else {
        return;
    };
    let Some((controls, args, devices)) = super::room(app, remote) else {
        return;
    };
    let (bindings, settling) = with(app, |engine| (saved_for(engine, &avatar_id), settling(engine)));
    if settling {
        return;
    }
    let state = app.state::<AppState>();
    for slot in slots {
        if slot.kind == Kind::Button || bindings.folders.get(&slot.person.to_string()).map(String::as_str) != Some(remote) {
            continue;
        }
        let Some(found) = bindings.slots.get(&slot.key).and_then(|saved| resolve(slot.kind, saved, &controls)) else {
            continue;
        };
        let Some(value) = value_for(slot.kind, found.control, &args, &devices) else {
            continue;
        };
        let write = with(app, |engine| {
            let recent = engine.touched.get(&slot.key).is_some_and(|at| at.elapsed() < ECHO);
            let same = engine.written.get(&slot.key).is_some_and(|written| (written - value).abs() < 0.001);
            if recent || same {
                return false;
            }
            engine.written.insert(slot.key.clone(), value);
            engine.recent.retain(|(_, _, at)| at.elapsed() < ECHO);
            engine.recent.push((slot.key.clone(), value, Instant::now()));
            true
        });
        if !write {
            continue;
        }
        let arg = match slot.kind {
            Kind::Toggle => OscArg::Bool(value > 0.5),
            _ => OscArg::Number(value)
        };
        let command = OscCommand { address: format!("/avatar/parameters/{PREFIX}{}", slot.key), args: vec![arg] };
        if let Err(err) = crate::osc::send(&state, &command) {
            tracing::debug!("Couldn't write a radial slot: {err}");
        }
    }
}

pub fn bind(app: &AppHandle, key: &str, to: Option<(String, String)>) -> Result<(), String> {
    let slot = parse(&format!("{PREFIX}{key}")).ok_or("Not a radial slot")?;
    let folders = view(app).folders;
    let controls = folders.get(&slot.person.to_string()).map_or(Value::Null, |remote| super::controls(app, remote));
    edit_set(app, |set| {
        let saved = set.slots.entry(slot.key.clone()).or_default();
        rebind(slot.kind, saved, &controls, to);
        if saved.is_empty() {
            set.slots.remove(&slot.key);
        }
    })
}

fn kinds_for(control_type: &str) -> Vec<String> {
    [Kind::Toggle, Kind::Slider, Kind::Button, Kind::Option].into_iter().filter(|kind| accepts(*kind, control_type)).map(|kind| format!("{kind:?}")).collect()
}

pub fn panel(app: &AppHandle) -> crate::wrist::protocol::Remote {
    use crate::wrist::protocol::{Remote, RemoteChoice, RemoteFolder, RemoteLast, RemoteSlot};
    let current = view(app);
    let last = with(app, |engine| engine.last.clone()).map(|(key, value, at)| RemoteLast { key, value, at });
    let mut people: Vec<u8> = current.slots.iter().map(|slot| slot.person).collect();
    people.dedup();
    let remotes = super::list(app);
    let folders = people
        .into_iter()
        .map(|person| {
            let remote = current.folders.get(&person.to_string()).and_then(|id| remotes.iter().find(|remote| &remote.record.id == id));
            let online = remote.is_some_and(|remote| remote.status == super::Status::Online);
            let controls = remote.filter(|_| online).map(|remote| remote.controls.clone()).unwrap_or(Value::Null);
            let args = remote.map(|remote| remote.args.clone()).unwrap_or_default();
            let devices = remote.map(|remote| remote.devices.clone()).unwrap_or_default();
            let slots = current
                .slots
                .iter()
                .filter(|slot| slot.person == person)
                .map(|slot| {
                    let bound = current.bound.get(&slot.key);
                    let control = bound.filter(|bound| bound.here).and_then(|bound| find(&controls, &bound.group_id, &bound.control_id));
                    RemoteSlot {
                        key: slot.key.clone(),
                        kind: format!("{:?}", slot.kind),
                        index: slot.index,
                        control: control.and_then(|control| text(control, "name")).map(str::to_owned).or_else(|| bound.map(|_| "Not shared now".to_owned())),
                        value: control.and_then(|control| value_for(slot.kind, control, &args, &devices)),
                        hold: control.and_then(|control| text(control, "type")).is_some_and(needs_hold)
                    }
                })
                .collect();
            let choices = controls
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|group| {
                    let group_id = text(group, "id").unwrap_or_default().to_owned();
                    group.get("controls").and_then(Value::as_array).into_iter().flatten().filter_map(move |control| {
                        let kinds = kinds_for(text(control, "type")?);
                        if kinds.is_empty() {
                            return None;
                        }
                        Some(RemoteChoice { group_id: group_id.clone(), control_id: text(control, "id")?.to_owned(), name: text(control, "name")?.to_owned(), kinds })
                    })
                })
                .collect();
            RemoteFolder {
                person,
                remote: remote.map(|remote| remote.record.id.clone()),
                who: remote.map(|remote| remote.shown_name().to_owned()),
                status: remote.map_or("Nobody picked", |remote| remote.shown_status()).to_owned(),
                online,
                slots,
                choices
            }
        })
        .collect();
    Remote { people: super::panel::people(app, &remotes), folders, last }
}

pub fn find<'a>(controls: &'a Value, group_id: &str, control_id: &str) -> Option<&'a Value> {
    each(controls).find(|(group, control)| *group == group_id && text(control, "id") == Some(control_id)).map(|(_, control)| control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_slot_names() {
        assert_eq!(parse("TKOSC/Remote/P2/Slider/3"), Some(Slot { key: "P2/Slider/3".into(), person: 2, kind: Kind::Slider, index: 3 }));
        assert!(parse("TKOSC/Remote/P5/Toggle/1").is_none());
        assert!(parse("TKOSC/Remote/P1/Dial/1").is_none());
        assert!(parse("TKOSC/Remote/P1/Toggle/1/x").is_none());
        assert!(parse("TKOSC/Panic").is_none());
    }

    #[test]
    fn a_removed_remote_keeps_its_folder_and_slots_for_later() {
        let folders = BTreeMap::from([("1".to_owned(), "old".to_owned()), ("2".to_owned(), "kim".to_owned())]);
        let slots = BTreeMap::from([("P1/Toggle/1".to_owned(), vec![Binding::default()])]);
        let mut file = BTreeMap::from([(SHARED.to_owned(), AvatarBindings { folders, slots: slots.clone(), name: None })]);
        assert!(rename_remote(&mut file, "old", "new"));
        assert!(!rename_remote(&mut file, "new", "new"));
        assert_eq!(file[SHARED].folders["1"], "new");
        assert_eq!(file[SHARED].folders["2"], "kim");
        assert_eq!(file[SHARED].slots, slots);
    }

    #[test]
    fn slot_kinds_only_take_matching_controls() {
        assert!(accepts(Kind::Toggle, "boolean"));
        assert!(accepts(Kind::Slider, "intiface-toy"));
        assert!(accepts(Kind::Button, "intiface-toy"));
        assert!(accepts(Kind::Button, "open-shock-shocker"));
        assert!(accepts(Kind::Option, "intiface-pattern"));
        assert!(command_for(Kind::Toggle, &json!({ "type": "slider" }), 1.0).is_none());
    }

    #[test]
    fn slot_values_become_commands() {
        let options = json!({ "type": "enum", "options": [{ "value": 4 }, { "value": 9 }] });
        assert_eq!(command_for(Kind::Option, &options, 2.0), Some(json!({ "type": "enum", "value": 1 })), "its place in the list, not its value");
        assert_eq!(command_for(Kind::Option, &options, 0.0), None);
        assert_eq!(command_for(Kind::Option, &options, 3.0), None);
        assert_eq!(command_for(Kind::Toggle, &json!({ "type": "boolean" }), 1.0), Some(json!({ "type": "boolean", "value": true })));
        assert_eq!(command_for(Kind::Toggle, &json!({ "type": "boolean", "reverse": true }), 1.0), Some(json!({ "type": "boolean", "value": false })));
        assert_eq!(command_for(Kind::Slider, &json!({ "type": "slider" }), 1.4), Some(json!({ "type": "slider", "value": 1.0 })));
        let pattern = json!({ "type": "intiface-pattern", "allowedPatterns": [{ "id": "wave" }] });
        assert_eq!(command_for(Kind::Button, &pattern, 1.0), Some(json!({ "type": "intiface-pattern", "value": "wave" })));
        assert!(needs_hold("open-shock-fixed") && !needs_hold("button"));
    }

    #[test]
    fn room_values_come_back_as_slot_values() {
        let args = json!({ "/a": [true], "/s": [0.25], "/e": [9] }).as_object().cloned().unwrap();
        assert_eq!(value_for(Kind::Toggle, &json!({ "type": "boolean", "inputAddress": "/a" }), &args, &Devices::default()), Some(1.0));
        assert_eq!(value_for(Kind::Toggle, &json!({ "type": "boolean", "inputAddress": "/a", "reverse": true }), &args, &Devices::default()), Some(0.0));
        assert_eq!(value_for(Kind::Slider, &json!({ "type": "slider", "inputAddress": "/s" }), &args, &Devices::default()), Some(0.25));
        let options = json!({ "type": "enum", "inputAddress": "/e", "options": [{ "value": 4 }, { "value": 9 }] });
        assert_eq!(value_for(Kind::Option, &options, &args, &Devices::default()), Some(2.0));
        assert_eq!(value_for(Kind::Button, &json!({ "type": "button" }), &args, &Devices::default()), None);
    }

    #[test]
    fn a_toy_follows_a_slider_and_a_pattern_an_option() {
        let toy = json!({ "id": "t", "type": "intiface-toy" });
        assert_eq!(command_for(Kind::Slider, &toy, 0.3), Some(json!({ "type": "intiface-toy", "value": 0.3 })));
        assert_eq!(command_for(Kind::Slider, &toy, 0.0), release_for(&toy), "letting go still works while stopped");
        let pattern = json!({ "id": "p", "type": "intiface-pattern", "allowedPatterns": [{ "id": "wave" }, { "id": "pulse" }] });
        assert_eq!(command_for(Kind::Option, &pattern, 2.0), Some(json!({ "type": "intiface-pattern", "value": "pulse" })));
        assert_eq!(command_for(Kind::Option, &pattern, 0.0), release_for(&pattern));
        assert_eq!(command_for(Kind::Option, &pattern, 3.0), None);
        let mut devices = Devices::default();
        assert_eq!(value_for(Kind::Slider, &toy, &Map::new(), &devices), Some(0.0));
        assert_eq!(value_for(Kind::Option, &pattern, &Map::new(), &devices), Some(0.0));
        devices.apply("intiface-value-update", &json!({ "controlId": "t", "value": 0.6 }));
        devices.apply("intiface-pattern-value-update", &json!({ "controlId": "p", "value": "pulse" }));
        assert_eq!(value_for(Kind::Slider, &toy, &Map::new(), &devices), Some(0.6));
        assert_eq!(value_for(Kind::Option, &pattern, &Map::new(), &devices), Some(2.0));
    }

    #[test]
    fn a_slider_or_option_never_lands_on_a_toy_by_name() {
        for (kind, own, toy) in [(Kind::Slider, "slider", "intiface-toy"), (Kind::Option, "enum", "intiface-pattern")] {
            let mut saved = Vec::new();
            rebind(kind, &mut saved, &shared(&[control("a", "Fun", own)]), at("a"));
            assert_eq!(picked(kind, &saved, &shared(&[control("b", "Fun", toy)])), None);
        }
    }

    #[test]
    fn every_control_type_fits_a_slot() {
        let schema: Value = serde_json::from_str(include_str!("../../../../../packages/shared-ui/control-types.schema.json")).unwrap();
        let mut types = Vec::new();
        for shape in schema["definitions"]["ControlType"]["anyOf"].as_array().unwrap() {
            let shape = &shape["properties"]["type"];
            types.extend(shape["const"].as_str());
            types.extend(shape["enum"].as_array().into_iter().flatten().filter_map(Value::as_str));
        }
        assert!(types.len() >= 16, "{types:?}");
        for control_type in types {
            let held_only = control_type == crate::openshock::HOLD_TYPE;
            assert_eq!(kinds_for(control_type).is_empty(), held_only, "{control_type}");
        }
    }

    #[test]
    fn a_toggle_logic_option_is_the_input_thats_on() {
        let hats = json!({ "type": "boolean-enum", "inputs": [
            { "id": "cap", "inputAddress": { "true": ["/cap"], "false": ["/bow"] } },
            { "id": "bow", "inputAddress": { "true": ["/bow"], "false": ["/cap"] } }
        ] });
        assert_eq!(command_for(Kind::Option, &hats, 2.0), Some(json!({ "type": "boolean-enum", "value": 1 })));
        assert_eq!(command_for(Kind::Option, &hats, 3.0), None);
        let args = json!({ "/cap": [false], "/bow": [true] }).as_object().cloned().unwrap();
        assert_eq!(value_for(Kind::Option, &hats, &args, &Devices::default()), Some(2.0));
        assert_eq!(value_for(Kind::Option, &hats, &Map::new(), &Devices::default()), Some(0.0));
    }

    #[test]
    fn voice_and_haptics_commands_pass_their_checks() {
        let passes = |kind, control: Value, value| {
            let command = command_for(kind, &control, value).unwrap();
            crate::server::limits::sanitize_command(&control, &command).unwrap_or_else(|| panic!("dropped: {command}"))
        };
        let mut playing = Devices::default();
        playing.apply("voicefx-value-update", &json!({ "controls": { "v": { "on": true } } }));
        for kind in ["toggle", "timed", "pick"] {
            let voice = json!({ "id": "v", "type": "voice-fx", "kind": kind, "effect": "muffled", "level": 0.4, "effects": ["radio"] });
            assert_eq!(passes(Kind::Toggle, voice.clone(), 1.0)["value"], json!(true));
            assert_eq!(passes(Kind::Toggle, voice.clone(), 0.0)["value"], json!(false));
            assert_eq!(value_for(Kind::Toggle, &voice, &Map::new(), &playing), Some(1.0));
            assert_eq!(value_for(Kind::Toggle, &voice, &Map::new(), &Devices::default()), Some(0.0));
        }
        let mut vest = json!({ "type": "bhaptics", "maxIntensity": 0.5, "positions": ["VestFront"], "effects": ["rain"] });
        assert_eq!(passes(Kind::Button, vest.clone(), 1.0)["effect"], json!("rain"));
        vest["effects"] = json!([]);
        assert_eq!(passes(Kind::Button, vest, 1.0)["motors"].as_array().unwrap().len(), 20);
        let owo = json!({ "type": "owo", "maxIntensity": 0.5, "sensations": ["tap"], "muscles": ["ArmL", "ArmR"] });
        assert_eq!(passes(Kind::Button, owo, 1.0)["muscles"], json!(["ArmR", "ArmL"]));
    }

    fn control(id: &str, name: &str, control_type: &str) -> Value {
        json!({ "id": id, "name": name, "type": control_type })
    }

    fn shared(controls: &[Value]) -> Value {
        json!([{ "id": "g", "name": "Group", "controls": controls }])
    }

    fn at(id: &str) -> Option<(String, String)> {
        Some(("g".into(), id.into()))
    }

    fn picked(kind: Kind, saved: &[Binding], controls: &Value) -> Option<(String, bool)> {
        resolve(kind, saved, controls).map(|found| (text(found.control, "id").unwrap().to_owned(), found.by_name))
    }

    #[test]
    fn a_slot_remembers_a_control_for_each_of_their_avatars() {
        let first = shared(&[control("a", "Glasses", "boolean")]);
        let second = shared(&[control("b", "Hoodie", "boolean"), control("c", "Hat", "boolean")]);
        let mut saved = Vec::new();
        rebind(Kind::Toggle, &mut saved, &first, at("a"));
        assert_eq!(picked(Kind::Toggle, &saved, &second), None);
        rebind(Kind::Toggle, &mut saved, &second, at("b"));
        rebind(Kind::Toggle, &mut saved, &second, at("c"));
        assert_eq!(picked(Kind::Toggle, &saved, &first), Some(("a".into(), false)));
        assert_eq!(picked(Kind::Toggle, &saved, &second), Some(("c".into(), false)));
        assert_eq!(saved.len(), 2);
    }

    #[test]
    fn an_unbound_avatar_matches_by_name_only_when_its_clear() {
        let mut saved = Vec::new();
        rebind(Kind::Toggle, &mut saved, &shared(&[control("a", "Ears", "boolean")]), at("a"));
        assert_eq!(picked(Kind::Toggle, &saved, &shared(&[control("b", " ears", "boolean-group")])), Some(("b".into(), true)));
        assert_eq!(picked(Kind::Toggle, &saved, &shared(&[control("b", "Ears", "slider")])), None);
        assert_eq!(picked(Kind::Toggle, &saved, &shared(&[control("b", "Ears", "boolean"), control("c", "Ears", "boolean")])), None);
    }

    #[test]
    fn toys_patterns_and_shocks_never_match_by_name() {
        for held in ["intiface-toy", "intiface-pattern", "open-shock-shocker", "bhaptics", "owo"] {
            let mut saved = Vec::new();
            rebind(Kind::Button, &mut saved, &shared(&[control("a", "Fun", held)]), at("a"));
            assert_eq!(picked(Kind::Button, &saved, &shared(&[control("b", "Fun", held)])), None);
            assert_eq!(picked(Kind::Button, &saved, &shared(&[control("b", "Fun", "button")])), None);
            let mut saved = Vec::new();
            rebind(Kind::Button, &mut saved, &shared(&[control("a", "Fun", "button")]), at("a"));
            assert_eq!(picked(Kind::Button, &saved, &shared(&[control("b", "Fun", held)])), None);
        }
    }

    #[test]
    fn clearing_a_match_sticks_on_that_avatar_only() {
        let first = shared(&[control("a", "Ears", "boolean")]);
        let second = shared(&[control("b", "Ears", "boolean")]);
        let mut saved = Vec::new();
        rebind(Kind::Toggle, &mut saved, &first, at("a"));
        rebind(Kind::Toggle, &mut saved, &second, None);
        assert_eq!(picked(Kind::Toggle, &saved, &second), None);
        assert_eq!(bound_view(Kind::Toggle, &saved, &second), None);
        assert_eq!(picked(Kind::Toggle, &saved, &first), Some(("a".into(), false)));
        rebind(Kind::Toggle, &mut saved, &second, at("b"));
        assert_eq!(picked(Kind::Toggle, &saved, &second), Some(("b".into(), false)));
        rebind(Kind::Toggle, &mut saved, &Value::Null, None);
        assert!(saved.is_empty());
    }

    #[test]
    fn bindings_from_one_avatar_become_the_shared_ones() {
        let old = json!({
            "avtr_1": { "folders": { "1": "r" }, "slots": { "P1/Toggle/1": { "groupId": "g", "controlId": "a" } }, "name": "One" },
            "avtr_2": { "folders": { "1": "r" }, "slots": {}, "name": "Two" }
        });
        let mut file: BTreeMap<String, AvatarBindings> = serde_json::from_value(old).unwrap();
        migrate(&mut file);
        assert_eq!(file.keys().collect::<Vec<_>>(), ["avtr_2", SHARED]);
        let saved = file.get_mut(SHARED).unwrap().slots.get_mut("P1/Toggle/1").unwrap();
        assert!(learn(saved, &shared(&[control("a", "Ears", "boolean")])));
        assert_eq!(picked(Kind::Toggle, saved, &shared(&[control("b", "Ears", "boolean")])), Some(("b".into(), true)));
        let again: BTreeMap<String, AvatarBindings> = serde_json::from_str(&serde_json::to_string(&file).unwrap()).unwrap();
        assert_eq!(again, file);
    }
}
