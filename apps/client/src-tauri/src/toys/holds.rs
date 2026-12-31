use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::server::limits::{HOST_PATTERN_ID, OFF_ID, VIEWER_LIVE_ID, VIEWER_PATTERN_ID};
use crate::state::AppState;

const LEFT: Duration = Duration::from_secs(10);
const BARRED: Duration = Duration::from_secs(15);
const STARTING: Duration = Duration::from_secs(1);

type Toy = (String, u32);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sharing {
    pub one_at_a_time: bool,
    pub idle_secs: u64,
    pub pattern_secs: Option<u64>
}

impl Default for Sharing {
    fn default() -> Self {
        Self { one_at_a_time: true, idle_secs: 30, pattern_secs: Some(120) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Who {
    Host,
    Viewer(String),
    Assistant(String)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Use {
    Off,
    Moving(Duration),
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

#[derive(Debug, Default)]
struct Table {
    held: HashMap<Toy, Hold>,
    barred: HashMap<(Toy, Who), Instant>
}

impl Table {
    fn prune(&mut self, now: Instant, playing: impl Fn(&str) -> bool) {
        self.held.retain(|_, hold| {
            let stopped = hold.pattern.as_deref().is_some_and(|control| now >= hold.since + STARTING && !playing(control));
            !stopped && hold.ends().is_none_or(|at| at > now)
        });
        self.barred.retain(|_, until| *until > now);
    }

    fn next(&self, now: Instant) -> Option<Instant> {
        let started = |hold: &Hold| hold.pattern.as_ref().map(|_| hold.since + STARTING).filter(|at| *at > now);
        self.held.values().flat_map(|hold| hold.ends().into_iter().chain(started(hold))).chain(self.barred.values().copied()).min()
    }

    fn take(&mut self, who: &Who, name: &str, control_id: &str, toys: &[Toy], used: Use, now: Instant) -> bool {
        let others = |toy: &Toy| self.held.get(toy).is_some_and(|hold| hold.who != *who) || self.barred.contains_key(&(toy.clone(), who.clone()));
        if *who != Who::Host && toys.iter().any(others) {
            return false;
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
                Use::Moving(idle) => (Some(now + idle), None),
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
        for hold in self.held.values_mut() {
            if let Who::Viewer(key) = &hold.who {
                hold.gone = if online.contains(key) { None } else { hold.gone.or(Some(now + LEFT)) };
            }
        }
    }
}

#[derive(Default)]
pub struct Holds {
    table: Mutex<Table>,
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
    let moving = Use::Moving(Duration::from_secs(sharing.idle_secs));
    let pattern = Use::Pattern(sharing.pattern_secs.map(Duration::from_secs));
    let value = command.get("value");
    match command.get("type").and_then(Value::as_str)? {
        "intiface-toy" => Some(if value.and_then(Value::as_f64).unwrap_or(0.0) > 0.0 { moving } else { Use::Off }),
        "intiface-pattern" => Some(match value.and_then(Value::as_str)? {
            OFF_ID => Use::Off,
            HOST_PATTERN_ID if command.get("samples").is_none() => Use::Off,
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
    if !sharing.one_at_a_time {
        return true;
    }
    let Some(used) = use_of(control, command, &sharing) else {
        return true;
    };
    let toys = toys_of(app, control);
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

pub async fn watch(app: AppHandle) {
    loop {
        let next = {
            let mut table = holds(&app).table.lock().unwrap();
            let now = Instant::now();
            table.prune(now, |control| playing(&app, control));
            table.next(now)
        };
        let wait = async {
            match next {
                Some(at) => tokio::time::sleep_until(at.max(Instant::now() + Duration::from_millis(50))).await,
                None => std::future::pending().await
            }
        };
        tokio::select! {
            _ = wait => {}
            _ = holds(&app).changed.notified() => {}
        }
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
        assert_eq!(used(&recorded, json!({ "type": "intiface-pattern", "value": "viewer-live", "level": 0.0 })), Some(IDLE), "a recording can touch 0");
        assert_eq!(used(&recorded, pattern("off")), Some(Use::Off));
        assert_eq!(used(&recorded, pattern("host")), Some(Use::Off));
        assert_eq!(used(&json!({}), json!({ "type": "boolean", "value": true })), None);
    }
}
