pub mod commands;
mod model;
mod store;
mod voicemeeter;
mod wavelink;

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::state::AppState;
use crate::types::{OscArg, OscMessage};
use model::{Mutes, Settings};

pub const ID: &str = "microphones";
const VOICEMEETER_ID: &str = "voicemeeter:";
const VR_MODE: &str = "/avatar/parameters/VRMode";
const SETTLE: Duration = Duration::from_secs(2);
const SOURCE_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Microphones {
    settings: Mutex<Option<Settings>>,
    tasks: Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>,
    wakes: [Notify; 2],
    live: Mutex<Live>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mixer {
    WaveLink,
    Voicemeeter
}

#[derive(Default)]
struct Link {
    channels: Option<Vec<Channel>>,
    error: Option<String>,
    failure: Option<String>
}

#[derive(Default)]
struct Live {
    links: [Link; 2],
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
    vr: Option<bool>,
    source: Option<String>,
    wavelink: MixerView,
    voicemeeter: MixerView
}

#[derive(Debug, Clone, Serialize)]
pub struct MixerView {
    connected: bool,
    error: Option<String>,
    microphones: Vec<Channel>
}

impl View {
    fn status(&self) -> crate::addons::Status {
        use crate::addons::{State, Status};
        let mixers = [("Wave Link", &self.wavelink), ("Voicemeeter", &self.voicemeeter)];
        let connected: Vec<_> = mixers.iter().filter(|(_, mixer)| mixer.connected).collect();
        if let Some(failure) = connected.iter().find_map(|(_, mixer)| mixer.error.clone()) {
            return Status::new(State::Warn, failure);
        }
        if !connected.is_empty() {
            let names: Vec<_> = connected.iter().map(|(name, _)| *name).collect();
            return Status::new(State::Ok, format!("Connected to {}", names.join(" and ")));
        }
        if mixers.iter().any(|(_, mixer)| mixer.error.is_none()) {
            return Status::new(State::Busy, "Looking for Wave Link and Voicemeeter…");
        }
        Status::new(State::Warn, "Open Wave Link or Voicemeeter")
    }
}

impl Link {
    fn view(&self) -> MixerView {
        MixerView {
            connected: self.channels.is_some(),
            error: self.error.clone().or_else(|| self.failure.clone()),
            microphones: self.channels.clone().unwrap_or_default()
        }
    }
}

impl Microphones {
    fn wake(&self) {
        self.wakes.iter().for_each(Notify::notify_one);
    }
}

fn microphones(app: &AppHandle) -> &Microphones {
    &app.state::<AppState>().inner().microphones
}

pub fn view(app: &AppHandle) -> View {
    let live = microphones(app).live.lock().unwrap();
    let [wavelink, voicemeeter] = &live.links;
    View { vr: live.vr, source: live.source.clone(), wavelink: wavelink.view(), voicemeeter: voicemeeter.view() }
}

fn announce(app: &AppHandle) {
    let _ = app.emit("microphones-state", view(app));
}

fn set_channels(app: &AppHandle, mixer: Mixer, channels: Vec<Channel>) {
    {
        let link = &mut microphones(app).live.lock().unwrap().links[mixer as usize];
        link.channels = Some(channels);
        link.error = None;
    }
    announce(app);
    crate::addons::changed(app);
}

fn set_muted(app: &AppHandle, mixer: Mixer, id: &str, muted: bool) {
    {
        let mut live = microphones(app).live.lock().unwrap();
        let Some(channel) = live.links[mixer as usize].channels.iter_mut().flatten().find(|channel| channel.id == id) else { return };
        channel.muted = muted;
    }
    announce(app);
}

fn set_failure(app: &AppHandle, mixer: Mixer, failure: Option<String>) {
    {
        let link = &mut microphones(app).live.lock().unwrap().links[mixer as usize];
        if link.failure == failure {
            return;
        }
        link.failure = failure;
    }
    announce(app);
    crate::addons::changed(app);
}

fn disconnected(app: &AppHandle, mixer: Mixer, error: String) {
    {
        let link = &mut microphones(app).live.lock().unwrap().links[mixer as usize];
        if link.channels.is_none() && link.error.as_ref() == Some(&error) {
            return;
        }
        *link = Link { error: Some(error), ..Link::default() };
    }
    announce(app);
    crate::addons::changed(app);
}

fn take_due(app: &AppHandle, mixer: Mixer) -> Vec<(Channel, bool)> {
    let (due, before) = {
        let mut live = microphones(app).live.lock().unwrap();
        let old = live.before.clone();
        let due = live.take_due(mixer);
        (due, (live.before != old).then(|| live.before.clone()))
    };
    if let Some(before) = before {
        store::save_before(app, &before);
    }
    due
}

impl Live {
    fn take_due(&mut self, mixer: Mixer) -> Vec<(Channel, bool)> {
        let Some(channels) = &self.links[mixer as usize].channels else { return Vec::new() };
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
        mics.wake();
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
    mics.wake();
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
    mics.wake();
    Ok(())
}

pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: ID,
            name: "Microphones",
            group: "voice",
            pitch: "Mutes and unmutes your Wave Link or Voicemeeter microphones for desktop, VR, Virtual Desktop, Steam Link and more",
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
        let tasks = vec![tauri::async_runtime::spawn(watch(app.clone())), tauri::async_runtime::spawn(wavelink::run(app.clone())), tauri::async_runtime::spawn(voicemeeter::run(app.clone()))];
        for old in std::mem::replace(&mut *microphones(app).tasks.lock().unwrap(), tasks) {
            old.abort();
        }
    }

    fn stop(&self, app: &AppHandle) {
        for task in microphones(app).tasks.lock().unwrap().drain(..) {
            task.abort();
        }
        let mut live = microphones(app).live.lock().unwrap();
        live.links = Default::default();
        live.pending.clear();
    }

    fn status(&self, app: &AppHandle) -> crate::addons::Status {
        view(app).status()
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
        assert!(live.take_due(Mixer::WaveLink).is_empty());
        live.links[0].channels = Some(vec![mic("desk", false), mic("right", true)]);
        assert_eq!(live.take_due(Mixer::WaveLink), [(mic("desk", false), true)]);
        assert!(live.take_due(Mixer::WaveLink).is_empty());
        live.links[0].channels = Some(vec![mic("desk", true), mic("headset", true)]);
        assert_eq!(live.take_due(Mixer::WaveLink), [(mic("headset", true), false)]);
    }

    #[test]
    fn closing_vrchat_puts_back_only_what_was_changed() {
        let mic = |id: &str, muted| Channel { id: id.into(), name: id.into(), muted };
        let mut live = Live {
            links: [Link { channels: Some(vec![mic("desk", false), mic("headset", true), mic("other", true)]), ..Link::default() }, Link::default()],
            pending: Mutes::from([("desk".into(), true), ("headset".into(), false)]),
            vr: Some(true),
            heard: Some(true),
            ..Live::default()
        };
        assert_eq!(live.take_due(Mixer::WaveLink).len(), 2);
        live.links[0].channels = Some(vec![mic("desk", true), mic("headset", false), mic("other", false)]);
        live.pending = Mutes::from([("desk".into(), false)]);
        live.take_due(Mixer::WaveLink);
        live.links[0].channels = Some(vec![mic("desk", true), mic("other", false)]);
        live.end();
        assert_eq!(live.take_due(Mixer::WaveLink), [(mic("desk", true), false)]);
        assert_eq!(live.before, Mutes::from([("headset".into(), true)]));
        live.links[0].channels = Some(vec![mic("headset", false)]);
        assert_eq!(live.take_due(Mixer::WaveLink), [(mic("headset", false), true)]);
        assert!(live.before.is_empty() && live.idle());
        assert!(live.hear(true).is_some());
    }

    #[test]
    fn each_mixer_only_takes_its_own_microphones() {
        let mic = |id: &str| Channel { id: id.into(), name: id.into(), muted: false };
        let mut live = Live { vr: Some(true), pending: Mutes::from([("desk".into(), true), ("voicemeeter:potato:1:Desk".into(), true)]), ..Live::default() };
        live.links[Mixer::WaveLink as usize].channels = Some(vec![mic("desk")]);
        assert!(live.take_due(Mixer::Voicemeeter).is_empty());
        assert_eq!(live.take_due(Mixer::WaveLink), [(mic("desk"), true)]);
        live.links[Mixer::Voicemeeter as usize].channels = Some(vec![mic("voicemeeter:potato:1:Desk")]);
        assert_eq!(live.take_due(Mixer::Voicemeeter), [(mic("voicemeeter:potato:1:Desk"), true)]);
        assert_eq!(live.before.len(), 2);
    }

    #[test]
    fn one_closed_mixer_is_no_problem_while_the_other_runs() {
        let view = |errors: [Option<&str>; 2], connected: [bool; 2]| {
            let [wavelink, voicemeeter] = [0, 1].map(|i| MixerView { connected: connected[i], error: errors[i].map(Into::into), microphones: Vec::new() });
            serde_json::to_value(View { vr: None, source: None, wavelink, voicemeeter }.status()).unwrap().to_string()
        };
        assert!(view([Some("closed"), None], [false, true]).contains("Connected to Voicemeeter"));
        assert!(view([None, None], [true, true]).contains("Connected to Wave Link and Voicemeeter"));
        assert!(view([Some("closed"), None], [false, false]).contains("Looking for"));
        assert!(view([Some("closed"), Some("closed")], [false, false]).contains("Open Wave Link or Voicemeeter"));
        assert!(view([Some("stuck"), None], [true, true]).contains("stuck"));
    }
}
