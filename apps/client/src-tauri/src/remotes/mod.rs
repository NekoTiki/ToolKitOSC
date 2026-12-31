pub mod avatar;
pub mod commands;
mod link;
pub mod panel;
mod store;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

use link::LinkCommand;
pub use store::Record;

const PROTOCOL_VERSION: u32 = 2;
const REFUSED_RETRY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Off,
    SignedOut,
    Connecting,
    Waiting,
    Online,
    Lost,
    Refused,
    Declined,
    Rejected,
    Full,
    Outdated
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Off => "Off",
            Status::SignedOut => "Sign in first",
            Status::Connecting => "Connecting",
            Status::Waiting => "Waiting to be let in",
            Status::Online => "Connected",
            Status::Lost => "Reconnecting",
            Status::Refused => "Remote control off",
            Status::Declined => "Said no",
            Status::Rejected => "Sign-in refused",
            Status::Full => "Room full",
            Status::Outdated => "Server needs an update"
        }
    }

    fn retry_after(self) -> Option<Duration> {
        matches!(self, Status::Refused | Status::Full | Status::Outdated).then_some(REFUSED_RETRY)
    }
}

pub enum After {
    Continue,
    Again,
    Stop(Status)
}

struct Link {
    generation: u64,
    token: String,
    tx: mpsc::UnboundedSender<LinkCommand>
}

#[derive(Default)]
struct Live {
    status: Option<Status>,
    authed: bool,
    host_online: bool,
    paused: bool,
    access: Value,
    controls: Value,
    args: Map<String, Value>,
    theme: Value,
    devices: panel::Devices,
    link: Option<Link>
}

#[derive(Default)]
struct Remotes {
    records: Option<Vec<Record>>,
    live: HashMap<String, Live>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(flatten)]
    pub record: Record,
    pub status: Status,
    pub host_online: bool,
    pub paused: bool,
    pub access: Value,
    pub controls: Value,
    pub args: Map<String, Value>,
    pub theme: Value,
    #[serde(skip)]
    devices: panel::Devices
}

impl View {
    pub fn shown_name(&self) -> &str {
        self.record.name.as_deref().unwrap_or(&self.record.code)
    }

    pub fn connected(&self) -> bool {
        self.status == Status::Online && self.host_online
    }

    pub fn away(&self) -> Option<&'static str> {
        away(&self.access).filter(|_| self.connected())
    }

    pub fn shown_status(&self) -> &'static str {
        if self.status == Status::Online && !self.host_online { "Their app is closed" } else { self.away().unwrap_or(self.status.label()) }
    }
}

fn away(access: &Value) -> Option<&'static str> {
    match access.get("access")?.as_str()? {
        "ok" => None,
        "sign-in" | "unverified" => Some("Verify your VRChat account"),
        "elsewhere" => Some("Not in their instance"),
        "host-away" => Some("They're not in a world"),
        "host-unverified" => Some("They're not verified yet"),
        "checking" => Some("Checking your instance"),
        _ => Some("Not available right now")
    }
}

static REMOTES: Mutex<Option<Remotes>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);

fn with<T>(app: &AppHandle, f: impl FnOnce(&mut Remotes) -> T) -> T {
    let mut guard = REMOTES.lock().unwrap();
    let remotes = guard.get_or_insert_with(Remotes::default);
    if remotes.records.is_none() {
        remotes.records = Some(store::load(app));
    }
    f(remotes)
}

fn view_of(record: &Record, live: Option<&Live>) -> View {
    let live_default = Live::default();
    let live = live.unwrap_or(&live_default);
    View {
        record: record.clone(),
        status: live.status.unwrap_or(Status::Off),
        host_online: live.host_online,
        paused: live.paused,
        access: live.access.clone(),
        controls: live.controls.clone(),
        args: live.args.clone(),
        theme: live.theme.clone(),
        devices: live.devices.clone()
    }
}

pub fn list(app: &AppHandle) -> Vec<View> {
    with(app, |remotes| remotes.records.as_deref().unwrap_or_default().iter().map(|record| view_of(record, remotes.live.get(&record.id))).collect())
}

fn view(app: &AppHandle, id: &str) -> Option<View> {
    with(app, |remotes| {
        let record = remotes.records.as_deref().unwrap_or_default().iter().find(|record| record.id == id)?;
        Some(view_of(record, remotes.live.get(id)))
    })
}

