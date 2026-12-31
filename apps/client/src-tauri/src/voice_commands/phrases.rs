use std::collections::{BTreeMap, HashMap, HashSet};

use super::names::{off_option, Kind, Spoken};
use super::words::{number, Language, EVERYDAY, SOUNDS_LIKE, WORDS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    On,
    Off,
    Toggle,
    Naked,
    Dressed,
    Pick(usize),
    Next,
    Previous,
    Level(u8),
    Load,
    Fire,
    Accept,
    Refuse,
    Stop
}

#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub act: Act,
    pub name: String,
    pub controls: Vec<usize>,
    pub ends_cleanly: bool
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub word: String,
    pub confidence: f32
}

pub const UNKNOWN: &str = "[unk]";
pub const MIN_CONFIDENCE: f32 = 0.8;
const MIN_TWIN_CONFIDENCE: f32 = 0.45;

const ENGLISH: &[(Act, &str)] = &[
    (Act::On, "turn on {}"),
    (Act::On, "turn {} on"),
    (Act::On, "put on {}"),
    (Act::On, "put {} on"),
    (Act::On, "wear {}"),
    (Act::On, "{} on"),
    (Act::Off, "turn off {}"),
    (Act::Off, "turn {} off"),
    (Act::Off, "take off {}"),
    (Act::Off, "take {} off"),
    (Act::Off, "remove {}"),
    (Act::Off, "{} off"),
    (Act::Toggle, "toggle {}")
];

const WHOLE: &[(Act, &str)] = &[
    (Act::Stop, "stop everything"),
    (Act::Stop, "emergency stop"),
    (Act::Accept, "accept"),
    (Act::Accept, "let them"),
    (Act::Refuse, "refuse"),
    (Act::Refuse, "not now"),
    (Act::Naked, "get me naked"),
    (Act::Naked, "get naked"),
    (Act::Naked, "take off everything"),
    (Act::Naked, "take everything off"),
    (Act::Naked, "take off all my clothes"),
    (Act::Dressed, "get dressed"),
    (Act::Dressed, "get me dressed"),
    (Act::Dressed, "put everything back on"),
    (Act::Dressed, "put my clothes back on")
];

const WHOLE_FRENCH: &[(Act, &str)] = &[(Act::Accept, "accepte"), (Act::Refuse, "refuse")];

const PICK: &[&str] = &["set {} to", "change {} to", "switch {} to", "{} to", "{}"];
const LEVEL: &[&str] = &["set {} to", "{} to", "{}"];
const LOAD: &[&str] = &["load {}", "load preset {}", "preset {}", "{} preset", "apply {}", "wear {}", "put on {}", "change to {}", "switch to {}"];
const TOY: &[(Act, &str)] = &[(Act::On, "turn on {}"), (Act::On, "turn {} on"), (Act::On, "start {}"), (Act::On, "{} on")];
const QUIET: &[(Act, &str)] = &[(Act::Off, "turn off {}"), (Act::Off, "turn {} off"), (Act::Off, "stop {}"), (Act::Off, "{} off")];
const FIRE: &[(Act, &str)] = &[(Act::Fire, "fire {}"), (Act::Fire, "trigger {}"), (Act::Fire, "activate {}"), (Act::Fire, "shock me with {}")];
const SHOCK_ME: &str = "shock me";
const MAYBE_SHOCK: &[&str] = &["show me", "shake me", "shut me", "shook me", "shot me", "shocks me", "the shock me"];
const AFTER_SHOW_ME: &[&str] = &["a", "how", "it", "some", "something", "that", "this", "what", "where", "your"];
const NOT_SHOCK: &[&str] = &[
    "show", "shop", "shocked", "shocks", "choke", "chalk", "check", "shake", "shut", "shot", "shoot", "sock", "suck", "stop", "watch", "lock", "block", "knock", "rock", "mock", "talk", "walk", "joke",
    "struck", "stuck", "strike", "shove", "shook", "chuck", "truck", "told", "tell", "give", "ask", "let", "for", "to", "with", "trust", "excuse", "call", "touch", "hug", "follow"
];
const NOT_FIRE: &[&str] = &["fired", "find", "fight", "five", "far", "fine", "hire", "higher", "wire", "tire", "buy", "triggered", "activated", "inactivate"];
const LEVELS: &[(u8, &str)] = &[
    (0, "zero"),
    (0, "minimum"),
    (10, "ten"),
    (20, "twenty"),
    (30, "thirty"),
    (40, "forty"),
    (50, "fifty"),
    (50, "half"),
    (60, "sixty"),
    (70, "seventy"),
    (80, "eighty"),
    (90, "ninety"),
    (100, "one hundred"),
    (100, "a hundred"),
    (100, "hundred"),
    (100, "maximum")
];

