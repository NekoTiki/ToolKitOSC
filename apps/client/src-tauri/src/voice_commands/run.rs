use std::collections::HashSet;

use serde_json::{json, Value};
use tauri::AppHandle;

use super::model::Undress;
use super::names::{undresses, Control, Guess};
use super::phrases::{Act, Heard};
use super::words::Category;
use super::{show, Last, Outcome, RECENT};
use crate::instance::Access;

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub group_id: String,
    pub control_id: String,
    pub control: Control
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

pub fn targets(groups: &[Value]) -> Vec<Target> {
    let mut targets = Vec::new();
    for group in groups {
        for control in group.get("controls").and_then(Value::as_array).into_iter().flatten() {
            let parameters = match control.get("type").and_then(Value::as_str) {
                Some("boolean") => vec![text(control, "inputAddress")],
                Some("boolean-group") => control.get("inputs").and_then(Value::as_array).into_iter().flatten().map(|input| text(input, "inputAddress")).collect(),
                _ => continue
            };
            targets.push(Target {
                group_id: text(group, "id"),
                control_id: text(control, "id"),
                control: Control { name: text(control, "name"), group: text(group, "name"), icon: text(control, "icon"), parameters, toggle: true }
            });
        }
    }
    targets
}

#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    group_id: String,
    control_id: String,
    back_to: bool
}

impl Taken {
    fn is(&self, target: &Target) -> bool {
        self.group_id == target.group_id && self.control_id == target.control_id
    }
}

pub struct Avatar<'a> {
    pub targets: &'a [Target],
    pub guesses: &'a [Guess],
    pub ignored: &'a [bool]
}

fn decide(command: &Heard, avatar: &Avatar, taken: &[Taken], is_on: impl Fn(usize) -> bool) -> Option<Vec<(usize, bool)>> {
    if command.controls.len() > 1 && command.act != Act::Off {
        return None;
    }
    let all = |on: fn(bool) -> bool| command.controls.iter().map(|&at| (at, on(is_on(at)))).collect();
    Some(match command.act {
        Act::On => all(|_| true),
        Act::Off => all(|_| false),
        Act::Toggle => all(|on| !on),
        Act::Naked => {
            let mut seen = HashSet::new();
            (0..avatar.targets.len())
                .filter(|&at| avatar.guesses[at].category == Category::Clothing && !avatar.ignored[at] && is_on(at))
                .filter(|&at| seen.insert(&avatar.targets[at].control.parameters))
                .map(|at| (at, false))
                .collect()
        }
        Act::Dressed => taken.iter().filter_map(|taken| Some((avatar.targets.iter().position(|target| taken.is(target))?, taken.back_to))).collect()
    })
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
    tracing::debug!("Voice commands: {text}");
    show(app, |view| {
        let last = Last { outcome, heard: view.heard.clone(), text, at: chrono::Utc::now().timestamp_millis() };
        view.recent.insert(0, last.clone());
        view.recent.truncate(RECENT);
        view.last = Some(last);
    });
}

pub fn run(app: &AppHandle, avatar: &Avatar, command: &Heard, taken: &mut Vec<Taken>, confirmed: bool) -> bool {
    if crate::automations::is_paused(app) {
        report(app, Outcome::Refused, "Stop everything is on".into());
        return false;
    }
    let control = |at: usize| crate::setup::find_control(app, &avatar.targets[at].group_id, &avatar.targets[at].control_id);
    let is_on = |at: usize| control(at).is_some_and(|control| (crate::automations::control_runs::current(app, &control) == json!(true)) != avatar.guesses[at].reversed);
    let Some(changes) = decide(command, avatar, taken, is_on) else {
        report(app, Outcome::Refused, format!("Several controls are called {}", command.name));
        return false;
    };

    let undressing = |&(at, on): &(usize, bool)| undresses(avatar.guesses[at].category, on);
    if command.act == Act::Naked || changes.iter().any(undressing) {
        let settings = super::store::get(app).undress;
        let instance = super::voice_commands(app).view.lock().unwrap().instance;
        if let Some(why) = refusal(&settings, instance, command.ends_cleanly) {
            report(app, Outcome::Refused, why);
            return false;
        }
        if settings.ask && !confirmed && !changes.is_empty() {
            let what = match command.act {
                Act::Naked => format!("take off {}", things(changes.len())),
                _ => format!("turn {} {}", command.name, if changes[0].1 { "on" } else { "off" })
            };
            report(app, Outcome::Asking, format!("Say \"yes\" to {what}"));
            return true;
        }
    }

    let mut done = 0;
    for change @ &(at, on) in &changes {
        let Some(control) = control(at) else { continue };
        let target = &avatar.targets[at];
        let was_on = is_on(at);
        crate::controls::run(app, &control, &json!({ "type": control.get("type"), "value": on != avatar.guesses[at].reversed }), None);
        done += 1;
        if !undressing(change) {
            taken.retain(|taken| !taken.is(target));
        } else if was_on != on && !taken.iter().any(|taken| taken.is(target)) {
            taken.push(Taken { group_id: target.group_id.clone(), control_id: target.control_id.clone(), back_to: was_on });
        }
    }
    let text = match command.act {
        Act::Naked if done == 0 => "Nothing left to take off".to_owned(),
        Act::Naked => format!("Took off {}", things(done)),
        Act::Dressed if done == 0 => "Your voice took nothing off".to_owned(),
        Act::Dressed => format!("Put {} back", things(done)),
        _ => format!("{} {}", crate::overlay::capitalize(&command.name), if changes.last().is_some_and(|change| change.1) { "on" } else { "off" })
    };
    report(app, Outcome::Done, text);
    false
}