fn emit_one(app: &AppHandle, id: &str) {
    if let Some(view) = view(app, id) {
        let _ = app.emit("remote-update", view);
    }
    crate::overlay::remotes_changed(app);
}

fn emit_list(app: &AppHandle) {
    let _ = app.emit("remotes-list", list(app));
}

fn ws_url(record: &Record) -> String {
    format!("{}/ws/{}?via=app", record.server.trim_end_matches('/'), record.code)
}

fn auth_message(token: &str, app_version: &str) -> String {
    json!({ "type": "viewer-auth", "message": { "token": token, "protocolVersion": PROTOCOL_VERSION, "appVersion": app_version } }).to_string()
}

fn connect(app: &AppHandle, id: &str) {
    let token_for = |record: &Record| crate::server::auth::token(app, &record.server);
    let target = with(app, |remotes| remotes.records.as_deref().unwrap_or_default().iter().find(|record| record.id == id).cloned());
    let Some(record) = target else {
        return;
    };
    let token = token_for(&record);
    let app_version = app.package_info().version.to_string();

    with(app, |remotes| {
        let live = remotes.live.entry(id.to_owned()).or_default();
        if let Some(old) = live.link.take() {
            let _ = old.tx.send(LinkCommand::Shutdown);
        }
        *live = Live::default();
        match token {
            None => live.status = Some(Status::SignedOut),
            Some(token) => {
                let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
                let tx = link::spawn(app.clone(), id.to_owned(), generation, ws_url(&record), auth_message(&token, &app_version));
                live.status = Some(Status::Connecting);
                live.link = Some(Link { generation, token, tx });
            }
        }
    });
    emit_one(app, id);
    fetch_name(app, record);
}

fn disconnect(app: &AppHandle, id: &str) {
    with(app, |remotes| {
        if let Some(live) = remotes.live.remove(id) {
            if let Some(link) = live.link {
                let _ = link.tx.send(LinkCommand::Shutdown);
            }
        }
    });
}

fn fetch_name(app: &AppHandle, record: Record) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let url = format!("{}/api/share/{}", crate::server::auth::http_url(&record.server).trim_end_matches('/'), record.code);
        let Ok(response) = crate::server::auth::client().get(url).send().await else {
            return;
        };
        let Ok(info) = response.json::<Value>().await else {
            return;
        };
        let Some(name) = info.get("hostName").and_then(Value::as_str).map(str::to_owned) else {
            return;
        };
        if record.name.as_deref() == Some(name.as_str()) {
            return;
        }
        let saved = with(&app, |remotes| {
            let records = remotes.records.get_or_insert_with(Vec::new);
            let found = records.iter_mut().find(|r| r.id == record.id)?;
            found.name = Some(name);
            Some(store::save(&app, records))
        });
        if let Some(Err(err)) = saved {
            tracing::error!("Couldn't save a remote's name: {err}");
        }
        emit_one(&app, &record.id);
    });
}

fn set_status(app: &AppHandle, id: &str, generation: u64, status: Status) {
    let changed = with(app, |remotes| {
        let Some(live) = remotes.live.get_mut(id).filter(|live| live.link.as_ref().is_some_and(|link| link.generation == generation)) else {
            return false;
        };
        if status != Status::Online && status != Status::Waiting {
            live.authed = false;
        }
        let changed = live.status != Some(status);
        live.status = Some(status);
        changed
    });
    if changed {
        emit_one(app, id);
    }
}

struct Outcome {
    after: After,
    changed: bool,
    forward: bool
}