const FRENCH: &[(Act, &str)] = &[
    (Act::On, "active {}"),
    (Act::On, "mets {}"),
    (Act::On, "remets {}"),
    (Act::On, "allume {}"),
    (Act::Off, "désactive {}"),
    (Act::Off, "enlève {}"),
    (Act::Off, "retire {}"),
    (Act::Off, "éteins {}"),
    (Act::Toggle, "bascule {}")
];

fn verbs(language: Language) -> &'static [(Act, &'static str)] {
    match language {
        Language::English => ENGLISH,
        Language::French => FRENCH
    }
}

fn whole(language: Language) -> &'static [(Act, &'static str)] {
    match language {
        Language::English => WHOLE,
        Language::French => WHOLE_FRENCH
    }
}

fn fillers(language: Language) -> &'static [&'static str] {
    match language {
        Language::English => &["my", "the"],
        Language::French => &["le", "la", "les", "mon", "ma", "mes"]
    }
}

fn levels() -> impl Iterator<Item = (Act, String)> {
    LEVELS.iter().flat_map(|(level, word)| LEVEL.iter().flat_map(move |verb| ["", " percent"].map(|end| (Act::Level(*level), format!("{verb} {word}{end}")))))
}

fn wordings(spoken: &Spoken, language: Language) -> Vec<(Act, String)> {
    let own = |list: &[(Act, &str)]| list.iter().map(|(act, verb)| (*act, (*verb).to_owned())).collect::<Vec<_>>();
    let offs = |on: bool| verbs(language).iter().filter(move |(act, _)| on || *act == Act::Off).map(|(act, verb)| (*act, (*verb).to_owned()));
    match &spoken.kind {
        Kind::Toggle => offs(true).collect(),
        Kind::Options(names) => {
            let mut wordings: Vec<(Act, String)> = Vec::new();
            for (at, option) in spoken.options.iter().enumerate() {
                wordings.extend(option.iter().flat_map(|name| PICK.iter().map(move |verb| (Act::Pick(at), format!("{verb} {name}")))));
            }
            if names.is_empty() {
                return wordings;
            }
            wordings.extend([(Act::Next, "next {}".to_owned()), (Act::Previous, "previous {}".to_owned())]);
            wordings.extend(off_option(names).into_iter().flat_map(|_| offs(false)));
            wordings
        }
        Kind::Slider => levels().collect(),
        Kind::Preset => LOAD.iter().map(|verb| (Act::Load, (*verb).to_owned())).collect(),
        Kind::Toy => levels().chain(own(TOY)).chain(own(QUIET)).collect(),
        Kind::Patterns(_) => {
            let mut wordings = own(QUIET);
            if !spoken.options.is_empty() {
                wordings.extend([(Act::Next, "next {}".to_owned()), (Act::Previous, "previous {}".to_owned())]);
            }
            for (at, option) in spoken.options.iter().enumerate() {
                for name in option {
                    wordings.push((Act::Pick(at), format!("play {name} on {{}}")));
                    wordings.extend(PICK.iter().map(|verb| (Act::Pick(at), format!("{verb} {name}"))));
                }
            }
            wordings
        }
        Kind::Shocker => own(FIRE)
    }
}

fn family(kind: &Kind) -> u8 {
    match kind {
        Kind::Toggle => 0,
        Kind::Options(_) => 1,
        Kind::Slider => 2,
        Kind::Preset => 3,
        Kind::Toy => DEVICES,
        Kind::Patterns(_) => DEVICES + 1,
        Kind::Shocker => DEVICES + 2
    }
}

const DEVICES: u8 = 4;

type Name = (u8, String);
type Command = (Act, String, Vec<usize>);

fn twin(word: &str) -> String {
    match word {
        "to" => "two".to_owned(),
        "two" => "to".to_owned(),
        _ => word.strip_suffix('s').map_or_else(|| format!("{word}s"), str::to_owned)
    }
}

fn plain(command: &str) -> String {
    let plain = |word: &str| match word {
        "two" => "to".to_owned(),
        _ => word.strip_suffix('s').filter(|start| start.len() > 2).unwrap_or(word).to_owned()
    };
    command.split(' ').map(plain).collect::<Vec<_>>().join(" ")
}

