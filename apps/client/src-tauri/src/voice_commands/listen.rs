use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use super::audio::{self, Microphone};
use super::model::{Choice, Settings};
use super::names::{self, guess, spoken, Clue, Guess, Kind, Spoken};
use super::phrases::{Heard, Phrases, Token, MIN_CONFIDENCE, UNKNOWN};
use super::run::{self, Avatar, Taken, Target};
use super::vosk::{Model, Recognizer};
use super::words::{Category, Language};
use super::{set_listening, show, store, talking, voice_commands, Ask, ControlView, Outcome, Phase, YES_WITHIN};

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
const YES: &str = "yes";
const SURE_AFTER: Duration = Duration::from_millis(300);
const LEVEL_EVERY: Duration = Duration::from_millis(100);

struct Ears {
    language: Language,
    wake_word: Option<String>,
    targets: Vec<Target>,
    choices: Vec<Option<Choice>>,
    guesses: Vec<Guess>,
    ignored: Vec<bool>,
    phrases: Phrases,
    asks: [bool; 2],
    asked: Option<(Heard, Instant)>,
    waiting: Option<Recognizer>,
    held: Option<Recognizer>
}

impl Ears {
    fn obey(&mut self, app: &AppHandle, words: &[Token], wake: Option<&str>, taken: &mut Vec<Taken>) -> bool {
        let asked = self.asked.take().filter(|(_, at)| at.elapsed() < YES_WITHIN);
        let (command, confirmed) = match self.phrases.hear(words, wake) {
            Some(command) => (command, false),
            None if asked.is_some() && says_yes(words, wake) => (asked.unwrap().0, true),
            None => {
                self.asked = asked;
                return false;
            }
        };
        let avatar = Avatar { targets: &self.targets, guesses: &self.guesses, ignored: &self.ignored };
        if run::run(app, &avatar, &command, taken, confirmed) {
            self.asked = Some((command, Instant::now()));
        }
        true
    }
}

fn says_yes(words: &[Token], wake: Option<&str>) -> bool {
    let mut said = words.iter().filter(|token| token.word != UNKNOWN && !wake.is_some_and(|wake| wake.split(' ').any(|word| word == token.word))).peekable();
    said.peek().is_some() && said.all(|token| token.word == YES && token.confidence >= MIN_CONFIDENCE)
}

fn called(said: &str, wake: &str) -> bool {
    let said: Vec<&str> = said.split_whitespace().skip_while(|word| *word == UNKNOWN).collect();
    let wake: Vec<&str> = wake.split_whitespace().collect();
    said.starts_with(&wake)
}