fn apply(live: &mut Live, value: &Value) -> Outcome {
    let message = value.get("message").cloned().unwrap_or(Value::Null);
    let mut outcome = Outcome { after: After::Continue, changed: true, forward: false };
    match value.get("type").and_then(Value::as_str).unwrap_or_default() {
        "viewer-auth-success" => {
            live.authed = true;
            outcome.changed = false;
        }
        "access-waiting" => live.status = Some(Status::Waiting),
        "welcome" => {
            if live.authed {
                live.status = Some(Status::Online);
            } else {
                outcome.after = After::Stop(Status::Outdated);
            }
        }
        "controls-update" => live.controls = message,
        "args-initial" => live.args = message.as_object().cloned().unwrap_or_default(),
        "args-update" => match message.get("address").and_then(Value::as_str) {
            Some(address) => {
                live.args.insert(address.to_owned(), message.get("args").cloned().unwrap_or(Value::Array(vec![])));
            }
            None => outcome.changed = false
        },
        "theme-update" => live.theme = message,
        "host-status" => {
            live.host_online = message.as_str() == Some("online");
            if !live.host_online {
                live.devices.levels = Value::Null;
            }
        }
        "host-paused" => live.paused = message.as_bool().unwrap_or(false),
        "viewer-access" => live.access = message,
        "remote-off" => outcome.after = After::Stop(Status::Refused),
        "access-declined" => outcome.after = After::Stop(Status::Declined),
        "auth-error" => outcome.after = After::Stop(Status::Rejected),
        "connection-refused" => outcome.after = After::Stop(Status::Full),
        "access-changed" => {
            outcome.after = After::Again;
            outcome.changed = false;
        }
        kind => {
            live.devices.apply(kind, &message);
            outcome.changed = false;
            outcome.forward = true;
        }
    }
    outcome
}

fn on_message(app: &AppHandle, id: &str, generation: u64, text: &str) -> After {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return After::Continue;
    };
    let outcome = with(app, |remotes| {
        let live = remotes.live.get_mut(id).filter(|live| live.link.as_ref().is_some_and(|link| link.generation == generation))?;
        Some(apply(live, &value))
    });
    let Some(outcome) = outcome else {
        return After::Continue;
    };
    if outcome.changed {
        emit_one(app, id);
        if value.get("type").and_then(Value::as_str) == Some("controls-update") {
            avatar::controls_changed(app, id);
        }
        avatar::sync(app, id);
    }
    if outcome.forward {
        avatar::sync(app, id);
        let _ = app.emit("remote-message", json!({ "id": id, "message": value }));
    }
    outcome.after
}

fn room(app: &AppHandle, id: &str) -> Option<(Value, Map<String, Value>, panel::Devices)> {
    with(app, |remotes| remotes.live.get(id).filter(|live| live.status == Some(Status::Online)).map(|live| (live.controls.clone(), live.args.clone(), live.devices.clone())))
}

fn controls(app: &AppHandle, id: &str) -> Value {
    with(app, |remotes| remotes.live.get(id).map_or(Value::Null, |live| live.controls.clone()))
}

pub fn send_command(app: &AppHandle, id: &str, command: Value) -> Result<(), String> {
    if crate::automations::is_paused(app) {
        return Err("Stop everything is on".to_owned());
    }
    if let Some(why) = with(app, |remotes| remotes.live.get(id).and_then(|live| away(&live.access))) {
        return Err(why.to_owned());
    }
    send_release(app, id, command)
}

pub fn send_release(app: &AppHandle, id: &str, command: Value) -> Result<(), String> {
    send(app, id, "command", command)
}

pub fn send(app: &AppHandle, id: &str, kind: &str, message: Value) -> Result<(), String> {
    let text = json!({ "type": kind, "message": message }).to_string();
    with(app, |remotes| {
        let live = remotes.live.get(id).ok_or("Not connected")?;
        if live.status != Some(Status::Online) {
            return Err("Not connected".to_owned());
        }
        if live.paused {
            return Err("They stopped everything".to_owned());
        }
        live.link.as_ref().ok_or("Not connected")?.tx.send(LinkCommand::Send(text)).map_err(|_| "Not connected".to_owned())
    })
}

pub fn parse_link(input: &str, default_server: Option<&str>) -> Result<(String, String), String> {
    parse_code_link(input, default_server, &["s", "share"], "That's not a share link")
}

