use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::server::limits::{HOST_PATTERN_ID, OFF_ID, VIEWER_LIVE_ID, VIEWER_PATTERN_ID};
use crate::server::viewer::Viewer;
use crate::state::AppState;
use crate::wrist::protocol::ToyAsk;

const LEFT: Duration = Duration::from_secs(10);
const BARRED: Duration = Duration::from_secs(15);
const STARTING: Duration = Duration::from_secs(1);
const TURN: Duration = Duration::from_secs(15);
const ASKING: Duration = Duration::from_secs(60);
const REFUSED: Duration = Duration::from_secs(60);
const MAX_ASKS: usize = 10;
const PAUSE: Duration = Duration::from_millis(50);

type Toy = (String, u32);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sharing {
    pub one_at_a_time: bool,
    pub idle_secs: u64,
    pub pattern_secs: Option<u64>,
    pub asks: bool
}

impl Default for Sharing {
    fn default() -> Self {
        Self { one_at_a_time: true, idle_secs: 30, pattern_secs: Some(120), asks: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Who {
    Host,
    Viewer(String),
    Assistant(String),
    Sync
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Use {
    Off,
    Moving(Duration),
    Resting(Duration),
    Pattern(Option<Duration>)
}

#[derive(Debug, Clone, PartialEq)]
struct Hold {
    who: Who,
    name: String,
    since: Instant,
    until: Option<Instant>,
    pattern: Option<String>,
    gone: Option<Instant>
}

impl Hold {
    fn ends(&self) -> Option<Instant> {
        self.until.into_iter().chain(self.gone).min()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Asking {
    ask: ToyAsk,
    key: String,
    control_id: String,
    toys: Vec<Toy>,
    until: Instant
}

#[derive(Debug, Clone, Default)]
struct Table {
    held: HashMap<Toy, Hold>,
    barred: HashMap<(Toy, Who), Instant>,
    asks: Vec<Asking>,
    refused: HashMap<String, Instant>,
    last_ask: u64
}

impl Table {
    fn prune(&mut self, now: Instant, playing: impl Fn(&str) -> bool) {
        self.held.retain(|_, hold| {
            let stopped = hold.pattern.as_deref().is_some_and(|control| now >= hold.since + STARTING && !playing(control));
            !stopped && hold.ends().is_none_or(|at| at > now)
        });
        self.barred.retain(|_, until| *until > now);
        self.refused.retain(|_, until| *until > now);
        let held = &self.held;
        self.asks.retain(|asking| asking.until > now && in_the_way(held, &asking.key, &asking.toys));
    }

    fn ask(&mut self, viewer: &Viewer, control_id: &str, control: &str, toys: Vec<Toy>, now: Instant) -> bool {
        let busy = self.asks.len() >= MAX_ASKS || self.refused.contains_key(&viewer.key) || self.asks.iter().any(|asking| asking.key == viewer.key);
        if busy || !in_the_way(&self.held, &viewer.key, &toys) {
            return false;
        }
        self.last_ask += 1;
        let ask = ToyAsk { id: self.last_ask, name: viewer.display_name.clone(), avatar: viewer.avatar.clone(), control: control.to_owned() };
        self.asks.push(Asking { ask, key: viewer.key.clone(), control_id: control_id.to_owned(), toys, until: now + ASKING });
        true
    }

    fn answer(&mut self, id: u64, yes: bool, now: Instant) -> bool {
        let Some(at) = self.asks.iter().position(|asking| asking.ask.id == id) else {
            return false;
        };
        let Asking { ask, key, toys, .. } = self.asks.remove(at);
        if !yes {
            self.refused.insert(key, now + REFUSED);
            return true;
        }
        let who = Who::Viewer(key);
        for toy in toys {
            if self.held.get(&toy).is_some_and(|hold| hold.who != who) {
                self.free(&toy, now);
            }
            self.barred.remove(&(toy.clone(), who.clone()));
            self.held.insert(toy, Hold { who: who.clone(), name: ask.name.clone(), since: now, until: Some(now + TURN), pattern: None, gone: None });
        }
        true
    }

    fn next(&self, now: Instant) -> Option<Instant> {
        let started = |hold: &Hold| hold.pattern.as_ref().map(|_| hold.since + STARTING).filter(|at| *at > now);
        self.held.values().flat_map(|hold| hold.ends().into_iter().chain(started(hold))).chain(self.barred.values().copied()).chain(self.asks.iter().map(|asking| asking.until)).chain(self.refused.values().copied()).min()
    }

    fn take(&mut self, who: &Who, name: &str, control_id: &str, toys: &[Toy], used: Use, now: Instant) -> bool {
        let taken = |toy: &Toy| self.held.get(toy).is_some_and(|hold| hold.who != *who);
        let barred = toys.iter().any(|toy| self.barred.contains_key(&(toy.clone(), who.clone())));
        if *who != Who::Host && (toys.iter().any(taken) || (barred && !quiet(used))) {
            return false;
        }
        if barred {
            return true;
        }
        for toy in toys {
            if *who == Who::Host {
                self.free(toy, now);
            }
            let (until, pattern) = match used {
                Use::Off => {
                    self.held.remove(toy);
                    continue;
                }
                Use::Moving(idle) | Use::Resting(idle) => (Some(now + idle), None),
                Use::Pattern(ends) => (ends.map(|ends| now + ends), Some(control_id.to_owned()))
            };
            self.held.insert(toy.clone(), Hold { who: who.clone(), name: name.to_owned(), since: now, until, pattern, gone: None });
        }
        true
    }

    fn free(&mut self, toy: &Toy, now: Instant) {
        if let Some(hold) = self.held.remove(toy).filter(|hold| hold.who != Who::Host) {
            self.barred.insert((toy.clone(), hold.who), now + BARRED);
        }
    }

    fn present(&mut self, online: &HashSet<String>, now: Instant) {
        self.asks.retain(|asking| online.contains(&asking.key));
        for hold in self.held.values_mut() {
            if let Who::Viewer(key) = &hold.who {
                hold.gone = if online.contains(key) { None } else { hold.gone.or(Some(now + LEFT)) };
            }
        }
    }
}

fn quiet(used: Use) -> bool {
    matches!(used, Use::Off | Use::Resting(_))
}

fn synced(app: &AppHandle, toys: &[Toy]) -> bool {
    let locked = super::sync::locked(app);
    toys.iter().any(|toy| locked.contains(toy))
}

fn in_the_way(held: &HashMap<Toy, Hold>, key: &str, toys: &[Toy]) -> bool {
    toys.iter().any(|toy| held.get(toy).is_some_and(|hold| !matches!(&hold.who, Who::Viewer(holder) if holder == key)))
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    control_id: String,
    hidden: bool,
    who: Who,
    name: String,
    peer_ids: Vec<String>,
    until: Option<Instant>,
    barred: bool
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Asks {
    allowed: bool,
    open: Vec<(String, Vec<String>)>,
    refused: Vec<(Vec<String>, Instant)>
}

#[derive(Debug, Default, PartialEq)]
struct Told {
    server: Option<(Vec<Entry>, bool, Asks)>,
    host: Value,
    asks: Vec<ToyAsk>
}

#[derive(Default)]
pub struct Holds {
    table: Mutex<Table>,
    told: Mutex<Told>,
    changed: Notify
}

fn holds(app: &AppHandle) -> &Holds {
    &app.state::<AppState>().inner().toy_holds
}

fn toys_of(app: &AppHandle, control: &Value) -> Vec<Toy> {
    let mut toys: Vec<Toy> = Vec::new();
    for actuator in crate::controls::actuators(control) {
        let toy = (actuator.server, actuator.device_index);
        if !toys.contains(&toy) && crate::intiface::has_device(app, &toy.0, toy.1) {
            toys.push(toy);
        }
    }
    toys
}

fn use_of(control: &Value, command: &Value, sharing: &Sharing) -> Option<Use> {
    let idle = Duration::from_secs(sharing.idle_secs);
    let moving = Use::Moving(idle);
    let pattern = Use::Pattern(sharing.pattern_secs.map(Duration::from_secs));
    let value = command.get("value");
    match command.get("type").and_then(Value::as_str)? {
        "intiface-toy" => Some(if value.and_then(Value::as_f64).unwrap_or(0.0) > 0.0 { moving } else { Use::Off }),
        "intiface-pattern" => Some(match value.and_then(Value::as_str)? {
            OFF_ID => Use::Off,
            HOST_PATTERN_ID if command.get("samples").is_none() => Use::Off,
            VIEWER_LIVE_ID if command.get("level").and_then(Value::as_f64).unwrap_or(0.0) <= 0.0 => Use::Resting(idle),
            VIEWER_LIVE_ID => moving,
            VIEWER_PATTERN_ID => match control.pointer("/viewerPatterns/stopsAfterMs").and_then(Value::as_f64) {
                Some(ms) => Use::Pattern(Some(Duration::from_millis(ms.max(0.0) as u64))),
                None => pattern
            },
            _ => pattern
        }),
        _ => None
    }
}

pub fn claim(app: &AppHandle, who: &Who, name: &str, control: &Value, command: &Value) -> bool {
    let sharing = crate::server::toy_sharing(app);
    let Some(used) = use_of(control, command, &sharing) else {
        return true;
    };
    let toys = toys_of(app, control);
    if *who != Who::Host && !quiet(used) && synced(app, &toys) {
        return false;
    }
    if !sharing.one_at_a_time {
        return true;
    }
    let control_id = control.get("id").and_then(Value::as_str).unwrap_or_default();
    let now = Instant::now();
    let taken = {
        let mut table = holds(app).table.lock().unwrap();
        table.prune(now, |control| playing(app, control));
        table.take(who, name, control_id, &toys, used, now)
    };
    changed(app);
    taken
}

pub fn claim_as_host(app: &AppHandle, control: &Value, command: &Value) {
    claim(app, &Who::Host, "", control, command);
}

fn playing(app: &AppHandle, control_id: &str) -> bool {
    super::patterns::value(app, control_id) != OFF_ID
}

pub fn present(app: &AppHandle, online: &HashSet<String>) {
    holds(app).table.lock().unwrap().present(online, Instant::now());
    changed(app);
}

pub fn clear(app: &AppHandle) {
    *holds(app).table.lock().unwrap() = Table::default();
    changed(app);
}

pub fn changed(app: &AppHandle) {
    holds(app).changed.notify_one();
}

pub fn free(app: &AppHandle, control_id: &str) {
    let groups = crate::setup::snapshot(app).groups;
    let toys = controls(&groups).find(|(_, id, _)| *id == control_id).map(|(_, _, control)| toys_of(app, control)).unwrap_or_default();
    {
        let mut table = holds(app).table.lock().unwrap();
        toys.iter().for_each(|toy| table.free(toy, Instant::now()));
    }
    changed(app);
}

pub fn tell_server_again(app: &AppHandle) {
    holds(app).told.lock().unwrap().server = None;
    changed(app);
}

pub fn told_host(app: &AppHandle) -> Value {
    holds(app).told.lock().unwrap().host.clone()
}

pub fn ask(app: &AppHandle, viewer: &Viewer, control: &Value) {
    let sharing = crate::server::toy_sharing(app);
    let (Some(control_id), true) = (control.get("id").and_then(Value::as_str), sharing.one_at_a_time && sharing.asks) else {
        return;
    };
    let toys = toys_of(app, control);
    if synced(app, &toys) {
        return;
    }
    let name = control.get("name").and_then(Value::as_str).unwrap_or_default();
    let now = Instant::now();
    {
        let mut table = holds(app).table.lock().unwrap();
        table.prune(now, |control| playing(app, control));
        table.ask(viewer, control_id, name, toys, now);
    }
    changed(app);
}

pub fn answer(app: &AppHandle, id: u64, yes: bool) -> Result<(), String> {
    let now = Instant::now();
    let answered = {
        let mut table = holds(app).table.lock().unwrap();
        table.prune(now, |control| playing(app, control));
        table.answer(id, yes, now)
    };
    changed(app);
    if answered { Ok(()) } else { Err("They're not asking any more".to_owned()) }
}

pub fn answer_first(app: &AppHandle, yes: bool) -> Option<ToyAsk> {
    let ask = asks(app).into_iter().next()?;
    answer(app, ask.id, yes).ok().map(|()| ask)
}

pub fn asks(app: &AppHandle) -> Vec<ToyAsk> {
    holds(app).told.lock().unwrap().asks.clone()
}

fn controls(groups: &[Value]) -> impl Iterator<Item = (bool, &str, &Value)> {
    groups.iter().flat_map(|group| {
        let hidden = group.get("hidden").and_then(Value::as_bool).unwrap_or(false);
        let controls = group.get("controls").and_then(Value::as_array).into_iter().flatten();
        controls.filter_map(move |control| Some((hidden, control.get("id")?.as_str()?, control)))
    })
}

fn entries(table: &Table, synced: &HashSet<Toy>, controls: &[(bool, &str, Vec<Toy>)], peers: &HashMap<String, Vec<String>>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for (hidden, control_id, toys) in controls {
        for toy in toys {
            let held = table.held.get(toy).map(|hold| (&hold.who, hold.name.as_str(), hold.until.filter(|_| hold.pattern.is_some()), false));
            let barred = table.barred.iter().filter(|((barred, _), _)| barred == toy).map(|((_, who), until)| (who, "", Some(*until), true));
            let sync = synced.contains(toy).then_some((&Who::Sync, "Toy sync", None, false));
            for (who, name, until, barred) in held.into_iter().chain(barred).chain(sync) {
                let peer_ids = match who {
                    Who::Viewer(key) => peers.get(key).cloned().unwrap_or_default(),
                    _ => Vec::new()
                };
                let entry = Entry { control_id: (*control_id).to_owned(), hidden: *hidden, who: who.clone(), name: name.to_owned(), peer_ids, until, barred };
                if !entries.contains(&entry) {
                    entries.push(entry);
                }
            }
        }
    }
    entries.sort_by(|a, b| (&a.control_id, a.barred, &a.name, &a.peer_ids).cmp(&(&b.control_id, b.barred, &b.name, &b.peer_ids)));
    entries
}

fn for_server(entries: &[Entry], show_names: bool, asks: &Asks, now: Instant) -> Value {
    let left = |until: Instant| until.saturating_duration_since(now).as_millis() as u64;
    let mut controls: Map<String, Value> = Map::new();
    let synced: HashSet<&str> = entries.iter().filter(|entry| entry.who == Who::Sync).map(|entry| entry.control_id.as_str()).collect();
    let shown = |entry: &&Entry| !entry.hidden && (entry.who == Who::Sync || !synced.contains(entry.control_id.as_str()));
    for entry in entries.iter().filter(shown) {
        let by = match &entry.who {
            Who::Host => Some("The host"),
            Who::Sync => Some(entry.name.as_str()),
            _ => Some(entry.name.as_str()).filter(|_| show_names && !entry.barred)
        };
        let mut hold = json!({ "by": by, "peerIds": entry.peer_ids });
        if let Some(until) = entry.until {
            hold["leftMs"] = json!(left(until));
        }
        if entry.who == Who::Sync {
            hold["sync"] = json!(true);
        }
        if entry.barred {
            hold["barred"] = json!(true);
        }
        if let Some(list) = controls.entry(entry.control_id.clone()).or_insert_with(|| json!([])).as_array_mut() {
            list.push(hold);
        }
    }
    json!({
        "controls": controls,
        "canAsk": asks.allowed,
        "asking": asks.open.iter().map(|(control_id, peer_ids)| json!({ "controlId": control_id, "peerIds": peer_ids })).collect::<Vec<_>>(),
        "refused": asks.refused.iter().map(|(peer_ids, until)| json!({ "peerIds": peer_ids, "leftMs": left(*until) })).collect::<Vec<_>>()
    })
}

fn for_host(entries: &[Entry]) -> Value {
    let mut names: HashMap<&str, Vec<&str>> = HashMap::new();
    for entry in entries.iter().filter(|entry| !entry.barred && !matches!(entry.who, Who::Host | Who::Sync)) {
        names.entry(&entry.control_id).or_default().push(&entry.name);
    }
    names.into_iter().map(|(id, names)| (id.to_owned(), json!({ "by": names.join(", "), "canFree": true }))).collect::<Map<_, _>>().into()
}

fn tell(app: &AppHandle, table: &Table) {
    let synced = super::sync::locked(app);
    let groups = if synced.is_empty() && table.held.is_empty() && table.barred.is_empty() { Vec::new() } else { crate::setup::snapshot(app).groups };
    let on_toys: Vec<_> = controls(&groups).map(|(hidden, id, control)| (hidden, id, toys_of(app, control))).filter(|(_, _, toys)| !toys.is_empty()).collect();
    let peers: HashMap<_, _> = crate::server::online(app).into_iter().map(|viewer| (viewer.key, viewer.peer_ids)).collect();
    let peers_of = |key: &String| peers.get(key).cloned().unwrap_or_default();
    let mut refused: Vec<_> = table.refused.iter().map(|(key, until)| (peers_of(key), *until)).collect();
    refused.sort();
    let asks = Asks { allowed: crate::server::toy_sharing(app).asks, open: table.asks.iter().map(|asking| (asking.control_id.clone(), peers_of(&asking.key))).collect(), refused };
    let asking: Vec<ToyAsk> = table.asks.iter().map(|asking| asking.ask.clone()).collect();
    let entries = entries(table, &synced, &on_toys, &peers);
    let show_names = crate::server::show_viewers(app);
    let host = for_host(&entries);
    let online = crate::server::authed(app);

    let (tell_server, tell_host, new_asks) = {
        let mut told = holds(app).told.lock().unwrap();
        let server = online.then(|| (entries.clone(), show_names, asks.clone()));
        let tell = (server.is_some() && told.server != server, told.host != host, (told.asks != asking).then(|| asking.iter().filter(|ask| !told.asks.contains(ask)).cloned().collect()));
        *told = Told { server, host: host.clone(), asks: asking.clone() };
        tell
    };
    if tell_server {
        crate::server::send_message(app, "toy-holds", for_server(&entries, show_names, &asks, Instant::now()));
    }
    if tell_host {
        let _ = app.emit("toy-holds", host);
    }
    if let Some(new) = new_asks {
        let _ = app.emit("toy-asks", asking);
        crate::overlay::toy_asks_changed(app, new);
    }
}

pub async fn watch(app: AppHandle) {
    loop {
        let (next, table) = {
            let mut table = holds(&app).table.lock().unwrap();
            let now = Instant::now();
            table.prune(now, |control| playing(&app, control));
            (table.next(now), table.clone())
        };
        tell(&app, &table);
        let wait = async {
            match next {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await
            }
        };
        tokio::select! {
            _ = wait => {}
            _ = holds(&app).changed.notified() => {}
        }
        tokio::time::sleep(PAUSE).await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const IDLE: Use = Use::Moving(Duration::from_secs(30));

    fn viewer(key: &str) -> Who {
        Who::Viewer(key.into())
    }

    fn lush() -> Vec<Toy> {
        vec![("pc".into(), 0)]
    }

    fn both() -> Vec<Toy> {
        vec![("pc".into(), 0), ("pc".into(), 1)]
    }

    struct Clock(Instant);

    impl Clock {
        fn at(&self, secs: u64) -> Instant {
            self.0 + Duration::from_secs(secs)
        }
    }

    fn start() -> (Table, Clock) {
        (Table::default(), Clock(Instant::now()))
    }

    fn take(table: &mut Table, who: &Who, toys: &[Toy], used: Use, now: Instant) -> bool {
        table.prune(now, |_| true);
        table.take(who, "", "c", toys, used, now)
    }

    #[test]
    fn one_person_at_a_time_until_they_stop_moving_it() {
        let (mut table, clock) = start();
        let (kim, alex) = (viewer("kim"), viewer("alex"));
        assert!(take(&mut table, &kim, &lush(), IDLE, clock.at(0)));
        assert!(!take(&mut table, &alex, &lush(), IDLE, clock.at(20)));
        assert!(!take(&mut table, &alex, &lush(), Use::Off, clock.at(20)), "nor switch it off");
        assert!(take(&mut table, &kim, &lush(), IDLE, clock.at(25)), "moving it again starts the wait over");
        assert!(!take(&mut table, &alex, &lush(), IDLE, clock.at(54)));
        assert!(take(&mut table, &alex, &lush(), IDLE, clock.at(55)));
        assert!(!take(&mut table, &kim, &lush(), IDLE, clock.at(56)));
    }

    #[test]
    fn a_toy_is_taken_on_every_control_it_is_on() {
        let (mut table, clock) = start();
        assert!(take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(0)));
        assert!(!take(&mut table, &viewer("alex"), &both(), IDLE, clock.at(1)));
        assert!(take(&mut table, &viewer("alex"), &[("pc".into(), 1)], IDLE, clock.at(1)), "a refused control takes nothing");
    }

    #[test]
    fn switching_off_frees_it_right_away() {
        let (mut table, clock) = start();
        assert!(take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(0)));
        assert!(take(&mut table, &viewer("kim"), &lush(), Use::Off, clock.at(1)));
        assert!(take(&mut table, &viewer("alex"), &lush(), IDLE, clock.at(1)));
    }

    #[test]
    fn a_pattern_holds_for_its_time_or_until_it_stops() {
        let (mut table, clock) = start();
        assert!(take(&mut table, &viewer("kim"), &lush(), Use::Pattern(Some(Duration::from_secs(120))), clock.at(0)));
        assert!(!take(&mut table, &viewer("alex"), &lush(), IDLE, clock.at(119)));
        assert!(take(&mut table, &viewer("alex"), &lush(), Use::Pattern(None), clock.at(120)));
        assert!(!take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(9000)));
        table.prune(clock.at(9001), |_| false);
        assert!(table.held.is_empty());
    }

    #[test]
    fn a_pattern_just_picked_has_time_to_start() {
        let (mut table, clock) = start();
        assert!(take(&mut table, &viewer("kim"), &lush(), Use::Pattern(None), clock.at(0)));
        table.prune(clock.at(0), |_| false);
        assert_eq!(table.held.len(), 1);
        assert_eq!(table.next(clock.at(0)), Some(clock.at(1)));
        assert_eq!(table.next(clock.at(1)), None, "then it waits for the pattern to say it stopped");
    }

    #[test]
    fn the_host_takes_over_and_blocks_like_anyone() {
        let (mut table, clock) = start();
        assert!(take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(0)));
        assert!(take(&mut table, &Who::Host, &lush(), IDLE, clock.at(1)));
        assert!(!take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(2)));
        assert!(take(&mut table, &Who::Host, &lush(), Use::Off, clock.at(3)));
        assert!(!take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(4)), "not straight back to who had it");
        assert!(take(&mut table, &viewer("alex"), &lush(), IDLE, clock.at(4)));
    }

    #[test]
    fn letting_go_of_a_freed_toy_still_quiets_it() {
        let (mut table, clock) = start();
        let resting = Use::Resting(Duration::from_secs(30));
        assert!(take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(0)));
        table.free(&lush()[0], clock.at(1));
        assert!(!take(&mut table, &viewer("kim"), &lush(), IDLE, clock.at(2)));
        assert!(take(&mut table, &viewer("kim"), &lush(), resting, clock.at(2)));
        assert!(table.held.is_empty());
        assert!(take(&mut table, &viewer("alex"), &lush(), IDLE, clock.at(3)));
        assert!(!take(&mut table, &viewer("kim"), &lush(), resting, clock.at(4)), "it's Alex's now");
    }

    fn someone(id: &str) -> Viewer {
        crate::server::viewer::describe(&json!({ "peerId": id, "ip": "10.0.0.1", "user": { "userDefinedDisplayName": id } })).unwrap()
    }

    #[test]
    fn a_yes_hands_it_over_and_a_no_means_wait() {
        let (mut table, clock) = start();
        let (kim, alex) = (someone("kim"), someone("alex"));
        let who = |viewer: &Viewer| Who::Viewer(viewer.key.clone());
        assert!(!table.ask(&alex, "c", "Lush", lush(), clock.at(0)), "nobody has it");
        assert!(take(&mut table, &who(&kim), &lush(), Use::Pattern(None), clock.at(0)));
        assert!(!table.ask(&kim, "c", "Lush", lush(), clock.at(0)), "it's theirs already");
        assert!(table.ask(&alex, "c", "Lush", lush(), clock.at(1)));
        assert!(!table.ask(&alex, "d", "Both", both(), clock.at(1)), "one at a time");
        let id = table.asks[0].ask.id;
        assert!(table.answer(id, false, clock.at(2)));
        table.prune(clock.at(61), |_| true);
        assert!(!table.ask(&alex, "c", "Lush", lush(), clock.at(61)));
        table.prune(clock.at(62), |_| true);
        assert!(table.ask(&alex, "c", "Lush", lush(), clock.at(62)));
        assert!(!table.answer(id, true, clock.at(63)), "that one was answered");
        assert!(table.answer(id + 1, true, clock.at(63)));
        assert!(!take(&mut table, &who(&kim), &lush(), IDLE, clock.at(64)));
        assert!(take(&mut table, &who(&alex), &lush(), IDLE, clock.at(77)));
        assert!(!take(&mut table, &who(&kim), &lush(), IDLE, clock.at(106)));
    }

    #[test]
    fn an_accepted_turn_nobody_starts_is_free_again() {
        let (mut table, clock) = start();
        let alex = someone("alex");
        assert!(take(&mut table, &viewer("kim"), &lush(), Use::Pattern(None), clock.at(0)));
        assert!(table.ask(&alex, "c", "Lush", lush(), clock.at(1)));
        assert!(table.answer(1, true, clock.at(1)));
        assert!(!take(&mut table, &viewer("sam"), &lush(), IDLE, clock.at(15)));
        assert!(take(&mut table, &viewer("sam"), &lush(), IDLE, clock.at(16)));
    }

    #[test]
    fn a_request_goes_away_by_itself() {
        let (mut table, clock) = start();
        let alex = someone("alex");
        let ask = |table: &mut Table, at| {
            assert!(take(table, &viewer("kim"), &lush(), Use::Pattern(None), clock.at(at)));
            assert!(table.ask(&alex, "c", "Lush", lush(), clock.at(at)));
        };
        ask(&mut table, 0);
        table.prune(clock.at(60), |_| true);
        assert!(table.asks.is_empty(), "no answer");
        ask(&mut table, 100);
        table.prune(clock.at(105), |_| false);
        assert!(table.asks.is_empty(), "it's free");
        ask(&mut table, 200);
        table.present(&HashSet::from(["kim".to_owned()]), clock.at(201));
        assert!(table.asks.is_empty(), "they left");
    }

    #[test]
    fn leaving_frees_it_after_a_moment_and_a_reload_keeps_it() {
        let (mut table, clock) = start();
        let here = HashSet::from(["kim".to_owned()]);
        assert!(take(&mut table, &viewer("kim"), &lush(), Use::Pattern(None), clock.at(0)));
        table.present(&HashSet::new(), clock.at(5));
        table.present(&HashSet::new(), clock.at(12));
        table.present(&here, clock.at(14));
        assert!(!take(&mut table, &viewer("alex"), &lush(), IDLE, clock.at(60)));
        table.present(&HashSet::new(), clock.at(60));
        assert!(take(&mut table, &viewer("alex"), &lush(), IDLE, clock.at(70)));
    }

    #[test]
    fn everyone_hears_who_has_what_without_names_they_should_not_see() {
        let (mut table, clock) = start();
        table.take(&viewer("kim"), "Kim", "c", &lush(), Use::Pattern(Some(Duration::from_secs(120))), clock.at(0));
        table.barred.insert((lush()[0].clone(), viewer("alex")), clock.at(15));
        let controls = [(false, "slider", lush()), (false, "both", both()), (false, "other", vec![("pc".into(), 1)]), (true, "secret", lush())];
        let peers = HashMap::from([("kim".to_owned(), vec!["k1".to_owned(), "k2".to_owned()]), ("alex".to_owned(), vec!["a".to_owned()])]);
        let entries = entries(&table, &HashSet::new(), &controls, &peers);
        let held = |by: Value| json!([{ "by": by, "peerIds": ["k1", "k2"], "leftMs": 120_000 }, { "by": null, "peerIds": ["a"], "leftMs": 15_000, "barred": true }]);
        let asks = Asks { allowed: true, open: vec![("both".to_owned(), vec!["b".to_owned()])], refused: vec![(vec!["a".to_owned()], clock.at(60))] };
        let told = for_server(&entries, true, &asks, clock.at(0));
        assert_eq!(told["controls"], json!({ "slider": held(json!("Kim")), "both": held(json!("Kim")) }));
        assert_eq!(told["asking"], json!([{ "controlId": "both", "peerIds": ["b"] }]));
        assert_eq!(told["refused"], json!([{ "peerIds": ["a"], "leftMs": 60_000 }]));
        assert_eq!(for_server(&entries, false, &asks, clock.at(0))["controls"], json!({ "slider": held(Value::Null), "both": held(Value::Null) }));
        assert_eq!(for_host(&entries)["secret"], json!({ "by": "Kim", "canFree": true }));
    }

    #[test]
    fn a_synced_toy_reads_toy_sync_and_the_host_still_sees_who_waits_underneath() {
        let (mut table, clock) = start();
        table.take(&viewer("kim"), "Kim", "c", &lush(), Use::Pattern(None), clock.at(0));
        let peers = HashMap::from([("kim".to_owned(), vec!["k1".to_owned()])]);
        let entries = entries(&table, &lush().into_iter().collect(), &[(false, "slider", lush()), (false, "other", vec![("pc".into(), 1)])], &peers);
        let told = for_server(&entries, false, &Asks::default(), clock.at(0));
        assert_eq!(told["controls"], json!({ "slider": [{ "by": "Toy sync", "peerIds": [], "sync": true }] }));
        assert_eq!(for_host(&entries), json!({ "slider": { "by": "Kim", "canFree": true } }));
    }

    #[test]
    fn what_each_command_counts_as() {
        let sharing = Sharing::default();
        let recorded = json!({ "viewerPatterns": { "stopsAfterMs": 300_000 } });
        let used = |control: &Value, command: Value| use_of(control, &command, &sharing);
        let pattern = |value: &str| json!({ "type": "intiface-pattern", "value": value });
        assert_eq!(used(&json!({}), json!({ "type": "intiface-toy", "value": 0.4 })), Some(IDLE));
        assert_eq!(used(&json!({}), json!({ "type": "intiface-toy", "value": 0.0 })), Some(Use::Off));
        assert_eq!(used(&recorded, pattern("viewer")), Some(Use::Pattern(Some(Duration::from_secs(300)))));
        assert_eq!(used(&json!({ "viewerPatterns": { "stopsAfterMs": null } }), pattern("viewer")), Some(Use::Pattern(Some(Duration::from_secs(120)))));
        assert_eq!(used(&recorded, pattern("wave")), Some(Use::Pattern(Some(Duration::from_secs(120)))));
        assert_eq!(used(&recorded, json!({ "type": "intiface-pattern", "value": "viewer-live", "level": 0.0 })), Some(Use::Resting(Duration::from_secs(30))), "a recording can touch 0");
        assert_eq!(used(&recorded, pattern("off")), Some(Use::Off));
        assert_eq!(used(&recorded, pattern("host")), Some(Use::Off));
        assert_eq!(used(&json!({}), json!({ "type": "boolean", "value": true })), None);
    }
}
