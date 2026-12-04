//! Avatar haptics: the SPS sockets, plugs and touch zones on the avatar you wear drive your toys, the
//! job OscGoesBrrr does. Contacts arrive live from `osc::udp`, `engine` turns them into one level
//! per actuator every tick, and `haptics.json` (see `store`) says which toy follows what: a global
//! setup, and per-avatar overrides.
//!
//! Two avatar parameters: `TKOSC/Haptics` (bool) turns haptics on and off from your expression
//! menu, and follows the switch on the page, and `TKOSC/HapticsLevel` (float) gets the strongest level back, for shaders or sounds.
mod depth;
mod engine;
pub mod model;
mod store;
pub(crate) mod zones;
pub mod commands;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::time::{interval, MissedTickBehavior};

use crate::state::AppState;
use crate::types::{AvatarDetails, OscArg, OscCommand, OscMessage};
use engine::{Engine, OutputLevel, ZoneView};
use model::HapticsSettings;

const TICK: Duration = Duration::from_millis(50);
/// `haptics-state` goes out at most this often.
const VIEW_EVERY: Duration = Duration::from_millis(100);
/// No OSC from VRChat for this long and every zone reads 0: VRChat closed, or OSC stopped
/// mid-touch. A contact held still sends nothing, so this can't be per contact.
const STALE_AFTER: Duration = Duration::from_secs(15);
/// Contacts moved this recently: shown as a hint while no toy follows them (see `View::ogb_hint`).
const CONTACTS_RECENT: Duration = Duration::from_secs(10);
/// `TKOSC/HapticsLevel` goes out at most this often.
const LEVEL_EVERY: Duration = Duration::from_millis(100);

/// SPS sockets and plugs only turn their contacts on while a haptics app says it's there, every
/// few seconds (touch zones always send). OscGoesBrrr's parameters: older SPS listens for the first,
/// SPS3 for the second.
const APP_PARAMETERS: [&str; 2] = ["OGB_ENABLED", "OGB/Enabled"];
const APP_EVERY: Duration = Duration::from_secs(5);
const SWITCH_PARAMETER: &str = "TKOSC/Haptics";
const LEVEL_PARAMETER: &str = "TKOSC/HapticsLevel";

#[derive(Default)]
pub struct Haptics {
    engine: Mutex<Engine>,
    /// `None` until read from disk (see `store`).
    settings: Mutex<Option<HapticsSettings>>,
    task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    levels: Mutex<Vec<OutputLevel>>,
    /// The last `haptics-state` sent, and when.
    sent: Mutex<Option<(Instant, View)>>,
    /// The last `toys-state` sent.
    touched: Mutex<Option<Vec<crate::toys::Touched>>>,
    /// When VRChat last sent anything (see `STALE_AFTER`).
    last_osc: Mutex<Option<Instant>>,
    /// When a contact parameter last changed.
    last_contact: Mutex<Option<Instant>>,
    /// The last `TKOSC/HapticsLevel` sent, and when.
    level_sent: Mutex<Option<(Instant, f64)>>,
    /// The last `OGB_ENABLED` / `OGB/Enabled` sent, and when. `None` sends it on the next tick.
    app_sent: Mutex<Option<(Instant, bool)>>,
    /// The last `TKOSC/Haptics` sent. `None` sends it once the worn avatar has it.
    switch_sent: Mutex<Option<bool>>
}

fn haptics(app: &AppHandle) -> &Haptics {
    &app.state::<AppState>().inner().haptics
}

/// What the Haptics page shows: the worn avatar's zones and each set-up actuator's level.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub avatar_id: Option<String>,
    pub zones: Vec<ZoneView>,
    pub outputs: Vec<OutputLevel>,
    /// Avatar contacts are moving but no toy follows them here: OscGoesBrrr may still be running,
    /// and once a toy is set up both apps would drive it.
    pub ogb_hint: bool,
    pub avatar_haptics_off: bool,
    pub avatar_outdated: bool
}

fn avatar_id(app: &AppHandle) -> Option<String> {
    app.state::<AppState>().avatar_details.lock().unwrap().as_ref().map(|details| details.id.clone())
}