#[derive(Default)]
pub struct Phrases {
    names: BTreeMap<Name, Vec<usize>>,
    commands: HashMap<String, Command>,
    twins: HashMap<String, Option<Command>>,
    vocabulary: HashSet<String>,
    families: Vec<u8>,
    with_fillers: Vec<String>,
    targets: Vec<String>,
    language: Language,
    asks_to_fire: bool
}

impl Phrases {
    pub fn new(spoken: &[Spoken], language: Language) -> Self {
        let families: Vec<u8> = spoken.iter().map(|spoken| family(&spoken.kind)).collect();
        let mut names: BTreeMap<Name, Vec<usize>> = BTreeMap::new();
        let mut claim = |name: &str, at: usize| {
            let controls = names.entry((families[at], name.to_owned())).or_default();
            let twin = controls.iter().any(|&other| !spoken[at].target.is_empty() && spoken[other].target == spoken[at].target);
            if !twin {
                controls.push(at);
            }
        };
        let exact_of = |only_chosen: bool| -> HashSet<(u8, &String)> {
            spoken.iter().zip(&families).filter(|(spoken, _)| spoken.chosen || !only_chosen).flat_map(|(spoken, family)| spoken.exact.iter().map(move |name| (*family, name))).collect()
        };
        let chosen = exact_of(true);
        for (at, spoken) in spoken.iter().enumerate() {
            spoken.exact.iter().filter(|name| spoken.chosen || !chosen.contains(&(families[at], *name))).for_each(|name| claim(name, at));
        }
        let exact = exact_of(false);
        for (at, spoken) in spoken.iter().enumerate() {
            spoken.general.iter().filter(|name| !exact.contains(&(families[at], *name))).for_each(|name| claim(name, at));
        }

        let targets = spoken.iter().map(|spoken| spoken.target.clone()).collect();
        let mut phrases = Self { names, commands: HashMap::new(), twins: HashMap::new(), vocabulary: HashSet::new(), families, with_fillers: Vec::new(), targets, language, asks_to_fire: false };
        for (at, own) in spoken.iter().enumerate() {
            let family = phrases.families[at];
            if !phrases.of(at).is_empty() {
                continue;
            }
            let told_apart = own.exact.iter().chain(&own.general).find_map(|name| {
                let rivals = phrases.names.get(&(family, name.clone()))?;
                let hint = own.hints.iter().find(|hint| rivals.iter().all(|&rival| rival == at || !spoken[rival].hints.contains(hint)))?;
                Some(format!("{hint} {name}")).filter(|name| !phrases.names.contains_key(&(family, name.clone())))
            });
            let numbered = || {
                let name = own.exact.first().or(own.general.first()).filter(|_| own.kind.is_device())?;
                let at = phrases.names.get(&(family, name.clone()))?.iter().position(|&rival| rival == at)?;
                Some(format!("{name} {}", number(&(at + 1).to_string(), language)?)).filter(|name| !phrases.names.contains_key(&(family, name.clone())))
            };
            if let Some(name) = told_apart.or_else(numbered) {
                phrases.names.insert((family, name), vec![at]);
            }
        }
        for ((family, name), controls) in &phrases.names {
            for (at, (act, wording)) in wordings(&spoken[controls[0]], language).into_iter().enumerate() {
                if !wording.starts_with("{}") && (at < PICK.len() || !matches!(act, Act::Pick(_) | Act::Level(_))) {
                    phrases.with_fillers.extend(fillers(language).iter().map(|filler| wording.replace("{}", &format!("{filler} {name}"))));
                }
                let same = phrases.commands.entry(wording.replace("{}", name)).or_insert_with(|| (act, name.clone(), Vec::new()));
                let also_off = *family >= DEVICES && act == Act::Off && same.0 == Act::Off;
                if same.2.is_empty() || also_off {
                    same.2.extend(controls);
                }
            }
        }
        let shockers: Vec<usize> = (0..spoken.len()).filter(|&at| spoken[at].kind == Kind::Shocker && !(spoken[at].exact.is_empty() && spoken[at].general.is_empty())).collect();
        if !shockers.is_empty() && language == Language::English {
            phrases.commands.insert(SHOCK_ME.to_owned(), (Act::Fire, "a shocker".to_owned(), shockers));
        }
        for (act, line) in whole(language) {
            let words: Vec<&str> = line.split(' ').filter(|word| !fillers(language).contains(word)).collect();
            let command = (*act, String::new(), Vec::new());
            if *act == Act::Stop {
                phrases.commands.insert(words.join(" "), command);
            } else {
                phrases.commands.entry(words.join(" ")).or_insert(command);
            }
        }
        phrases.vocabulary = WORDS.iter().flat_map(|word| word.spoken(language)).flat_map(|line| line.split(' ')).map(str::to_owned).collect();
        for (line, command) in &phrases.commands {
            phrases.vocabulary.extend(line.split(' ').map(str::to_owned));
            let same = phrases.twins.entry(plain(line)).or_insert_with(|| Some(command.clone()));
            if same.as_ref().is_some_and(|same| (same.0, &same.2) != (command.0, &command.2)) {
                *same = None;
            }
        }
        phrases
    }

