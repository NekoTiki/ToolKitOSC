use serde::Serialize;

use super::words::{number, Category, Language, Word, NEGATIONS, NOISE, SETTINGS, TRANSLATIONS, WEAK, WORDS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Clue {
    Name,
    Parameter,
    Icon,
    Group,
    Nothing
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Kind {
    #[default]
    Toggle,
    Options(Vec<String>),
    Slider,
    Preset,
    Toy,
    Patterns(Vec<String>),
    Shocker
}

impl Kind {
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Toggle => "toggle",
            Kind::Options(_) => "options",
            Kind::Slider => "slider",
            Kind::Preset => "preset",
            Kind::Toy => "toy",
            Kind::Patterns(_) => "pattern",
            Kind::Shocker => "shocker"
        }
    }

    pub fn is_device(&self) -> bool {
        matches!(self, Kind::Toy | Kind::Patterns(_) | Kind::Shocker)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Control {
    pub name: String,
    pub group: String,
    pub icon: String,
    pub parameters: Vec<String>,
    pub kind: Kind
}

#[derive(Clone)]
pub struct Guess {
    pub category: Category,
    pub clue: Clue,
    pub reversed: bool,
    pub tokens: Vec<String>,
    head: Option<Match>
}

#[derive(Clone, Copy)]
struct Match {
    start: usize,
    len: usize,
    word: &'static Word
}

pub fn tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut last: Option<char> = None;
    let chars: Vec<char> = text.chars().collect();
    for (at, &c) in chars.iter().enumerate() {
        if c.is_alphanumeric() {
            let starts = match last {
                None => true,
                Some(before) if before.is_numeric() != c.is_numeric() => true,
                Some(before) if c.is_uppercase() => before.is_lowercase() || chars.get(at + 1).is_some_and(|next| next.is_lowercase()),
                Some(_) => false
            };
            if starts {
                tokens.push(String::new());
            }
            if let Some(token) = tokens.last_mut() {
                token.extend(c.to_lowercase());
            }
            last = Some(c);
        } else if c != '\'' {
            last = None;
        }
    }
    tokens
}

fn matches(tokens: &[String]) -> Vec<Match> {
    let mut found = Vec::new();
    let mut start = 0;
    while start < tokens.len() {
        let best = WORDS
            .iter()
            .flat_map(|word| word.keys().map(move |key| (word, key)))
            .filter_map(|(word, key)| {
                let len = key.split(' ').count();
                let same = tokens.len() >= start + len && key.split(' ').eq(tokens[start..start + len].iter().map(String::as_str));
                same.then_some(Match { start, len, word })
            })
            .max_by_key(|found| found.len);
        start += best.map_or(1, |found| found.len);
        found.extend(best);
    }
    let weak = |found: &Match| found.len == 1 && WEAK.contains(&tokens[found.start].as_str());
    if found.iter().any(|found| !weak(found)) {
        found.retain(|found| !weak(found));
    }
    found
}

fn category(found: &[Match]) -> Option<Category> {
    [Category::Intimate, Category::Clothing]
        .into_iter()
        .find(|wanted| found.iter().any(|found| found.word.category == *wanted))
        .or_else(|| found.last().map(|found| found.word.category))
}

fn has(tokens: &[String], list: &[&str]) -> bool {
    tokens.iter().any(|token| list.contains(&token.as_str()))
}

fn without(tokens: Vec<String>, list: &[&str]) -> Vec<String> {
    let kept: Vec<String> = tokens.iter().filter(|token| !list.contains(&token.as_str())).cloned().collect();
    if kept.is_empty() {
        tokens
    } else {
        kept
    }
}

pub fn guess(control: &Control) -> Guess {
    let mut words = without(tokens(&control.name), NOISE);
    let negated = |word: Option<&String>| word.is_some_and(|word| NEGATIONS.contains(&word.as_str()));
    let reversed = control.kind == Kind::Toggle && words.len() > 1 && (negated(words.first()) || negated(words.last()));
    if reversed {
        words = without(words, NEGATIONS);
    }

    let found = matches(&words);
    if has(&words, SETTINGS) {
        return Guess { category: Category::Other, clue: Clue::Name, reversed, head: found.last().copied(), tokens: words };
    }
    if let Some(category) = category(&found) {
        return Guess { category, clue: Clue::Name, reversed, head: found.last().copied(), tokens: words };
    }

    let last_segment = |address: &String| tokens(address.rsplit('/').next().unwrap_or_default());
    let hints = [
        (Clue::Parameter, control.parameters.iter().flat_map(last_segment).collect::<Vec<_>>()),
        (Clue::Icon, tokens(control.icon.rsplit(':').next().unwrap_or_default())),
        (Clue::Group, tokens(&control.group))
    ]
    .map(|(clue, tokens)| (clue, category(&matches(&tokens))));
    let clothing = hints.iter().find(|(_, category)| *category == Some(Category::Clothing));
    let (clue, category) = match clothing.or_else(|| hints[..2].iter().find(|(_, category)| category.is_some())) {
        Some((clue, Some(category))) => (*clue, *category),
        _ => (Clue::Nothing, Category::Other)
    };
    Guess { category, clue, reversed, head: None, tokens: words }
}

fn say(tokens: &[String], language: Language) -> Vec<String> {
    let translate = |token: &String| match language {
        Language::English => token.clone(),
        Language::French => TRANSLATIONS.iter().find(|(english, _)| english == token).map_or_else(|| token.clone(), |(_, french)| (*french).to_owned())
    };
    tokens.iter().flat_map(|token| number(token, language).map_or_else(|| translate(token), str::to_owned).split(' ').map(str::to_owned).collect::<Vec<_>>()).collect()
}

#[derive(Default)]
pub struct Spoken {
    pub exact: Vec<String>,
    pub general: Vec<String>,
    pub hints: Vec<String>,
    pub target: String,
    pub chosen: bool,
    pub kind: Kind,
    pub options: Vec<Vec<String>>
}

impl Spoken {
    pub fn with_kind(self, control: &Control, language: Language, known: &dyn Fn(&str) -> bool) -> Self {
        let (Kind::Options(names) | Kind::Patterns(names)) = &control.kind else {
            return Self { kind: control.kind.clone(), ..self };
        };
        let own = tokens(&control.name);
        let options = names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let all = tokens(name);
                let rest: Vec<String> = all.iter().filter(|token| !own.contains(token)).cloned().collect();
                let mut said: Vec<String> = Vec::new();
                for tokens in [all, rest] {
                    let words: Vec<String> = say(&tokens, language).into_iter().filter(|word| known(word) && !["my", "the"].contains(&word.as_str())).collect();
                    let name = words.join(" ");
                    if !name.is_empty() && !said.contains(&name) {
                        said.push(name);
                    }
                }
                if said.is_empty() {
                    said.extend(number(&(at + 1).to_string(), language).map(str::to_owned));
                }
                said
            })
            .collect();
        Self { kind: control.kind.clone(), options, ..self }
    }

    fn add(&mut self, words: Vec<String>, exact: bool, known: &dyn Fn(&str) -> bool) {
        let said: Vec<&str> = words.iter().map(String::as_str).filter(|word| known(word)).collect();
        if !said.iter().any(|word| word.chars().count() > 2) {
            return;
        }
        let name = said.join(" ");
        if self.exact.contains(&name) || self.general.contains(&name) {
            return;
        }
        if exact && said.len() == words.len() {
            self.exact.push(name);
        } else {
            self.general.push(name);
        }
    }
}

