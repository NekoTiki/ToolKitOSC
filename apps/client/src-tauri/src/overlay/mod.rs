//! VR overlay: ToolKitOSC in the headset. Toasts through XSOverlay or OVR Toolkit when a viewer
//! shocks you, someone joins, Stop everything goes on or off (see `notify`), and a panel on your
//! wrist with Stop always one poke away (see `panel`, and `crate::wrist` for the panel itself).
//! Built in Rust so both keep going while the window is in the tray. `overlay.json` (see `store`)
//! holds what sends a toast and where the panel sits.
pub mod commands;
pub mod model;
mod notify;
pub mod panel;
mod store;

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::{mpsc, oneshot};

use crate::state::AppState;
use crate::types::{OscArg, OscMessage};
use crate::wrist::protocol::{SyncAsk, Theme, ToyAsk};
use model::{NotifySettings, Target};
use notify::{Kind, Toast};

/// Shows or hides the HUD, from the avatar's menu.
const HUD_PARAMETER: &str = "/avatar/parameters/TKOSC/Hud";

const CALIBRATION_MOST: Duration = Duration::from_secs(75);

/// How often it looks for XSOverlay, OVR Toolkit and SteamVR.
const SCAN_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Overlay {
    /// `None` until read from disk (see `store`).
    settings: Mutex<Option<model::OverlaySettings>>,
    /// Toasts to send, while the add-on is on.
    toasts: Mutex<Option<mpsc::UnboundedSender<Toast>>>,
    tasks: Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>,
    /// Which of the two runs, as last found.
    found: Mutex<Option<Target>>,
    /// The last Stop everything state. The first one is restored at launch, not a change.
    paused: Mutex<Option<bool>>,
    panel: Mutex<panel::Panel>,
    calibrating: Mutex<Option<oneshot::Sender<Result<(), String>>>>
}

pub use notify::capitalize;

fn overlay(app: &AppHandle) -> &Overlay {
    &app.state::<AppState>().inner().overlay
}

/// Where toasts go now: the one picked, or the one that runs. None when off or nothing runs.
fn destination(app: &AppHandle) -> Option<Target> {
    match store::get(app).notify.to {
        Target::Off => None,
        Target::Auto => *overlay(app).found.lock().unwrap(),
        picked => Some(picked)
    }
}

/// Every running process's name, in lower case.
pub fn process_names() -> Vec<String> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().map(|process| process.name().to_string_lossy().to_lowercase()).collect()
}

fn start(app: &AppHandle) {
    let (tx, rx) = mpsc::unbounded_channel();
    *overlay(app).toasts.lock().unwrap() = Some(tx);
    let sender = tauri::async_runtime::spawn(notify::run(app.clone(), rx));
    let listener = tauri::async_runtime::spawn(panel::listen(app.clone()));
    let handle = app.clone();
    let scanner = tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(SCAN_EVERY);
        loop {
            ticker.tick().await;
            let handle = handle.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let names = process_names();
                let found = notify::detect(&names);
                if std::mem::replace(&mut *overlay(&handle).found.lock().unwrap(), found) != found {
                    crate::addons::changed(&handle);
                }
                panel::supervise(&handle, names.iter().any(|name| name.starts_with("vrserver")));
            })
            .await;
        }
    });
    *overlay(app).tasks.lock().unwrap() = vec![sender, listener, scanner];
}

fn stop(app: &AppHandle) {
    overlay(app).toasts.lock().unwrap().take();
    for task in overlay(app).tasks.lock().unwrap().drain(..) {
        task.abort();
    }
    *overlay(app).found.lock().unwrap() = None;
    panel::stop(app);
}

/// Queues a toast, when the add-on is on and `wanted` says this kind sends one.
fn push(app: &AppHandle, wanted: impl FnOnce(&NotifySettings) -> bool, toast: Toast) {
    if !crate::addons::is_on(app, "overlay") || !wanted(&store::get(app).notify) {
        return;
    }
    if let Some(tx) = overlay(app).toasts.lock().unwrap().as_ref() {
        let _ = tx.send(toast);
    }
}

/// A viewer's command ran.
pub fn viewer_command(app: &AppHandle, who: &str, control: Option<&serde_json::Value>, control_type: &str, name: &str, value: Option<&serde_json::Value>) {
    let kind = notify::kind_of(control_type);
    let (what, detail) = notify::describe(control, control_type, name, value);
    if crate::addons::is_on(app, "overlay") {
        panel::note_action(app, who, &what);
    }
    let wanted = move |n: &NotifySettings| match kind {
        Kind::Shock => n.shocks,
        Kind::Toy => n.toys,
        _ => n.controls
    };
    push(app, wanted, Toast { kind, who: Some(who.to_owned()), what, detail });
}

/// Viewers joined; `watching` is how many are on now.
pub fn viewers_joined(app: &AppHandle, names: Vec<String>, watching: usize) {
    for name in names {
        push(app, |n| n.viewers, Toast { kind: Kind::Viewer, who: Some(name), what: "joined".into(), detail: format!("{watching} watching") });
    }
}