pub fn view(app: &AppHandle) -> View {
    View {
        avatar_id: avatar_id(app),
        zones: haptics(app).engine.lock().unwrap().zones(),
        outputs: haptics(app).levels.lock().unwrap().clone(),
        ogb_hint: ogb_hint(app),
        avatar_haptics_off: avatar_haptics_off(app),
        avatar_outdated: avatar_outdated(app)
    }
}

fn avatar_haptics_off(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let messages = state.messages.lock().unwrap();
    match messages.get("/avatar/parameters/OGB/HapticsDisabled").and_then(|message| message.args.first()) {
        Some(OscArg::Bool(on)) => *on,
        Some(OscArg::Number(value)) => *value != 0.0,
        _ => false
    }
}

fn avatar_outdated(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let details = state.avatar_details.lock().unwrap();
    let names = details.iter().flat_map(|details| &details.parameters).map(|parameter| parameter.name.as_str());
    outdated(names)
}

fn outdated<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let mut has_zones = false;
    for name in names {
        let version = name.rsplit_once("/Version/").and_then(|(dir, number)| Some((dir, number.parse::<u32>().ok()?)));
        let up_to_date = match version {
            Some(("OGB", number)) => number >= 11,
            Some(("VFH", number)) => number >= 9,
            Some((dir, number)) if dir.starts_with("OGB/Pen/") => number >= 8,
            Some((dir, number)) if dir.starts_with("OGB/Orf/") => number >= 9,
            _ => false
        };
        if up_to_date {
            return false;
        }
        has_zones |= zones::parse(name).is_some();
    }
    has_zones
}

fn ogb_hint(app: &AppHandle) -> bool {
    let recent = haptics(app).last_contact.lock().unwrap().is_some_and(|at| at.elapsed() < CONTACTS_RECENT);
    recent && !store::get(app).active_outputs(avatar_id(app).as_deref()).iter().any(|output| !output.sources.is_empty())
}

/// VRChat sent something live: it's still there.
pub fn osc_alive(app: &AppHandle) {
    *haptics(app).last_osc.lock().unwrap() = Some(Instant::now());
}

/// A live avatar parameter from VRChat. Values read when an avatar loads never get here, so they
/// never drive a toy.
pub fn on_parameter(app: &AppHandle, message: &OscMessage) {
    let Some(name) = message.address.strip_prefix("/avatar/parameters/") else {
        return;
    };
    let contact = name.starts_with("OGB/") || name.starts_with("VFH/") || name.starts_with("TPS_Internal/");
    if !contact && name != SWITCH_PARAMETER {
        return;
    }
    let value = match message.args.first() {
        Some(OscArg::Number(value)) => zones::Value::Number(*value),
        Some(OscArg::Bool(on)) => zones::Value::Bool(*on),
        _ => return
    };
    if haptics(app).task.lock().unwrap().is_none() {
        return;
    }

    if name == SWITCH_PARAMETER {
        let on = match value {
            zones::Value::Bool(on) => on,
            zones::Value::Number(value) => value != 0.0
        };
        store::with(app, |settings| {
            let changed = settings.enabled != on;
            settings.enabled = on;
            ((), changed)
        });
        return;
    }

    if haptics(app).engine.lock().unwrap().on_parameter(name, value) {
        *haptics(app).last_contact.lock().unwrap() = Some(Instant::now());
    }
}

pub fn on_avatar_setting(app: &AppHandle, message: &OscMessage) {
    let Some(name) = message.address.strip_prefix("/avatar/parameters/") else {
        return;
    };
    if !zones::parse(name).is_some_and(|(_, key)| zones::SETTINGS.contains(&key.as_str())) {
        return;
    }
    if let Some(OscArg::Number(value)) = message.args.first() {
        haptics(app).engine.lock().unwrap().on_parameter(name, zones::Value::Number(*value));
    }
}

/// Intiface's toys changed: a toy seen for the first time gets the default sources.
pub fn devices_changed(app: &AppHandle) {
    if haptics(app).task.lock().unwrap().is_none() {
        return;
    }
    let actuators: Vec<model::Actuator> = crate::intiface::devices(app)
        .into_iter()
        .flat_map(|device| {
            device.actuators.into_iter().map(move |actuator| model::Actuator {
                server: device.server.clone(),
                device_index: device.index,
                actuator_index: actuator.index,
                actuator_type: actuator.actuator_type,
                device_name: device.name.clone(),
                actuator_description: actuator.description,
                bhaptics: None,
                owo: None
            })
        })
        .collect();
    store::with(app, |settings| ((), settings.add_missing(actuators)));
}

