//! OpenShock, run from Rust so a shock waiting for its reel animation doesn't depend on the window,
//! and Stop everything can cancel it from here. The token lives in the system password store (see
//! `secrets`) and never reaches the webview. It's an add-on (see `addons`): the registry turns it
//! on and off.
//!
//! It fails closed: nothing goes out unless the last token check passed, the switch is on and
//! Stop everything isn't on. A shock still waiting for its animation checks again before it goes.
//!
//! The webview still rolls intensity and duration and checks the cooldown, because the tile
//! animation and the activity log need them straight away. Rust waits, checks and sends.
mod hub;
pub mod live;
mod log;
mod rest;
pub mod commands;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

use crate::secrets;
use crate::state::AppState;
use hub::HubCommand;
use rest::Failure;

pub const API: &str = "https://api.openshock.app";
/// OpenShock refuses requests without one.
pub const USER_AGENT: &str = concat!("ToolKitOSC/", env!("CARGO_PKG_VERSION"));
const WARNING_MS: u64 = 2000;
const WARNING_BEEP_MS: u16 = 500;
const BEEP_INTENSITY: u8 = 100;
const USE_PERMISSION: &str = "shockers.use";
const EXPIRES_SOON: chrono::TimeDelta = chrono::TimeDelta::days(14);
const LOG_NAME: &str = "ToolKitOSC";
pub const HOLD_TYPE: &str = "open-shock-hold";
const TOKEN_KEY: &str = "openshock-token";
const FILE: &str = "openshock.json";
/// How long a Stop everything `Stop` lasts.
const STOP_DURATION_MS: u16 = 300;
const MIN_RETRY: Duration = Duration::from_secs(5);
const MAX_RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Unconfigured,
    Checking,
    Valid,
    Invalid,
    Unreachable
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shocker {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub is_paused: bool,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub limits: Limits
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Permissions {
    pub shock: bool,
    pub vibrate: bool,
    pub sound: bool,
    pub live: bool
}

impl Default for Permissions {
    fn default() -> Self {
        Self { shock: true, vibrate: true, sound: true, live: true }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Limits {
    pub intensity: Option<u8>,
    pub duration: Option<u16>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub name: String,
    #[serde(default)]
    pub valid_until: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    pub shocker_control: KeyControl
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyControl {
    pub paused: bool,
    pub intensity: KeyRange,
    pub duration: KeyRange
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyRange {
    pub min: u16,
    pub max: u16,
    pub mode: String
}

impl Key {
    fn warning(&self, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
        if self.shocker_control.paused {
            return Some("Your API key is paused on OpenShock".into());
        }
        if !self.permissions.iter().any(|permission| permission == USE_PERMISSION) {
            return Some("Your API key can't use shockers".into());
        }
        let until = chrono::DateTime::parse_from_rfc3339(self.valid_until.as_deref()?).ok()?;
        let left = until.to_utc() - now;
        if left > EXPIRES_SOON {
            return None;
        }
        Some(match left.num_days() {
            _ if left <= chrono::TimeDelta::zero() => "Your API key expired".into(),
            0 => "Your API key expires today".into(),
            1 => "Your API key expires in 1 day".into(),
            days => format!("Your API key expires in {days} days")
        })
    }
}

/// A shocker hub (the device), with the shockers paired to it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hub {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub shockers: Vec<Shocker>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlType {
    Stop,
    Shock,
    Vibrate,
    Sound
}

#[derive(Debug, Clone)]
pub struct Control {
    pub id: String,
    pub kind: ControlType,
    pub intensity: u8,
    pub duration: u16
}

impl Control {
    /// The REST API takes the type by name.
    fn rest_json(&self) -> Value {
        let kind = match self.kind {
            ControlType::Stop => "Stop",
            ControlType::Shock => "Shock",
            ControlType::Vibrate => "Vibrate",
            ControlType::Sound => "Sound"
        };
        json!({ "id": self.id, "type": kind, "intensity": self.intensity, "duration": self.duration })
    }

    /// The hub's JSON has no enum names, only numbers.
    fn hub_json(&self) -> Value {
        let kind = match self.kind {
            ControlType::Stop => 0,
            ControlType::Shock => 1,
            ControlType::Vibrate => 2,
            ControlType::Sound => 3
        };
        json!({ "id": self.id, "type": kind, "intensity": self.intensity, "duration": self.duration, "exclusive": false })
    }
}

/// One shock or vibration from a control, already rolled by the webview.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fire {
    pub shockers: Vec<String>,
    pub mode: ControlType,
    pub intensity: u8,
    pub duration: u16,
    /// The reel animation to wait for first.
    pub delay_ms: u64,
    #[serde(default)]
    pub warn: bool,
    /// Who it's for, shown in the OpenShock log after "ToolKitOSC".
    pub viewer_name: Option<String>
}

/// What the webview shows. The token itself never leaves Rust.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    enabled: bool,
    has_token: bool,
    status: Status,
    hubs: Vec<Hub>,
    /// Whether the live hub is connected. Only then is `online` known.
    live: bool,
    /// Shocker hubs that are online, while `live`.
    online: Vec<String>,
    key: Option<Key>,
    key_warning: Option<String>,
    /// Where the token is saved.
    secret_store: secrets::Backend
}

/// `openshock.json`. Now only a marker that the localStorage hand-off happened: the switch moved to
/// `addons.json`, and `enabled` is only read from files written before that.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Settings {
    #[serde(default, skip_serializing)]
    enabled: Option<bool>
}

struct Inner {
    loaded: bool,
    enabled: bool,
    token: Option<String>,
    status: Status,
    hubs: Vec<Hub>,
    /// Guards against an older check finishing after a newer one.
    check_id: u64,
    hub: Option<(u64, mpsc::UnboundedSender<HubCommand>)>,
    next_hub_id: u64,
    live: bool,
    online: HashSet<String>,
    key: Option<Key>,
    vibrating: live::Live,
    pending: Vec<JoinHandle<()>>,
    /// When each control may shock again, in Unix ms.
    cooldowns: HashMap<String, Cooling>
}

pub struct OpenShock {
    inner: Mutex<Inner>,
    client: reqwest::Client
}

impl Default for OpenShock {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                loaded: false,
                enabled: false,
                token: None,
                status: Status::Unconfigured,
                hubs: Vec::new(),
                check_id: 0,
                hub: None,
                next_hub_id: 0,
                live: false,
                online: HashSet::new(),
                key: None,
                vibrating: live::Live::default(),
                pending: Vec::new(),
                cooldowns: HashMap::new()
            }),
            client: reqwest::Client::builder()
                .user_agent(USER_AGENT)
                .timeout(Duration::from_secs(10))
                .build()
                .unwrap_or_default()
        }
    }
}

