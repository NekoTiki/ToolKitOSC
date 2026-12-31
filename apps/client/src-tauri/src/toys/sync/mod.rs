pub mod commands;
mod levels;
mod link;
mod model;
pub mod people;
mod store;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio::time::{interval, Instant, MissedTickBehavior};

use crate::intiface::protocol::Device;
use crate::relay::{LinkCommand, Next};
use crate::state::AppState;
use crate::wrist::protocol::SyncAsk;
use levels::{Asked, Heard, Levels, ToyLevel};
use model::{End, Link, Person, Settings, State, Toy};

const TICK: Duration = Duration::from_millis(50);
const HEARTBEAT: Duration = Duration::from_secs(1);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    Both,
    Out,
    In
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
    asked: Vec<Asked>,
    accepted: Vec<Link>,
    heard_levels: HashMap<String, Heard>,
    sent_levels: Option<(Levels, Instant)>,
    halted: bool,
    driven_at: HashMap<String, Instant>,
    locked: HashSet<(String, u32)>,
    invite_next: Option<String>,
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
    invites: Vec<people::Invite>,
    told: Vec<SyncAsk>,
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
    shared: bool,
    max: f64
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub wants: String,
    #[serde(skip)]
    pub brief: String,
    pub yes: &'static str,
    pub no: &'static str,
    pub toy: Option<String>
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    phase: Phase,
    link: Option<String>,
    ended: Option<String>,
    ends_at: Option<u64>,
    state: Option<State>,
    halted: bool,
    trust: bool,
    share_all: bool,
    toys: Vec<MyToy>,
    people: Vec<Person>,
    can_invite: bool,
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
    let key_of = |toy: &str| session.ids.iter().find(|(_, id)| *id == toy).map(|(key, _)| key.clone());
    let links = state.links.iter().filter(|link| !link.on && link.by != state.you && !session.accepted.iter().any(|known| known.id == link.id)).filter_map(|link| {
        let person = &state.members.iter().find(|member| member.person.id == link.by)?.person;
        Some(Request {
            id: format!("link:{}", link.id),
            name: person.name.clone(),
            avatar: person.avatar.clone(),
            wants: state.wants(link),
            brief: state.brief(link),
            yes: "Link them",
            no: "No",
            toy: link.my_end(&state.you).filter(|_| link.drives(&state.you)).and_then(|end| key_of(&end.toy))
        })
    });
    state
        .waiting
        .iter()
        .map(|person| Request {
            id: format!("join:{}", person.id),
            name: person.name.clone(),
            avatar: person.avatar.clone(),
            wants: "Wants to join your toy sync group".into(),
            brief: "wants to join your sync group".into(),
            yes: "Let in",
            no: "No",
            toy: None
        })
        .chain(links)
        .collect()
}

pub fn view(app: &AppHandle) -> View {
    let settings = settings(app);
    let devices = crate::intiface::devices(app);
    let server = people::server(app);
    with(app, |inner| {
        let session = inner.session.as_ref();
        let state = session.and_then(|session| session.state.as_ref());
        let here = |id: &str| state.is_some_and(|state| state.members.iter().any(|member| member.person.id == id));
        View {
            phase: session.map_or(Phase::Off, |session| session.phase),
            link: session.and_then(|session| Some(format!("{}/sync/{}", crate::server::auth::http_url(&session.server).trim_end_matches('/'), session.state.as_ref()?.code))),
            ended: inner.ended.clone(),
            ends_at: session.and_then(|session| session.ends_at),
            state: session.and_then(|session| session.state.clone()),
            halted: session.is_some_and(|session| session.halted),
            trust: settings.trust,
            share_all: settings.share_all,
            toys: devices
                .iter()
                .filter(|device| !device.actuators.is_empty())
                .map(|device| {
                    let key = model::key(device);
                    MyToy { id: session.and_then(|session| session.ids.get(&key).cloned()), name: device.name.clone(), shared: settings.shares(&key), max: settings.max(&key), key }
                })
                .collect(),
            people: settings
                .people
                .into_iter()
                .filter(|known| server.as_deref().is_some_and(|server| people::same_server(&known.server, server)) && !here(&known.person.id))
                .map(|known| known.person)
                .collect(),
            can_invite: match session {
                Some(session) => session.phase == Phase::In && state.is_some_and(|state| state.creator == state.you),
                None => true
            },
            requests: requests(inner)
        }
    })
}

fn requests(inner: &Inner) -> Vec<Request> {
    people::requests(inner).chain(inner.session.iter().flat_map(requests_of)).collect()
}

pub fn asks(app: &AppHandle) -> Vec<SyncAsk> {
    with(app, |inner| inner.told.clone())
}

fn changed(app: &AppHandle) {
    let _ = app.emit("toy-sync", view(app));
    let new = with(app, |inner| {
        let asks: Vec<SyncAsk> =
            requests(inner).into_iter().map(|request| SyncAsk { id: request.id, name: request.name, wants: request.brief, yes: request.yes.into(), no: request.no.into() }).collect();
        (asks != inner.told).then(|| {
            let new = asks.iter().filter(|ask| !inner.told.iter().any(|told| told.id == ask.id)).cloned().collect();
            inner.told = asks;
            new
        })
    });
    if let Some(new) = new {
        crate::overlay::sync_asks_changed(app, new);
    }
}