pub fn spoken(control: &Control, guess: &Guess, language: Language, known: &dyn Fn(&str) -> bool) -> Spoken {
    let places = control.parameters.iter().map(String::as_str).chain([control.group.as_str()]).flat_map(tokens);
    let hints = places.filter(|word| word.chars().count() > 2 && known(word) && !guess.tokens.contains(word) && !NOISE.contains(&word.as_str())).collect();
    let mut spoken = Spoken { hints, target: control.parameters.join(" "), ..Default::default() };

    let Some(head) = guess.head else {
        spoken.add(say(&guess.tokens, language), true, known);
        return spoken;
    };
    if language == Language::English {
        spoken.add(say(&guess.tokens, language), true, known);
    }
    let before = say(&guess.tokens[..head.start], language);
    let after = say(&guess.tokens[head.start + head.len..], language);
    let forms: Vec<Vec<String>> = head.word.spoken(language).map(|form| form.split(' ').map(str::to_owned).collect()).collect();
    for (at, form) in forms.iter().enumerate() {
        let words = match language {
            Language::English => [&before, form, &after],
            Language::French => [form, &before, &after]
        };
        spoken.add(words.into_iter().flatten().cloned().collect(), language == Language::French && at == 0, known);
    }
    if guess.category != Category::Other {
        for form in forms {
            spoken.add(form, false, known);
        }
    }
    spoken
}

pub fn chosen(names: &[String], control: &Control, language: Language, known: &dyn Fn(&str) -> bool) -> (Spoken, Vec<String>) {
    let mut spoken = Spoken { target: control.parameters.join(" "), chosen: true, ..Default::default() };
    let mut unknown = Vec::new();
    for name in names {
        let words = say(&tokens(name), language);
        let missing: Vec<String> = words.iter().filter(|word| !known(word)).cloned().collect();
        if missing.is_empty() && !words.is_empty() {
            spoken.exact.push(words.join(" "));
        }
        unknown.extend(missing);
    }
    (spoken, unknown)
}

const BARE: &[&str] = &["off", "none", "nothing", "no", "empty", "bare", "disabled", "hidden", "hide", "remove", "removed", "without", "topless", "bottomless", "nude", "naked", "naky"];
const UNDERWEAR: &[&str] = &["underwear", "lingerie", "panties", "undies"];

pub fn off_option(names: &[String]) -> Option<usize> {
    names.iter().position(|name| tokens(name).first().is_some_and(|first| BARE.contains(&first.as_str())))
}

pub fn exposes(category: Category, option: &str) -> bool {
    let words = tokens(option);
    let bare = has(&words, BARE);
    match category {
        Category::Clothing => bare || has(&words, UNDERWEAR) || words.iter().all(|word| word.parse::<f64>().is_ok()),
        Category::Intimate => !bare,
        _ => self::category(&matches(&words)) == Some(Category::Intimate)
    }
}

