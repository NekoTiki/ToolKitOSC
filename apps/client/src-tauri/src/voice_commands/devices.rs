use serde_json::{json, Value};
use tauri::AppHandle;

use super::model::Devices;
use super::names::Kind;
use super::phrases::Act;
use super::run::Target;

pub enum Answer {
    Done(String),
    Refused(String),
    Ask(String)
}

fn quiet(act: Act) -> bool {
    matches!(act, Act::Off | Act::Level(0))
}

fn refusal(kind: &Kind, act: Act, devices: &Devices, ends_cleanly: bool) -> Option<&'static str> {
    if quiet(act) {
        return None;
    }
    match kind {
        Kind::Shocker if !devices.shocks => Some("Not done: shockers by voice are off"),
        Kind::Shocker if !ends_cleanly => Some("Not done: say only the command to fire a shocker"),
        Kind::Shocker => None,
        _ if !devices.toys => Some("Not done: toys by voice are off"),
        _ if !ends_cleanly => Some("Not done: say only the command to use a toy"),
        _ => None
    }
}

fn percent(level: f64) -> f64 {
    (level * 100.0).round()
}

fn order(control: &Value, act: Act, limit: f64, playing: &str) -> Option<(Value, String)> {
    let kind = control.get("type")?.as_str()?;
    let name = control.get("name").and_then(Value::as_str).unwrap_or_default();
    let (value, what) = match kind {
        "intiface-toy" => {
            let limit = limit.clamp(0.0, 1.0);
            let wanted = match act {
                Act::Off => 0.0,
                Act::On => limit,
                Act::Level(level) => f64::from(level) / 100.0,
                _ => return None
            };
            let level = wanted.min(limit);
            let what = if level == 0.0 { format!("{name} off") } else { format!("{name} {}%{}", percent(level), if wanted > limit { ", your limit" } else { "" }) };
            (json!(level), what)
        }
        "intiface-pattern" if act == Act::Off => (json!(crate::server::limits::OFF_ID), format!("{name} off")),
        "intiface-pattern" => {
            let patterns = control.get("allowedPatterns")?.as_array()?;
            let current = patterns.iter().position(|pattern| pattern.get("id").and_then(Value::as_str) == Some(playing));
            let count = patterns.len();
            let at = match act {
                Act::Pick(at) => at,
                Act::Next => current.map_or(0, |at| (at + 1) % count.max(1)),
                Act::Previous => current.map_or(0, |at| (at + count - 1) % count.max(1)),
                _ => return None
            };
            let pattern = patterns.get(at)?;
            (pattern.get("id")?.clone(), format!("{name}: {}", pattern.get("name").and_then(Value::as_str).unwrap_or_default()))
        }
        _ if act == Act::Fire => return Some((json!({ "type": kind }), name.to_owned())),
        _ => return None
    };
    Some((json!({ "type": kind, "value": value }), what))
}