fn openshock(app: &AppHandle) -> &OpenShock {
    &app.state::<AppState>().inner().openshock
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(FILE))
}

fn load_settings(app: &AppHandle) -> Option<Settings> {
    let data = std::fs::read_to_string(settings_path(app)?).ok()?;
    serde_json::from_str(&data).ok()
}

fn save_settings(app: &AppHandle, settings: &Settings) {
    let result = (|| -> Result<(), String> {
        let path = settings_path(app).ok_or("no app data folder")?;
        let tmp_path = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
        std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())
    })();

    if let Err(err) = result {
        tracing::error!("Couldn't save {FILE}: {err}");
    }
}

/// The add-on was turned on (or is on at launch): reads the token, then checks it. The password
/// store can be slow to answer, so this runs off the main thread.
fn start(app: &AppHandle) {
    openshock(app).inner.lock().unwrap().enabled = true;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        load(&app);
        recheck(&app);
    });
}

/// The add-on was turned off: shocks still waiting are dropped and the live hub closes.
fn stop(app: &AppHandle) {
    {
        let mut inner = openshock(app).inner.lock().unwrap();
        inner.enabled = false;
        inner.vibrating.clear();
        for task in inner.pending.drain(..) {
            task.abort();
        }
    }
    recheck(app);
}

/// Blocking: may read the password store.
fn load(app: &AppHandle) {
    if openshock(app).inner.lock().unwrap().loaded {
        return;
    }
    let token = secrets::get(app, TOKEN_KEY);

    let mut inner = openshock(app).inner.lock().unwrap();
    if !inner.loaded {
        inner.loaded = true;
        inner.token = token;
    }
}

/// The first launch after this moved out of the webview: takes over the token and switch it kept
/// in localStorage, and keeps the add-on on if it was. A no-op once `openshock.json` exists.
/// Blocking.
pub fn migrate(app: &AppHandle, token: Option<String>, enabled: Option<bool>) -> Result<(), String> {
    load(app);
    if load_settings(app).is_some() {
        return Ok(());
    }

    let token = token.filter(|token| !token.is_empty());
    if let Some(token) = &token {
        if secrets::get(app, TOKEN_KEY).is_none() {
            secrets::set(app, TOKEN_KEY, Some(token))?;
            openshock(app).inner.lock().unwrap().token = Some(token.clone());
        }
    }

    save_settings(app, &Settings::default());
    tracing::info!("Moved the OpenShock settings out of the webview");
    if enabled.unwrap_or(true) && token.is_some() {
        crate::addons::adopt(app, "openshock");
    }
    recheck(app);
    Ok(())
}

fn key_warning(inner: &Inner) -> Option<String> {
    inner.key.as_ref()?.warning(chrono::Utc::now())
}

pub fn view(app: &AppHandle) -> View {
    let inner = openshock(app).inner.lock().unwrap();
    let mut online: Vec<String> = inner.online.iter().cloned().collect();
    online.sort();
    View {
        enabled: inner.enabled,
        has_token: inner.token.is_some(),
        status: inner.status,
        hubs: inner.hubs.clone(),
        live: inner.live,
        online,
        key: inner.key.clone(),
        key_warning: key_warning(&inner),
        secret_store: secrets::backend()
    }
}