fn live_names(details: &AvatarDetails) -> impl Iterator<Item = &str> {
    details.parameters.iter().map(|parameter| {
        parameter
            .output
            .as_ref()
            .and_then(|output| output.address.strip_prefix("/avatar/parameters/"))
            .unwrap_or(&parameter.name)
    })
}

/// Another avatar: its zones start at rest.
pub fn avatar_changed(app: &AppHandle, details: &AvatarDetails) {
    haptics(app).engine.lock().unwrap().reset(live_names(details));
    // The new avatar's sockets and plugs hear we're here right away.
    *haptics(app).app_sent.lock().unwrap() = None;
    // Its menu shows the switch as it is here, not as the avatar saved it.
    *haptics(app).switch_sent.lock().unwrap() = None;
}

/// Tells the avatar's sockets and plugs whether haptics are on: right away when that changes or
/// the avatar does, then again every few seconds while on.
fn send_app_enabled(app: &AppHandle, enabled: bool) {
    {
        let mut sent = haptics(app).app_sent.lock().unwrap();
        let due = match *sent {
            None => true,
            Some((at, last)) => last != enabled || (enabled && at.elapsed() >= APP_EVERY)
        };
        if !due {
            return;
        }
        *sent = Some((Instant::now(), enabled));
    }
    let state = app.state::<AppState>();
    for parameter in APP_PARAMETERS {
        let command = OscCommand { address: format!("/avatar/parameters/{parameter}"), args: vec![OscArg::Bool(enabled)] };
        if let Err(err) = crate::osc::send(&state, &command) {
            tracing::debug!("Couldn't send {parameter}: {err}");
        }
    }
}

fn tick(app: &AppHandle) {
    let stale = !haptics(app).last_osc.lock().unwrap().is_some_and(|at| at.elapsed() < STALE_AFTER);
    if stale {
        haptics(app).engine.lock().unwrap().clear();
    }

    let settings = store::get(app);
    send_app_enabled(app, settings.enabled_for(avatar_id(app).as_deref()));
    send_switch(app, settings.enabled);
    let outputs = settings.active_outputs(avatar_id(app).as_deref());
    let levels = haptics(app).engine.lock().unwrap().tick(Instant::now(), &outputs);

    // Stop everything keeps haptics off until you resume.
    let touches = if crate::automations::is_paused(app) {
        Vec::new()
    } else {
        outputs
            .iter()
            .zip(&levels)
            .filter(|(output, _)| !output.sources.is_empty() && output.actuator.bhaptics.is_none() && output.actuator.owo.is_none())
            .map(|(output, level)| crate::toys::Touch {
                actuator: crate::toys::ActuatorRef {
                    server: output.actuator.server.clone(),
                    device_index: output.actuator.device_index,
                    actuator_index: output.actuator.actuator_index,
                    actuator_type: output.actuator.actuator_type.clone()
                },
                level: level.level
            })
            .collect()
    };
    let priority = crate::toys::Priority {
        threshold: settings.priority.threshold.clamp(0.0, 1.0),
        grace: Duration::from_millis(settings.priority.grace_ms)
    };
    // Parts of your bHaptics gear, merged per motor.
    let mut vest = crate::bhaptics::Levels::new();
    if !crate::automations::is_paused(app) {
        for (output, level) in outputs.iter().zip(&levels) {
            let Some(target) = output.actuator.bhaptics.filter(|_| !output.sources.is_empty()) else {
                continue;
            };
            let motors = vest.entry(target.position).or_insert_with(|| vec![0.0; target.position.motors()]);
            for (motor, value) in motors.iter_mut().zip(target.levels(level.level, output.max_strength.clamp(0.0, 1.0))) {
                *motor = motor.max(value);
            }
        }
    }
    // Muscles of your OWO Skin, the strongest per muscle. Below the dead zone a level is 0 and
    // nothing plays.
    let mut muscles = crate::owo::Levels::new();
    if !crate::automations::is_paused(app) {
        for (output, level) in outputs.iter().zip(&levels) {
            let Some(target) = output.actuator.owo.filter(|_| !output.sources.is_empty()) else {
                continue;
            };
            for muscle in target.muscles() {
                let out = muscles.entry(muscle).or_default();
                *out = out.max(level.level);
            }
        }
    }
    let gear = levels.iter().filter(|l| l.bhaptics.is_some() || l.owo.is_some()).map(|l| l.level);
    let strongest = touches.iter().map(|touch| touch.level).chain(gear).fold(0.0, f64::max);
    crate::bhaptics::set_zones(app, vest);
    crate::owo::set_zones(app, muscles);
    crate::toys::set_touch(app, touches, priority);
    send_level(app, strongest);
    touch_changed(app, strongest > priority.threshold);

    *haptics(app).levels.lock().unwrap() = levels;
    emit_view(app, false);
    emit_touched(app);
}

