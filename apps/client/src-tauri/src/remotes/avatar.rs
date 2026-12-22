use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::types::{OscArg, OscCommand, OscMessage};

const FILE: &str = "remote-bindings.json";
const PREFIX: &str = "TKOSC/Remote/";
const HOLD: Duration = Duration::from_secs(1);
const ECHO: Duration = Duration::from_millis(500);
const SNAP_BACK: Duration = Duration::from_millis(700);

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub group_id: String,
    pub control_id: String
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AvatarBindings {
    #[serde(default)]
    pub folders: BTreeMap<String, String>,
    #[serde(default)]
    pub slots: BTreeMap<String, Binding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>
}

#[derive(Debug, Clone, Serialize)]
pub struct OtherAvatar {
    pub id: String,
    pub name: Option<String>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RadialView {
    pub avatar_id: Option<String>,
    pub avatar_name: Option<String>,
    pub slots: Vec<Slot>,
    pub bindings: AvatarBindings,
    pub others: Vec<OtherAvatar>
}

#[derive(Default)]
struct Engine {
    file: Option<BTreeMap<String, AvatarBindings>>,
    touched: HashMap<String, Instant>,
    written: HashMap<String, f64>,
    pressed: HashMap<String, Instant>,
    fired: HashMap<String, Value>,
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
        Kind::Toggle => matches!(control_type, "boolean" | "boolean-group"),
        Kind::Slider => control_type == "slider",
        Kind::Option => matches!(control_type, "enum" | "step-enum"),
        Kind::Button => matches!(control_type, "button" | "preset" | "intiface-toy" | "intiface-pattern") || control_type.starts_with("open-shock")
    }
}

