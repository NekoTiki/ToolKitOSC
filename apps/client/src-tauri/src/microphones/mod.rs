pub mod commands;
mod link;
mod model;
mod store;

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::state::AppState;
use crate::types::{OscArg, OscMessage};
use model::{Mutes, Settings};

pub const ID: &str = "microphones";
const VR_MODE: &str = "/avatar/parameters/VRMode";
const SETTLE: Duration = Duration::from_secs(2);
const SOURCE_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Microphones {
    settings: Mutex<Option<Settings>>,
    tasks: Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>,
    wake: Notify,
    live: Mutex<Live>
}

#[derive(Default)]
struct Live {
    channels: Option<Vec<Channel>>,
    error: Option<String>,
    failure: Option<String>,
    heard: Option<bool>,
    heard_count: u64,
    vr: Option<bool>,
    source: Option<String>,
    pending: Mutes,
    before: Mutes
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub muted: bool
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    connected: bool,
    error: Option<String>,
    vr: Option<bool>,
    source: Option<String>,
    microphones: Vec<Channel>
}

fn microphones(app: &AppHandle) -> &Microphones {
    &app.state::<AppState>().inner().microphones
}

pub fn view(app: &AppHandle) -> View {
    let live = microphones(app).live.lock().unwrap();
    View {
        connected: live.channels.is_some(),
        error: live.error.clone().or_else(|| live.failure.clone()),
        vr: live.vr,
        source: live.source.clone(),
        microphones: live.channels.clone().unwrap_or_default()
    }
}

fn announce(app: &AppHandle) {
    let _ = app.emit("microphones-state", view(app));
}

fn set_channels(app: &AppHandle, channels: Vec<Channel>) {
    {
        let mut live = microphones(app).live.lock().unwrap();
        live.channels = Some(channels);
        live.error = None;
    }
    announce(app);
    crate::addons::changed(app);
}

fn set_muted(app: &AppHandle, id: &str, muted: bool) {
    {
        let mut live = microphones(app).live.lock().unwrap();
        let Some(channel) = live.channels.iter_mut().flatten().find(|channel| channel.id == id) else { return };
        channel.muted = muted;
    }
    announce(app);
}

fn set_failure(app: &AppHandle, failure: Option<String>) {
    {
        let mut live = microphones(app).live.lock().unwrap();
        if live.failure == failure {
            return;
        }
        live.failure = failure;
    }
    announce(app);
    crate::addons::changed(app);
}

fn disconnected(app: &AppHandle, error: String) {
    {
        let mut live = microphones(app).live.lock().unwrap();
        if live.channels.is_none() && live.error.as_ref() == Some(&error) {
            return;
        }
        live.channels = None;
        live.failure = None;
        live.error = Some(error);
    }
    announce(app);
    crate::addons::changed(app);
}

fn take_due(app: &AppHandle) -> Vec<(Channel, bool)> {
    let (due, before) = {
        let mut live = microphones(app).live.lock().unwrap();
        let old = live.before.clone();
        let due = live.take_due();
        (due, (live.before != old).then(|| live.before.clone()))
    };
    if let Some(before) = before {
        store::save_before(app, &before);
    }
    due
}

impl Live {
    fn take_due(&mut self) -> Vec<(Channel, bool)> {
        let Some(channels) = &self.channels else { return Vec::new() };
        let mut due = Vec::new();
        for channel in channels {
            let Some(muted) = self.pending.remove(&channel.id) else { continue };
            if self.vr.is_none() {
                self.before.remove(&channel.id);
            } else if channel.muted != muted {
                self.before.entry(channel.id.clone()).or_insert(channel.muted);
            }
            if channel.muted != muted {
                due.push((channel.clone(), muted));
            }
        }
        due
    }

    fn end(&mut self) {
        self.vr = None;
        self.heard = None;
        self.heard_count += 1;
        self.source = None;
        self.pending = self.before.clone();
    }

    fn idle(&self) -> bool {
        self.vr.is_none() && self.pending == self.before
    }

    fn hear(&mut self, vr: bool) -> Option<u64> {
        if self.heard == Some(vr) {
            return None;
        }
        self.heard = Some(vr);
        self.heard_count += 1;
        Some(self.heard_count)
    }

    fn settle(&mut self, count: u64) -> Option<bool> {
        if self.heard_count != count || self.vr == self.heard {
            return None;
        }
        self.vr = self.heard;
        self.source = None;
        self.vr
    }
}

pub fn on_parameter(app: &AppHandle, message: &OscMessage) {
    if message.address != VR_MODE {
        return;
    }
    let vr = match message.args.first() {
        Some(OscArg::Number(value)) => *value != 0.0,
        Some(OscArg::Bool(on)) => *on,
        _ => return
    };
    let Some(count) = microphones(app).live.lock().unwrap().hear(vr) else { return };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SETTLE).await;
        let Some(vr) = microphones(&app).live.lock().unwrap().settle(count) else { return };
        if crate::addons::is_on(&app, ID) {
            tracing::info!("Microphones: now {}", if vr { "in VR" } else { "on desktop" });
            follow(&app, true).await;
        }
    });
}

fn look() -> (bool, Option<String>) {
    let names = crate::overlay::process_names();
    let runs = |process: &str| names.iter().any(|name| name.starts_with(process));
    let steamvr = runs("vrserver");
    (steamvr || runs("vrchat"), if steamvr { crate::steamvr::active_driver() } else { None })
}