/// `TKOSC/Haptics`, so the expression menu follows the switch on the page. Only once the worn avatar
/// has it: its parameters may arrive after the avatar change.
fn send_switch(app: &AppHandle, enabled: bool) {
    let mut sent = haptics(app).switch_sent.lock().unwrap();
    if *sent == Some(enabled) {
        return;
    }
    let state = app.state::<AppState>();
    let has_parameter = state
        .avatar_details
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|details| details.parameters.iter().any(|parameter| parameter.name == SWITCH_PARAMETER));
    if !has_parameter {
        return;
    }
    *sent = Some(enabled);
    let command = OscCommand { address: format!("/avatar/parameters/{SWITCH_PARAMETER}"), args: vec![OscArg::Bool(enabled)] };
    if let Err(err) = crate::osc::send(&state, &command) {
        tracing::warn!("Couldn't send {SWITCH_PARAMETER}: {err}");
    }
}

/// Whether touch drives anything, as automations last heard it.
static TOUCHING: Mutex<bool> = Mutex::new(false);

/// Tells automations when touch starts or stops.
// shortcut: any zone counts; add a zone to the Touch trigger if someone wants only one.
fn touch_changed(app: &AppHandle, touching: bool) {
    if std::mem::replace(&mut *TOUCHING.lock().unwrap(), touching) == touching {
        return;
    }
    let event = if touching { crate::automations::model::TouchEvent::Starts } else { crate::automations::model::TouchEvent::Stops };
    crate::automations::touch_event(app, event);
}

/// `TKOSC/HapticsLevel`, when the worn avatar has it and the level changed.
fn send_level(app: &AppHandle, level: f64) {
    let level = (level * 100.0).round() / 100.0;
    {
        let mut sent = haptics(app).level_sent.lock().unwrap();
        if sent.is_some_and(|(at, last)| last == level || at.elapsed() < LEVEL_EVERY) {
            return;
        }
        *sent = Some((Instant::now(), level));
    }
    let state = app.state::<AppState>();
    let has_parameter = state
        .avatar_details
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|details| details.parameters.iter().any(|parameter| parameter.name == LEVEL_PARAMETER));
    if !has_parameter {
        return;
    }
    let command = OscCommand { address: format!("/avatar/parameters/{LEVEL_PARAMETER}"), args: vec![OscArg::Number(level)] };
    if let Err(err) = crate::osc::send(&state, &command) {
        tracing::warn!("Couldn't send {LEVEL_PARAMETER}: {err}");
    }
}

/// Which actuators touch drives, for the tiles: a toy or pattern control on one of them reads
/// Paused, on the share page too (without saying why).
fn emit_touched(app: &AppHandle) {
    let touched = crate::toys::touched(app);
    let mut sent = haptics(app).touched.lock().unwrap();
    if sent.as_ref() != Some(&touched) {
        let _ = app.emit("toys-state", serde_json::json!({ "touched": touched }));
        *sent = Some(touched);
        drop(sent);
        crate::setup::refresh(app);
    }
}

pub fn touched(app: &AppHandle) -> Vec<crate::toys::Touched> {
    crate::toys::touched(app)
}

fn emit_view(app: &AppHandle, now: bool) {
    let view = view(app);
    let mut sent = haptics(app).sent.lock().unwrap();
    let due = match &*sent {
        Some((at, last)) => *last != view && (now || at.elapsed() >= VIEW_EVERY),
        None => true
    };
    if due {
        let _ = app.emit("haptics-state", &view);
        *sent = Some((Instant::now(), view));
    }
}