fn needs_hold(control_type: &str) -> bool {
    matches!(control_type, "intiface-toy" | "intiface-pattern") || control_type.starts_with("open-shock")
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

pub fn command_for(kind: Kind, control: &Value, value: f64) -> Option<Value> {
    let control_type = text(control, "type")?;
    if !accepts(kind, control_type) {
        return None;
    }
    match kind {
        Kind::Toggle => Some(json!({ "type": control_type, "value": value > 0.5 })),
        Kind::Slider => Some(json!({ "type": "slider", "value": value.clamp(0.0, 1.0) })),
        Kind::Option => {
            let n = value.round() as usize;
            let option = control.get("options")?.as_array()?.get(n.checked_sub(1)?)?;
            Some(json!({ "type": control_type, "value": option.get("value")? }))
        }
        Kind::Button => match control_type {
            "intiface-toy" => Some(json!({ "type": control_type, "value": 1.0 })),
            "intiface-pattern" => {
                let first = control.get("allowedPatterns")?.as_array()?.first()?.get("id")?.clone();
                Some(json!({ "type": control_type, "value": first }))
            }
            _ => Some(json!({ "type": control_type }))
        }
    }
}

fn release_for(control: &Value) -> Option<Value> {
    match text(control, "type")? {
        "intiface-toy" => Some(json!({ "type": "intiface-toy", "value": 0.0 })),
        "intiface-pattern" => Some(json!({ "type": "intiface-pattern", "value": crate::server::limits::OFF_ID })),
        _ => None
    }
}

pub fn value_for(kind: Kind, control: &Value, args: &Map<String, Value>) -> Option<f64> {
    let control_type = text(control, "type")?;
    if !accepts(kind, control_type) {
        return None;
    }
    match kind {
        Kind::Toggle => {
            let address = match control_type {
                "boolean" => text(control, "inputAddress")?,
                _ => control.pointer("/inputs/0/inputAddress")?.as_str()?
            };
            let on = arg(args, address).as_ref().and_then(number).unwrap_or(0.0) > 0.5;
            let reverse = control.get("reverse").and_then(Value::as_bool).unwrap_or(false);
            Some(if on != reverse { 1.0 } else { 0.0 })
        }
        Kind::Slider => arg(args, text(control, "inputAddress")?).as_ref().and_then(number).or(Some(0.0)),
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
        engine.file = Some(read.ok().and_then(|data| serde_json::from_str(&data).ok()).unwrap_or_default());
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

pub fn view(app: &AppHandle) -> RadialView {
    let current = avatar(app);
    let (bindings, others) = with(app, |engine| {
        let file = engine.file.as_ref().unwrap();
        let id = current.as_ref().map(|(id, _, _)| id.as_str());
        let bindings = id.and_then(|id| file.get(id)).cloned().unwrap_or_default();
        let others = file.iter().filter(|(key, _)| Some(key.as_str()) != id).map(|(key, saved)| OtherAvatar { id: key.clone(), name: saved.name.clone() }).collect();
        (bindings, others)
    });
    let (avatar_id, avatar_name, slots) = match current {
        Some((id, name, slots)) => (Some(id), Some(name), slots),
        None => (None, None, Vec::new())
    };
    RadialView { avatar_id, avatar_name, slots, bindings, others }
}

pub fn save(app: &AppHandle, mut bindings: AvatarBindings) -> Result<(), String> {
    let (id, name, _) = avatar(app).ok_or("No avatar loaded")?;
    bindings.name = Some(name);
    let json = with(app, |engine| {
        let file = engine.file.as_mut().unwrap();
        file.insert(id, bindings);
        engine.written.clear();
        serde_json::to_string_pretty(file).map_err(|e| e.to_string())
    })?;
    let path = path(app)?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())?;
    let _ = app.emit("remote-radial", view(app));
    sync_all(app);
    Ok(())
}

pub fn copy_from(app: &AppHandle, avatar_id: &str) -> Result<(), String> {
    let from = with(app, |engine| engine.file.as_ref().unwrap().get(avatar_id).cloned()).ok_or("Nothing saved for that avatar")?;
    save(app, from)
}

pub fn avatar_changed(app: &AppHandle) {
    with(app, |engine| {
        engine.touched.clear();
        engine.written.clear();
        engine.pressed.clear();
        engine.fired.clear();
        engine.last = None;
    });
    let _ = app.emit("remote-radial", view(app));
    sync_all(app);
}

fn bound(app: &AppHandle, slot: &Slot) -> Option<(String, Binding)> {
    let (id, _, _) = avatar(app)?;
    with(app, |engine| {
        let bindings = engine.file.as_ref()?.get(&id)?;
        let remote = bindings.folders.get(&slot.person.to_string())?.clone();
        Some((remote, bindings.slots.get(&slot.key)?.clone()))
    })
}

fn send(app: &AppHandle, remote: &str, binding: &Binding, control: &Value, mut command: Value) {
    command["groupId"] = json!(binding.group_id);
    command["controlId"] = json!(binding.control_id);
    command["controlName"] = control.get("name").cloned().unwrap_or(Value::Null);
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
    let Some((remote, binding)) = bound(app, &slot) else {
        return;
    };
    let Some(control) = super::control(app, &remote, &binding.group_id, &binding.control_id) else {
        return;
    };
    let control_type = text(&control, "type").unwrap_or_default().to_owned();

    if slot.kind != Kind::Button {
        if let Some(command) = command_for(slot.kind, &control, value) {
            send(app, &remote, &binding, &control, command);
        }
        snap_back(app, remote);
        return;
    }

    if value <= 0.5 {
        let fired = with(app, |engine| {
            engine.pressed.remove(&slot.key);
            engine.fired.remove(&slot.key)
        });
        if fired.is_some() {
            if let Some(release) = release_for(&control) {
                send(app, &remote, &binding, &control, release);
            }
        }
        return;
    }

    let Some(command) = command_for(Kind::Button, &control, value) else {
        return;
    };
    if !needs_hold(&control_type) {
        send(app, &remote, &binding, &control, command);
        return;
    }
    let pressed_at = Instant::now();
    with(app, |engine| engine.pressed.insert(slot.key.clone(), pressed_at));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(HOLD).await;
        let still = with(&app, |engine| {
            let still = engine.pressed.get(&slot.key) == Some(&pressed_at);
            if still {
                engine.fired.insert(slot.key.clone(), command.clone());
            }
            still
        });
        if still {
            send(&app, &remote, &binding, &control, command);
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
    let Some((controls, args)) = super::room(app, remote) else {
        return;
    };
    let bindings = with(app, |engine| engine.file.as_ref().unwrap().get(&avatar_id).cloned());
    let Some(bindings) = bindings else {
        return;
    };
    let state = app.state::<AppState>();
    for slot in slots {
        if slot.kind == Kind::Button || bindings.folders.get(&slot.person.to_string()).map(String::as_str) != Some(remote) {
            continue;
        }
        let Some(binding) = bindings.slots.get(&slot.key) else {
            continue;
        };
        let Some(control) = find(&controls, &binding.group_id, &binding.control_id) else {
            continue;
        };
        let Some(value) = value_for(slot.kind, control, &args) else {
            continue;
        };
        let write = with(app, |engine| {
            let recent = engine.touched.get(&slot.key).is_some_and(|at| at.elapsed() < ECHO);
            let same = engine.written.get(&slot.key).is_some_and(|written| (written - value).abs() < 0.001);
            if recent || same {
                return false;
            }
            engine.written.insert(slot.key.clone(), value);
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

pub fn bind(app: &AppHandle, slot: &str, to: Option<(String, String)>) -> Result<(), String> {
    let mut bindings = view(app).bindings;
    match to {
        Some((group_id, control_id)) => bindings.slots.insert(slot.to_owned(), Binding { group_id, control_id }),
        None => bindings.slots.remove(slot)
    };
    save(app, bindings)
}

fn kinds_for(control_type: &str) -> Vec<String> {
    [Kind::Toggle, Kind::Slider, Kind::Button, Kind::Option].into_iter().filter(|kind| accepts(*kind, control_type)).map(|kind| format!("{kind:?}")).collect()
}

pub fn panel(app: &AppHandle) -> crate::wrist::protocol::Remote {
    use crate::wrist::protocol::{Remote, RemoteAsk, RemoteChoice, RemoteFolder, RemoteLast, RemoteSlot};
    let asking = crate::server::remote_waiting(app).into_iter().map(|(peer_id, discord_id, name)| RemoteAsk { peer_id, discord_id, name }).collect();
    let current = view(app);
    let last = with(app, |engine| engine.last.clone()).map(|(key, value, at)| RemoteLast { key, value, at });
    let mut people: Vec<u8> = current.slots.iter().map(|slot| slot.person).collect();
    people.dedup();
    let remotes = super::list(app);
    let folders = people
        .into_iter()
        .map(|person| {
            let remote = current.bindings.folders.get(&person.to_string()).and_then(|id| remotes.iter().find(|remote| &remote.record.id == id));
            let online = remote.is_some_and(|remote| remote.status == super::Status::Online);
            let controls = remote.filter(|_| online).map(|remote| remote.controls.clone()).unwrap_or(Value::Null);
            let args = remote.map(|remote| remote.args.clone()).unwrap_or_default();
            let slots = current
                .slots
                .iter()
                .filter(|slot| slot.person == person)
                .map(|slot| {
                    let binding = current.bindings.slots.get(&slot.key);
                    let control = binding.and_then(|binding| find(&controls, &binding.group_id, &binding.control_id));
                    RemoteSlot {
                        key: slot.key.clone(),
                        kind: format!("{:?}", slot.kind),
                        index: slot.index,
                        control: control.and_then(|control| text(control, "name")).map(str::to_owned).or_else(|| binding.map(|_| "Not shared now".to_owned())),
                        value: control.and_then(|control| value_for(slot.kind, control, &args)),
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
                who: remote.map(|remote| remote.record.name.clone().unwrap_or_else(|| remote.record.code.clone())),
                status: match remote {
                    None => "Nobody picked".to_owned(),
                    Some(remote) if remote.status == super::Status::Online && !remote.host_online => "Their app is closed".to_owned(),
                    Some(remote) => remote.status.label().to_owned(),
                },
                online,
                slots,
                choices
            }
        })
        .collect();
    Remote { folders, last, asking }
}

pub fn find<'a>(controls: &'a Value, group_id: &str, control_id: &str) -> Option<&'a Value> {
    controls
        .as_array()?
        .iter()
        .find(|group| text(group, "id") == Some(group_id))?
        .get("controls")?
        .as_array()?
        .iter()
        .find(|control| text(control, "id") == Some(control_id))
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
    fn slot_kinds_only_take_matching_controls() {
        assert!(accepts(Kind::Toggle, "boolean"));
        assert!(!accepts(Kind::Slider, "intiface-toy"));
        assert!(accepts(Kind::Button, "intiface-toy"));
        assert!(accepts(Kind::Button, "open-shock-shocker"));
        assert!(!accepts(Kind::Option, "intiface-pattern"));
        assert!(command_for(Kind::Toggle, &json!({ "type": "slider" }), 1.0).is_none());
    }

    #[test]
    fn slot_values_become_commands() {
        let options = json!({ "type": "enum", "options": [{ "value": 4 }, { "value": 9 }] });
        assert_eq!(command_for(Kind::Option, &options, 2.0), Some(json!({ "type": "enum", "value": 9 })));
        assert_eq!(command_for(Kind::Option, &options, 0.0), None);
        assert_eq!(command_for(Kind::Option, &options, 3.0), None);
        assert_eq!(command_for(Kind::Toggle, &json!({ "type": "boolean" }), 1.0), Some(json!({ "type": "boolean", "value": true })));
        assert_eq!(command_for(Kind::Slider, &json!({ "type": "slider" }), 1.4), Some(json!({ "type": "slider", "value": 1.0 })));
        let pattern = json!({ "type": "intiface-pattern", "allowedPatterns": [{ "id": "wave" }] });
        assert_eq!(command_for(Kind::Button, &pattern, 1.0), Some(json!({ "type": "intiface-pattern", "value": "wave" })));
        assert!(needs_hold("open-shock-fixed") && !needs_hold("button"));
    }

    #[test]
    fn room_values_come_back_as_slot_values() {
        let args = json!({ "/a": [true], "/s": [0.25], "/e": [9] }).as_object().cloned().unwrap();
        assert_eq!(value_for(Kind::Toggle, &json!({ "type": "boolean", "inputAddress": "/a" }), &args), Some(1.0));
        assert_eq!(value_for(Kind::Toggle, &json!({ "type": "boolean", "inputAddress": "/a", "reverse": true }), &args), Some(0.0));
        assert_eq!(value_for(Kind::Slider, &json!({ "type": "slider", "inputAddress": "/s" }), &args), Some(0.25));
        let options = json!({ "type": "enum", "inputAddress": "/e", "options": [{ "value": 4 }, { "value": 9 }] });
        assert_eq!(value_for(Kind::Option, &options, &args), Some(2.0));
        assert_eq!(value_for(Kind::Button, &json!({ "type": "button" }), &args), None);
    }
}