pub fn toy_asks_changed(app: &AppHandle, new: Vec<ToyAsk>) {
    panel::refresh(app);
    let how = if crate::addons::is_on(app, "voicecommands") { "Answer on your wrist, or say accept or refuse" } else { "Answer on your wrist or in the app" };
    for ask in new {
        push(app, |n| n.requests, Toast { kind: Kind::Request, what: ask.wants(), who: Some(ask.name), detail: how.into() });
    }
}

pub fn sync_asks_changed(app: &AppHandle, new: Vec<SyncAsk>) {
    panel::refresh(app);
    for ask in new {
        push(app, |n| n.requests, Toast { kind: Kind::Request, who: Some(ask.name), what: ask.wants, detail: "Answer on your wrist or in the app".into() });
    }
}

/// The viewer list changed.
pub fn viewers_changed(app: &AppHandle) {
    panel::refresh(app);
}

pub fn remotes_changed(app: &AppHandle) {
    panel::refresh(app);
}

pub fn location_changed(app: &AppHandle) {
    panel::refresh(app);
}

pub fn hud_settings(app: &AppHandle) -> model::HudSettings {
    store::get(app).hud
}

/// Stop everything's state, every time the webview says it; toasts only on a change.
pub fn paused(app: &AppHandle, paused: bool) {
    let before = overlay(app).paused.lock().unwrap().replace(paused);
    panel::refresh(app);
    if before != Some(!paused) {
        return;
    }
    let toast = if paused {
        Toast { kind: Kind::Stop, who: None, what: "everything stopped".into(), detail: "Viewers can't use your controls until you resume.".into() }
    } else {
        Toast { kind: Kind::Stop, who: None, what: "controls resumed".into(), detail: "Viewers can use your controls again.".into() }
    };
    push(app, |n| n.stop, toast);
}

pub fn headset_charged(app: &AppHandle, level: u8) {
    push(app, |n| n.headset_charge.is_some(), Toast { kind: Kind::Battery, who: None, what: format!("headset charged to {level} %"), detail: String::new() });
}

/// An automation ran.
pub fn automation_ran(app: &AppHandle, name: &str) {
    push(app, |n| n.automations, Toast { kind: Kind::Automation, who: None, what: format!("automation {name} ran"), detail: String::new() });
}

/// An automation's VR message step: always shown, whatever the toast settings say.
pub fn automation_message(app: &AppHandle, text: &str) {
    push(app, |_| true, Toast { kind: Kind::Automation, who: None, what: text.to_owned(), detail: String::new() });
}

pub fn voice_changed(app: &AppHandle) {
    panel::refresh(app);
}

pub fn hud_shows(app: &AppHandle, card: model::HudCard) -> bool {
    let hud = store::get(app).hud;
    crate::addons::is_on(app, "overlay") && hud.enabled && hud.is_on(card) && overlay(app).panel.lock().unwrap().running()
}

pub fn voice_message(app: &AppHandle, text: &str, detail: String) {
    push(app, |_| true, Toast { kind: Kind::Voice, who: None, what: text.to_owned(), detail });
}

/// The profiles and the active one, the viewer groups and the theme, from the webview.
pub fn set_theme(app: &AppHandle, theme: Theme) {
    panel::set_theme(app, theme);
}

/// The controls, profiles or viewer groups changed (see `setup`): the panel shows them.
pub fn setup_changed(app: &AppHandle) {
    panel::refresh(app);
}

/// A live avatar parameter from VRChat: `TKOSC/Hud` shows or hides the HUD while the add-on is on.
pub fn on_parameter(app: &AppHandle, message: &OscMessage) {
    if message.address != HUD_PARAMETER || overlay(app).toasts.lock().unwrap().is_none() {
        return;
    }
    match message.args.first() {
        Some(OscArg::Bool(on)) => set_hud(app, *on),
        Some(OscArg::Number(value)) => set_hud(app, *value != 0.0),
        _ => {}
    }
}

/// Shows or hides the HUD: from `TKOSC/Hud` or the wrist panel.
pub fn set_hud(app: &AppHandle, on: bool) {
    let changed = store::with(app, |settings| {
        let changed = settings.hud.enabled != on;
        settings.hud.enabled = on;
        (changed, changed)
    });
    if changed {
        settings_changed(app);
    }
}

pub fn set_settings(app: &AppHandle, panel: &model::PanelSettings, hud: &model::HudSettings, notify: &model::NotifySettings) {
    let within = |value: f32, range: std::ops::RangeInclusive<f32>| value.clamp(*range.start(), *range.end());
    let changed = store::with(app, |settings| {
        let before = (settings.panel.clone(), settings.hud.clone(), settings.notify.clone());
        let wrist_at = if panel.hand == settings.panel.hand { settings.panel.wrist_at } else { None };
        settings.panel = model::PanelSettings {
            enabled: settings.panel.enabled,
            dock_width_cm: within(panel.dock_width_cm, model::PANEL_WIDTH_CM),
            opacity: within(panel.opacity, model::PANEL_OPACITY),
            floating_at: settings.panel.floating_at,
            wrist_at,
            ..panel.clone()
        };
        settings.hud = model::HudSettings { gaze_fix: settings.hud.gaze_fix, ..hud.clone() };
        settings.hud.complete();
        settings.notify = notify.clone();
        let changed = (&settings.panel, &settings.hud, &settings.notify) != (&before.0, &before.1, &before.2);
        (changed, changed)
    });
    if changed {
        settings_changed(app);
    }
}