/// Whether the token checks out, so shockers can be used.
pub fn token_valid(app: &AppHandle) -> bool {
    openshock(app).inner.lock().unwrap().status == Status::Valid
}

fn paused(hubs: &[Hub], shocker_id: &str) -> bool {
    hubs.iter().flat_map(|hub| &hub.shockers).any(|shocker| shocker.id == shocker_id && shocker.is_paused)
}

fn blocked_reason(hubs: &[Hub], online: &HashSet<String>, shocker_ids: &[String]) -> Option<&'static str> {
    let mut reason = None;
    for hub in hubs {
        for shocker in hub.shockers.iter().filter(|shocker| shocker_ids.contains(&shocker.id)) {
            if !online.contains(&hub.id) {
                reason = Some("Hub offline");
            } else if shocker.is_paused {
                reason = reason.or(Some("Shocker paused"));
            } else {
                return None;
            }
        }
    }
    reason
}

pub fn blocked(app: &AppHandle, shocker_ids: &[String]) -> Option<&'static str> {
    let inner = openshock(app).inner.lock().unwrap();
    if inner.live { blocked_reason(&inner.hubs, &inner.online, shocker_ids) } else { None }
}

fn emit_state(app: &AppHandle) {
    let _ = app.emit("openshock-state", view(app));
    crate::addons::changed(app);
}

fn emit_error(app: &AppHandle, message: String) {
    tracing::warn!("OpenShock: {message}");
    let _ = app.emit("openshock-error", message);
}

/// Blocking: writes the password store. An empty token removes it.
pub fn set_token(app: &AppHandle, token: String) -> Result<(), String> {
    load(app);
    let token = Some(token.trim().to_owned()).filter(|token| !token.is_empty());
    secrets::set(app, TOKEN_KEY, token.as_deref())?;

    let old_hub = {
        let mut inner = openshock(app).inner.lock().unwrap();
        inner.token = token;
        inner.hubs.clear();
        inner.key = None;
        inner.hub.take()
    };
    if let Some((_, tx)) = old_hub {
        let _ = tx.send(HubCommand::Shutdown);
    }
    recheck(app);
    Ok(())
}

/// Checks the token by fetching the shocker list, then starts or stops the live hub to match.
pub fn recheck(app: &AppHandle) {
    let (id, token) = {
        let mut inner = openshock(app).inner.lock().unwrap();
        inner.check_id += 1;

        let token = inner.token.clone().filter(|_| inner.enabled);
        if token.is_none() {
            inner.status = Status::Unconfigured;
        } else {
            inner.status = Status::Checking;
        }
        (inner.check_id, token)
    };

    let Some(token) = token else {
        stop_hub(app);
        emit_state(app);
        return;
    };
    emit_state(app);

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut retry = MIN_RETRY;
        loop {
            let result = rest::shockers(&openshock(&app).client, &token).await;

            let status = {
                let mut inner = openshock(&app).inner.lock().unwrap();
                if inner.check_id != id {
                    return;
                }
                inner.status = match result {
                    Ok(hubs) => {
                        inner.hubs = hubs;
                        Status::Valid
                    }
                    Err(err) => {
                        tracing::warn!("OpenShock token check failed: {err}");
                        if matches!(err, Failure::Key(_)) { Status::Invalid } else { Status::Unreachable }
                    }
                };
                if inner.status == Status::Valid && inner.hub.is_none() {
                    inner.next_hub_id += 1;
                    let hub_id = inner.next_hub_id;
                    inner.hub = Some((hub_id, hub::spawn(app.clone(), hub_id, token.clone())));
                }
                inner.status
            };

            if status == Status::Invalid {
                stop_hub(&app);
            }
            emit_state(&app);
            if status == Status::Valid {
                refresh_key(&app);
            }
            if status != Status::Unreachable {
                return;
            }

            tokio::time::sleep(retry).await;
            retry = (retry * 2).min(MAX_RETRY);
            if openshock(&app).inner.lock().unwrap().check_id != id {
                return;
            }
        }
    });
}

fn stop_hub(app: &AppHandle) {
    let hub = {
        let mut inner = openshock(app).inner.lock().unwrap();
        inner.live = false;
        inner.online.clear();
        inner.hub.take()
    };
    if let Some((_, tx)) = hub {
        let _ = tx.send(HubCommand::Shutdown);
    }
}

/// The shocker list again, e.g. after the hub said something changed. Keeps the status.
pub fn refresh_hubs(app: &AppHandle) {
    let Some(token) = openshock(app).inner.lock().unwrap().token.clone() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match rest::shockers(&openshock(&app).client, &token).await {
            Ok(hubs) => {
                openshock(&app).inner.lock().unwrap().hubs = hubs;
                emit_state(&app);
            }
            Err(err) => tracing::warn!("Couldn't refresh the OpenShock shockers: {err}")
        }
    });
}

