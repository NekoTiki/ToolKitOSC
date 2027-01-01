//! Decides what each actuator gets and sends it to Intiface: one ScalarCmd per device, only for
//! devices it has, and only when a level actually changed since it was last sent.
//!
//! Controls, patterns and automations ask for a level, and among them the last one wins. Avatar
//! haptics come first: while touch drives an actuator (above the threshold, and for a grace period
//! after), what everyone else asks for is kept but held back. When touch lets go, the actuator gets
//! whatever they ask for now, so a pattern picks up where its clock has got to.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::intiface::{self, protocol};
use crate::state::AppState;

/// An actuator a control drives, as the webview stores it (see `IntifaceActuatorRef`). Its type
/// has to match what the device reports for that index, or Intiface rejects the whole command.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActuatorRef {
    /// The Intiface server the toy is on. Saved before there were several: this PC.
    #[serde(default = "intiface::this_pc")]
    pub server: String,
    pub device_index: u32,
    pub actuator_index: u32,
    pub actuator_type: String
}

impl ActuatorRef {
    fn key(&self) -> Key {
        (self.server.clone(), self.device_index, self.actuator_index)
    }
}

/// Server, toy, motor.
type Key = (String, u32, u32);

/// One actuator touch is driving or may drive, as `haptics` reports it each tick.
#[derive(Debug, Clone)]
pub struct Touch {
    pub actuator: ActuatorRef,
    pub level: f64
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Priority {
    pub threshold: f64,
    pub grace: Duration
}

#[derive(Debug, Default)]
struct TouchSlot {
    level: f64,
    /// Touch keeps the actuator until then, even below the threshold.
    until: Option<Instant>,
    owns: bool
}

#[derive(Debug, Clone, Copy)]
struct Asked {
    level: f64,
    viewer: bool
}

/// Each actuator's state, without the sending, so it can be tested.
#[derive(Debug, Default)]
pub(super) struct Arbiter {
    /// What controls, patterns and automations last asked for.
    requested: HashMap<Key, Asked>,
    /// The actuators haptics has sources for.
    touch: HashMap<Key, TouchSlot>,
    local: HashMap<Key, f64>,
    synced: HashMap<Key, f64>,
    held: HashSet<Key>,
    sent: HashMap<Key, f64>,
    output: HashMap<Key, f64>,
    types: HashMap<Key, String>
}

/// A level to send now.
type Send = (Key, f64);

impl Arbiter {
    fn out(&mut self, key: Key, level: f64) -> Option<Send> {
        self.local.insert(key.clone(), level);
        self.settle(key)
    }

    fn settle(&mut self, key: Key) -> Option<Send> {
        let of = |levels: &HashMap<Key, f64>| levels.get(&key).copied().unwrap_or(0.0);
        let level = of(&self.local).max(of(&self.synced));
        if self.sent.get(&key) == Some(&level) {
            return None;
        }
        self.sent.insert(key.clone(), level);
        self.output.insert(key.clone(), level);
        Some((key, level))
    }

    fn asked(&self, key: &Key) -> f64 {
        self.requested.get(key).filter(|asked| !(asked.viewer && self.held.contains(key))).map_or(0.0, |asked| asked.level)
    }

    fn owned(&self, key: &Key) -> bool {
        self.touch.get(key).is_some_and(|slot| slot.owns)
    }

    /// A control, pattern or automation asks for `level`. Held back while touch owns it.
    pub(super) fn request(&mut self, actuator: &ActuatorRef, level: f64, viewer: bool) -> Option<Send> {
        let key = actuator.key();
        self.types.insert(key.clone(), actuator.actuator_type.clone());
        self.requested.insert(key.clone(), Asked { level, viewer });
        if self.owned(&key) {
            return None;
        }
        let level = self.asked(&key);
        self.out(key, level)
    }

