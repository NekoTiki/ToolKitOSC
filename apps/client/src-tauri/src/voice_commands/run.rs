use std::collections::HashSet;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::devices::{self, Answer};
use super::model::Undress;
use super::names::{exposes, guess, off_option, undresses, Control, Guess, Kind};
use super::phrases::{Act, Heard};
use super::words::Category;
use super::{show, Last, Outcome, RECENT};
use crate::instance::Access;
use crate::state::AppState;

pub const PRESETS: &str = "presets";
const SAME: f64 = 0.005;
const NAMES: usize = 3;

type Write = (String, Value);
pub type Taken = Vec<Write>;

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub group_id: String,
    pub control_id: String,
    pub control: Control,
    pub options: Vec<Vec<Write>>
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

pub fn targets(groups: &[Value]) -> Vec<Target> {
    let mut targets = Vec::new();
    for group in groups {
        for control in group.get("controls").and_then(Value::as_array).into_iter().flatten() {
            let (kind, count) = match control.get("type").and_then(Value::as_str) {
                Some("boolean" | "boolean-group") => (Kind::Toggle, 0),
                Some("slider") => (Kind::Slider, 0),
                Some(kind @ ("enum" | "step-enum" | "boolean-enum")) => {
                    let options = control.get(if kind == "boolean-enum" { "inputs" } else { "options" }).and_then(Value::as_array);
                    let names: Vec<String> = options.into_iter().flatten().map(|option| text(option, "name")).collect();
                    let count = names.len();
                    (Kind::Options(names), count)
                }
                Some("intiface-toy") => (Kind::Toy, 0),
                Some("intiface-pattern") => {
                    let patterns = control.get("allowedPatterns").and_then(Value::as_array);
                    (Kind::Patterns(patterns.into_iter().flatten().map(|pattern| text(pattern, "name")).collect()), 0)
                }
                Some(kind) if crate::openshock::is_shocker(kind) => (Kind::Shocker, 0),
                _ => continue
            };
            let writes = |value: Value| crate::controls::writes(control, &value).unwrap_or_default();
            let options: Vec<Vec<Write>> = (0..count).map(|at| writes(json!(at))).collect();
            let mut parameters: Vec<String> = Vec::new();
            for (address, _) in options.iter().flatten().cloned().chain(if count == 0 { writes(json!(0)) } else { Vec::new() }) {
                if !parameters.contains(&address) {
                    parameters.push(address);
                }
            }
            targets.push(Target {
                group_id: text(group, "id"),
                control_id: text(control, "id"),
                control: Control { name: text(control, "name"), group: text(group, "name"), icon: text(control, "icon"), parameters, kind },
                options
            });
        }
    }
    targets
}

pub fn all_targets(app: &AppHandle) -> Vec<Target> {
    let mut targets = crate::setup::with_groups(app, targets);
    let presets = crate::setup::avatar_id(app).and_then(|id| crate::presets::with_original(app, &id).ok());
    targets.extend(presets.into_iter().flatten().map(|preset| Target {
        group_id: PRESETS.into(),
        control_id: preset.id,
        control: Control { name: preset.name, kind: Kind::Preset, ..Default::default() },
        options: Vec::new()
    }));
    targets
}

pub struct Avatar<'a> {
    pub targets: &'a [Target],
    pub guesses: &'a [Guess],
    pub ignored: &'a [bool]
}

type Now<'a> = &'a dyn Fn(&str) -> Option<Value>;

fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_bool().map(|on| if on { 1.0 } else { 0.0 }))
}

fn same(a: &Value, b: &Value) -> bool {
    match (number(a), number(b)) {
        (Some(a), Some(b)) => (a - b).abs() < SAME,
        _ => a == b
    }
}

fn truthy(value: Option<Value>) -> bool {
    value.as_ref().and_then(number).is_some_and(|value| value != 0.0)
}

fn active(options: &[Vec<Write>], now: Now) -> Option<usize> {
    options.iter().position(|writes| !writes.is_empty() && writes.iter().all(|(address, value)| now(address).is_some_and(|now| same(&now, value))))
}

