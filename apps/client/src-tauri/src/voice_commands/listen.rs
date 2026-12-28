use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use super::audio::{self, Microphone};
use super::model::Settings;
use super::names::{guess, spoken, Guess};
use super::phrases::{Phrases, Token, UNKNOWN};
use super::run::{self, Target};
use super::vosk::{Model, Recognizer};
use super::words::Language;
use super::{set_listening, show, store, talking, voice_commands, ControlView, Outcome, Phase};

fn note(app: &AppHandle, words: &[Token]) {
    let heard = words.iter().map(|token| if token.word == UNKNOWN { "..." } else { &token.word }).collect::<Vec<_>>().join(" ");
    tracing::debug!("Voice commands heard: {heard}");
    show(app, |view| (view.heard, view.last) = (heard, None));
}

const RETRY_EVERY: Duration = Duration::from_secs(3);
const RETRY_DOWNLOAD_EVERY: Duration = Duration::from_secs(30);
const WAIT: Duration = Duration::from_millis(200);
const TAIL: Duration = Duration::from_millis(400);
const SILENT_AFTER: Duration = Duration::from_secs(5);
const SILENCE: u16 = 30;
const LEVEL_EVERY: Duration = Duration::from_millis(100);

struct Ears {
    language: Language,
    wake_word: Option<String>,
    targets: Vec<Target>,
    guesses: Vec<Guess>,
    phrases: Phrases,
    waiting: Option<Recognizer>,
    held: Option<Recognizer>
}

fn pause(keep: &AtomicBool, how_long: Duration) {
    let until = Instant::now() + how_long;
    while keep.load(Ordering::Relaxed) && Instant::now() < until {
        std::thread::sleep(WAIT);
    }
}

fn load(app: &AppHandle, keep: &AtomicBool, language: Language) -> Result<Model, String> {
    let dir = app.path().app_data_dir().map_err(|err| err.to_string())?.join("voice-commands");
    let files = tauri::async_runtime::block_on(super::download::ready(&dir, language, |progress| {
        let progress = (progress * 100.0).floor() / 100.0;
        let alive = keep.load(Ordering::Relaxed);
        if alive {
            show(app, |view| (view.phase, view.progress) = (Phase::Downloading, progress));
        }
        alive
    }))?;
    if keep.load(Ordering::Relaxed) {
        show(app, |view| view.phase = Phase::Loading);
    }
    Model::load(&files.library, &files.model)
}

fn prepare(app: &AppHandle, model: &Model, settings: &Settings, before: Option<Ears>) -> Result<Ears, String> {
    let wake_word = settings.spoken_wake_word();
    let unknown: Vec<String> = wake_word.split(' ').filter(|word| !model.knows(word)).map(str::to_owned).collect();
    let wake_word = (settings.wake && unknown.is_empty()).then_some(wake_word);
    show(app, |view| view.unknown_wake_words = if settings.wake { unknown } else { Vec::new() });

    let targets = crate::setup::with_groups(app, run::targets);
    if let Some(before) = before {
        if before.language == settings.language && before.wake_word == wake_word && before.targets == targets && before.held.is_some() == settings.talk {
            return Ok(before);
        }
    }

    let guesses: Vec<Guess> = targets.iter().map(|target| guess(&target.control)).collect();
    let names: Vec<_> = targets.iter().zip(&guesses).map(|(target, guess)| spoken(&target.control, guess, settings.language, &|word| model.knows(word))).collect();
    let phrases = Phrases::new(&names, settings.language);
    let recognizer = |before: &str| model.recognizer(audio::RATE as f32, phrases.grammar(before, &|word| model.knows(word)));
    let waiting = wake_word.as_deref().map(recognizer).transpose()?;
    let held = settings.talk.then(|| recognizer("")).transpose()?;

    let controls: Vec<ControlView> = targets
        .iter()
        .zip(&guesses)
        .enumerate()
        .map(|(at, (target, guess))| ControlView {
            group_id: target.group_id.clone(),
            control_id: target.control_id.clone(),
            name: target.control.name.clone(),
            phrases: phrases.of(at).into_iter().map(str::to_owned).collect(),
            category: guess.category,
            clue: guess.clue,
            reversed: guess.reversed
        })
        .collect();
    let _ = app.emit("voice-commands-controls", &controls);
    *voice_commands(app).controls.lock().unwrap() = controls;
    Ok(Ears { language: settings.language, wake_word, targets, guesses, phrases, waiting, held })
}

pub fn run(app: &AppHandle, keep: &AtomicBool) {
    while keep.load(Ordering::Relaxed) {
        let language = store::get(app).language;
        let result = load(app, keep, language).and_then(|model| listen(app, keep, &model, language));
        if let Err(err) = result {
            if keep.load(Ordering::Relaxed) {
                tracing::warn!("Voice commands: {err}");
                show(app, |view| (view.phase, view.error) = (Phase::Failed, Some(err)));
                pause(keep, RETRY_DOWNLOAD_EVERY);
            }
        }
    }
}