pub fn parse_code_link(input: &str, default_server: Option<&str>, pages: &[&str], wrong: &str) -> Result<(String, String), String> {
    let input = input.trim().trim_end_matches('/');
    let valid = |code: &str| !code.is_empty() && code.len() <= 64 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let Some((scheme, rest)) = input.split_once("://") else {
        let server = default_server.ok_or("Paste the whole link")?;
        return if valid(input) { Ok((server.trim_end_matches('/').to_owned(), input.to_owned())) } else { Err(wrong.to_owned()) };
    };
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "https" | "wss" => "wss",
        "http" | "ws" => "ws",
        _ => return Err(wrong.to_owned())
    };
    let rest = rest.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let mut parts = rest.split('/');
    let host = parts.next().filter(|host| !host.is_empty()).ok_or(wrong)?;
    let path: Vec<&str> = parts.collect();
    let code = match path.as_slice() {
        [page, code] if pages.contains(page) && valid(code) => *code,
        _ => return Err(wrong.to_owned())
    };
    Ok((format!("{scheme}://{host}"), code.to_owned()))
}

fn id_for(server: &str, code: &str) -> String {
    let server: String = server.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("{server}-{code}")
}

pub fn add(app: &AppHandle, link: &str) -> Result<View, String> {
    crate::addons::require(app, "remotes")?;
    let default_server = crate::server::url(app);
    let (server, code) = parse_link(link, default_server.as_deref())?;
    let existing = with(app, |remotes| remotes.records.as_deref().unwrap_or_default().iter().find(|r| r.server == server && r.code == code).map(|r| r.id.clone()));
    if let Some(id) = existing {
        return view(app, &id).ok_or_else(|| "Already added".to_owned());
    }
    let record = Record { id: id_for(&server, &code), server, code, name: None, added_at: crate::setup::viewers::now_ms() };
    let id = record.id.clone();
    with(app, |remotes| {
        let records = remotes.records.get_or_insert_with(Vec::new);
        records.push(record);
        store::save(app, records)
    })?;
    connect(app, &id);
    emit_list(app);
    view(app, &id).ok_or_else(|| "Couldn't add it".to_owned())
}

pub fn remove(app: &AppHandle, id: &str) -> Result<(), String> {
    disconnect(app, id);
    let next_id = with(app, |remotes| {
        let records = remotes.records.get_or_insert_with(Vec::new);
        let next_id = records.iter().find(|record| record.id == id).map(|record| id_for(&record.server, &record.code));
        records.retain(|record| record.id != id);
        store::save(app, records).map(|()| next_id)
    })?;
    emit_list(app);
    avatar::removed(app, id, next_id.as_deref().unwrap_or(id));
    Ok(())
}

pub fn reconnect(app: &AppHandle, id: &str) -> Result<(), String> {
    crate::addons::require(app, "remotes")?;
    connect(app, id);
    Ok(())
}

fn ids(app: &AppHandle) -> Vec<String> {
    with(app, |remotes| remotes.records.as_deref().unwrap_or_default().iter().map(|record| record.id.clone()).collect())
}

pub fn refresh(app: &AppHandle) {
    if !crate::addons::is_on(app, "remotes") {
        return;
    }
    for id in ids(app) {
        let stale = with(app, |remotes| {
            let record = remotes.records.as_deref().unwrap_or_default().iter().find(|record| record.id == id).cloned();
            let current = remotes.live.get(&id).and_then(|live| live.link.as_ref()).map(|link| link.token.clone());
            record.map(|record| (record, current))
        });
        if let Some((record, current)) = stale {
            if crate::server::auth::token(app, &record.server) != current {
                connect(app, &id);
            }
        }
    }
}

pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: "remotes",
            name: "Remotes",
            group: "remote",
            pitch: "Open other people's share links in the app and use their controls from here",
            platforms: &["windows", "linux"],
            badges: &["beta"],
            needs: &[],
            needs_any: &[],
            control_types: &[],
            automation_kinds: &[],
            pages: &["remotes"]
        }
    }

    fn start(&self, app: &AppHandle) {
        for id in ids(app) {
            connect(app, &id);
        }
    }

    fn stop(&self, app: &AppHandle) {
        for id in ids(app) {
            disconnect(app, &id);
            emit_one(app, &id);
        }
    }

    fn status(&self, app: &AppHandle) -> crate::addons::Status {
        use crate::addons::{State, Status as AddonStatus};
        let views = list(app);
        let online = views.iter().filter(|view| view.status == Status::Online).count();
        match views.len() {
            0 => AddonStatus::new(State::Ok, "No remotes yet"),
            total => AddonStatus::new(State::Ok, format!("{online} of {total} connected"))
        }
    }

    fn stop_everything(&self, _app: &AppHandle) -> crate::addons::StopFuture {
        Box::pin(async { Ok(()) })
    }

    fn was_in_use(&self, _app: &AppHandle) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_refusals_that_can_clear_up_are_retried() {
        for status in [Status::Refused, Status::Full, Status::Outdated] {
            assert_eq!(status.retry_after(), Some(REFUSED_RETRY));
        }
        for status in [Status::Declined, Status::Rejected, Status::SignedOut, Status::Off] {
            assert_eq!(status.retry_after(), None);
        }
    }

    #[test]
    fn the_same_link_always_gets_the_same_id() {
        assert_eq!(id_for("wss://osc.example.com", "Sam_1"), "wss---osc-example-com-Sam_1");
        assert_ne!(id_for("wss://osc.example.com", "sam"), id_for("wss://osc.example.com", "kim"));
    }

    #[test]
    fn parses_share_links() {
        assert_eq!(parse_link("https://tk.example/s/abc-1", None), Ok(("wss://tk.example".into(), "abc-1".into())));
        assert_eq!(parse_link(" http://localhost:3000/share/Name_2/?x=1 ", None), Ok(("ws://localhost:3000".into(), "Name_2".into())));
        assert_eq!(parse_link("abc", Some("wss://tk.example/")), Ok(("wss://tk.example".into(), "abc".into())));
        assert!(parse_link("abc", None).is_err());
        assert!(parse_link("https://tk.example/dashboard", None).is_err());
        assert!(parse_link("ftp://tk.example/s/abc", None).is_err());
        assert!(parse_link("https://tk.example/s/a%20b", None).is_err());
    }

    fn msg(kind: &str, message: Value) -> Value {
        json!({ "type": kind, "message": message })
    }

    #[test]
    fn welcome_needs_viewer_auth_first() {
        let mut live = Live::default();
        assert!(matches!(apply(&mut live, &msg("welcome", json!("hi"))).after, After::Stop(Status::Outdated)));

        let mut live = Live::default();
        apply(&mut live, &msg("viewer-auth-success", json!({ "name": "A" })));
        apply(&mut live, &msg("access-waiting", json!({ "signedIn": true })));
        assert_eq!(live.status, Some(Status::Waiting));
        assert!(matches!(apply(&mut live, &msg("welcome", json!("hi"))).after, After::Continue));
        assert_eq!(live.status, Some(Status::Online));
    }

    #[test]
    fn keeps_room_state() {
        let mut live = Live::default();
        apply(&mut live, &msg("args-initial", json!({ "/a": [1] })));
        apply(&mut live, &msg("args-update", json!({ "address": "/b", "args": [true] })));
        apply(&mut live, &msg("host-status", json!("online")));
        apply(&mut live, &msg("host-paused", json!(true)));
        assert_eq!(Value::Object(live.args.clone()), json!({ "/a": [1], "/b": [true] }));
        assert!(live.host_online && live.paused);
        assert!(apply(&mut live, &msg("viewer-action", json!({}))).forward);
    }

    #[test]
    fn being_away_says_why_and_clears() {
        let mut live = Live::default();
        assert_eq!(away(&live.access), None);
        for (access, blocked) in [("elsewhere", true), ("unverified", true), ("something-new", true), ("ok", false)] {
            apply(&mut live, &msg("viewer-access", json!({ "access": access })));
            assert_eq!(away(&live.access).is_some(), blocked, "{access}");
        }
        apply(&mut live, &msg("viewer-access", json!({ "access": "elsewhere" })));
        apply(&mut live, &msg("viewer-access", Value::Null));
        assert_eq!(away(&live.access), None);
    }

    #[test]
    fn refusals_stop_and_let_in_reconnects() {
        let mut live = Live::default();
        assert!(matches!(apply(&mut live, &msg("remote-off", Value::Null)).after, After::Stop(Status::Refused)));
        assert!(matches!(apply(&mut live, &msg("access-declined", Value::Null)).after, After::Stop(Status::Declined)));
        assert!(matches!(apply(&mut live, &msg("auth-error", json!("bad"))).after, After::Stop(Status::Rejected)));
        assert!(matches!(apply(&mut live, &msg("access-changed", Value::Null)).after, After::Again));
    }
}