fn worn(target: &Target, guess: &Guess, now: Now) -> bool {
    let Some(first) = target.control.parameters.first() else { return false };
    match &target.control.kind {
        Kind::Toggle => truthy(now(first)) != guess.reversed,
        Kind::Options(names) => off_option(names).is_some_and(|off| active(&target.options, now) != Some(off)) && now(first).is_some(),
        _ => false
    }
}

fn off(target: &Target, guess: &Guess) -> Vec<Write> {
    match &target.control.kind {
        Kind::Options(names) => off_option(names).map(|off| target.options[off].clone()).unwrap_or_default(),
        _ => target.control.parameters.iter().map(|address| (address.clone(), json!(guess.reversed))).collect()
    }
}

#[derive(Debug, PartialEq)]
struct Plan {
    writes: Vec<Write>,
    things: usize,
    picked: Option<(usize, usize)>,
    what: String
}

fn plan(command: &Heard, avatar: &Avatar, taken: &[Vec<Write>], now: Now, preset: &dyn Fn(&str) -> Vec<Write>) -> Option<Plan> {
    if command.controls.len() > 1 && command.act != Act::Off {
        return None;
    }
    let mut picked = None;
    let mut what = String::new();
    let mut things = command.controls.len();
    let mut writes: Vec<Write> = Vec::new();
    match command.act {
        Act::Naked => {
            let mut seen = HashSet::new();
            for (target, guess) in avatar.targets.iter().zip(avatar.guesses).zip(avatar.ignored).filter(|(_, ignored)| !**ignored).map(|(both, _)| both) {
                if guess.category == Category::Clothing && worn(target, guess, now) && seen.insert(&target.control.parameters) {
                    writes.extend(off(target, guess));
                }
            }
            things = seen.len();
        }
        Act::Dressed => {
            writes = taken.concat();
            things = taken.len();
        }
        act => {
            for &at in &command.controls {
                let (target, guess) = (&avatar.targets[at], &avatar.guesses[at]);
                let name = &target.control.name;
                let mut pick = |option: usize| {
                    let Kind::Options(names) = &target.control.kind else { return Vec::new() };
                    picked = Some((at, option));
                    let label = names[option].trim();
                    what = format!("{name}: {}", if label.is_empty() { (option + 1).to_string() } else { label.to_owned() });
                    target.options[option].clone()
                };
                writes.extend(match act {
                    Act::Pick(option) => pick(option),
                    Act::Next | Act::Previous => {
                        let count = target.options.len();
                        let step = if act == Act::Next { 1 } else { count - 1 };
                        pick(active(&target.options, now).map_or(0, |at| (at + step) % count))
                    }
                    Act::Level(level) => {
                        what = format!("{name} {level}%");
                        target.control.parameters.iter().map(|address| (address.clone(), json!(f64::from(level) / 100.0))).collect()
                    }
                    Act::Load => {
                        what = name.clone();
                        preset(&target.control_id)
                    }
                    Act::Off => {
                        what = format!("{} off", command.name);
                        off(target, guess)
                    }
                    _ => {
                        let on = act == Act::On || !worn(target, guess, now);
                        what = format!("{} {}", command.name, if on { "on" } else { "off" });
                        target.control.parameters.iter().map(|address| (address.clone(), json!(on != guess.reversed))).collect()
                    }
                });
            }
        }
    }
    Some(Plan { writes, things, picked, what })
}

fn changed(plan: &Plan, avatar: &Avatar, now: Now) -> String {
    let changes = |address: &String| plan.writes.iter().rev().find(|(to, _)| to == address).is_some_and(|(_, value)| now(address).is_none_or(|now| !same(&now, value)));
    let mut names: Vec<&str> = Vec::new();
    for target in avatar.targets.iter().filter(|target| target.control.parameters.iter().any(changes)) {
        if !names.contains(&target.control.name.as_str()) {
            names.push(&target.control.name);
        }
    }
    let more = names.len().saturating_sub(NAMES);
    names.truncate(NAMES);
    let names = names.join(", ");
    if more > 0 { format!("{names} +{more}") } else { names }
}

fn rises(before: Option<Value>, after: &Value) -> bool {
    number(after).is_some_and(|after| after > before.as_ref().and_then(number).unwrap_or(0.0) + SAME)
}