async fn follow(app: &AppHandle, always: bool) {
    let mics = microphones(app);
    if mics.live.lock().unwrap().idle() {
        return;
    }
    let Ok((playing, found)) = tauri::async_runtime::spawn_blocking(look).await else { return };
    let settings = store::get(app);
    if !playing {
        tracing::info!("Microphones: VRChat and SteamVR are closed, putting back what was there before");
        mics.live.lock().unwrap().end();
        mics.wake.notify_one();
        announce(app);
        return;
    }
    {
        let mut live = mics.live.lock().unwrap();
        let new = found.is_some() && live.vr == Some(true) && live.source != found;
        if !always && !new {
            return;
        }
        let vr = live.vr.unwrap_or(false);
        let before = settings.place(vr, live.source.as_deref()).to_owned();
        if new {
            tracing::info!("Microphones: SteamVR runs on {}", found.as_deref().unwrap_or_default());
            live.source = found;
        }
        if live.vr.is_some() && (always || before != settings.place(vr, live.source.as_deref())) {
            live.pending = settings.mutes(vr, live.source.as_deref());
        }
    }
    mics.wake.notify_one();
    announce(app);
}

async fn watch(app: AppHandle) {
    follow(&app, true).await;
    loop {
        tokio::time::sleep(SOURCE_EVERY).await;
        follow(&app, false).await;
    }
}

fn save(app: &AppHandle, settings: Settings) -> Result<(), String> {
    let before = store::replace(app, settings.clone())?;
    let mics = microphones(app);
    {
        let mut live = mics.live.lock().unwrap();
        let Some(vr) = live.vr else { return Ok(()) };
        let source = live.source.clone();
        model::edited(&mut live.pending, &before.mutes(vr, source.as_deref()), &settings.mutes(vr, source.as_deref()));
    }
    mics.wake.notify_one();
    Ok(())
}

pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: ID,
            name: "Microphones",
            group: "voice",
            pitch: "Mutes and unmutes your Elgato Wave Link microphones for desktop, VR, Virtual Desktop, Steam Link and more",
            platforms: &["windows"],
            badges: &["beta"],
            needs: &[],
            needs_any: &[],
            control_types: &[],
            automation_kinds: &[],
            pages: &[]
        }
    }

    fn start(&self, app: &AppHandle) {
        {
            let before = store::before(app);
            let mut live = microphones(app).live.lock().unwrap();
            if live.before.is_empty() {
                live.before = before;
            }
        }
        let tasks = vec![tauri::async_runtime::spawn(watch(app.clone())), tauri::async_runtime::spawn(link::run(app.clone()))];
        for old in std::mem::replace(&mut *microphones(app).tasks.lock().unwrap(), tasks) {
            old.abort();
        }
    }

    fn stop(&self, app: &AppHandle) {
        for task in microphones(app).tasks.lock().unwrap().drain(..) {
            task.abort();
        }
        let mut live = microphones(app).live.lock().unwrap();
        live.channels = None;
        live.error = None;
        live.failure = None;
        live.pending.clear();
    }

    fn status(&self, app: &AppHandle) -> crate::addons::Status {
        use crate::addons::{State, Status};
        let view = view(app);
        match (view.error, view.connected) {
            (Some(error), _) => Status::new(State::Warn, error),
            (None, true) => Status::new(State::Ok, "Connected to Wave Link"),
            (None, false) => Status::new(State::Busy, "Connecting to Wave Link…")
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
    fn a_short_flip_while_an_avatar_loads_changes_nothing() {
        let mut live = Live::default();
        let first = live.hear(true).unwrap();
        assert_eq!(live.settle(first), Some(true));
        let off = live.hear(false).unwrap();
        let back = live.hear(true).unwrap();
        assert_eq!(live.settle(off), None);
        assert_eq!(live.settle(back), None);
        assert_eq!(live.hear(true), None);
        let desktop = live.hear(false).unwrap();
        assert_eq!(live.settle(desktop), Some(false));
    }

    #[test]
    fn a_missing_microphone_waits_until_it_is_back() {
        let mic = |id: &str, muted| Channel { id: id.into(), name: id.into(), muted };
        let mut live = Live { vr: Some(false), pending: Mutes::from([("desk".into(), true), ("headset".into(), false), ("right".into(), true)]), ..Live::default() };
        assert!(live.take_due().is_empty());
        live.channels = Some(vec![mic("desk", false), mic("right", true)]);
        assert_eq!(live.take_due(), [(mic("desk", false), true)]);
        assert!(live.take_due().is_empty());
        live.channels = Some(vec![mic("desk", true), mic("headset", true)]);
        assert_eq!(live.take_due(), [(mic("headset", true), false)]);
    }

    #[test]
    fn closing_vrchat_puts_back_only_what_was_changed() {
        let mic = |id: &str, muted| Channel { id: id.into(), name: id.into(), muted };
        let mut live = Live {
            channels: Some(vec![mic("desk", false), mic("headset", true), mic("other", true)]),
            pending: Mutes::from([("desk".into(), true), ("headset".into(), false)]),
            vr: Some(true),
            heard: Some(true),
            ..Live::default()
        };
        assert_eq!(live.take_due().len(), 2);
        live.channels = Some(vec![mic("desk", true), mic("headset", false), mic("other", false)]);
        live.pending = Mutes::from([("desk".into(), false)]);
        live.take_due();
        live.channels = Some(vec![mic("desk", true), mic("other", false)]);
        live.end();
        assert_eq!(live.take_due(), [(mic("desk", true), false)]);
        assert_eq!(live.before, Mutes::from([("headset".into(), true)]));
        live.channels = Some(vec![mic("headset", false)]);
        assert_eq!(live.take_due(), [(mic("headset", false), true)]);
        assert!(live.before.is_empty() && live.idle());
        assert!(live.hear(true).is_some());
    }
}