fn start(app: &AppHandle, server: String, entry: Entry) -> Result<(), String> {
    crate::addons::require(app, "intiface")?;
    let token = crate::server::auth::token(app, &server).ok_or("Sign in with Discord on that server first")?;
    leave(app);
    let generation = with(app, |inner| {
        inner.next_generation += 1;
        inner.ended = None;
        let generation = inner.next_generation;
        let tx = link::spawn(app.clone(), generation, format!("{}/sync", server.trim_end_matches('/')), token);
        inner.session = Some(Session {
            generation,
            server,
            entry,
            phase: Phase::Connecting,
            heard: false,
            state: None,
            ends_at: None,
            ids: BTreeMap::new(),
            sent: None,
            asked: Vec::new(),
            accepted: Vec::new(),
            heard_levels: HashMap::new(),
            sent_levels: None,
            driven_at: HashMap::new(),
            locked: HashSet::new(),
            invite_next: None,
            halted: false,
            tx
        });
        generation
    });
    tauri::async_runtime::spawn(play(app.clone(), generation));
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
        Some(("invite", code)) => people::answer(app, code, yes),
        Some(("link", id)) => {
            with(app, |inner| {
                let session = inner.session.as_mut().filter(|session| session.phase == Phase::In).ok_or(NOT_IN)?;
                let link = session.state.as_ref().and_then(|state| state.links.iter().find(|link| link.id == id && !link.on && link.by != state.you)).cloned();
                let link = link.ok_or("They're not asking any more")?;
                if yes {
                    session.accepted.push(link);
                }
                session.send("link-answer", json!({ "id": id, "yes": yes }));
                Ok::<(), String>(())
            })?;
            changed(app);
            Ok(())
        }
        _ => Err("They're not asking any more".into())
    }
}

pub fn link(app: &AppHandle, mine: &str, member: String, toy: String, way: Way) -> Result<(), String> {
    with(app, |inner| {
        let session = inner.session.as_mut().filter(|session| session.phase == Phase::In).ok_or(NOT_IN)?;
        let you = session.state.as_ref().ok_or(NOT_IN)?.you.clone();
        let mine = End { member: you, toy: session.ids.get(mine).cloned().ok_or("That toy isn't in the group")? };
        let theirs = End { member, toy };
        let (from, to) = if way == Way::In { (theirs, mine) } else { (mine, theirs) };
        let both = way == Way::Both;
        session.send("link", json!({ "from": from, "to": to, "both": both }));
        session.asked.push(Asked { from, to, both });
        Ok(())
    })
}

pub fn set_trust(app: &AppHandle, on: bool) -> Result<(), String> {
    change_settings(app, |settings| settings.trust = on)?;
    settle_links(app);
    changed(app);
    Ok(())
}

pub fn set_max(app: &AppHandle, toy: String, level: f64) -> Result<(), String> {
    change_settings(app, |settings| {
        settings.max.insert(toy, level.clamp(0.0, 1.0));
    })?;
    changed(app);
    Ok(())
}

fn settle_links(app: &AppHandle) {
    let trust = settings(app).trust;
    with(app, |inner| {
        let Some(session) = inner.session.as_mut().filter(|session| session.phase == Phase::In) else {
            return;
        };
        let Some(state) = &session.state else {
            return;
        };
        let settled = levels::settle(state, &mut session.asked, &mut session.accepted, trust);
        for id in settled.accept {
            session.send("link-answer", json!({ "id": id, "yes": true }));
        }
        for id in settled.drop {
            session.send("unlink", json!({ "id": id }));
        }
    });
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
    if !crate::automations::is_paused(app) {
        with(app, |inner| {
            if let Some(session) = &mut inner.session {
                session.halted = false;
            }
        });
    }
    tell_paused(app);
}

pub fn halt(app: &AppHandle) {
    let halted = with(app, |inner| inner.session.as_mut().map(|session| std::mem::replace(&mut session.halted, true)));
    if halted == Some(false) {
        tell_paused(app);
    }
}

pub fn resume(app: &AppHandle) -> Result<(), String> {
    if crate::automations::is_paused(app) {
        return Err("Stop everything is on: resume that first".into());
    }
    paused_changed(app);
    Ok(())
}

fn tell_paused(app: &AppHandle) {
    let paused = crate::automations::is_paused(app);
    with(app, |inner| {
        if let Some(session) = inner.session.as_ref().filter(|session| session.phase == Phase::In) {
            session.send("paused", json!(paused || session.halted));
        }
    });
    changed(app);
}

fn actuators(device: &Device) -> Vec<super::ActuatorRef> {
    device
        .actuators
        .iter()
        .map(|actuator| super::ActuatorRef {
            server: device.server.clone(),
            device_index: device.index,
            actuator_index: actuator.index,
            actuator_type: actuator.actuator_type.clone()
        })
        .collect()
}

pub fn locked(app: &AppHandle) -> HashSet<(String, u32)> {
    with(app, |inner| inner.session.as_ref().map(|session| session.locked.clone())).unwrap_or_default()
}

