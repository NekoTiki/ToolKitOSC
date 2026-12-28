use std::collections::{HashMap, HashSet};

use super::names::Spoken;
use super::words::{Language, WORDS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    On,
    Off,
    Toggle,
    Naked,
    Dressed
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
        Language::French => &[]
    }
}

fn fillers(language: Language) -> &'static [&'static str] {
    match language {
        Language::English => &["my", "the"],
        Language::French => &["le", "la", "les", "mon", "ma", "mes"]
    }
}

#[derive(Default)]
pub struct Phrases {
    names: HashMap<String, Vec<usize>>,
    commands: HashMap<String, (Act, String)>,
    targets: Vec<String>,
    language: Language
}

impl Phrases {
    pub fn new(spoken: &[Spoken], language: Language) -> Self {
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        let mut claim = |name: &str, at: usize| {
            let controls = names.entry(name.to_owned()).or_default();
            let twin = controls.iter().any(|&other| !spoken[at].target.is_empty() && spoken[other].target == spoken[at].target);
            if !twin {
                controls.push(at);
            }
        };
        let chosen: HashSet<&String> = spoken.iter().filter(|spoken| spoken.chosen).flat_map(|spoken| &spoken.exact).collect();
        for (at, spoken) in spoken.iter().enumerate() {
            spoken.exact.iter().filter(|name| spoken.chosen || !chosen.contains(name)).for_each(|name| claim(name, at));
        }
        let exact: HashSet<&String> = spoken.iter().flat_map(|spoken| &spoken.exact).collect();
        for (at, spoken) in spoken.iter().enumerate() {
            spoken.general.iter().filter(|name| !exact.contains(name)).for_each(|name| claim(name, at));
        }

        let mut phrases = Self { names, commands: HashMap::new(), targets: spoken.iter().map(|spoken| spoken.target.clone()).collect(), language };
        for (at, own) in spoken.iter().enumerate() {
            if !phrases.of(at).is_empty() {
                continue;
            }
            let told_apart = own.exact.iter().chain(&own.general).find_map(|name| {
                let rivals = phrases.names.get(name)?;
                let hint = own.hints.iter().find(|hint| rivals.iter().all(|&rival| rival == at || !spoken[rival].hints.contains(hint)))?;
                Some(format!("{hint} {name}")).filter(|name| !phrases.names.contains_key(name))
            });
            if let Some(name) = told_apart {
                phrases.names.insert(name, vec![at]);
            }
        }
        phrases.commands = phrases
            .names
            .keys()
            .flat_map(|name| verbs(language).iter().map(move |(act, verb)| (verb.replace("{}", name), (*act, name.clone()))))
            .collect();
        for (act, line) in whole(language) {
            let words: Vec<&str> = line.split(' ').filter(|word| !fillers(language).contains(word)).collect();
            phrases.commands.entry(words.join(" ")).or_insert_with(|| (*act, String::new()));
        }
        phrases
    }

    pub fn of(&self, control: usize) -> Vec<&str> {
        let same = |other: usize| other == control || (!self.targets[control].is_empty() && self.targets[other] == self.targets[control]);
        let mut names: Vec<&str> = self.names.iter().filter(|(_, controls)| matches!(controls.as_slice(), [only] if same(*only))).map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        names
    }

    pub fn grammar(&self, before: &str, known: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut lines = Vec::new();
        let decoys: HashSet<&str> = WORDS.iter().flat_map(|word| word.spoken(self.language)).filter(|name| !self.names.contains_key(*name) && name.split(' ').all(known)).collect();
        for name in decoys {
            lines.extend(verbs(self.language).iter().map(|(_, verb)| format!("{before} {}", verb.replace("{}", name)).trim().to_owned()));
        }
        let whole = whole(self.language).iter().filter(|(_, line)| line.split(' ').all(known));
        lines.extend(whole.map(|(_, line)| format!("{before} {line}").trim().to_owned()));
        for name in self.names.keys() {
            for (_, verb) in verbs(self.language) {
                let command = verb.replace("{}", name);
                lines.push(format!("{before} {command}").trim().to_owned());
                if !verb.starts_with("{}") {
                    lines.extend(fillers(self.language).iter().map(|filler| format!("{before} {}", verb.replace("{}", &format!("{filler} {name}"))).trim().to_owned()));
                }
            }
        }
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
        let longest = self.commands.keys().map(|command| command.split(' ').count()).max()?;

        (0..words.len()).find_map(|start| {
            let after = start + wake.len();
            if after >= words.len() || !words[start..after].iter().map(|token| token.word.as_str()).eq(wake.iter().copied()) {
                return None;
            }
            (after + 1..=words.len().min(after + longest)).rev().find_map(|end| {
                let command = words[after..end].iter().map(|token| token.word.as_str()).collect::<Vec<_>>().join(" ");
                let (act, name) = self.commands.get(&command)?;
                let sure = words[start..end].iter().all(|token| token.confidence >= MIN_CONFIDENCE);
                sure.then(|| Heard {
                    act: *act,
                    name: name.clone(),
                    controls: self.names.get(name).cloned().unwrap_or_default(),
                    ends_cleanly: words.get(end).is_none_or(|token| token.word == UNKNOWN)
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
}