pub fn run(app: &AppHandle, target: &Target, act: Act, ends_cleanly: bool, confirmed: bool) -> Answer {
    let refused = |why: &str| Answer::Refused(why.to_owned());
    let devices = super::store::get(app).devices;
    if let Some(why) = refusal(&target.control.kind, act, &devices, ends_cleanly) {
        return refused(why);
    }
    let name = &target.control.name;
    let Some(control) = crate::setup::find_control(app, &target.group_id, &target.control_id) else {
        return Answer::Refused(format!("Not done: {name} isn't there anymore"));
    };
    if !quiet(act) && crate::overlay::panel::pinned::is_locked(&control) {
        return Answer::Refused(format!("Not done: {name} is locked or not available"));
    }
    let playing = crate::toys::patterns::value(app, &target.control_id);
    let Some((command, what)) = order(&control, act, devices.toy_limit, &playing) else {
        return Answer::Refused(format!("Not done: {name} can't do that"));
    };

    if target.control.kind != Kind::Shocker {
        if !crate::intiface::connected(app) {
            return refused("Not done: Intiface isn't connected");
        }
        crate::controls::run(app, &control, &command, None);
        return Answer::Done(what);
    }

    let wait = crate::openshock::cooldown_left(app, &target.control_id);
    if wait > 0 {
        return Answer::Refused(format!("Not done: {name} is cooling down, {wait} s left"));
    }
    if devices.ask && !confirmed {
        return Answer::Ask(format!("Say \"yes\" to fire {what}"));
    }
    match crate::controls::run(app, &control, &command, None).shock {
        Some(_) => Answer::Done(format!("Fired {what}")),
        None => refused("Not done: OpenShock isn't available")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_but_quieting_a_toy_needs_its_switch() {
        let off = Devices::default();
        let on = Devices { toys: true, shocks: true, ..Default::default() };
        let patterns = Kind::Patterns(vec!["Wave".into()]);
        for (kind, act) in [(&Kind::Toy, Act::On), (&Kind::Toy, Act::Level(10)), (&patterns, Act::Pick(0)), (&patterns, Act::Next), (&Kind::Shocker, Act::Fire)] {
            assert!(refusal(kind, act, &off, true).is_some());
            assert!(refusal(kind, act, &on, false).is_some());
            assert!(refusal(kind, act, &on, true).is_none());
        }
        assert!(refusal(&Kind::Shocker, Act::Fire, &Devices { toys: true, ..Default::default() }, true).is_some());
        assert!(refusal(&Kind::Toy, Act::On, &Devices { shocks: true, ..Default::default() }, true).is_some());
        assert!(refusal(&Kind::Toy, Act::Off, &off, false).is_none());
        assert!(refusal(&Kind::Toy, Act::Level(0), &off, false).is_none());
        assert!(refusal(&patterns, Act::Off, &off, false).is_none());
    }

    #[test]
    fn a_toy_never_goes_over_the_limit() {
        let toy = json!({ "type": "intiface-toy", "name": "Lush" });
        let say = |act, limit| order(&toy, act, limit, "off").map(|(command, what)| (command["value"].as_f64().unwrap(), what));
        assert_eq!(say(Act::Level(30), 0.5), Some((0.3, "Lush 30%".into())));
        assert_eq!(say(Act::Level(100), 0.5), Some((0.5, "Lush 50%, your limit".into())));
        assert_eq!(say(Act::On, 0.5), Some((0.5, "Lush 50%".into())));
        assert_eq!(say(Act::On, 7.0), Some((1.0, "Lush 100%".into())));
        assert_eq!(say(Act::Off, 0.5), Some((0.0, "Lush off".into())));
        assert_eq!(say(Act::Fire, 0.5), None);
    }

    #[test]
    fn patterns_are_picked_from_the_control() {
        let control = json!({ "type": "intiface-pattern", "name": "Fun", "allowedPatterns": [{ "id": "a", "name": "Wave" }, { "id": "b", "name": "Pulse" }] });
        let say = |act, playing| order(&control, act, 0.5, playing).map(|(command, _)| command["value"].as_str().unwrap().to_owned());
        assert_eq!(say(Act::Pick(1), "off").as_deref(), Some("b"));
        assert_eq!(say(Act::Pick(2), "off"), None);
        assert_eq!(say(Act::Next, "off").as_deref(), Some("a"));
        assert_eq!(say(Act::Next, "b").as_deref(), Some("a"));
        assert_eq!(say(Act::Previous, "a").as_deref(), Some("b"));
        assert_eq!(say(Act::Off, "a").as_deref(), Some("off"));
    }

    #[test]
    fn a_shock_never_says_how_strong() {
        let control = json!({ "type": "open-shock-choice", "name": "Leg", "intensity": { "min": 1, "max": 90 } });
        assert_eq!(order(&control, Act::Fire, 0.5, "off"), Some((json!({ "type": "open-shock-choice" }), "Leg".into())));
        assert_eq!(order(&control, Act::Level(100), 0.5, "off"), None);
    }
}