pub async fn update_key(app: &AppHandle) -> Result<(), String> {
    let token = openshock(app).inner.lock().unwrap().token.clone().ok_or("No OpenShock token saved")?;
    let key = match rest::key(&openshock(app).client, &token).await {
        Ok(key) => key,
        Err(err) => {
            if matches!(err, Failure::Key(_)) {
                recheck(app);
            }
            return Err(err.to_string());
        }
    };
    {
        let mut inner = openshock(app).inner.lock().unwrap();
        if inner.token.as_ref() != Some(&token) {
            return Ok(());
        }
        inner.key = Some(key);
    }
    emit_state(app);
    Ok(())
}

fn refresh_key(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = update_key(&app).await {
            tracing::warn!("Couldn't read the OpenShock key's details: {err}");
        }
    });
}

pub async fn pause(app: &AppHandle, shocker_id: String, paused: bool) -> Result<(), String> {
    let token = openshock(app).inner.lock().unwrap().token.clone().ok_or("No OpenShock token saved")?;
    let client = &openshock(app).client;
    if paused {
        let stop = Control { id: shocker_id.clone(), kind: ControlType::Stop, intensity: 0, duration: STOP_DURATION_MS };
        if let Err(err) = rest::control(client, &token, &[stop], LOG_NAME).await {
            tracing::warn!("Couldn't stop the shocker before pausing it: {err}");
        }
    }
    rest::pause(client, &token, &shocker_id, paused).await.map_err(|err| err.to_string())?;
    for shocker in openshock(app).inner.lock().unwrap().hubs.iter_mut().flat_map(|hub| &mut hub.shockers) {
        if shocker.id == shocker_id {
            shocker.is_paused = paused;
        }
    }
    emit_state(app);
    Ok(())
}

fn logged(app: &AppHandle, id: u64, arguments: &[Value]) {
    if openshock(app).inner.lock().unwrap().hub.as_ref().map(|(hub_id, _)| *hub_id) != Some(id) {
        return;
    }
    let entries = log::live(arguments);
    if entries.iter().any(log::Entry::is_outside_shock) {
        crate::automations::shock_received(app);
    }
    if !entries.is_empty() {
        let _ = app.emit("openshock-log", entries);
    }
}

pub async fn history(app: &AppHandle) -> Result<Vec<log::Entry>, String> {
    let token = openshock(app).inner.lock().unwrap().token.clone().ok_or("No OpenShock token saved")?;
    rest::logs(&openshock(app).client, &token).await.map(log::saved).map_err(|err| err.to_string())
}

pub async fn stats(app: &AppHandle, tz: &str, from: Option<&str>) -> Result<Value, String> {
    let token = openshock(app).inner.lock().unwrap().token.clone().ok_or("No OpenShock token saved")?;
    let mut stats = rest::stats(&openshock(app).client, &token, tz, from).await.map_err(|err| err.to_string())?;
    Ok(stats["received"].take())
}

/// Fetches the shocker list for the control editor, and keeps it.
pub async fn shockers(app: &AppHandle) -> Result<Vec<Hub>, String> {
    let token = openshock(app).inner.lock().unwrap().token.clone().ok_or("No OpenShock token saved")?;
    let hubs = rest::shockers(&openshock(app).client, &token).await.map_err(|err| err.to_string())?;
    openshock(app).inner.lock().unwrap().hubs = hubs.clone();
    emit_state(app);
    Ok(hubs)
}

/// From live hub task `id`, ignored once it's been replaced.
fn hub_connected(app: &AppHandle, id: u64, connected: bool) {
    {
        let mut inner = openshock(app).inner.lock().unwrap();
        if inner.hub.as_ref().map(|(hub_id, _)| *hub_id) != Some(id) || inner.live == connected {
            return;
        }
        inner.live = connected;
        if !connected {
            inner.online.clear();
        }
    }
    emit_state(app);
}

/// Hubs that came online or went offline. `reset` forgets the ones known so far.
fn hubs_online(app: &AppHandle, id: u64, changes: Vec<(String, bool)>, reset: bool) {
    {
        let mut inner = openshock(app).inner.lock().unwrap();
        if inner.hub.as_ref().map(|(hub_id, _)| *hub_id) != Some(id) {
            return;
        }
        if reset {
            inner.online.clear();
        }
        for (device, online) in changes {
            if online {
                inner.online.insert(device);
            } else {
                inner.online.remove(&device);
            }
        }
    }
    emit_state(app);
}

fn available(app: &AppHandle) -> bool {
    let inner = openshock(app).inner.lock().unwrap();
    inner.enabled && inner.status == Status::Valid && inner.token.is_some() && !crate::automations::is_paused(app)
}