    pub fn asking_to_fire(self, asks_to_fire: bool) -> Self {
        Self { asks_to_fire, ..self }
    }

    pub fn of(&self, control: usize) -> Vec<&str> {
        let same = |other: usize| other == control || (self.families[other] == self.families[control] && !self.targets[control].is_empty() && self.targets[other] == self.targets[control]);
        let mut names: Vec<&str> = self.names.iter().filter(|(_, controls)| matches!(controls.as_slice(), [only] if same(*only))).map(|((_, name), _)| name.as_str()).collect();
        names.sort_unstable();
        names
    }

    pub fn grammar(&self, before: &str, known: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut lines = Vec::new();
        let decoys: HashSet<&str> = WORDS.iter().flat_map(|word| word.spoken(self.language)).filter(|name| !self.names.contains_key(&(0, (*name).to_owned())) && name.split(' ').all(known)).collect();
        for name in decoys {
            lines.extend(verbs(self.language).iter().map(|(_, verb)| format!("{before} {}", verb.replace("{}", name)).trim().to_owned()));
        }
        let whole = whole(self.language).iter().filter(|(_, line)| line.split(' ').all(known));
        lines.extend(whole.map(|(_, line)| format!("{before} {line}").trim().to_owned()));
        if self.commands.contains_key(SHOCK_ME) {
            for word in NOT_SHOCK.iter().filter(|word| known(word)) {
                lines.extend(["", "that ", "it "].map(|start| format!("{before} {start}{word} me").trim().to_owned()));
            }
            lines.extend(AFTER_SHOW_ME.iter().filter(|word| known(word)).map(|word| format!("{before} show me {word}").trim().to_owned()));
            let named = self.commands.keys().filter_map(|line| line.strip_prefix("fire ")).filter(|name| name.split(' ').all(known));
            lines.extend(named.flat_map(|name| NOT_FIRE.iter().filter(|word| known(word)).map(move |word| format!("{before} {word} {name}").trim().to_owned())));
        }
        if !before.is_empty() && self.language == Language::English {
            lines.extend(EVERYDAY.iter().filter(|word| known(word) && !before.split(' ').any(|own| own == **word)).map(|word| (*word).to_owned()));
        }
        let mut said: Vec<&String> = self.commands.keys().chain(&self.with_fillers).filter(|line| line.split(' ').all(known)).collect();
        said.sort_unstable();
        lines.extend(said.into_iter().map(|line| format!("{before} {line}").trim().to_owned()));
        lines
    }