pub fn undresses(category: Category, on: bool) -> bool {
    match category {
        Category::Clothing => !on,
        Category::Intimate => on,
        _ => false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toggle(name: &str, group: &str, icon: &str) -> Guess {
        guess(&Control { name: name.into(), group: group.into(), icon: icon.into(), ..Default::default() })
    }

    #[test]
    fn names_split_into_words() {
        assert_eq!(tokens("KemonoTop_v2 (Left)"), ["kemono", "top", "v", "2", "left"]);
        assert_eq!(tokens("NSFWSlide"), ["nsfw", "slide"]);
    }

    #[test]
    fn a_clear_name_wins_over_the_group() {
        let choker = toggle("Choker", "Clothing", "");
        assert_eq!((choker.category, choker.clue), (Category::Accessory, Clue::Name));
        assert_eq!(toggle("White thigh highs", "Accessories", "").category, Category::Clothing);
        assert_eq!(toggle("Ears top", "Other", "").category, Category::Body);
    }

    #[test]
    fn an_unclear_name_takes_the_other_clues() {
        let shirt = toggle("Kemono v2", "Stuff", "icon-park-solid:t-shirt");
        assert_eq!((shirt.category, shirt.clue), (Category::Clothing, Clue::Icon));
        let group = toggle("Nightgroin", "Clothing", "game-icons:tattoo");
        assert_eq!((group.category, group.clue), (Category::Clothing, Clue::Group));
        assert_eq!(toggle("Scanner", "Effects", "").clue, Clue::Nothing);
    }

    #[test]
    fn a_colour_of_clothes_isnt_clothes() {
        assert_eq!(toggle("Hoodie Hue", "Colors", "").category, Category::Other);
        assert_eq!(toggle("Transparent Skirt", "Hair & Outfit", "").category, Category::Clothing);
    }

    #[test]
    fn only_a_name_that_says_so_is_reversed() {
        let hidden = toggle("Hide Pants", "", "");
        assert!(hidden.reversed);
        assert_eq!(hidden.tokens, ["pants"]);
        assert!(toggle("Tail Off", "", "").reversed);
        assert!(!toggle("Nose Boop", "", "").reversed);
    }

    #[test]
    fn unknown_words_are_left_out_of_what_you_say() {
        let known = |word: &str| word != "kemono";
        let say = |name: &str, language| {
            let control = Control { name: name.into(), ..Default::default() };
            let spoken = spoken(&control, &guess(&control), language, &known);
            (spoken.exact, spoken.general)
        };
        let none: Vec<String> = Vec::new();
        assert_eq!(say("Kemono Pants 2", Language::English), (none.clone(), vec!["pants two".to_owned(), "trousers two".into(), "pants".into(), "trousers".into()]));
        assert_eq!(say("White Pants", Language::French), (vec!["pantalon blanc".to_owned()], vec!["pantalon".to_owned()]));
        assert_eq!(say("Kemono", Language::English), (none.clone(), none));
    }

    #[test]
    fn a_name_you_chose_is_used_only_when_every_word_is_known() {
        let known = |word: &str| word != "kemono";
        let names = ["Kemono boots".to_owned(), "Winter-Boots 2".into(), " ".into()];
        let (spoken, unknown) = chosen(&names, &Control::default(), Language::English, &known);
        assert_eq!((spoken.exact, unknown), (vec!["winter boots two".to_owned()], vec!["kemono".to_owned()]));
    }

    #[test]
    fn options_are_said_with_or_without_the_controls_own_words() {
        let kind = Kind::Options(vec!["Hair 1".into(), "The Long One".into(), "".into(), "Zzyx".into()]);
        let control = Control { name: "Hair Style".into(), kind, ..Default::default() };
        let said = Spoken::default().with_kind(&control, Language::English, &|word| word != "zzyx");
        assert_eq!(said.options, [vec!["hair one", "one"], vec!["long one"], vec!["three"], vec!["four"]]);
    }

    #[test]
    fn an_option_that_shows_more_is_known_by_its_name() {
        let shows = |category, names: &[&str]| names.iter().map(|name| exposes(category, name)).collect::<Vec<_>>();
        assert_eq!(shows(Category::Clothing, &["Off", "Naky", "0", "", "Lingerie", "Style 1", "Skirt"]), [true, true, true, true, true, false, false]);
        assert_eq!(shows(Category::Intimate, &["Off", "Style 1"]), [false, true]);
        assert_eq!(shows(Category::Other, &["Naked", "Off", "Party"]), [true, false, false]);
        assert_eq!(off_option(&["Style 1".into(), "Off".into()]), Some(1));
        assert_eq!(off_option(&["Lace with no straps".into()]), None);
    }

    #[test]
    fn taking_clothes_off_or_showing_more_undresses() {
        assert!(undresses(Category::Clothing, false) && undresses(Category::Intimate, true));
        assert!(!undresses(Category::Clothing, true) && !undresses(Category::Accessory, false));
    }
}