/// Sends a rolled shock once its reel animation is over. Refused straight away when OpenShock
/// isn't available, and dropped if that changes while it waits.
pub fn fire(app: &AppHandle, fire: Fire) -> Result<(), String> {
    if !available(app) {
        return Err("OpenShock isn't available".into());
    }

    let controls: Vec<Control> = fire
        .shockers
        .iter()
        .map(|id| Control { id: id.clone(), kind: fire.mode, intensity: fire.intensity, duration: fire.duration })
        .collect();
    let name = match &fire.viewer_name {
        Some(viewer) => format!("{LOG_NAME} · {viewer}"),
        None => LOG_NAME.to_owned()
    };

    let task_app = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        let due = tokio::time::Instant::now() + Duration::from_millis(fire.delay_ms);
        if fire.warn {
            let _ = tokio::time::timeout_at(due, beep(&task_app, &controls, &name)).await;
        }
        tokio::time::sleep_until(due).await;
        if available(&task_app) {
            let shock = controls.iter().any(|control| control.kind == ControlType::Shock);
            if send(&task_app, controls, &name).await && shock {
                crate::automations::shock_sent(&task_app);
            }
        }
    });

    let mut inner = openshock(app).inner.lock().unwrap();
    inner.pending.retain(|task| !task.inner().is_finished());
    inner.pending.push(task);
    Ok(())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default()
}

/// `floor(random × (max − min) + min)`, as the webview always rolled: `max` itself never comes up.
/// The three Shocker control types: rolled ("open-shock-shocker"), fixed, and the viewer's choice.
pub fn is_shocker(kind: &str) -> bool {
    matches!(kind, "open-shock-shocker" | "open-shock-fixed" | "open-shock-choice")
}

pub fn bounds(range: Option<&Value>) -> (f64, f64) {
    let min = range.and_then(|r| r.get("min")).and_then(Value::as_f64).unwrap_or(0.0);
    let max = range.and_then(|r| r.get("max")).and_then(Value::as_f64).unwrap_or(min);
    (min, max.max(min))
}

fn roll(range: Option<&Value>) -> f64 {
    let (min, max) = bounds(range);
    (rand::random::<f64>() * (max - min) + min).floor()
}

/// A viewer's choice, kept within the control's range. No choice (an automation, the overlay, an
/// assistant) rolls, like a random pick.
fn chosen(range: Option<&Value>, choice: Option<&Value>) -> f64 {
    let (min, max) = bounds(range);
    choice.and_then(Value::as_f64).filter(|value| value.is_finite()).map(|value| value.round().clamp(min, max)).unwrap_or_else(|| roll(range))
}

#[derive(Debug, Clone, Copy)]
struct Cooling {
    over: u64,
    yours: u64
}

pub fn cooldown_left(app: &AppHandle, control_id: &str) -> u64 {
    openshock(app).inner.lock().unwrap().cooldowns.get(control_id).map_or(0, |cooling| cooling.yours.saturating_sub(now_ms()).div_ceil(1000))
}

/// Runs a Shocker control: checks its cooldown, picks the intensity and duration (rolled, fixed, or
/// the viewer's choice from `command`, by the control's type), shows them on its tile (the
/// `shock-value` event, which the share page gets too), and sends the shock, after the reel
/// animation for a rolled one. Returns what was sent, with the shockers' names, or `None` when
/// OpenShock isn't available, the control is cooling down or its shockers are all paused.
pub fn fire_control(app: &AppHandle, control: &Value, command: &Value, viewer_name: Option<String>) -> Option<Value> {
    if !available(app) {
        return None;
    }
    let control_id = control.get("id")?.as_str()?.to_owned();
    let now = now_ms();
    let cooldown = control.get("cooldown").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u64;
    if openshock(app).inner.lock().unwrap().cooldowns.get(&control_id).is_some_and(|cooling| cooling.over + cooldown > now) {
        return None;
    }

    let mode = serde_json::from_value::<ControlType>(control.get("mode")?.clone()).ok()?;
    let mut shockers: Vec<String> = serde_json::from_value(control.get("shockers")?.clone()).ok()?;
    {
        let inner = openshock(app).inner.lock().unwrap();
        if inner.live {
            shockers.retain(|id| !paused(&inner.hubs, id));
        }
    }
    if shockers.is_empty() {
        return None;
    }
    let kind = control.get("type").and_then(Value::as_str).unwrap_or_default();
    let (intensity_range, duration_range) = (control.get("intensity"), control.get("duration"));
    let (intensity, duration) = match kind {
        "open-shock-fixed" => (bounds(intensity_range).0, bounds(duration_range).0),
        "open-shock-choice" => (chosen(intensity_range, command.get("intensity")), chosen(duration_range, command.get("duration"))),
        _ => (roll(intensity_range), roll(duration_range))
    };
    let intensity = if mode == ControlType::Sound { f64::from(BEEP_INTENSITY) } else { intensity };
    let warn = mode != ControlType::Sound && control.get("warn").and_then(Value::as_bool).unwrap_or(false);
    // Only a rolled shock plays the reels first; the others go out at once, or after their warning.
    let animation = if kind != "open-shock-shocker" {
        if warn { WARNING_MS } else { 0 }
    } else {
        control.get("animationDuration").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u64
    };
    // The cooldown starts once the shock is over: after the reels, then the shock itself.
    let over = now + animation + duration.clamp(0.0, 65535.0) as u64;
    let (yours, viewers) = crate::server::limits::cooldowns(control);
    let (yours, viewers) = (over + yours as u64, over + viewers as u64);

    let names: Vec<String> = {
        let mut inner = openshock(app).inner.lock().unwrap();
        inner.cooldowns.insert(control_id.clone(), Cooling { over, yours });
        // Names now, not ids: a shocker can be renamed or removed by the time the log is read.
        shockers
            .iter()
            .filter_map(|id| inner.hubs.iter().flat_map(|hub| &hub.shockers).find(|s| &s.id == id).map(|s| s.name.clone()))
            .collect()
    };

    let _ = app.emit(
        "shock-value",
        json!({
            "controlId": control_id,
            "value": { "intensity": intensity, "duration": duration, "cooldownEnd": yours, "viewerCooldownEnd": viewers, "animationDuration": animation }
        })
    );

    let fired = fire(
        app,
        Fire {
            shockers,
            mode,
            intensity: intensity.clamp(0.0, 100.0) as u8,
            duration: duration.clamp(0.0, 65535.0) as u16,
            delay_ms: animation,
            warn,
            viewer_name
        }
    );
    if let Err(err) = fired {
        tracing::warn!("Shock refused: {err}");
    }

    Some(json!({ "intensity": intensity, "duration": duration, "mode": mode, "shockers": names }))
}