fn tried(words: &[Token], wake: &str) -> bool {
    words.iter().any(|token| token.word != UNKNOWN && token.confidence >= MIN_CONFIDENCE && !wake.split(' ').any(|word| word == token.word))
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

fn ask(guess: &Guess, choice: Option<&Choice>, phrases: &[&str], own: &Spoken) -> Option<Ask> {
    if choice.is_some_and(|choice| choice.ignored) {
        None
    } else if phrases.is_empty() {
        Some(if own.exact.is_empty() && own.general.is_empty() { Ask::Name } else { Ask::Shared })
    } else if choice.is_some() {
        None
    } else if guess.category == Category::Clothing && guess.clue != Clue::Name {
        Some(Ask::Clothing)
    } else {
        guess.reversed.then_some(Ask::Reversed)
    }
}

fn prepare(app: &AppHandle, model: &Model, settings: &Settings, before: Option<Ears>) -> Result<Ears, String> {
    let wake_word = settings.spoken_wake_word();
    let unknown: Vec<String> = wake_word.split(' ').filter(|word| !model.knows(word)).map(str::to_owned).collect();
    let wake_word = (settings.wake && unknown.is_empty()).then_some(wake_word);
    show(app, |view| view.unknown_wake_words = if settings.wake { unknown } else { Vec::new() });

    let asks = [settings.undress.allow && settings.undress.ask, settings.devices.shocks && settings.devices.ask];
    let targets = run::all_targets(app);
    let avatar_id = crate::setup::avatar_id(app).unwrap_or_default();
    let choices: Vec<Option<Choice>> = targets.iter().map(|target| settings.choice(&avatar_id, &target.control_id, &target.control.parameters).cloned()).collect();
    if let Some(before) = before {
        if before.asks == asks && before.choices == choices && before.language == settings.language && before.wake_word == wake_word && before.targets == targets && before.held.is_some() == settings.talk {
            return Ok(before);
        }
    }

    let known = |word: &str| model.knows(word);
    let guesses: Vec<Guess> = targets
        .iter()
        .zip(&choices)
        .map(|(target, choice)| {
            let mut guess = guess(&target.control);
            if let Some(choice) = choice {
                guess.category = choice.category.unwrap_or(guess.category);
                guess.reversed = choice.reversed.unwrap_or(guess.reversed);
            }
            guess
        })
        .collect();
    let (names, unknown): (Vec<Spoken>, Vec<Vec<String>>) = targets
        .iter()
        .zip(&guesses)
        .zip(&choices)
        .map(|((target, guess), choice)| {
            let choice = choice.clone().unwrap_or_default();
            if choice.ignored {
                return (Spoken::default().with_kind(&target.control, settings.language, &known), Vec::new());
            }
            let (own, unknown) = names::chosen(&choice.names, &target.control, settings.language, &known);
            let own = if own.exact.is_empty() { spoken(&target.control, guess, settings.language, &known) } else { own };
            (own.with_kind(&target.control, settings.language, &known), unknown)
        })
        .unzip();
    let phrases = Phrases::new(&names, settings.language).asking_to_fire(asks[1]);
    let recognizer = |before: &str| {
        let mut lines = phrases.grammar(before, &known);
        lines.extend(asks.contains(&true).then(|| YES.to_owned()));
        model.recognizer(audio::RATE as f32, lines)
    };
    let waiting = wake_word.as_deref().map(recognizer).transpose()?;
    let held = settings.talk.then(|| recognizer("")).transpose()?;

    let controls: Vec<ControlView> = targets
        .iter()
        .zip(&guesses)
        .enumerate()
        .map(|(at, (target, guess))| {
            let own = phrases.of(at);
            let ask = ask(guess, choices[at].as_ref(), &own, &names[at]).filter(|_| target.control.kind == Kind::Toggle);
            ControlView {
                group_id: target.group_id.clone(),
                control_id: target.control_id.clone(),
                name: target.control.name.clone(),
                kind: target.control.kind.label(),
                options: names[at].options.iter().map(|option| option.first().cloned().unwrap_or_default()).collect(),
                shared: names[at].exact.iter().chain(&names[at].general).next().filter(|_| ask == Some(Ask::Shared)).cloned(),
                phrases: own.into_iter().map(str::to_owned).collect(),
                category: guess.category,
                clue: guess.clue,
                reversed: guess.reversed,
                ask,
                unknown: unknown[at].clone(),
                choice: choices[at].clone()
            }
        })
        .collect();
    let _ = app.emit("voice-commands-controls", &controls);
    *voice_commands(app).controls.lock().unwrap() = controls;
    let ignored = choices.iter().map(|choice| choice.as_ref().is_some_and(|choice| choice.ignored)).collect();
    Ok(Ears { language: settings.language, wake_word, targets, ignored, choices, guesses, phrases, asks, asked: None, waiting, held })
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
    let mut worn = crate::setup::avatar_id(app);
    let mut taken: Vec<Taken> = Vec::new();
    let mut microphone: Option<(Microphone, Receiver<Vec<i16>>, Option<String>)> = None;
    let mut retry_at = Instant::now();
    let mut held_until: Option<Instant> = None;
    let mut called_since: Option<Instant> = None;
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
            let now_worn = crate::setup::avatar_id(app);
            if worn != now_worn {
                worn = now_worn;
                taken.clear();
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
                    if !ears.obey(app, &words, None, &mut taken) {
                        run::report(app, Outcome::NotUnderstood, "Didn't catch that".into());
                    }
                }
            }
            _ => {
                held_until = None;
                let (Some(waiting), Some(wake_word)) = (&mut ears.waiting, ears.wake_word.clone()) else {
                    set_listening(app, false);
                    continue;
                };
                match waiting.feed(&heard) {
                    Some(words) => {
                        set_listening(app, false);
                        called_since = None;
                        let said = words.iter().map(|token| token.word.as_str()).collect::<Vec<_>>().join(" ");
                        let called = called(&said, &wake_word);
                        if called || ears.phrases.hear(&words, Some(&wake_word)).is_some() {
                            note(app, &words);
                        }
                        if !ears.obey(app, &words, Some(&wake_word), &mut taken) && called {
                            let why = "No command for this avatar in that".to_owned();
                            if tried(&words, &wake_word) {
                                run::report(app, Outcome::NotUnderstood, why);
                            } else {
                                run::note(app, Outcome::NotUnderstood, why, String::new());
                            }
                        }
                    }
                    None => {
                        called_since = called(&waiting.so_far(), &wake_word).then(|| called_since.unwrap_or_else(Instant::now));
                        set_listening(app, called_since.is_some_and(|since| since.elapsed() >= SURE_AFTER));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::names::Control;
    use super::*;

    fn asked(name: &str, group: &str, choice: Option<&Choice>, phrases: &[&str]) -> Option<Ask> {
        let control = Control { name: name.into(), group: group.into(), ..Default::default() };
        let guess = guess(&control);
        ask(&guess, choice, phrases, &spoken(&control, &guess, Language::English, &|word| word != "sfx"))
    }

    #[test]
    fn only_a_clear_yes_confirms() {
        let said = |text: &str, confidence| text.split(' ').map(|word| Token { word: word.into(), confidence }).collect::<Vec<_>>();
        assert!(says_yes(&said("yes", 1.0), Some("toolkit")));
        assert!(says_yes(&said("toolkit yes [unk]", 1.0), Some("toolkit")));
        assert!(!says_yes(&said("yes", 0.5), Some("toolkit")));
        assert!(!says_yes(&said("[unk]", 1.0), None));
        assert!(!says_yes(&said("yes pants", 1.0), None));
    }

    #[test]
    fn the_wake_word_calls_only_at_the_start() {
        assert!(called("toolkit", "toolkit") && called("[unk] hey claude turn on", "hey claude"));
        assert!(!called("take the toolkit", "toolkit") && !called("hey", "hey claude") && !called("", "toolkit"));
    }

    #[test]
    fn a_wake_word_said_by_accident_stays_quiet() {
        let said = |text: &str, confidence| text.split(' ').map(|word| Token { word: word.into(), confidence }).collect::<Vec<_>>();
        assert!(!tried(&said("hey toolkit [unk]", 1.0), "hey toolkit"));
        assert!(!tried(&said("toolkit pants", 0.5), "toolkit"));
        assert!(tried(&said("toolkit turn off [unk]", 1.0), "toolkit"));
    }

    #[test]
    fn only_unsure_names_are_asked_about() {
        assert_eq!(asked("Choker", "Clothing", None, &["choker"]), None);
        assert_eq!(asked("Scanner", "Effects", None, &["scanner"]), None);
        assert_eq!(asked("Braces", "Clothing", None, &["braces"]), Some(Ask::Clothing));
        assert_eq!(asked("Tail Off", "Body", None, &["tail"]), Some(Ask::Reversed));
        assert_eq!(asked("SFX", "Effects", None, &[]), Some(Ask::Name));
        assert_eq!(asked("Hair Brush", "Hair", None, &[]), Some(Ask::Shared));
    }

    #[test]
    fn an_answer_ends_the_question_unless_it_still_cant_be_said() {
        let yes = Choice { category: Some(Category::Clothing), ..Default::default() };
        assert_eq!(asked("Braces", "Clothing", Some(&yes), &["braces"]), None);
        assert_eq!(asked("SFX", "Effects", Some(&yes), &[]), Some(Ask::Name));
        assert_eq!(asked("SFX", "Effects", Some(&Choice { ignored: true, ..Default::default() }), &[]), None);
    }
}