fn taken_off(plan: &Plan, avatar: &Avatar, now: Now) -> (bool, Vec<Vec<Write>>) {
    let written = |address: &str| plan.writes.iter().rev().find(|(to, _)| to == address).map(|(_, value)| value.clone());
    let after = |address: &str| written(address).or_else(|| now(address));
    let changes = |address: &str| written(address).is_some_and(|value| now(address).is_none_or(|now| !same(&now, &value)));
    let mut exposed = false;
    let mut backs: Vec<Vec<Write>> = Vec::new();
    let mut covered: HashSet<&str> = HashSet::new();

    for (at, (target, guess)) in avatar.targets.iter().zip(avatar.guesses).enumerate() {
        let parameters = &target.control.parameters;
        covered.extend(parameters.iter().map(String::as_str));
        if !parameters.iter().any(|address| changes(address)) {
            continue;
        }
        let back = match &target.control.kind {
            Kind::Toggle => {
                let on = truthy(after(&parameters[0])) != guess.reversed;
                if !undresses(guess.category, on) {
                    continue;
                }
                parameters.iter().map(|address| (address.clone(), json!(on == guess.reversed))).collect()
            }
            Kind::Options(names) => {
                let cautious = matches!(guess.category, Category::Clothing | Category::Intimate);
                let shows = |option: Option<usize>| option.map_or(cautious, |option| exposes(guess.category, &names[option]));
                let option = plan.picked.filter(|(target, _)| *target == at).map(|(_, option)| option).or_else(|| active(&target.options, &after));
                if !shows(option) {
                    continue;
                }
                if shows(active(&target.options, now)) {
                    Vec::new()
                } else {
                    parameters.iter().filter_map(|address| Some((address.clone(), now(address)?))).collect()
                }
            }
            Kind::Slider if guess.category == Category::Clothing => Vec::new(),
            Kind::Slider if guess.category == Category::Intimate && after(&parameters[0]).is_some_and(|after| rises(now(&parameters[0]), &after)) => Vec::new(),
            _ => continue
        };
        exposed = true;
        if !back.is_empty() && !backs.contains(&back) {
            backs.push(back);
        }
    }

    for (address, value) in plan.writes.iter().filter(|(address, _)| !covered.contains(address.as_str()) && changes(address)) {
        let kind = if value.is_boolean() { Kind::Toggle } else { Kind::Slider };
        let guess = guess(&Control { name: address.rsplit('/').next().unwrap_or_default().to_owned(), kind, ..Default::default() });
        if value.is_boolean() {
            if undresses(guess.category, truthy(Some(value.clone())) != guess.reversed) {
                exposed = true;
                backs.extend(now(address).map(|now| vec![(address.clone(), now)]));
            }
        } else {
            exposed |= guess.category == Category::Clothing || (guess.category == Category::Intimate && rises(now(address), value));
        }
    }
    (exposed, backs)
}

fn remember(taken: &mut Vec<Vec<Write>>, writes: &[Write], backs: Vec<Vec<Write>>) {
    let touches = |thing: &[Write], others: &[Write]| thing.iter().any(|(address, _)| others.iter().any(|(other, _)| other == address));
    let still_off = backs.concat();
    taken.retain(|thing| !touches(thing, writes) || touches(thing, &still_off));
    for back in backs {
        if !touches(&back, &taken.concat()) {
            taken.push(back);
        }
    }
}

fn refusal(undress: &Undress, instance: Option<Access>, ends_cleanly: bool) -> Option<String> {
    if !undress.allow {
        return Some("Not done: undressing by voice is off".into());
    }
    let Some(instance) = instance else {
        return Some("Not done: can't tell what kind of instance you're in".into());
    };
    if !undress.places.contains(&instance) {
        let place = match instance {
            Access::Public => "Public",
            Access::GroupPublic => "Group public",
            Access::GroupPlus => "Group+",
            Access::Group => "Group",
            Access::FriendsPlus => "Friends+",
            Access::Friends => "Friends",
            Access::InvitePlus => "Invite+",
            Access::Invite => "Invite"
        };
        return Some(format!("Not done: undressing is off in {place} instances"));
    }
    (!ends_cleanly).then(|| "Not done: say only the command to undress".into())
}