    /// Haptics' levels this tick, for every actuator it has sources for. One left out isn't
    /// touch's any more.
    pub(super) fn touch(&mut self, touches: &[Touch], priority: Priority, now: Instant) -> Vec<Send> {
        let mut sends = Vec::new();

        let gone: Vec<Key> = self.touch.keys().filter(|key| !touches.iter().any(|t| t.actuator.key() == **key)).cloned().collect();
        for key in gone {
            if self.touch.remove(&key).is_some_and(|slot| slot.owns) {
                let level = self.asked(&key);
                sends.extend(self.out(key, level));
            }
        }

        for touch in touches {
            let key = touch.actuator.key();
            let level = touch.level.clamp(0.0, 1.0);
            self.types.insert(key.clone(), touch.actuator.actuator_type.clone());
            let slot = self.touch.entry(key.clone()).or_default();
            let was_owned = slot.owns;
            if level > priority.threshold {
                slot.until = Some(now + priority.grace);
            }
            slot.level = level;
            slot.owns = level > priority.threshold || slot.until.is_some_and(|until| now < until);
            if !slot.owns {
                slot.until = None;
            }
            let owns = slot.owns;
            if owns {
                sends.extend(self.out(key, level));
            } else if was_owned {
                let level = self.asked(&key);
                sends.extend(self.out(key, level));
            }
        }
        sends
    }

    pub(super) fn sync(&mut self, levels: &[Touch], held: HashSet<Key>) -> Vec<Send> {
        let mut keys: HashSet<Key> = std::mem::take(&mut self.synced).into_keys().collect();
        keys.extend(self.held.symmetric_difference(&held).filter(|key| self.requested.contains_key(*key)).cloned());
        self.held = held;
        for synced in levels {
            let key = synced.actuator.key();
            self.types.insert(key.clone(), synced.actuator.actuator_type.clone());
            self.synced.insert(key.clone(), synced.level.clamp(0.0, 1.0));
            keys.insert(key);
        }
        keys.into_iter()
            .filter_map(|key| {
                if self.requested.contains_key(&key) && !self.owned(&key) {
                    self.local.insert(key.clone(), self.asked(&key));
                }
                self.settle(key)
            })
            .collect()
    }

    pub(super) fn own(&self, actuator: &ActuatorRef) -> f64 {
        self.local.get(&actuator.key()).copied().unwrap_or(0.0)
    }

    pub(super) fn viewer_asks(&self, actuator: &ActuatorRef) -> bool {
        self.requested.get(&actuator.key()).is_some_and(|asked| asked.viewer && asked.level > 0.0)
    }

    fn viewer_plays(&self, actuator: &ActuatorRef) -> bool {
        self.viewer_asks(actuator) && !self.owned(&actuator.key())
    }

    /// Stop everything: nothing is asked for any more, and touch lets go.
    pub(super) fn stop_all(&mut self) {
        self.requested.clear();
        self.touch.clear();
        self.local.clear();
        self.synced.clear();
        self.held.clear();
        self.sent.clear();
        self.output.clear();
    }

    fn forget_sent(&mut self) {
        self.sent.clear();
    }

    fn forget_gone(&mut self, online: impl Fn(&str, u32) -> bool) {
        self.output.retain(|(server, device, _), _| online(server, *device));
        self.local.retain(|(server, device, _), _| online(server, *device));
    }

    /// The actuators touch drives right now.
    pub(super) fn touched(&self) -> Vec<Key> {
        let mut keys: Vec<Key> = self.touch.iter().filter(|(_, slot)| slot.owns).map(|(key, _)| key.clone()).collect();
        keys.sort_unstable();
        keys
    }

    pub(super) fn power(&self, server: &str, device: u32) -> f64 {
        self.output.iter().filter(|((s, d, _), _)| s == server && *d == device).map(|(_, level)| *level).fold(0.0, f64::max)
    }

    pub(super) fn levels(&self) -> Vec<Level> {
        let mut levels: Vec<Level> = self
            .output
            .iter()
            .filter(|(_, level)| **level > 0.0)
            .map(|((server, device, actuator), level)| Level { server: server.clone(), device_index: *device, actuator_index: *actuator, level: (level * 100.0).round() / 100.0 })
            .collect();
        levels.sort_by(|a, b| (&a.server, a.device_index, a.actuator_index).cmp(&(&b.server, b.device_index, b.actuator_index)));
        levels
    }

    pub(super) fn only_toy(&self, actuators: &[ActuatorRef], online: impl Fn(&str, u32) -> bool) -> Option<f64> {
        let mut here = actuators.iter().filter(|actuator| online(&actuator.server, actuator.device_index)).peekable();
        let first = *here.peek()?;
        here.try_fold(0.0, |level: f64, actuator| {
            let same = actuator.server == first.server && actuator.device_index == first.device_index;
            same.then(|| level.max(self.output.get(&actuator.key()).copied().unwrap_or(0.0)))
        })
    }