fn listen(app: &AppHandle, keep: &AtomicBool, model: &Model, language: Language) -> Result<(), String> {
    let v = voice_commands(app);
    let mut settings = store::get(app);
    let mut ears = prepare(app, model, &settings, None)?;
    let mut microphone: Option<(Microphone, Receiver<Vec<i16>>, Option<String>)> = None;
    let mut retry_at = Instant::now();
    let mut held_until: Option<Instant> = None;
    let mut quiet_since = Some(Instant::now());
    let mut peak = 0;
    let mut level_at = Instant::now();

    while keep.load(Ordering::Relaxed) {
        if v.stale.swap(false, Ordering::Relaxed) {
            settings = store::get(app);
            if settings.language != language {
                set_listening(app, false);
                return Ok(());
            }
            ears = prepare(app, model, &settings, Some(ears))?;
        }

        if microphone.as_ref().is_some_and(|(open, _, mic)| open.failed() || *mic != settings.mic) {
            microphone = None;
            held_until = None;
            set_listening(app, false);
        }
        let Some((_, samples, _)) = &microphone else {
            if Instant::now() >= retry_at {
                retry_at = Instant::now() + RETRY_EVERY;
                let (sender, receiver) = channel();
                match audio::open(settings.mic.as_deref(), sender) {
                    Ok(open) => {
                        tracing::info!("Voice commands: listening to {}, {} controls", open.name, ears.targets.len());
                        show(app, |view| (view.phase, view.error, view.mic) = (Phase::Ready, None, open.name.clone()));
                        microphone = Some((open, receiver, settings.mic.clone()));
                        quiet_since = Some(Instant::now());
                    }
                    Err(err) => show(app, |view| (view.phase, view.error) = (Phase::Failed, Some(err)))
                }
            }
            if microphone.is_none() {
                std::thread::sleep(WAIT);
            }
            continue;
        };

        let heard = match samples.recv_timeout(WAIT) {
            Ok(samples) => samples,
            Err(RecvTimeoutError::Timeout) => Vec::new(),
            Err(RecvTimeoutError::Disconnected) => {
                microphone = None;
                continue;
            }
        };

        let loudest = heard.iter().map(|sample| sample.unsigned_abs()).max().unwrap_or_default();
        if loudest > SILENCE {
            quiet_since = None;
        }
        peak = peak.max(loudest);
        if level_at.elapsed() >= LEVEL_EVERY {
            let _ = app.emit("voice-commands-level", f32::from(peak) / f32::from(i16::MAX));
            (peak, level_at) = (0, Instant::now());
        }
        show(app, |view| view.silent = quiet_since.is_some_and(|since| since.elapsed() > SILENT_AFTER));

        if settings.talk && talking(app) {
            held_until = Some(Instant::now() + TAIL);
        }
        match (held_until, &mut ears.held) {
            (Some(until), Some(held)) => {
                set_listening(app, true);
                let mut said = held.feed(&heard);
                if Instant::now() >= until {
                    let rest = held.finish();
                    said = said.filter(|words| !words.is_empty()).or(Some(rest));
                    held_until = None;
                    if let Some(waiting) = &mut ears.waiting {
                        waiting.finish();
                    }
                    set_listening(app, false);
                }
                if let Some(words) = said.filter(|words| !words.is_empty()) {
                    note(app, &words);
                    match ears.phrases.hear(&words, None) {
                        Some(command) => run::run(app, &ears.targets, &ears.guesses, &command),
                        None => run::report(app, Outcome::NotUnderstood, "Didn't catch that".into())
                    }
                }
            }
            _ => {
                held_until = None;
                let (Some(waiting), Some(wake_word)) = (&mut ears.waiting, &ears.wake_word) else {
                    set_listening(app, false);
                    continue;
                };
                match waiting.feed(&heard) {
                    Some(words) => {
                        set_listening(app, false);
                        let said = words.iter().map(|token| token.word.as_str()).collect::<Vec<_>>().join(" ");
                        let called = format!(" {said} ").contains(&format!(" {wake_word} "));
                        if called {
                            note(app, &words);
                        }
                        match ears.phrases.hear(&words, Some(wake_word)) {
                            Some(command) => run::run(app, &ears.targets, &ears.guesses, &command),
                            None if called => run::report(app, Outcome::NotUnderstood, "No command for this avatar in that".into()),
                            None => {}
                        }
                    }
                    None => set_listening(app, format!(" {} ", waiting.so_far()).contains(&format!(" {wake_word} ")))
                }
            }
        }
    }
    Ok(())
}
