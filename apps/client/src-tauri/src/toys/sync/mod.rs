pub mod commands;
mod link;
mod model;
mod store;

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

use crate::relay::{LinkCommand, Next};
use crate::state::AppState;
use model::{Settings, State, Toy};

const NOT_IN: &str = "You're not in a sync group";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Off,
    Connecting,
    Waiting,
    In,
    Lost
}

enum Entry {
    Create(Option<u32>),
    Join(String)
}

struct Session {
    generation: u64,
    server: String,
    entry: Entry,
    phase: Phase,
    heard: bool,
    state: Option<State>,
    ends_at: Option<u64>,
    ids: BTreeMap<String, String>,
    sent: Option<Vec<Toy>>,
    tx: mpsc::UnboundedSender<LinkCommand>
}

impl Session {
    fn send(&self, kind: &str, message: Value) {
        let _ = self.tx.send(LinkCommand::Send(json!({ "type": kind, "message": message }).to_string()));
    }
}

#[derive(Default)]
struct Inner {
    settings: Option<Settings>,
    session: Option<Session>,
    next_generation: u64,
    ended: Option<String>
}

impl Inner {
    fn current(&mut self, generation: u64) -> Option<&mut Session> {
        self.session.as_mut().filter(|session| session.generation == generation)
    }
}