    pub fn hear(&self, said: &[Token], wake: Option<&str>) -> Option<Heard> {
        let wake: Vec<&str> = wake.unwrap_or_default().split_whitespace().collect();
        let mut words: Vec<Token> = Vec::new();
        for token in said {
            let starts = words.len() >= wake.len() && words[words.len() - wake.len()..].iter().map(|token| token.word.as_str()).eq(wake.iter().copied());
            if starts && token.word == "mes" {
                words.push(Token { word: "mets".into(), confidence: token.confidence });
            } else if !fillers(self.language).contains(&token.word.as_str()) {
                words.push(token.clone());
            }
        }
        if self.asks_to_fire && words.len() > wake.len() {
            let (called, rest) = words.split_at(wake.len());
            let line = rest.iter().map(|token| token.word.as_str()).collect::<Vec<_>>().join(" ");
            let sure = called.iter().map(|token| token.word.as_str()).eq(wake.iter().copied()) && words.iter().all(|token| token.confidence >= MIN_TWIN_CONFIDENCE);
            if let Some((act, name, controls)) = self.commands.get(SHOCK_ME).filter(|_| sure && (line == SHOCK_ME || MAYBE_SHOCK.contains(&line.as_str()))) {
                return Some(Heard { act: *act, name: name.clone(), controls: controls.clone(), ends_cleanly: true });
            }
        }
        let longest = self.commands.keys().map(|command| command.split(' ').count()).max()?;

        (0..words.len()).find_map(|start| {
            let after = start + wake.len();
            if after >= words.len() || !words[start..after].iter().map(|token| token.word.as_str()).eq(wake.iter().copied()) {
                return None;
            }
            (after + 1..=words.len().min(after + longest)).rev().find_map(|end| {
                let command = words[after..end].iter().map(|token| token.word.as_str()).collect::<Vec<_>>().join(" ");
                let only = self.twins.get(&plain(&command))?.as_ref();
                let (act, name, controls) = only.or_else(|| self.commands.get(&command))?;
                let split = |word: &str| only.is_some() && self.vocabulary.contains(&twin(word)) || SOUNDS_LIKE.iter().any(|(name, _)| *name == word) || *act == Act::Level(100) && ["a", "one"].contains(&word);
                let needed = |token: &Token| if *act == Act::Stop || *act != Act::Fire && split(&token.word) { MIN_TWIN_CONFIDENCE } else { MIN_CONFIDENCE };
                let sure = words[start..end].iter().all(|token| token.confidence >= needed(token));
                sure.then(|| Heard {
                    act: *act,
                    name: name.clone(),
                    controls: controls.clone(),
                    ends_cleanly: words.get(end).is_none_or(|token| token.word == UNKNOWN) && !(*act == Act::Fire && wake.is_empty() && start > 0)
                })
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spoken(exact: &[&str], general: &[&str]) -> Spoken {
        let own = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        Spoken { exact: own(exact), general: own(general), ..Default::default() }
    }

    fn said(text: &str) -> Vec<Token> {
        text.split(' ').map(|word| Token { word: word.into(), confidence: 1.0 }).collect()
    }

    fn wardrobe() -> Phrases {
        Phrases::new(&[spoken(&["pants"], &["trousers"]), spoken(&["hoodie one"], &["hoodie"]), spoken(&["hoodie two"], &["hoodie"]), spoken(&["white pants"], &["pants"])], Language::English)
    }

    #[test]
    fn a_command_needs_the_wake_word_right_before_it() {
        let phrases = wardrobe();
        let heard = phrases.hear(&said("toolkit turn off my pants"), Some("toolkit")).unwrap();
        assert_eq!((heard.act, heard.controls, heard.ends_cleanly), (Act::Off, vec![0], true));
        assert_eq!(phrases.hear(&said("turn off pants"), Some("toolkit")), None);
        assert_eq!(phrases.hear(&said("toolkit [unk] turn off pants"), Some("toolkit")), None);
        assert!(phrases.hear(&said("turn off pants"), None).is_some());
        assert!(phrases.hear(&said("hey claude pants on"), Some("hey claude")).is_some());
    }

    #[test]
    fn a_request_is_answered_in_both_languages() {
        for (language, yes, no) in [(Language::English, "accept", "refuse"), (Language::French, "accepte", "refuse")] {
            let phrases = Phrases::new(&[], language);
            let act = |line: &str| phrases.hear(&said(&format!("toolkit {line}")), Some("toolkit")).map(|heard| (heard.act, heard.ends_cleanly));
            assert_eq!(act(yes), Some((Act::Accept, true)));
            assert_eq!(act(no), Some((Act::Refuse, true)));
            assert_eq!(act(&format!("{yes} toolkit")), Some((Act::Accept, false)));
            assert!(phrases.hear(&said(yes), Some("toolkit")).is_none());
            assert!(phrases.grammar("toolkit", &|_| true).contains(&format!("toolkit {yes}")));
        }
    }

    #[test]
    fn talk_around_a_command_is_skipped_and_noted() {
        let phrases = wardrobe();
        assert!(phrases.hear(&said("[unk] on toolkit pants off [unk]"), Some("toolkit")).unwrap().ends_cleanly);
        assert!(!phrases.hear(&said("toolkit pants off hoodie"), Some("toolkit")).unwrap().ends_cleanly);
    }

    #[test]
    fn an_exact_name_wins_and_a_shared_one_names_them_all() {
        let phrases = wardrobe();
        assert_eq!(phrases.hear(&said("pants off"), None).unwrap().controls, [0]);
        assert_eq!(phrases.hear(&said("white pants off"), None).unwrap().controls, [3]);
        assert_eq!(phrases.hear(&said("hoodie off"), None).unwrap().controls, [1, 2]);
        assert_eq!(phrases.of(1), ["hoodie one"]);
    }

    #[test]
    fn a_name_you_chose_is_taken_from_the_others() {
        let yours = Spoken { chosen: true, ..spoken(&["boots"], &[]) };
        let phrases = Phrases::new(&[spoken(&["boots", "shoes"], &[]), yours, spoken(&[], &["boots"])], Language::English);
        assert_eq!(phrases.hear(&said("boots on"), None).unwrap().controls, [1]);
        assert_eq!(phrases.of(0), ["shoes"]);
    }

    #[test]
    fn options_sliders_and_presets_have_their_own_wordings() {
        let of = |name: &str, kind: Kind, options: &[&str]| Spoken { kind, options: options.iter().map(|option| vec![(*option).to_owned()]).collect(), ..spoken(&[name], &[]) };
        let boots = of("boots", Kind::Options(vec!["Off".into(), "Style 1".into(), "Style 2".into()]), &["off", "style one", "style two"]);
        let phrases = Phrases::new(&[boots, of("tail", Kind::Slider, &[]), of("tail", Kind::Toggle, &[]), of("bikini", Kind::Preset, &[]), of("bikini", Kind::Toggle, &[])], Language::English);
        let heard = |text: &str| phrases.hear(&said(text), None).map(|heard| (heard.act, heard.controls));
        assert_eq!(heard("set my boots to style one"), Some((Act::Pick(1), vec![0])));
        assert_eq!(heard("next boots"), Some((Act::Next, vec![0])));
        assert_eq!(heard("take off my boots"), Some((Act::Off, vec![0])));
        assert_eq!(heard("boots on"), None);
        assert_eq!(heard("boots style to"), Some((Act::Pick(2), vec![0])));
        assert_eq!(heard("tail fifty percent"), Some((Act::Level(50), vec![1])));
        assert_eq!(heard("set tail to a hundred"), Some((Act::Level(100), vec![1])));
        assert_eq!(heard("set tail to hundred percent"), Some((Act::Level(100), vec![1])));
        assert_eq!(heard("tail off"), Some((Act::Off, vec![2])));
        assert_eq!(heard("wear bikini"), Some((Act::On, vec![4])));
        assert_eq!(heard("load bikini"), Some((Act::Load, vec![3])));
        assert!(phrases.grammar("toolkit", &|_| true).contains(&"toolkit set my tail to zero".to_owned()));
    }

    #[test]
    fn toys_patterns_and_shockers_have_their_own_wordings() {
        let of = |name: &str, kind: Kind, options: &[&str]| Spoken { kind, options: options.iter().map(|option| vec![(*option).to_owned()]).collect(), ..spoken(&[name], &[]) };
        let all = [of("plug", Kind::Toggle, &[]), of("plug", Kind::Toy, &[]), of("plug", Kind::Patterns(vec!["Wave".into()]), &["wave"]), of("leg", Kind::Shocker, &[])];
        let phrases = Phrases::new(&all, Language::English);
        let heard = |text: &str| phrases.hear(&said(text), Some("toolkit")).map(|heard| (heard.act, heard.controls));
        assert_eq!(heard("toolkit set my plug to fifty percent"), Some((Act::Level(50), vec![1])));
        assert_eq!(heard("toolkit play wave on my plug"), Some((Act::Pick(0), vec![2])));
        assert_eq!(heard("toolkit turn on plug"), Some((Act::On, vec![0])), "the avatar's own plug, not the toy");
        assert_eq!(heard("toolkit plug off"), Some((Act::Off, vec![0, 1, 2])), "off reaches everything with that name");
        assert_eq!(heard("toolkit stop plug"), Some((Act::Off, vec![1, 2])));
        assert_eq!(heard("toolkit fire leg"), Some((Act::Fire, vec![3])));
        assert_eq!(heard("toolkit shock me"), Some((Act::Fire, vec![3])));
        assert_eq!(heard("toolkit leg on"), None);
        let grammar = phrases.grammar("toolkit", &|word| word != "chalk");
        for decoy in ["toolkit show me", "toolkit that shocked me", "toolkit fired leg"] {
            assert!(grammar.contains(&decoy.to_owned()) && heard(decoy).is_none(), "{decoy}");
        }
        assert!(!grammar.contains(&"toolkit chalk me".to_owned()) && !wardrobe().grammar("toolkit", &|_| true).contains(&"toolkit show me".to_owned()));
        assert_eq!(wardrobe().hear(&said("toolkit shock me"), Some("toolkit")), None);
        let left_out = Phrases::new(&[Spoken { kind: Kind::Shocker, ..Default::default() }], Language::English);
        assert_eq!(left_out.hear(&said("shock me"), None), None);
    }

    #[test]
    fn stopping_forgives_a_mumble_and_firing_doesnt() {
        let phrases = Phrases::new(&[Spoken { kind: Kind::Shocker, ..spoken(&["leg"], &[]) }], Language::English);
        let act = |text: &str, confidence| phrases.hear(&said(text).into_iter().map(|token| Token { confidence, ..token }).collect::<Vec<_>>(), None).map(|heard| heard.act);
        assert_eq!(act("stop everything", 0.5), Some(Act::Stop));
        let everything = Phrases::new(&[Spoken { kind: Kind::Toy, ..spoken(&["everything"], &[]) }], Language::English);
        assert_eq!(everything.hear(&said("stop everything"), None).unwrap().act, Act::Stop);
        assert_eq!(act("fire legs", 1.0), Some(Act::Fire));
        assert_eq!(act("fire legs", 0.7), None);
        assert!(phrases.hear(&said("fire leg"), None).unwrap().ends_cleanly);
        assert!(!phrases.hear(&said("[unk] fire leg"), None).unwrap().ends_cleanly);
        assert!(!phrases.hear(&said("fire leg leg"), None).unwrap().ends_cleanly);
    }

    #[test]
    fn an_unsure_shock_me_only_counts_when_it_asks_first() {
        let phrases = |asks| Phrases::new(&[Spoken { kind: Kind::Shocker, ..spoken(&["leg"], &[]) }], Language::English).asking_to_fire(asks);
        let hears = |asks, text: &str, confidence| phrases(asks).hear(&said(text).into_iter().map(|token| Token { confidence, ..token }).collect::<Vec<_>>(), Some("hey claude")).is_some();
        assert!(hears(true, "hey claude shock me", 0.6) && !hears(false, "hey claude shock me", 0.6));
        assert!(hears(true, "hey claude show me", 1.0) && !hears(false, "hey claude show me", 1.0));
        assert!(!hears(true, "hey claude shock me", 0.4));
        assert!(!hears(true, "hey claude show me [unk]", 1.0) && !hears(true, "hey claude show me your", 1.0));
        assert!(!hears(true, "show me", 1.0) && !hears(true, "hey claude fire leg", 0.6));
        assert!(wardrobe().asking_to_fire(true).hear(&said("toolkit show me"), Some("toolkit")).is_none());
    }

    #[test]
    fn devices_that_share_a_name_are_numbered() {
        let shocker = || Spoken { kind: Kind::Shocker, ..spoken(&["open shock"], &[]) };
        let phrases = Phrases::new(&[shocker(), shocker()], Language::English);
        assert_eq!((phrases.of(0), phrases.of(1)), (vec!["open shock one"], vec!["open shock two"]));
        assert_eq!(phrases.hear(&said("fire open shock two"), None).unwrap().controls, [1]);
        assert_eq!(phrases.hear(&said("fire open shock"), None).unwrap().controls, [0, 1]);
    }

    #[test]
    fn whole_commands_need_no_control() {
        let act = |text: &str| wardrobe().hear(&said(text), Some("toolkit")).map(|heard| (heard.act, heard.ends_cleanly));
        assert_eq!(act("toolkit get me naked"), Some((Act::Naked, true)));
        assert_eq!(act("toolkit take off all my clothes"), Some((Act::Naked, true)));
        assert_eq!(act("toolkit get naked pants"), Some((Act::Naked, false)));
        assert_eq!(act("toolkit put my clothes back on"), Some((Act::Dressed, true)));
        assert_eq!(act("get me naked"), None);
        assert!(wardrobe().grammar("toolkit", &|word| word != "naked").iter().all(|line| !line.contains("naked")));
    }

    #[test]
    fn a_clash_borrows_a_word_and_twins_dont_clash() {
        let named = |hint: &str, target: &str| Spoken { hints: vec![hint.into()], target: target.into(), ..spoken(&["harness"], &[]) };
        let phrases = Phrases::new(&[named("summer", "/a"), named("winter", "/b")], Language::English);
        assert_eq!((phrases.of(0), phrases.of(1)), (vec!["summer harness"], vec!["winter harness"]));
        let twins = Phrases::new(&[named("summer", "/a"), named("winter", "/a")], Language::English);
        assert_eq!((twins.of(0), twins.of(1)), (vec!["harness"], vec!["harness"]));
    }

    #[test]
    fn a_word_torn_between_two_forms_still_counts_when_only_one_command_fits() {
        let torn = |text: &str, unsure: &str, confidence| said(text).into_iter().map(|token| Token { confidence: if token.word == unsure { confidence } else { 1.0 }, ..token }).collect::<Vec<_>>();
        let phrases = Phrases::new(&[spoken(&["horn size", "horns"], &[]), spoken(&["ring"], &[]), spoken(&["rings"], &[]), spoken(&["pants"], &[])], Language::English);
        let heard = |words: Vec<Token>| phrases.hear(&words, None).map(|heard| heard.controls);
        assert_eq!(heard(torn("horns size off", "horns", 0.6)), Some(vec![0]));
        assert_eq!(heard(torn("horns size off", "horns", 0.4)), None);
        assert_eq!(heard(torn("rings off", "rings", 0.6)), None);
        assert_eq!(heard(torn("rings off", "rings", 0.9)), Some(vec![2]));
        assert_eq!(heard(torn("pants off", "pants", 0.6)), None);
    }

    #[test]
    fn an_unsure_word_isnt_a_command() {
        let mut words = said("toolkit pants off");
        words[1].confidence = 0.4;
        assert_eq!(wardrobe().hear(&words, Some("toolkit")), None);
    }

    #[test]
    fn mes_right_after_the_wake_word_is_mets() {
        let phrases = Phrases::new(&[spoken(&["pantalon"], &[])], Language::French);
        assert_eq!(phrases.hear(&said("toolkit mes mon pantalon"), Some("toolkit")).unwrap().act, Act::On);
        assert_eq!(phrases.hear(&said("toolkit enlève mes pantalon"), Some("toolkit")).unwrap().act, Act::Off);
    }

    #[test]
    fn the_grammar_has_every_wording() {
        let lines = Phrases::new(&[spoken(&["pantalon"], &[])], Language::French).grammar("toolkit", &|word| word != "culotte");
        assert!(lines.contains(&"toolkit enlève le pantalon".to_owned()) && lines.contains(&"toolkit active pantalon".to_owned()));
        assert!(lines.contains(&"toolkit enlève manteau".to_owned()) && !lines.contains(&"toolkit enlève culotte".to_owned()));
    }

    #[test]
    fn a_name_heard_through_sound_alikes_needs_less_certainty_but_not_to_fire() {
        let sure = |name: &str, kind: Kind, line: &str, confidence: f32| {
            let words: Vec<Token> = said(line).into_iter().map(|token| if token.word == name { Token { confidence, ..token } } else { token }).collect();
            Phrases::new(&[Spoken { kind, ..spoken(&[name], &[]) }], Language::English).hear(&words, None).is_some()
        };
        assert!(sure("domi", Kind::Toy, "turn on domi", 0.5));
        assert!(!sure("domi", Kind::Toy, "turn on domi", 0.4));
        assert!(!sure("hush", Kind::Toy, "turn on hush", 0.5));
        assert!(!sure("domi", Kind::Shocker, "fire domi", 0.5) && sure("domi", Kind::Shocker, "fire domi", 0.9));
    }

    #[test]
    fn everyday_words_are_there_to_be_heard_instead_of_the_wake_word() {
        let phrases = Phrases::new(&[spoken(&["pants"], &[])], Language::English);
        let has = |before: &str, line: &str| phrases.grammar(before, &|_| true).contains(&line.to_owned());
        assert!(has("toolkit", "took") && has("hey claude", "cloud"));
        assert!(!has("hey claude", "hey") && !has("", "took"));
        assert_eq!(phrases.hear(&said("so toolkit pants off"), Some("toolkit")).map(|heard| heard.act), Some(Act::Off));
    }

    #[test]
    fn a_or_one_hundred_is_the_same_level() {
        let phrases = Phrases::new(&[Spoken { kind: Kind::Toy, ..spoken(&["hush"], &[]) }], Language::English);
        let heard = |line: &str, unsure: &str| {
            let words: Vec<Token> = said(line).into_iter().map(|token| if token.word == unsure { Token { confidence: 0.5, ..token } } else { token }).collect();
            phrases.hear(&words, None).map(|heard| heard.act)
        };
        assert_eq!(heard("hush a hundred", "a"), Some(Act::Level(100)));
        assert_eq!(heard("hush one hundred percent", "one"), Some(Act::Level(100)));
        assert_eq!(heard("hush a hundred", "hundred"), None);
    }
}