pub fn set_place(app: &AppHandle, at: Option<[[f32; 4]; 3]>, wrist_at: Option<[[f32; 4]; 3]>) {
    store::with(app, |settings| {
        let changed = settings.panel.floating_at != at || settings.panel.wrist_at != wrist_at;
        settings.panel.floating_at = at;
        settings.panel.wrist_at = wrist_at;
        ((), changed)
    });
}

pub async fn calibrate(app: &AppHandle) -> Result<(), String> {
    let (done, result) = oneshot::channel();
    {
        let mut panel = overlay(app).panel.lock().unwrap();
        if !panel.running() || panel::in_windows(app) {
            return Err("The HUD has to be showing in your headset first. Start SteamVR, then try again.".into());
        }
        panel.calibrations = panel.calibrations.wrapping_add(1);
        *overlay(app).calibrating.lock().unwrap() = Some(done);
    }
    panel::refresh(app);
    match tokio::time::timeout(CALIBRATION_MOST, result).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err("It was started again.".into()),
        Err(_) => Err("The headset didn't answer. Try again.".into())
    }
}

fn calibrated(app: &AppHandle, fix: Option<[f32; 2]>, seen: bool) {
    let result = match (fix, seen) {
        (Some(fix), _) => {
            store::with(app, |settings| {
                settings.hud.gaze_fix = Some(fix);
                ((), true)
            });
            settings_changed(app);
            Ok(())
        }
        (None, true) => Err("Your eyes didn't settle on enough rings. Try again, and move only your eyes.".into()),
        (None, false) => Err("No eye tracking came from your headset. It has to support it and share it with other apps on this PC, in SteamVR's settings.".into())
    };
    if let Some(done) = overlay(app).calibrating.lock().unwrap().take() {
        let _ = done.send(result);
    }
}

/// The settings changed: the panel gets them, and may start again after crashing.
fn settings_changed(app: &AppHandle) {
    overlay(app).panel.lock().unwrap().gave_up = false;
    panel::refresh(app);
    crate::addons::changed(app);
}

/// The VR overlay as an add-on (see `crate::addons`).
pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: "overlay",
            name: "VR overlay",
            group: "vr",
            pitch: "ToolKitOSC on your wrist in SteamVR, with Stop one poke away, a HUD in a corner of your view, and toasts in XSOverlay or OVR Toolkit",
            // Built and tried on Windows first; SteamVR on Linux follows.
            platforms: &["windows"],
            badges: &["experimental"],
            needs: &[],
            needs_any: &[],
            control_types: &[],
            automation_kinds: &["vr-toast"],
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
        use crate::addons::{State, Status};
        let settings = store::get(app);
        let (running, gave_up) = {
            let panel = overlay(app).panel.lock().unwrap();
            (panel.running(), panel.gave_up)
        };
        if gave_up {
            return Status::new(State::Error, "Panel stopped after crashing 3 times");
        }
        let panel = match (settings.panel.enabled, settings.hud.enabled, running) {
            (false, false, _) => None,
            _ if panel::in_windows(app) => Some("Panel and HUD in test windows"),
            (true, false, true) => Some("Panel on your wrist"),
            (false, true, true) => Some("HUD in your view"),
            (true, true, true) => Some("Panel and HUD in VR"),
            (true, false, false) => Some("Panel waits for SteamVR"),
            (false, true, false) => Some("HUD waits for SteamVR"),
            (true, true, false) => Some("Panel and HUD wait for SteamVR")
        };
        let toasts = match (settings.notify.to, destination(app)) {
            (Target::Off, _) => None,
            (_, Some(Target::Xsoverlay)) => Some("toasts to XSOverlay"),
            (_, Some(Target::Ovrtoolkit)) => Some("toasts to OVR Toolkit"),
            _ => Some("waiting for XSOverlay or OVR Toolkit")
        };
        let text = match (panel, toasts) {
            (Some(panel), Some(toasts)) => format!("{panel} · {toasts}"),
            (Some(panel), None) => panel.to_owned(),
            (None, Some(toasts)) => notify::capitalize(toasts),
            (None, None) => "Panel, HUD and toasts off".to_owned()
        };
        let waiting = !running && toasts.map_or(true, |toasts| toasts.starts_with("waiting"));
        Status::new(if waiting { State::Warn } else { State::Ok }, text)
    }

    fn stop_everything(&self, _app: &AppHandle) -> crate::addons::StopFuture {
        Box::pin(async { Ok(()) })
    }

    fn was_in_use(&self, _app: &AppHandle) -> bool {
        false
    }
}