async fn beep(app: &AppHandle, controls: &[Control], name: &str) {
    let Some(token) = openshock(app).inner.lock().unwrap().token.clone() else {
        return;
    };
    let beeps = controls.iter().map(|control| Control { kind: ControlType::Sound, intensity: BEEP_INTENSITY, duration: WARNING_BEEP_MS, ..control.clone() }).collect();
    let (client, token) = (&openshock(app).client, token.as_str());
    match deliver(beeps, |batch| async move { rest::control(client, token, &batch, name).await }).await {
        Ok(delivery) if delivery.refused.is_empty() => {}
        Ok(delivery) => tracing::info!("No warning beep on some shockers: {:?}", delivery.refused),
        Err(err) => tracing::warn!("Couldn't send the warning beep: {err}")
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Delivery {
    sent: bool,
    refused: Vec<(String, &'static str)>
}

async fn deliver<F, Fut>(mut controls: Vec<Control>, post: F) -> Result<Delivery, Failure>
where
    F: Fn(Vec<Control>) -> Fut,
    Fut: std::future::Future<Output = Result<(), Failure>>
{
    let mut refused = Vec::new();
    while !controls.is_empty() {
        match post(controls.clone()).await {
            Ok(()) => return Ok(Delivery { sent: true, refused }),
            Err(Failure::Shocker { id, reason }) if controls.iter().any(|control| control.id == id) => {
                controls.retain(|control| control.id != id);
                refused.push((id, reason));
            }
            Err(err) => return Err(err)
        }
    }
    Ok(Delivery { sent: false, refused })
}

async fn send(app: &AppHandle, controls: Vec<Control>, name: &str) -> bool {
    let Some(token) = openshock(app).inner.lock().unwrap().token.clone() else {
        return false;
    };
    let client = &openshock(app).client;
    let token = token.as_str();
    let delivery = match deliver(controls, |batch| async move { rest::control(client, token, &batch, name).await }).await {
        Ok(delivery) => delivery,
        Err(err) => {
            emit_error(app, format!("Couldn't send to OpenShock: {err}"));
            return false;
        }
    };

    if !delivery.refused.is_empty() {
        let reasons: Vec<String> = {
            let inner = openshock(app).inner.lock().unwrap();
            delivery
                .refused
                .iter()
                .map(|(id, reason)| {
                    let shocker = inner.hubs.iter().flat_map(|hub| &hub.shockers).find(|shocker| &shocker.id == id);
                    format!("{} {reason}", shocker.map_or("A shocker", |shocker| shocker.name.as_str()))
                })
                .collect()
        };
        emit_error(app, format!("Not sent: {}", reasons.join(", ")));
        refresh_hubs(app);
    }
    delivery.sent
}

pub async fn stop_all(app: &AppHandle) -> Result<(), String> {
    let (token, status, hub, stops) = {
        let mut inner = openshock(app).inner.lock().unwrap();
        inner.vibrating.clear();
        for task in inner.pending.drain(..) {
            task.abort();
        }
        let stops: Vec<Control> = inner
            .hubs
            .iter()
            .flat_map(|hub| &hub.shockers)
            .map(|shocker| Control { id: shocker.id.clone(), kind: ControlType::Stop, intensity: 0, duration: STOP_DURATION_MS })
            .collect();
        let hub = inner.hub.as_ref().filter(|_| inner.live).map(|(_, tx)| tx.clone());
        (inner.token.clone(), inner.status, hub, stops)
    };

    let Some(token) = token.filter(|_| !matches!(status, Status::Unconfigured | Status::Invalid)) else {
        return Ok(());
    };
    if stops.is_empty() {
        return if status == Status::Unreachable { Err("OpenShock can't be reached".into()) } else { Ok(()) };
    }

    let client = &openshock(app).client;
    let results = futures_util::future::join_all(stops.iter().map(|stop| rest::control(client, &token, std::slice::from_ref(stop), LOG_NAME))).await;
    let mut failed = None;
    for (stop, result) in stops.into_iter().zip(results) {
        match result {
            Ok(()) => {}
            Err(err @ Failure::Shocker { .. }) => tracing::warn!("OpenShock refused a stop: {err}"),
            Err(err) => {
                if let Some(hub) = &hub {
                    let _ = hub.send(HubCommand::Control(vec![stop], Some(LOG_NAME.to_owned())));
                }
                failed = Some(err.to_string());
            }
        }
    }
    failed.map_or(Ok(()), Err)
}

/// OpenShock as an add-on (see `crate::addons`).
pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: "openshock",
            name: "OpenShock",
            group: "shockers",
            pitch: "Shockers your viewers can fire, with the limits you set",
            platforms: &["windows", "linux"],
            badges: &["shocks"],
            needs: &[],
            needs_any: &[],
            control_types: &["open-shock-shocker", "open-shock-fixed", "open-shock-choice", HOLD_TYPE],
            automation_kinds: &["shock-sent", "shock-received"],
            pages: &[]
        }
    }

    fn start(&self, app: &AppHandle) {
        start(app);
    }

    fn stop(&self, app: &AppHandle) {
        stop(app);
    }

    fn status(&self, app: &AppHandle) -> crate::addons::Status {
        use crate::addons::{State, Status as S};
        let inner = openshock(app).inner.lock().unwrap();
        if inner.token.is_none() {
            return S::new(if inner.loaded { State::Warn } else { State::Busy }, if inner.loaded { "No API key yet" } else { "Starting…" });
        }
        let shockers: usize = inner.hubs.iter().map(|hub| hub.shockers.len()).sum();
        let count = format!("{shockers} shocker{}", if shockers == 1 { "" } else { "s" });
        match inner.status {
            Status::Unconfigured | Status::Checking => S::new(State::Busy, "Checking your API key…"),
            Status::Invalid => S::new(State::Error, "OpenShock refused your API key"),
            Status::Unreachable => S::new(State::Warn, "Can't reach OpenShock, trying again"),
            Status::Valid if key_warning(&inner).is_some() => S::new(State::Warn, key_warning(&inner).unwrap_or_default()),
            Status::Valid if inner.live && !inner.hubs.is_empty() && inner.online.is_empty() => S::new(State::Warn, "Hub offline"),
            Status::Valid if inner.live => S::new(State::Ok, format!("Connected · {count}")),
            Status::Valid => S::new(State::Ok, format!("Ready · {count}"))
        }
    }

    fn devices(&self, app: &AppHandle) -> Option<usize> {
        Some(openshock(app).inner.lock().unwrap().hubs.iter().map(|hub| hub.shockers.len()).sum())
    }

    fn stop_everything(&self, app: &AppHandle) -> crate::addons::StopFuture {
        let app = app.clone();
        Box::pin(async move { stop_all(&app).await })
    }

    fn was_in_use(&self, app: &AppHandle) -> bool {
        load_settings(app).map_or(true, |settings| settings.enabled.unwrap_or(true)) && secrets::get(app, TOKEN_KEY).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shocker(id: &str, is_paused: bool) -> Shocker {
        Shocker { id: id.into(), name: id.into(), is_paused, permissions: Permissions::default(), limits: Limits::default() }
    }

    fn vibrate(id: &str) -> Control {
        Control { id: id.into(), kind: ControlType::Vibrate, intensity: 10, duration: 300 }
    }

    #[tokio::test]
    async fn a_refused_shocker_does_not_hold_back_the_others() {
        let post = |batch: Vec<Control>| async move {
            match batch.iter().find(|control| control.id != "ok") {
                Some(control) => Err(Failure::Shocker { id: control.id.clone(), reason: "is paused" }),
                None => Ok(())
            }
        };
        let some = deliver(vec![vibrate("a"), vibrate("ok"), vibrate("b")], post).await.unwrap();
        assert_eq!(some, Delivery { sent: true, refused: vec![("a".into(), "is paused"), ("b".into(), "is paused")] });
        assert!(!deliver(vec![vibrate("a")], post).await.unwrap().sent);

        let down = |_: Vec<Control>| async { Err(Failure::Other("down".into())) };
        assert!(deliver(vec![vibrate("ok")], down).await.is_err());
    }

    #[test]
    fn a_key_warns_before_it_stops_working() {
        let key = |valid_until: Value, permissions: Value, paused: bool| -> Option<String> {
            let key: Key = serde_json::from_value(json!({
                "id": "k", "name": "ToolKitOSC", "createdOn": "2026-01-01T00:00:00Z", "lastUsed": null,
                "validUntil": valid_until, "permissions": permissions,
                "shockerControl": {
                    "paused": paused,
                    "intensity": { "min": 0, "max": 100, "mode": "Clamp" },
                    "duration": { "min": 300, "max": 65535, "mode": "Clamp" }
                }
            }))
            .unwrap();
            key.warning("2026-12-29T12:00:00Z".parse().unwrap())
        };
        let can = json!(["shockers.use"]);
        assert_eq!(key(Value::Null, can.clone(), false), None);
        assert_eq!(key(json!("2027-02-01T00:00:00Z"), can.clone(), false), None);
        assert_eq!(key(json!("2027-01-05T13:00:00.123456Z"), can.clone(), false).as_deref(), Some("Your API key expires in 7 days"));
        assert_eq!(key(json!("2026-12-29T18:00:00Z"), can.clone(), false).as_deref(), Some("Your API key expires today"));
        assert_eq!(key(json!("2026-12-01T00:00:00Z"), can.clone(), false).as_deref(), Some("Your API key expired"));
        assert_eq!(key(Value::Null, json!([]), false).as_deref(), Some("Your API key can't use shockers"));
        assert_eq!(key(Value::Null, can, true).as_deref(), Some("Your API key is paused on OpenShock"));
    }

    #[test]
    fn shockers_are_blocked_only_when_none_can_fire() {
        let hubs = [
            Hub { id: "h1".into(), name: "On".into(), shockers: vec![shocker("free", false), shocker("held", true)] },
            Hub { id: "h2".into(), name: "Off".into(), shockers: vec![shocker("far", false)] }
        ];
        let online = HashSet::from(["h1".to_owned()]);
        let reason = |ids: &[&str]| blocked_reason(&hubs, &online, &ids.iter().map(|id| id.to_string()).collect::<Vec<_>>());
        assert_eq!(reason(&["held"]), Some("Shocker paused"));
        assert_eq!(reason(&["far"]), Some("Hub offline"));
        assert_eq!(reason(&["held", "far"]), Some("Hub offline"));
        assert_eq!(reason(&["held", "free"]), None);
        assert_eq!(reason(&["unknown"]), None);
    }

    #[test]
    fn a_viewer_choice_stays_within_the_range() {
        let range = json!({ "min": 10, "max": 40 });
        assert_eq!(chosen(Some(&range), Some(&json!(25.4))), 25.0);
        assert_eq!(chosen(Some(&range), Some(&json!(99))), 40.0);
        assert_eq!(chosen(Some(&range), Some(&json!(-5))), 10.0);
        // No choice rolls within the range.
        let rolled = chosen(Some(&range), None);
        assert!((10.0..=40.0).contains(&rolled));
        let rolled = chosen(Some(&range), Some(&json!("loud")));
        assert!((10.0..=40.0).contains(&rolled));
    }

    #[test]
    fn rest_json_names_the_type() {
        let control = Control { id: "s1".into(), kind: ControlType::Shock, intensity: 10, duration: 500 };
        let value = control.rest_json();
        assert_eq!(value["type"], "Shock");
        assert_eq!(value["duration"], 500);
    }

    #[test]
    fn fire_parses_from_the_webview() {
        let fire: Fire = serde_json::from_value(json!({
            "shockers": ["a", "b"], "mode": "Vibrate", "intensity": 30, "duration": 1200, "delayMs": 3000, "viewerName": null
        }))
        .unwrap();
        assert_eq!(fire.mode, ControlType::Vibrate);
        assert_eq!(fire.delay_ms, 3000);
        assert!(fire.viewer_name.is_none() && !fire.warn);
    }

    #[test]
    fn hubs_parse_from_the_api() {
        let hubs: Vec<Hub> = serde_json::from_value(json!([{
            "id": "h1", "name": "Hub", "createdOn": "2024-01-01T00:00:00Z",
            "shockers": [{ "id": "s1", "rfId": 1, "model": "CaiXianlin", "name": "Leg", "isPaused": false, "createdOn": "x" }]
        }]))
        .unwrap();
        assert_eq!(hubs[0].shockers[0].name, "Leg");
        assert!(hubs[0].shockers[0].permissions.shock);

        let limited: Shocker = serde_json::from_value(json!({
            "id": "s1", "name": "Leg", "isPaused": true,
            "permissions": { "vibrate": true, "sound": true, "shock": false, "live": false },
            "limits": { "intensity": 60, "duration": null }
        }))
        .unwrap();
        assert!(!limited.permissions.shock && limited.permissions.vibrate);
        assert_eq!((limited.limits.intensity, limited.limits.duration), (Some(60), None));
    }
}