async fn play(app: AppHandle, generation: u64) {
    let mut ticker = interval(TICK);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        if !step(&app, generation) {
            super::arbiter::set_synced(&app, Vec::new(), &[]);
            super::holds::changed(&app);
            return;
        }
    }
}

fn step(app: &AppHandle, generation: u64) -> bool {
    let settings = settings(app);
    let paused = crate::automations::is_paused(app);
    let devices = crate::intiface::devices(app);
    let asked: HashSet<String> = devices.iter().filter(|device| super::viewer_asks(app, &actuators(device))).map(model::key).collect();
    let now = Instant::now();

    let Some((synced, held, sources, lock_changed)) = with(app, |inner| {
        let session = inner.current(generation)?;
        let Some(state) = session.state.as_ref().filter(|_| session.phase == Phase::In && !session.halted && !paused) else {
            session.driven_at.clear();
            let unlocked = !std::mem::take(&mut session.locked).is_empty();
            return Some((Vec::new(), Vec::new(), Vec::new(), unlocked));
        };
        let incoming = levels::incoming(state, &session.accepted, &session.heard_levels, now);
        let viewer_asks: BTreeSet<String> = session.ids.iter().filter(|(key, _)| asked.contains(*key)).map(|(_, id)| id.clone()).collect();
        let locked_ids = levels::lock(&state.you, &incoming, &viewer_asks, &mut session.driven_at, now);
        let mut locked = HashSet::new();
        let mut held = Vec::new();
        let outgoing = levels::outgoing(state, &session.accepted);
        let mut synced = Vec::new();
        let mut sources = Vec::new();
        for device in &devices {
            let key = model::key(device);
            let Some(id) = session.ids.get(&key) else {
                continue;
            };
            let max = settings.max(&key);
            if locked_ids.contains(id) {
                locked.insert((device.server.clone(), device.index));
                held.extend(actuators(device));
            }
            let motors = incoming.get(id).into_iter().flat_map(|driven| &driven.motors);
            synced.extend(actuators(device).into_iter().zip(motors).map(|(actuator, level)| super::Touch { actuator, level: level.min(max) }));
            if outgoing.contains(id) {
                sources.push((id.clone(), actuators(device)));
            }
        }
        let lock_changed = session.locked != locked;
        session.locked = locked;
        Some((synced, held, sources, lock_changed))
    }) else {
        return false;
    };

    super::arbiter::set_synced(app, synced, &held);
    if lock_changed {
        super::holds::changed(app);
    }
    let own: Levels = sources
        .into_iter()
        .map(|(id, actuators)| {
            let (motors, viewer) = super::arbiter::own_levels(app, &actuators);
            (id, ToyLevel { motors, viewer })
        })
        .filter(|(_, level)| level.motors.iter().any(|motor| *motor > 0.0))
        .collect();

    with(app, |inner| {
        let Some(session) = inner.current(generation).filter(|session| session.phase == Phase::In) else {
            return;
        };
        let due = match &session.sent_levels {
            Some((sent, at)) => *sent != own || (!own.is_empty() && now.duration_since(*at) >= HEARTBEAT),
            None => true
        };
        if due {
            session.send("levels", json!(own));
            session.sent_levels = Some((own, now));
        }
    });
    true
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
            session.sent_levels = None;
        }
    });
    changed(app);
}

fn lost(app: &AppHandle, generation: u64) -> Next {
    let next = with(app, |inner| match inner.current(generation) {
        Some(session) if session.heard => {
            session.phase = Phase::Lost;
            session.heard_levels.clear();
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
        "sync-levels" => {
            let Some(from) = message.get("from").and_then(Value::as_str) else {
                return Next::Continue;
            };
            let toys = serde_json::from_value(message["toys"].clone()).unwrap_or_default();
            with(app, |inner| {
                if let Some(session) = inner.current(generation) {
                    session.heard_levels.insert(from.to_owned(), Heard { toys, at: Instant::now() });
                }
            });
        }
        "sync-refused" => {
            let _ = app.emit("toy-sync-refused", message);
        }
        "sync-ended" => return end(app, generation, message.as_str().unwrap_or_default().to_owned()),
        "auth-error" => return end(app, generation, "signed-out".into()),
        _ => {}
    }
    Next::Continue
}

fn on_state(app: &AppHandle, generation: u64, state: State) {
    if let Some(server) = with(app, |inner| inner.current(generation).map(|session| session.server.clone())) {
        people::met(app, &server, &state);
    }
    let entered = with(app, |inner| {
        let session = inner.current(generation)?;
        let entered = session.phase != Phase::In;
        session.phase = Phase::In;
        if let Some(id) = session.invite_next.take() {
            session.send("invite", json!({ "id": id }));
        }
        session.ends_at = state.left_ms.map(|left| crate::setup::viewers::now_ms() + left);
        session.state = Some(state);
        Some(entered)
    });
    settle_links(app);
    match entered {
        Some(true) => {
            paused_changed(app);
            toys_changed(app);
        }
        Some(false) => changed(app),
        None => {}
    }
}
