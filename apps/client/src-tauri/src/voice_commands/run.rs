use serde_json::{json, Value};
use tauri::AppHandle;

use super::names::{undresses, Control, Guess};
use super::phrases::{Act, Heard};
use super::{show, Last, Outcome, RECENT};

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

#[derive(Debug, PartialEq)]
enum Refusal {
    Several,
    Undresses
}

fn decide(command: &Heard, guesses: &[Guess], is_on: impl Fn(usize) -> bool) -> Result<Vec<(usize, bool)>, Refusal> {
    if command.controls.len() > 1 && command.act != Act::Off {
        return Err(Refusal::Several);
    }
    let changes: Vec<(usize, bool)> = command
        .controls
        .iter()
        .map(|&at| {
            let on = match command.act {
                Act::On => true,
                Act::Off => false,
                Act::Toggle => is_on(at) == guesses[at].reversed
            };
            (at, on)
        })
        .collect();
    if changes.iter().any(|&(at, on)| undresses(guesses[at].category, on)) {
        return Err(Refusal::Undresses);
    }
    Ok(changes.into_iter().map(|(at, on)| (at, on != guesses[at].reversed)).collect())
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

pub fn run(app: &AppHandle, targets: &[Target], guesses: &[Guess], command: &Heard) {
    if crate::automations::is_paused(app) {
        return report(app, Outcome::Refused, "Stop everything is on".into());
    }
    let control = |at: usize| crate::setup::find_control(app, &targets[at].group_id, &targets[at].control_id);
    let is_on = |at: usize| control(at).is_some_and(|control| crate::automations::control_runs::current(app, &control) == json!(true));
    let changes = match decide(command, guesses, is_on) {
        Ok(changes) => changes,
        Err(Refusal::Several) => return report(app, Outcome::Refused, format!("Several controls are called {}", command.name)),
        Err(Refusal::Undresses) => return report(app, Outcome::Refused, format!("{} would undress you", crate::overlay::capitalize(&command.name)))
    };
    let mut on = false;
    for (at, value) in changes {
        if let Some(control) = control(at) {
            crate::controls::run(app, &control, &json!({ "type": control.get("type"), "value": value }), None);
            on = value != guesses[at].reversed;
        }
    }
    report(app, Outcome::Done, format!("{} {}", crate::overlay::capitalize(&command.name), if on { "on" } else { "off" }));
}

#[cfg(test)]
mod tests {
    use super::super::names::guess;
    use super::*;

    fn guesses(names: &[&str]) -> Vec<Guess> {
        names.iter().map(|name| guess(&Control { name: (*name).into(), toggle: true, ..Default::default() })).collect()
    }

    fn command(act: Act, controls: &[usize]) -> Heard {
        Heard { act, name: "it".into(), controls: controls.to_vec(), ends_cleanly: true }
    }

    #[test]
    fn a_reversed_toggle_gets_the_opposite_value() {
        let guesses = guesses(&["Hide Glasses", "Glasses"]);
        assert_eq!(decide(&command(Act::Off, &[0]), &guesses, |_| false), Ok(vec![(0, true)]));
        assert_eq!(decide(&command(Act::Off, &[1]), &guesses, |_| true), Ok(vec![(1, false)]));
        assert_eq!(decide(&command(Act::Toggle, &[0]), &guesses, |_| false), Ok(vec![(0, true)]));
        assert_eq!(decide(&command(Act::Toggle, &[1]), &guesses, |_| true), Ok(vec![(1, false)]));
    }

    #[test]
    fn nothing_undresses_you() {
        let guesses = guesses(&["Pants", "Hide Pants", "Nipples"]);
        assert_eq!(decide(&command(Act::Off, &[0]), &guesses, |_| true), Err(Refusal::Undresses));
        assert_eq!(decide(&command(Act::Off, &[1]), &guesses, |_| false), Err(Refusal::Undresses));
        assert_eq!(decide(&command(Act::Toggle, &[0]), &guesses, |_| true), Err(Refusal::Undresses));
        assert_eq!(decide(&command(Act::Toggle, &[1]), &guesses, |_| false), Err(Refusal::Undresses));
        assert_eq!(decide(&command(Act::On, &[2]), &guesses, |_| false), Err(Refusal::Undresses));
        assert_eq!(decide(&command(Act::On, &[0]), &guesses, |_| false), Ok(vec![(0, true)]));
    }

    #[test]
    fn a_shared_name_only_turns_things_off() {
        let guesses = guesses(&["Hat 1", "Hat 2"]);
        assert_eq!(decide(&command(Act::On, &[0, 1]), &guesses, |_| false), Err(Refusal::Several));
        assert_eq!(decide(&command(Act::Off, &[0, 1]), &guesses, |_| false), Ok(vec![(0, false), (1, false)]));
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