    fn actuator_type(&self, key: &Key) -> String {
        self.types.get(key).cloned().unwrap_or_default()
    }
}

#[derive(Default)]
pub struct Toys {
    arbiter: Mutex<Arbiter>,
    changed: Notify
}

fn toys(app: &AppHandle) -> &Toys {
    &app.state::<AppState>().inner().toys
}

pub(super) fn forget_sent(app: &AppHandle) {
    let mut arbiter = toys(app).arbiter.lock().unwrap();
    arbiter.forget_sent();
    arbiter.forget_gone(|server, device| intiface::has_device(app, server, device));
    toys(app).changed.notify_one();
}

const LEVELS_EVERY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub server: String,
    pub device_index: u32,
    pub actuator_index: u32,
    pub level: f64
}

pub fn levels(app: &AppHandle) -> Vec<Level> {
    toys(app).arbiter.lock().unwrap().levels()
}

pub fn only_toy(app: &AppHandle, actuators: &[ActuatorRef]) -> Option<f64> {
    toys(app).arbiter.lock().unwrap().only_toy(actuators, |server, device| intiface::has_device(app, server, device))
}

pub async fn watch_levels(app: AppHandle) {
    let mut sent = Vec::new();
    loop {
        toys(&app).changed.notified().await;
        let now = levels(&app);
        if now != sent {
            let _ = app.emit("toy-levels", &now);
            sent = now;
        }
        tokio::time::sleep(LEVELS_EVERY).await;
    }
}

/// One toy's motors to set: motor, level, actuator type.
type Scalars = Vec<(u32, f64, String)>;

/// Sends these levels: one batch per server, one ScalarCmd per toy.
fn send(app: &AppHandle, arbiter: &Arbiter, sends: Vec<Send>) {
    if !sends.is_empty() {
        toys(app).changed.notify_one();
    }
    let mut by_device: BTreeMap<(String, u32), Scalars> = BTreeMap::new();
    for (key, level) in sends {
        let actuator_type = arbiter.actuator_type(&key);
        let (server, device, actuator) = key;
        by_device.entry((server, device)).or_default().push((actuator, level, actuator_type));
    }
    let mut by_server: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    for ((server, device), scalars) in &by_device {
        by_server.entry(server.clone()).or_default().push(protocol::scalar_cmd(*device, scalars));
    }
    for (server, messages) in by_server {
        intiface::send(app, &server, messages);
    }
}

/// Asks for these actuators at `level` (0–1). Nothing happens unless Intiface is connected. A toy
/// that isn't there is skipped: Intiface would refuse the whole command for it.
pub fn set(app: &AppHandle, actuators: &[ActuatorRef], level: f64, viewer: bool) {
    if !intiface::connected(app) {
        return;
    }
    let level = level.clamp(0.0, 1.0);
    let mut arbiter = toys(app).arbiter.lock().unwrap();
    let sends = actuators
        .iter()
        .filter(|actuator| intiface::has_device(app, &actuator.server, actuator.device_index))
        .filter_map(|actuator| arbiter.request(actuator, level, viewer))
        .collect();
    send(app, &arbiter, sends);
}

/// Haptics' levels this tick (see `Arbiter::touch`).
pub fn set_touch(app: &AppHandle, touches: Vec<Touch>, priority: Priority) {
    if !intiface::connected(app) {
        return;
    }
    let touches: Vec<Touch> = touches.into_iter().filter(|touch| intiface::has_device(app, &touch.actuator.server, touch.actuator.device_index)).collect();
    let mut arbiter = toys(app).arbiter.lock().unwrap();
    let sends = arbiter.touch(&touches, priority, Instant::now());
    send(app, &arbiter, sends);
}

pub(super) fn set_synced(app: &AppHandle, levels: Vec<Touch>, held: &[ActuatorRef]) {
    let levels: Vec<Touch> = levels.into_iter().filter(|synced| intiface::has_device(app, &synced.actuator.server, synced.actuator.device_index)).collect();
    let mut arbiter = toys(app).arbiter.lock().unwrap();
    let sends = arbiter.sync(&levels, held.iter().map(ActuatorRef::key).collect());
    send(app, &arbiter, sends);
}

pub(super) fn own_levels(app: &AppHandle, actuators: &[ActuatorRef]) -> (Vec<f64>, bool) {
    let arbiter = toys(app).arbiter.lock().unwrap();
    let viewer = actuators.iter().filter(|actuator| arbiter.own(actuator) > 0.0).all(|actuator| arbiter.viewer_plays(actuator));
    (actuators.iter().map(|actuator| (arbiter.own(actuator) * 100.0).round() / 100.0).collect(), viewer)
}