#[derive(Default)]
pub struct ToySync {
    inner: Mutex<Inner>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyToy {
    key: String,
    id: Option<String>,
    name: String,
    shared: bool
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub wants: String,
    pub yes: &'static str,
    pub no: &'static str
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    phase: Phase,
    link: Option<String>,
    ended: Option<String>,
    ends_at: Option<u64>,
    state: Option<State>,
    share_all: bool,
    toys: Vec<MyToy>,
    requests: Vec<Request>
}

fn with<T>(app: &AppHandle, f: impl FnOnce(&mut Inner) -> T) -> T {
    f(&mut app.state::<AppState>().inner().toy_sync.inner.lock().unwrap())
}

fn settings(app: &AppHandle) -> Settings {
    with(app, |inner| inner.settings.get_or_insert_with(|| store::load(app)).clone())
}

fn change_settings(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let mut settings = settings(app);
    change(&mut settings);
    store::save(app, &settings)?;
    with(app, |inner| inner.settings = Some(settings));
    Ok(())
}

fn requests_of(session: &Session) -> Vec<Request> {
    let Some(state) = session.state.as_ref().filter(|_| session.phase == Phase::In) else {
        return Vec::new();
    };
    state
        .waiting
        .iter()
        .map(|person| Request {
            id: format!("join:{}", person.id),
            name: person.name.clone(),
            avatar: person.avatar.clone(),
            wants: "Wants to join your toy sync group".into(),
            yes: "Let in",
            no: "No"
        })
        .collect()
}

pub fn view(app: &AppHandle) -> View {
    let settings = settings(app);
    let devices = crate::intiface::devices(app);
    with(app, |inner| {
        let session = inner.session.as_ref();
        View {
            phase: session.map_or(Phase::Off, |session| session.phase),
            link: session.and_then(|session| Some(format!("{}/sync/{}", crate::server::auth::http_url(&session.server).trim_end_matches('/'), session.state.as_ref()?.code))),
            ended: inner.ended.clone(),
            ends_at: session.and_then(|session| session.ends_at),
            state: session.and_then(|session| session.state.clone()),
            share_all: settings.share_all,
            toys: devices
                .iter()
                .filter(|device| !device.actuators.is_empty())
                .map(|device| {
                    let key = model::key(device);
                    MyToy { id: session.and_then(|session| session.ids.get(&key).cloned()), name: device.name.clone(), shared: settings.shares(&key), key }
                })
                .collect(),
            requests: session.map(requests_of).unwrap_or_default()
        }
    })
}

fn changed(app: &AppHandle) {
    let _ = app.emit("toy-sync", view(app));
}

fn start(app: &AppHandle, server: String, entry: Entry) -> Result<(), String> {
    crate::addons::require(app, "intiface")?;
    let token = crate::server::auth::token(app, &server).ok_or("Sign in with Discord on that server first")?;
    leave(app);
    with(app, |inner| {
        inner.next_generation += 1;
        inner.ended = None;
        let generation = inner.next_generation;
        let tx = link::spawn(app.clone(), generation, format!("{}/sync", server.trim_end_matches('/')), token);
        inner.session = Some(Session { generation, server, entry, phase: Phase::Connecting, heard: false, state: None, ends_at: None, ids: BTreeMap::new(), sent: None, tx });
    });
    changed(app);
    Ok(())
}

pub fn create(app: &AppHandle, minutes: Option<u32>) -> Result<(), String> {
    let server = crate::server::url(app).ok_or("Connect to a server first")?;
    start(app, server, Entry::Create(minutes))
}

pub fn join(app: &AppHandle, link: &str) -> Result<(), String> {
    let default_server = crate::server::url(app);
    let (server, code) = crate::remotes::parse_code_link(link, default_server.as_deref(), &["sync"], "That's not a sync group link")?;
    start(app, server, Entry::Join(code))
}

pub fn leave(app: &AppHandle) {
    let left = with(app, |inner| {
        inner.ended = None;
        inner.session.take()
    });
    if let Some(session) = left {
        session.send("leave", Value::Null);
        let _ = session.tx.send(LinkCommand::Shutdown);
        changed(app);
    }
}

pub fn signed_out(app: &AppHandle) {
    let server = with(app, |inner| inner.session.as_ref().map(|session| session.server.clone()));
    if server.is_some_and(|server| crate::server::auth::token(app, &server).is_none()) {
        leave(app);
    }
}

pub fn send(app: &AppHandle, kind: &str, message: Value) -> Result<(), String> {
    with(app, |inner| {
        let session = inner.session.as_ref().filter(|session| session.phase == Phase::In).ok_or(NOT_IN)?;
        session.send(kind, message);
        Ok(())
    })
}

pub fn answer(app: &AppHandle, id: &str, yes: bool) -> Result<(), String> {
    match id.split_once(':') {
        Some(("join", person)) => send(app, "let-in", json!({ "id": person, "yes": yes })),
        _ => Err("They're not asking any more".into())
    }
}

pub fn share_all(app: &AppHandle, on: bool) -> Result<(), String> {
    let online: Vec<String> = crate::intiface::devices(app).iter().map(model::key).collect();
    change_settings(app, |settings| {
        if settings.share_all && !on && settings.toys.is_empty() {
            settings.toys = online;
        }
        settings.share_all = on;
    })?;
    toys_changed(app);
    Ok(())
}

pub fn share(app: &AppHandle, toy: String, on: bool) -> Result<(), String> {
    change_settings(app, |settings| {
        settings.toys.retain(|key| *key != toy);
        if on {
            settings.toys.push(toy);
        }
    })?;
    toys_changed(app);
    Ok(())
}

pub fn toys_changed(app: &AppHandle) {
    let settings = settings(app);
    let devices = crate::intiface::devices(app);
    with(app, |inner| {
        let Some(session) = inner.session.as_mut().filter(|session| session.phase == Phase::In) else {
            return;
        };
        let toys = model::shared_toys(&devices, &settings, &mut session.ids, session.sent.as_deref().unwrap_or_default(), session.state.as_ref());
        if session.sent.as_ref() != Some(&toys) {
            session.send("toys", json!(toys));
            session.sent = Some(toys);
        }
    });
    changed(app);
}

pub fn paused_changed(app: &AppHandle) {
    let _ = send(app, "paused", json!(crate::automations::is_paused(app)));
}

fn hello(app: &AppHandle, generation: u64, token: &str) -> String {
    let how = with(app, |inner| {
        let session = inner.current(generation)?;
        Some(match (&session.state, &session.entry) {
            (Some(state), _) => ("join", json!(state.code)),
            (None, Entry::Join(code)) => ("join", json!(code)),
            (None, Entry::Create(minutes)) => ("create", json!({ "minutes": minutes }))
        })
    });
    let mut message = json!({ "token": token });
    if let Some((key, value)) = how {
        message[key] = value;
    }
    json!({ "type": "sync-auth", "message": message }).to_string()
}

fn connecting(app: &AppHandle, generation: u64) {
    with(app, |inner| {
        if let Some(session) = inner.current(generation) {
            session.phase = Phase::Connecting;
            session.sent = None;
        }
    });
    changed(app);
}

fn lost(app: &AppHandle, generation: u64) -> Next {
    let next = with(app, |inner| match inner.current(generation) {
        Some(session) if session.heard => {
            session.phase = Phase::Lost;
            Next::Continue
        }
        Some(_) => {
            inner.session = None;
            inner.ended = Some("unreachable".into());
            Next::Stop(None)
        }
        None => Next::Stop(None)
    });
    changed(app);
    next
}

fn end(app: &AppHandle, generation: u64, reason: String) -> Next {
    with(app, |inner| {
        if inner.current(generation).is_some() {
            inner.session = None;
            inner.ended = Some(reason);
        }
    });
    changed(app);
    Next::Stop(None)
}

fn on_text(app: &AppHandle, generation: u64, text: &str) -> Next {
    let Ok(mut value) = serde_json::from_str::<Value>(text) else {
        return Next::Continue;
    };
    let message = value.get_mut("message").map(Value::take).unwrap_or_default();
    if with(app, |inner| inner.current(generation).map(|session| session.heard = true)).is_none() {
        return Next::Stop(None);
    }
    match value.get("type").and_then(Value::as_str).unwrap_or_default() {
        "sync-state" => match serde_json::from_value::<State>(message) {
            Ok(state) => on_state(app, generation, state),
            Err(err) => tracing::warn!("Couldn't read the sync group: {err}")
        },
        "sync-waiting" => {
            with(app, |inner| {
                if let Some(session) = inner.current(generation) {
                    session.phase = Phase::Waiting;
                    session.state = None;
                }
            });
            changed(app);
        }
        "sync-ended" => return end(app, generation, message.as_str().unwrap_or_default().to_owned()),
        "auth-error" => return end(app, generation, "signed-out".into()),
        _ => {}
    }
    Next::Continue
}

fn on_state(app: &AppHandle, generation: u64, state: State) {
    let entered = with(app, |inner| {
        let session = inner.current(generation)?;
        let entered = session.phase != Phase::In;
        session.phase = Phase::In;
        session.ends_at = state.left_ms.map(|left| crate::setup::viewers::now_ms() + left);
        session.state = Some(state);
        Some(entered)
    });
    match entered {
        Some(true) => {
            paused_changed(app);
            toys_changed(app);
        }
        Some(false) => changed(app),
        None => {}
    }
}