fn things(count: usize) -> String {
    format!("{count} {}", if count == 1 { "thing" } else { "things" })
}

pub fn report(app: &AppHandle, outcome: Outcome, text: String) {
    answer(app, outcome, text, String::new());
}

fn answer(app: &AppHandle, outcome: Outcome, text: String, detail: String) {
    super::tell(app, &note(app, outcome, text, detail));
}

pub fn note(app: &AppHandle, outcome: Outcome, text: String, detail: String) -> Last {
    tracing::debug!("Voice commands: {text}");
    let heard = super::voice_commands(app).view.lock().unwrap().heard.clone();
    let last = Last { outcome, heard, text, detail, at: chrono::Utc::now().timestamp_millis() };
    show(app, |view| {
        view.recent.insert(0, last.clone());
        view.recent.truncate(RECENT);
        view.last = Some(last.clone());
    });
    last
}

fn tell_device(app: &AppHandle, answer: Answer) -> bool {
    let (outcome, text) = match answer {
        Answer::Done(text) => (Outcome::Done, text),
        Answer::Refused(text) => (Outcome::Refused, text),
        Answer::Ask(text) => (Outcome::Asking, text)
    };
    report(app, outcome, text);
    outcome == Outcome::Asking
}

pub fn run(app: &AppHandle, avatar: &Avatar, command: &Heard, taken: &mut Vec<Taken>, confirmed: bool) -> bool {
    if command.act == Act::Stop {
        crate::setup::stop::stop_now(app);
        report(app, Outcome::Done, "Stopped everything. Resume from the app".into());
        return false;
    }
    if matches!(command.act, Act::Accept | Act::Refuse) {
        let yes = command.act == Act::Accept;
        let (outcome, text) = if yes && !command.ends_cleanly {
            (Outcome::Refused, "Not done: say only \"accept\"".to_owned())
        } else {
            match crate::toys::holds::answer_first(app, yes) {
                Some(ask) if yes => (Outcome::Done, format!("{} can use {}", ask.name, ask.control)),
                Some(ask) => (Outcome::Done, format!("{} has to wait", ask.name)),
                None => (Outcome::Refused, "Not done: nobody is asking for a toy".to_owned())
            }
        };
        report(app, outcome, text);
        return false;
    }
    let (used, worn): (Vec<usize>, Vec<usize>) = command.controls.iter().partition(|&&at| avatar.targets[at].control.kind.is_device());
    let mut stopped = None;
    if command.act == Act::Off {
        for &at in &used {
            stopped = Some(devices::run(app, &avatar.targets[at], command.act, command.ends_cleanly, confirmed));
        }
    }
    if let (Some(answer), true) = (stopped, worn.is_empty()) {
        return tell_device(app, answer);
    }
    let command = &Heard { controls: if command.act == Act::Off { worn } else { command.controls.clone() }, ..command.clone() };
    if crate::automations::is_paused(app) {
        report(app, Outcome::Refused, "Stop everything is on".into());
        return false;
    }
    if let ([at], [_]) = (used.as_slice(), command.controls.as_slice()) {
        return tell_device(app, devices::run(app, &avatar.targets[*at], command.act, command.ends_cleanly, confirmed));
    }
    if command.act == Act::Fire {
        let name = {
            let controls = super::voice_commands(app).controls.lock().unwrap();
            command.controls.iter().find_map(|&at| controls.get(at)?.phrases.first().cloned())
        };
        let hint = name.map_or_else(|| "Give each its own name".to_owned(), |name| format!("Say \"fire {name}\""));
        report(app, Outcome::Refused, format!("Not done: you have several shockers. {hint}"));
        return false;
    }
    let now = |address: &str| {
        let state = app.state::<AppState>();
        let arg = state.messages.lock().unwrap().get(address)?.args.first()?.clone();
        serde_json::to_value(arg).ok()
    };
    let Some(plan) = plan(command, avatar, taken, &now, &|id| crate::controls::preset_writes(app, id)) else {
        report(app, Outcome::Refused, format!("Several controls are called {}", command.name));
        return false;
    };

    let (exposed, backs) = if command.act == Act::Dressed { (false, Vec::new()) } else { taken_off(&plan, avatar, &now) };
    let several = command.controls.len() > 1 || matches!(command.act, Act::Naked | Act::Dressed | Act::Load);
    let detail = if several { changed(&plan, avatar, &now) } else { String::new() };
    if exposed || command.act == Act::Naked {
        let settings = super::store::get(app).undress;
        let instance = super::voice_commands(app).view.lock().unwrap().instance;
        if let Some(why) = refusal(&settings, instance, command.ends_cleanly) {
            report(app, Outcome::Refused, why);
            return false;
        }
        if settings.ask && !confirmed && !plan.writes.is_empty() {
            let what = match command.act {
                Act::Naked => format!("take off {}", things(plan.things)),
                Act::Load => format!("load {}", plan.what),
                _ => format!("get {}", plan.what)
            };
            answer(app, Outcome::Asking, format!("Say \"yes\" to {what}"), detail);
            return true;
        }
    }

    crate::controls::write(app, &plan.writes);
    remember(taken, &plan.writes, backs);
    if command.act == Act::Dressed {
        taken.clear();
    }
    let text = match command.act {
        Act::Naked if plan.things == 0 => "Nothing left to take off".to_owned(),
        Act::Naked => format!("Took off {}", things(plan.things)),
        Act::Dressed if plan.things == 0 => "Your voice took nothing off".to_owned(),
        Act::Dressed => format!("Put {} back", things(plan.things)),
        Act::Load => format!("Loaded {}", plan.what),
        _ => crate::overlay::capitalize(&plan.what)
    };
    answer(app, Outcome::Done, text, detail);
    false
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    struct Closet {
        targets: Vec<Target>,
        guesses: Vec<Guess>,
        now: HashMap<String, Value>
    }

    fn closet(controls: Value, now: Value) -> Closet {
        let targets = targets(&[json!({ "id": "g", "name": "", "controls": controls })]);
        Closet { guesses: targets.iter().map(|target| guess(&target.control)).collect(), targets, now: serde_json::from_value(now).unwrap() }
    }

    fn toggle(name: &str) -> Value {
        json!({ "id": name, "type": "boolean", "name": name, "inputAddress": name })
    }

    fn slider(name: &str) -> Value {
        json!({ "id": name, "type": "slider", "name": name, "inputAddress": name })
    }

    fn outfits() -> Value {
        let options = ["Skirt", "Dress", "Naky"].iter().enumerate().map(|(at, name)| json!({ "name": name, "value": at })).collect::<Vec<_>>();
        json!({ "id": "Outfit", "type": "enum", "name": "Outfit", "inputAddress": "Outfit", "options": options })
    }

    impl Closet {
        fn say(&mut self, act: Act, controls: &[usize], taken: &mut Vec<Vec<Write>>) -> Option<(bool, Vec<Write>)> {
            let command = Heard { act, name: "it".into(), controls: controls.to_vec(), ends_cleanly: true };
            let ignored: Vec<bool> = self.targets.iter().map(|target| target.control.name.starts_with("Socks")).collect();
            let avatar = Avatar { targets: &self.targets, guesses: &self.guesses, ignored: &ignored };
            let now = |address: &str| self.now.get(address).cloned();
            let preset = |_: &str| vec![("Pants".to_owned(), json!(false)), ("Hidden/Shirt".to_owned(), json!(false)), ("Tail".to_owned(), json!(true))];
            let plan = plan(&command, &avatar, taken, &now, &preset)?;
            let (exposed, backs) = if act == Act::Dressed { (false, Vec::new()) } else { taken_off(&plan, &avatar, &now) };
            remember(taken, &plan.writes, backs);
            self.now.extend(plan.writes.iter().cloned());
            Some((exposed, plan.writes))
        }
    }

    fn to(address: &str, value: Value) -> Write {
        (address.to_owned(), value)
    }

    #[test]
    fn a_toggle_flips_and_a_shared_name_only_turns_things_off() {
        let mut hats = closet(json!([toggle("Hat 1"), toggle("Hide Hat")]), json!({ "Hat 1": true, "Hide Hat": true }));
        let none = &mut Vec::new();
        assert_eq!(hats.say(Act::On, &[0, 1], none), None);
        assert_eq!(hats.say(Act::Toggle, &[0], none), Some((false, vec![to("Hat 1", json!(false))])));
        assert_eq!(hats.say(Act::Toggle, &[1], none), Some((false, vec![to("Hide Hat", json!(false))])));
        assert_eq!(hats.say(Act::Off, &[0, 1], none), Some((false, vec![to("Hat 1", json!(false)), to("Hide Hat", json!(true))])));
    }

    #[test]
    fn taking_clothes_off_or_showing_more_undresses() {
        let on = json!({ "Pants": true, "Hide Skirt": false, "Nipples": false, "Glasses": true });
        let mut closet = closet(json!([toggle("Pants"), toggle("Hide Skirt"), toggle("Nipples"), toggle("Glasses")]), on);
        let mut undresses = |act, at: usize| closet.say(act, &[at], &mut Vec::new()).unwrap().0;
        assert!(undresses(Act::Off, 0) && undresses(Act::Toggle, 1) && undresses(Act::On, 2));
        assert!(!undresses(Act::Off, 3) && !undresses(Act::On, 0) && !undresses(Act::Off, 1) && !undresses(Act::Off, 2));
    }

    #[test]
    fn naked_takes_off_worn_clothes_and_dressing_puts_only_those_back() {
        let controls = json!([toggle("Pants"), toggle("Pants"), toggle("Shirt"), toggle("Socks"), toggle("Glasses"), outfits()]);
        let mut closet = closet(controls, json!({ "Pants": true, "Shirt": false, "Socks": true, "Glasses": true, "Outfit": 1 }));
        let mut taken = Vec::new();
        assert_eq!(closet.say(Act::Naked, &[], &mut taken), Some((true, vec![to("Pants", json!(false)), to("Outfit", json!(2))])));
        assert_eq!(closet.say(Act::Naked, &[], &mut taken), Some((false, vec![])));
        assert_eq!(closet.say(Act::Dressed, &[], &mut taken), Some((false, vec![to("Pants", json!(true)), to("Outfit", json!(1))])));
    }

    #[test]
    fn a_recap_names_what_really_changes() {
        let names = ["Pants", "Pants", "Shirt", "Belt", "Boots", "Gloves"].map(toggle);
        let closet = closet(json!(names), json!({ "Pants": true, "Shirt": true, "Belt": false, "Boots": true, "Gloves": true }));
        let recap = |addresses: &[&str]| {
            let writes = addresses.iter().map(|address| to(address, json!(false))).collect();
            let avatar = Avatar { targets: &closet.targets, guesses: &closet.guesses, ignored: &[] };
            changed(&Plan { writes, things: 0, picked: None, what: String::new() }, &avatar, &|address| closet.now.get(address).cloned())
        };
        assert_eq!(recap(&["Pants", "Shirt", "Belt"]), "Pants, Shirt");
        assert_eq!(recap(&["Pants", "Shirt", "Boots", "Gloves"]), "Pants, Shirt, Boots +1");
        assert_eq!(recap(&["Belt"]), "");
    }

    #[test]
    fn putting_something_on_yourself_forgets_it() {
        let mut closet = closet(json!([toggle("Pants"), toggle("Shirt")]), json!({ "Pants": true, "Shirt": true }));
        let mut taken = Vec::new();
        closet.say(Act::Naked, &[], &mut taken);
        closet.say(Act::On, &[0], &mut taken);
        assert_eq!(taken, [vec![to("Shirt", json!(true))]]);
    }

    #[test]
    fn options_change_outfits_but_the_bare_one_undresses() {
        let mut closet = closet(json!([outfits()]), json!({ "Outfit": 0 }));
        let none = &mut Vec::new();
        assert_eq!(closet.say(Act::Next, &[0], none), Some((false, vec![to("Outfit", json!(1))])));
        assert_eq!(closet.say(Act::Next, &[0], none), Some((true, vec![to("Outfit", json!(2))])));
        assert_eq!(closet.say(Act::Next, &[0], none), Some((false, vec![to("Outfit", json!(0))])));
        assert_eq!(closet.say(Act::Off, &[0], none), Some((true, vec![to("Outfit", json!(2))])));
    }

    #[test]
    fn a_clothes_slider_could_show_anything() {
        let mut closet = closet(json!([slider("Top Toggles"), slider("Tail Size"), slider("Boobs")]), json!({ "Top Toggles": 0.2, "Tail Size": 0.2, "Boobs": 0.5 }));
        let mut taken = Vec::new();
        assert_eq!(closet.say(Act::Level(50), &[0], &mut taken), Some((true, vec![to("Top Toggles", json!(0.5))])));
        assert_eq!(closet.say(Act::Level(50), &[0], &mut taken).unwrap().0, false);
        assert_eq!(closet.say(Act::Level(100), &[1], &mut taken), Some((false, vec![to("Tail Size", json!(1.0))])));
        assert!(!closet.say(Act::Level(20), &[2], &mut taken).unwrap().0);
        assert!(closet.say(Act::Level(80), &[2], &mut taken).unwrap().0);
        assert!(taken.is_empty());
    }

    #[test]
    fn a_preset_is_judged_by_what_it_changes_even_without_a_control() {
        let mut closet = closet(json!([toggle("Pants")]), json!({ "Pants": false, "Hidden/Shirt": true }));
        closet.targets.push(Target { group_id: PRESETS.into(), control_id: "p".into(), control: Control { name: "Beach".into(), kind: Kind::Preset, ..Default::default() }, options: Vec::new() });
        closet.guesses.push(guess(&closet.targets[1].control));
        let mut taken = Vec::new();
        assert!(closet.say(Act::Load, &[1], &mut taken).unwrap().0);
        assert_eq!(taken, [vec![to("Hidden/Shirt", json!(true))]]);
        assert!(!closet.say(Act::Load, &[1], &mut taken).unwrap().0);
    }

    #[test]
    fn undressing_needs_the_switch_the_place_and_a_clean_command() {
        let on = Undress { allow: true, ..Default::default() };
        let refused = |undress: &Undress, instance, clean| refusal(undress, instance, clean).is_some();
        assert!(refused(&Undress::default(), Some(Access::Invite), true));
        assert!(refused(&on, None, true));
        assert!(refused(&on, Some(Access::Public), true));
        assert!(refused(&on, Some(Access::FriendsPlus), true));
        assert!(refused(&on, Some(Access::Invite), false));
        assert!(!refused(&on, Some(Access::Invite), true));
    }

    #[test]
    fn avatar_controls_toys_and_shockers_are_offered() {
        let groups = [json!({ "id": "g", "name": "Clothes", "controls": [
            toggle("Hat"),
            { "id": "b", "type": "open-shock-shocker", "name": "Shock" },
            { "id": "c", "type": "boolean-group", "name": "Rings", "inputs": [{ "inputAddress": "/x" }, { "inputAddress": "/y" }] },
            { "id": "d", "type": "boolean-enum", "name": "Top", "inputs": [{ "name": "Tank", "inputAddress": { "true": ["/1"], "false": ["/2"] } }] },
            slider("Tail"),
            { "id": "e", "type": "intiface-toy", "name": "Toy" },
            { "id": "f", "type": "intiface-pattern", "name": "Fun", "allowedPatterns": [{ "id": "wave", "name": "Wave" }] },
            { "id": "h", "type": "bhaptics", "name": "Vest" }
        ] })];
        let targets = targets(&groups);
        assert_eq!(targets.iter().map(|target| target.control_id.as_str()).collect::<Vec<_>>(), ["Hat", "b", "c", "d", "Tail", "e", "f"]);
        assert!(targets.iter().filter(|target| target.control.kind.is_device()).all(|target| target.control.parameters.is_empty()));
        assert_eq!(targets[6].control.kind, Kind::Patterns(vec!["Wave".into()]));
        assert_eq!(targets[2].control.parameters, ["/x", "/y"]);
        assert_eq!(targets[3].options, [vec![to("/1", json!(true)), to("/2", json!(false))]]);
    }
}