#[cfg(test)]
mod tests {
    use super::super::names::guess;
    use super::*;

    fn changes(names: &[&str], act: Act, controls: &[usize], taken: &[Taken], on: &[usize]) -> Option<Vec<(usize, bool)>> {
        let targets: Vec<Target> = names.iter().map(|name| Target { group_id: "g".into(), control_id: (*name).into(), control: control(name) }).collect();
        let guesses: Vec<Guess> = targets.iter().map(|target| guess(&target.control)).collect();
        let ignored: Vec<bool> = names.iter().map(|name| name.starts_with("Socks")).collect();
        let command = Heard { act, name: "it".into(), controls: controls.to_vec(), ends_cleanly: true };
        decide(&command, &Avatar { targets: &targets, guesses: &guesses, ignored: &ignored }, taken, |at| on.contains(&at))
    }

    fn control(name: &str) -> Control {
        Control { name: name.into(), parameters: vec![name.trim_end_matches(" copy").into()], toggle: true, ..Default::default() }
    }

    #[test]
    fn a_toggle_flips_and_a_shared_name_only_turns_things_off() {
        let hats = ["Hat 1", "Hat 2"];
        assert_eq!(changes(&hats, Act::Toggle, &[0], &[], &[0]), Some(vec![(0, false)]));
        assert_eq!(changes(&hats, Act::Toggle, &[1], &[], &[0]), Some(vec![(1, true)]));
        assert_eq!(changes(&hats, Act::On, &[0, 1], &[], &[]), None);
        assert_eq!(changes(&hats, Act::Off, &[0, 1], &[], &[]), Some(vec![(0, false), (1, false)]));
    }

    #[test]
    fn naked_takes_off_worn_clothes_once_and_leaves_the_rest() {
        let names = ["Pants", "Glasses", "Shirt", "Socks", "Nipples", "Pants copy", "Boots"];
        assert_eq!(changes(&names, Act::Naked, &[], &[], &[0, 1, 3, 5, 6]), Some(vec![(0, false), (6, false)]));
    }

    #[test]
    fn dressing_puts_back_only_what_was_taken() {
        let taken = |id: &str, back_to| Taken { group_id: "g".into(), control_id: id.into(), back_to };
        let taken = [taken("Pants", true), taken("Gone", true), taken("Nipples", false)];
        assert_eq!(changes(&["Shirt", "Nipples", "Pants"], Act::Dressed, &[], &taken, &[]), Some(vec![(2, true), (1, false)]));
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
    fn only_toggles_are_offered() {
        let groups = [json!({ "id": "g", "name": "Clothes", "controls": [
            { "id": "a", "type": "boolean", "name": "Hat", "inputAddress": "/avatar/parameters/Hat" },
            { "id": "b", "type": "open-shock-shocker", "name": "Shock" },
            { "id": "c", "type": "boolean-group", "name": "Rings", "inputs": [{ "inputAddress": "/x" }, { "inputAddress": "/y" }] }
        ] })];
        let targets = targets(&groups);
        assert_eq!(targets.iter().map(|target| target.control_id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!(targets[1].control.parameters, ["/x", "/y"]);
    }
}
