mod audio;
pub mod commands;
mod devices;
mod download;
mod listen;
mod model;
pub mod names;
pub mod phrases;
mod run;
mod sounds;
mod store;
mod vosk;
pub mod words;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::instance::Access;
use crate::state::AppState;
use crate::types::{OscArg, OscCommand, OscMessage};
use crate::wrist::protocol::{Voice, VoiceAnswer};
use model::{Choice, Settings};
use sounds::Sound;
use words::Category;

pub const ID: &str = "voicecommands";
const TALK_ADDRESS: &str = "/avatar/parameters/TKOSC/VoiceCommands/Talk";
const RECENT: usize = 3;
pub const YES_WITHIN: Duration = Duration::from_secs(8);
const CHIME_EVERY: Duration = Duration::from_secs(2);
const LISTENING_ADDRESS: &str = "/avatar/parameters/TKOSC/VoiceCommands/Listening";

#[derive(Default)]
pub struct VoiceCommands {
    settings: Mutex<Option<Settings>>,
    running: Mutex<Option<Arc<AtomicBool>>>,
    stale: AtomicBool,
    talk_parameter: AtomicBool,
    talk_hotkey: AtomicBool,
    chimed: Mutex<Option<Instant>>,
    view: Mutex<View>,
    answer: Mutex<Option<VoiceAnswer>>,
    controls: Mutex<Vec<ControlView>>
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    #[default]
    Off,
    Downloading,
    Loading,
    Ready,
    Failed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Done,
    Refused,
    Asking,
    NotUnderstood
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Last {
    pub outcome: Outcome,
    pub heard: String,
    pub text: String,
    pub detail: String,
    pub at: i64
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub phase: Phase,
    pub progress: f64,
    pub error: Option<String>,
    pub unknown_wake_words: Vec<String>,
    pub listening: bool,
    pub mic: String,
    pub silent: bool,
    pub heard: String,
    pub last: Option<Last>,
    pub recent: Vec<Last>,
    pub instance: Option<Access>
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlView {
    pub group_id: String,
    pub control_id: String,
    pub name: String,
    pub kind: &'static str,
    pub options: Vec<String>,
    pub phrases: Vec<String>,
    pub category: Category,
    pub clue: names::Clue,
    pub reversed: bool,
    pub ask: Option<Ask>,
    pub shared: Option<String>,
    pub unknown: Vec<String>,
    pub choice: Option<Choice>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ask {
    Name,
    Shared,
    Clothing,
    Reversed
}

fn voice_commands(app: &AppHandle) -> &VoiceCommands {
    &app.state::<AppState>().inner().voice_commands
}

fn show(app: &AppHandle, change: impl FnOnce(&mut View)) {
    let changed = {
        let mut view = voice_commands(app).view.lock().unwrap();
        let before = view.clone();
        change(&mut view);
        (*view != before).then(|| view.clone())
    };
    if let Some(view) = changed {
        let _ = app.emit("voice-commands-state", &view);
        crate::addons::changed(app);
    }
}

fn set_listening(app: &AppHandle, on: bool) {
    if voice_commands(app).view.lock().unwrap().listening == on {
        return;
    }
    show(app, |view| view.listening = on);
    crate::overlay::voice_changed(app);
    let settings = store::get(app);
    if on && settings.sounds {
        let before = voice_commands(app).chimed.lock().unwrap().replace(Instant::now());
        if before.is_none_or(|before| before.elapsed() > CHIME_EVERY) {
            sounds::play(settings.sound_pack, Sound::Listening, crate::voicefx::output(app));
        }
    }
    if !settings.listening_parameter {
        return;
    }
    let command = OscCommand { address: LISTENING_ADDRESS.into(), args: vec![OscArg::Bool(on)] };
    if let Err(err) = crate::osc::send(&app.state::<AppState>(), &command) {
        tracing::debug!("Couldn't send {LISTENING_ADDRESS}: {err}");
    }
}

pub fn hud(app: &AppHandle) -> Voice {
    let v = voice_commands(app);
    let listening = v.view.lock().unwrap().listening;
    let answer = v.answer.lock().unwrap().clone();
    Voice { listening, answer }
}

fn next_answer(before: Option<VoiceAnswer>, new: VoiceAnswer) -> VoiceAnswer {
    before.filter(|before| new.outcome == Outcome::NotUnderstood && before.waits_for_yes(new.at)).unwrap_or(new)
}

fn tell(app: &AppHandle, last: &Last) {
    let heard = !last.heard.is_empty() && matches!(last.outcome, Outcome::Refused | Outcome::NotUnderstood);
    let detail = if heard { format!("Heard \"{}\"", last.heard) } else { last.detail.clone() };
    {
        let mut answer = voice_commands(app).answer.lock().unwrap();
        let new = VoiceAnswer { at: last.at.unsigned_abs(), outcome: last.outcome, text: last.text.clone(), detail: detail.clone() };
        *answer = Some(next_answer(answer.take(), new));
    }
    crate::overlay::voice_changed(app);
    let settings = store::get(app);
    if settings.sounds {
        let sound = match last.outcome {
            Outcome::Done => Sound::Done,
            Outcome::Asking => Sound::Question,
            Outcome::Refused | Outcome::NotUnderstood => Sound::NotDone
        };
        sounds::play(settings.sound_pack, sound, crate::voicefx::output(app));
    }
    if settings.messages && !crate::overlay::hud_shows(app, crate::overlay::model::HudCard::VoiceCommands) {
        crate::overlay::voice_message(app, &last.text, detail);
    }
}

fn talking(app: &AppHandle) -> bool {
    let v = voice_commands(app);
    v.talk_parameter.load(Ordering::Relaxed) || v.talk_hotkey.load(Ordering::Relaxed)
}

pub fn controls_changed(app: &AppHandle) {
    voice_commands(app).stale.store(true, Ordering::Relaxed);
}

pub fn follows_instance(app: &AppHandle) -> bool {
    voice_commands(app).running.lock().unwrap().is_some() && store::get(app).undress.allow
}

pub fn in_instance(app: &AppHandle, access: Option<Access>) {
    show(app, |view| view.instance = access);
}

pub fn avatar_changed(app: &AppHandle) {
    voice_commands(app).talk_parameter.store(false, Ordering::Relaxed);
    voice_commands(app).answer.lock().unwrap().take();
}

pub fn on_parameter(app: &AppHandle, message: &OscMessage) {
    if message.address != TALK_ADDRESS {
        return;
    }
    if let Some(OscArg::Bool(on)) = message.args.first() {
        voice_commands(app).talk_parameter.store(*on, Ordering::Relaxed);
    }
}

fn start(app: &AppHandle) {
    let mut running = voice_commands(app).running.lock().unwrap();
    if running.is_some() {
        return;
    }
    let keep = Arc::new(AtomicBool::new(true));
    *running = Some(keep.clone());
    let app = app.clone();
    std::thread::spawn(move || listen::run(&app, &keep));
}

fn stop(app: &AppHandle) {
    let v = voice_commands(app);
    if let Some(keep) = v.running.lock().unwrap().take() {
        keep.store(false, Ordering::Relaxed);
    }
    v.talk_hotkey.store(false, Ordering::Relaxed);
    v.answer.lock().unwrap().take();
    set_listening(app, false);
    show(app, |view| *view = View::default());
}

pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: ID,
            name: "Voice commands",
            group: "voice",
            pitch: "Say \"toolkit, turn off glasses\" to use your avatar's controls. Your voice stays on this PC. Turning it on downloads about 56 MB",
            platforms: &["windows", "linux"],
            badges: &["beta"],
            needs: &[],
            needs_any: &[],
            control_types: &[],
            automation_kinds: &[],
            pages: &["voicecommands"]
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
        let view = voice_commands(app).view.lock().unwrap().clone();
        match view.phase {
            Phase::Off => Status::new(State::Off, "Off"),
            Phase::Downloading => Status::new(State::Busy, format!("Downloading, {:.0}%", view.progress * 100.0)),
            Phase::Loading => Status::new(State::Busy, "Starting"),
            Phase::Failed => Status::new(State::Warn, view.error.unwrap_or_default()),
            Phase::Ready if !settings.wake && !settings.talk => Status::new(State::Warn, "Not listening: turn on the wake word or push-to-talk"),
            Phase::Ready if settings.wake && !view.unknown_wake_words.is_empty() => {
                Status::new(State::Warn, format!("Can't listen for \"{}\": pick another wake word", settings.wake_word))
            }
            Phase::Ready if view.silent => Status::new(State::Warn, format!("No sound from {} yet", view.mic)),
            Phase::Ready => {
                let waiting = if settings.wake { format!("Listening for \"{}\"", settings.wake_word) } else { "Ready, hold to talk".to_owned() };
                let heard = if view.heard.is_empty() { String::new() } else { format!(". Heard \"{}\"", view.heard) };
                let last = view.last.map(|last| format!(": {}", last.text)).unwrap_or_default();
                Status::new(State::Ok, format!("{waiting} on {}{heard}{last}", view.mic))
            }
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
    fn background_talk_doesnt_hide_the_question() {
        let answer = |at, outcome| VoiceAnswer { at, outcome, text: String::new(), detail: String::new() };
        let after = |at, outcome| next_answer(Some(answer(1_000, Outcome::Asking)), answer(at, outcome)).outcome;
        assert_eq!(after(3_000, Outcome::NotUnderstood), Outcome::Asking);
        assert_eq!(after(3_000, Outcome::Done), Outcome::Done);
        assert_eq!(after(3_000, Outcome::Refused), Outcome::Refused);
        assert_eq!(after(9_500, Outcome::NotUnderstood), Outcome::NotUnderstood);
        assert_eq!(next_answer(Some(answer(1_000, Outcome::Done)), answer(2_000, Outcome::NotUnderstood)).outcome, Outcome::NotUnderstood);
    }
}