pub fn viewer_asks(app: &AppHandle, actuators: &[ActuatorRef]) -> bool {
    let arbiter = toys(app).arbiter.lock().unwrap();
    actuators.iter().any(|actuator| arbiter.viewer_asks(actuator))
}

/// An actuator touch drives right now, for the tiles.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Touched {
    pub server: String,
    pub device_index: u32,
    pub actuator_index: u32
}

pub fn touched(app: &AppHandle) -> Vec<Touched> {
    toys(app)
        .arbiter
        .lock()
        .unwrap()
        .touched()
        .into_iter()
        .map(|(server, device_index, actuator_index)| Touched { server, device_index, actuator_index })
        .collect()
}

pub fn power(app: &AppHandle, server: &str, device: u32) -> f64 {
    toys(app).arbiter.lock().unwrap().power(server, device)
}

/// Stops every connected toy, not only the ones a control drives.
pub fn stop_all(app: &AppHandle) {
    super::sync::halt(app);
    toys(app).arbiter.lock().unwrap().stop_all();
    toys(app).changed.notify_one();
    super::holds::clear(app);
    intiface::send_all(app, vec![protocol::message("StopAllDevices", serde_json::json!({}))]);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIORITY: Priority = Priority { threshold: 0.02, grace: Duration::from_millis(1500) };

    fn lush() -> ActuatorRef {
        ActuatorRef { server: intiface::THIS_PC.into(), device_index: 0, actuator_index: 0, actuator_type: "Vibrate".into() }
    }

    fn edge() -> ActuatorRef {
        ActuatorRef { server: intiface::THIS_PC.into(), device_index: 1, actuator_index: 0, actuator_type: "Vibrate".into() }
    }

    fn touch(level: f64) -> Vec<Touch> {
        vec![Touch { actuator: lush(), level }]
    }

    #[test]
    fn last_writer_wins_without_touch() {
        let mut arbiter = Arbiter::default();
        assert_eq!(arbiter.request(&lush(), 0.4, false), Some(((intiface::THIS_PC.into(), 0, 0), 0.4)));
        assert_eq!(arbiter.request(&lush(), 0.4, false), None, "unchanged");
        assert_eq!(arbiter.request(&lush(), 0.6, false), Some(((intiface::THIS_PC.into(), 0, 0), 0.6)));
    }

    #[test]
    fn touch_owns_then_hands_back_after_the_grace() {
        let mut arbiter = Arbiter::default();
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);

        // A pattern runs; touch is set up but nobody touches.
        arbiter.request(&lush(), 0.5, false);
        assert_eq!(arbiter.touch(&touch(0.0), PRIORITY, at(0)), vec![]);
        assert_eq!(arbiter.request(&lush(), 0.6, false), Some(((intiface::THIS_PC.into(), 0, 0), 0.6)));

        // Touch starts: the toy follows it, the pattern is held back.
        assert_eq!(arbiter.touch(&touch(0.3), PRIORITY, at(2000)), vec![((intiface::THIS_PC.into(), 0, 0), 0.3)]);
        assert_eq!(arbiter.touched(), vec![(intiface::THIS_PC.to_owned(), 0, 0)]);
        assert_eq!(arbiter.request(&lush(), 0.7, false), None);

        // Touch stops: it keeps the toy at 0 for the grace.
        assert_eq!(arbiter.touch(&touch(0.3), PRIORITY, at(4950)), vec![]);
        assert_eq!(arbiter.touch(&touch(0.0), PRIORITY, at(5000)), vec![((intiface::THIS_PC.into(), 0, 0), 0.0)]);
        assert_eq!(arbiter.request(&lush(), 0.8, false), None);
        assert_eq!(arbiter.touch(&touch(0.0), PRIORITY, at(6400)), vec![]);

        // Grace over: the toy rejoins the pattern where it is now.
        assert_eq!(arbiter.touch(&touch(0.0), PRIORITY, at(6550)), vec![((intiface::THIS_PC.into(), 0, 0), 0.8)]);
        assert!(arbiter.touched().is_empty());
        assert_eq!(arbiter.request(&lush(), 0.9, false), Some(((intiface::THIS_PC.into(), 0, 0), 0.9)));
    }

    #[test]
    fn a_new_touch_during_the_grace_extends_it() {
        let mut arbiter = Arbiter::default();
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        arbiter.touch(&touch(0.4), PRIORITY, at(0));
        arbiter.touch(&touch(0.0), PRIORITY, at(100));
        arbiter.touch(&touch(0.2), PRIORITY, at(1000));
        arbiter.touch(&touch(0.0), PRIORITY, at(1100));
        assert_eq!(arbiter.touch(&touch(0.0), PRIORITY, at(2000)), vec![], "grace runs from 1000 ms");
        assert_eq!(arbiter.touched(), vec![(intiface::THIS_PC.to_owned(), 0, 0)]);
        assert_eq!(arbiter.touch(&touch(0.0), PRIORITY, at(2600)), vec![], "back to the request: 0, already sent");
        assert!(arbiter.touched().is_empty());
    }

    #[test]
    fn toys_without_sources_are_never_touched() {
        let mut arbiter = Arbiter::default();
        arbiter.touch(&touch(0.5), PRIORITY, Instant::now());
        assert_eq!(arbiter.request(&edge(), 0.25, false), Some(((intiface::THIS_PC.into(), 1, 0), 0.25)));
    }

    #[test]
    fn the_same_index_on_another_server_is_another_toy() {
        let mut arbiter = Arbiter::default();
        let phone = ActuatorRef { server: "phone".into(), ..lush() };
        arbiter.touch(&touch(0.5), PRIORITY, Instant::now());
        assert_eq!(arbiter.request(&phone, 0.25, false), Some((("phone".into(), 0, 0), 0.25)), "touch on this PC's toy 0 doesn't hold the phone's");
        assert_eq!(arbiter.request(&lush(), 0.25, false), None);
    }

    #[test]
    fn removing_sources_hands_the_toy_back() {
        let mut arbiter = Arbiter::default();
        arbiter.request(&lush(), 0.3, false);
        arbiter.touch(&touch(0.6), PRIORITY, Instant::now());
        assert_eq!(arbiter.touch(&[], PRIORITY, Instant::now()), vec![((intiface::THIS_PC.into(), 0, 0), 0.3)]);
    }

    #[test]
    fn power_is_what_a_toy_gets_not_what_was_asked() {
        let mut arbiter = Arbiter::default();
        let second = ActuatorRef { actuator_index: 1, ..lush() };
        arbiter.request(&lush(), 0.3, false);
        arbiter.request(&second, 0.5, false);
        assert_eq!(arbiter.power(intiface::THIS_PC, 0), 0.5);
        arbiter.touch(&[Touch { actuator: lush(), level: 0.9 }, Touch { actuator: second.clone(), level: 0.9 }], PRIORITY, Instant::now());
        arbiter.request(&second, 0.1, false);
        assert_eq!(arbiter.power(intiface::THIS_PC, 0), 0.9);
        arbiter.forget_sent();
        assert_eq!(arbiter.power(intiface::THIS_PC, 0), 0.9);
        arbiter.stop_all();
        assert_eq!(arbiter.power(intiface::THIS_PC, 0), 0.0);
    }

    #[test]
    fn the_sync_mixes_in_and_is_never_passed_on() {
        let mut arbiter = Arbiter::default();
        let key = || (intiface::THIS_PC.to_owned(), 0, 0);
        assert_eq!(arbiter.sync(&touch(0.6), HashSet::new()), vec![(key(), 0.6)]);
        assert_eq!(arbiter.own(&lush()), 0.0, "not sent back to whoever it came from");
        assert_eq!(arbiter.request(&lush(), 0.4, false), None, "the sync is stronger");
        assert_eq!(arbiter.own(&lush()), 0.4);
        assert_eq!(arbiter.request(&lush(), 0.8, false), Some((key(), 0.8)));
        assert_eq!(arbiter.sync(&touch(0.5), HashSet::new()), vec![]);
        assert_eq!(arbiter.request(&lush(), 0.0, false), Some((key(), 0.5)));
        assert_eq!(arbiter.sync(&[], HashSet::new()), vec![(key(), 0.0)]);
    }

    #[test]
    fn a_viewer_is_held_back_while_the_sync_plays_and_comes_back_after() {
        let mut arbiter = Arbiter::default();
        let key = || (intiface::THIS_PC.to_owned(), 0, 0);
        let held = || HashSet::from([key()]);
        arbiter.request(&lush(), 0.9, true);
        assert_eq!(arbiter.sync(&touch(0.3), held()), vec![(key(), 0.3)]);
        assert_eq!(arbiter.own(&lush()), 0.0, "not sent to the others either");
        assert_eq!(arbiter.request(&lush(), 0.7, true), None, "their pattern goes on underneath");
        assert_eq!(arbiter.sync(&[], held()), vec![(key(), 0.0)], "still held for a moment");
        assert_eq!(arbiter.sync(&[], HashSet::new()), vec![(key(), 0.7)]);

        arbiter.sync(&touch(0.3), held());
        assert_eq!(arbiter.request(&lush(), 0.5, false), Some((key(), 0.5)), "the host is never held back");
    }

    #[test]
    fn touch_goes_on_over_a_held_back_viewer() {
        let mut arbiter = Arbiter::default();
        let held = HashSet::from([(intiface::THIS_PC.to_owned(), 0, 0)]);
        arbiter.request(&lush(), 0.9, true);
        arbiter.touch(&touch(0.6), PRIORITY, Instant::now());
        arbiter.sync(&touch(0.3), held);
        assert_eq!(arbiter.power(intiface::THIS_PC, 0), 0.6);
        arbiter.touch(&[], PRIORITY, Instant::now());
        assert_eq!(arbiter.power(intiface::THIS_PC, 0), 0.3);
    }

    #[test]
    fn two_toys_linked_both_ways_go_back_to_zero() {
        let (mut mine, mut theirs) = (Arbiter::default(), Arbiter::default());
        mine.request(&lush(), 0.7, false);
        for level in [0.7, 0.0] {
            mine.request(&lush(), level, false);
            theirs.sync(&touch(mine.own(&lush())), HashSet::new());
            mine.sync(&touch(theirs.own(&lush())), HashSet::new());
            assert_eq!((mine.power(intiface::THIS_PC, 0), theirs.power(intiface::THIS_PC, 0)), (level, level));
        }
    }

    #[test]
    fn a_synced_toy_that_came_back_plays_again() {
        let mut arbiter = Arbiter::default();
        arbiter.sync(&touch(0.5), HashSet::new());
        assert_eq!(arbiter.sync(&touch(0.5), HashSet::new()), vec![]);
        arbiter.forget_sent();
        assert_eq!(arbiter.sync(&touch(0.5), HashSet::new()).len(), 1);
    }

    #[test]
    fn levels_follow_what_is_sent_until_the_toy_is_gone() {
        let mut arbiter = Arbiter::default();
        arbiter.request(&edge(), 0.0, false);
        arbiter.request(&lush(), 0.333, false);
        let lush_at = |level| vec![Level { server: intiface::THIS_PC.into(), device_index: 0, actuator_index: 0, level }];
        assert_eq!(arbiter.levels(), lush_at(0.33), "whole percents, idle motors left out");
        arbiter.touch(&touch(0.8), PRIORITY, Instant::now());
        arbiter.request(&lush(), 0.1, false);
        assert_eq!(arbiter.levels(), lush_at(0.8));
        arbiter.forget_sent();
        arbiter.forget_gone(|_, device| device == 0);
        assert_eq!(arbiter.levels(), lush_at(0.8), "still here");
        arbiter.forget_gone(|_, device| device == 1);
        assert!(arbiter.levels().is_empty());
    }

    #[test]
    fn only_toy_needs_exactly_one_online() {
        let mut arbiter = Arbiter::default();
        let second = ActuatorRef { actuator_index: 1, ..lush() };
        let control = [lush(), second.clone(), edge()];
        assert_eq!(arbiter.only_toy(&control, |_, device| device == 0), Some(0.0));
        arbiter.request(&lush(), 0.3, false);
        arbiter.request(&second, 0.5, false);
        arbiter.request(&edge(), 0.9, false);
        assert_eq!(arbiter.only_toy(&control, |_, device| device == 0), Some(0.5));
        assert_eq!(arbiter.only_toy(&control, |_, _| true), None);
        assert_eq!(arbiter.only_toy(&control, |_, _| false), None);
    }

    #[test]
    fn stop_everything_clears_touch_and_requests() {
        let mut arbiter = Arbiter::default();
        arbiter.request(&lush(), 0.3, false);
        arbiter.touch(&touch(0.6), PRIORITY, Instant::now());
        arbiter.stop_all();
        assert!(arbiter.touched().is_empty());
        assert_eq!(arbiter.touch(&[], PRIORITY, Instant::now()), vec![]);
        assert_eq!(arbiter.request(&lush(), 0.0, false), Some(((intiface::THIS_PC.into(), 0, 0), 0.0)));
    }
}