fn start(app: &AppHandle) {
    {
        let mut task = haptics(app).task.lock().unwrap();
        if task.is_some() {
            return;
        }
        let app = app.clone();
        *task = Some(tauri::async_runtime::spawn(async move {
            let mut ticker = interval(TICK);
            ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
            loop {
                ticker.tick().await;
                tick(&app);
            }
        }));
    }
    // Toys already connected before haptics were turned on.
    devices_changed(app);
}

fn stop(app: &AppHandle) {
    if let Some(task) = haptics(app).task.lock().unwrap().take() {
        task.abort();
    }
    haptics(app).engine.lock().unwrap().clear();
    haptics(app).levels.lock().unwrap().clear();
    send_app_enabled(app, false);
    *haptics(app).switch_sent.lock().unwrap() = None;
    // Touch lets go of every toy, and of your bHaptics gear.
    crate::toys::set_touch(app, Vec::new(), crate::toys::Priority { threshold: 1.0, grace: Duration::ZERO });
    crate::bhaptics::set_zones(app, crate::bhaptics::Levels::new());
    crate::owo::set_zones(app, crate::owo::Levels::new());
    emit_view(app, true);
    emit_touched(app);
}

/// Avatar haptics as an add-on (see `crate::addons`). It drives Intiface toys, bHaptics gear or the
/// OWO Skin, so it needs one of them.
pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: "haptics",
            name: "Avatar haptics",
            group: "avatar",
            pitch: "Your toys, bHaptics gear and OWO Skin respond when someone touches your SPS avatar, like OscGoesBrrr",
            platforms: &["windows", "linux"],
            badges: &[],
            needs: &[],
            needs_any: &["intiface", "bhaptics", "owo"],
            control_types: &[],
            automation_kinds: &["touch"],
            pages: &["haptics"]
        }
    }

    fn start(&self, app: &AppHandle) {
        start(app);
    }

    fn stop(&self, app: &AppHandle) {
        stop(app);
    }

    fn status(&self, app: &AppHandle) -> crate::addons::Status {
        use crate::addons::{State, Status};
        if haptics(app).task.lock().unwrap().is_none() {
            return Status::new(State::Off, "Off");
        }
        let settings = store::get(app);
        let set_up = settings.outputs.iter().chain(settings.avatars.values().flat_map(|avatar| &avatar.outputs)).any(|o| !o.sources.is_empty());
        let zones = haptics(app).engine.lock().unwrap().zones().len();
        match (set_up, zones) {
            (_, _) if !settings.enabled => Status::new(State::Warn, "Turned off"),
            (false, _) => Status::new(State::Ok, "Nothing follows your avatar yet"),
            (true, 0) => Status::new(State::Ok, "Waiting for avatar contacts"),
            (true, zones) => Status::new(State::Ok, format!("{zones} zone{} on this avatar", if zones == 1 { "" } else { "s" }))
        }
    }

    fn stop_everything(&self, _app: &AppHandle) -> crate::addons::StopFuture {
        // The toys themselves stop with Intiface's part.
        Box::pin(async { Ok(()) })
    }

    fn was_in_use(&self, _app: &AppHandle) -> bool {
        false
    }
}

#[cfg(test)]
mod outdated_tests {
    use super::outdated;

    #[test]
    fn flags_avatars_without_a_recent_version() {
        assert!(!outdated([]));
        assert!(!outdated(["TKOSC/Panic"]));
        assert!(outdated(["OGB/Orf/Vagina/PenOthers", "OGB/Orf/Vagina/Version/7"]));
        assert!(outdated(["TPS_Internal/Orf/Mouth/Depth_In"]));
        assert!(!outdated(["OGB/Socket/Vagina/DepthOthers", "OGB/Version/11"]));
        assert!(!outdated(["VFH/Zone/Touch/Head/Others", "VFH/Version/12"]));
        assert!(!outdated(["OGB/Orf/Vagina/PenOthers", "OGB/Orf/Vagina/Version/9"]));
        assert!(!outdated(["OGB/Pen/Penis/Version/8", "OGB/Pen/Penis/PenOthers"]));
    }
}
