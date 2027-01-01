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

fn order(control: &Value, act: Act, devices: &Devices, playing: &str) -> Option<(Value, String)> {
    let kind = control.get("type")?.as_str()?;
    let name = control.get("name").and_then(Value::as_str).unwrap_or_default();
    let (value, what) = match kind {
        "intiface-toy" => {
            let limit = devices.toy_limit.clamp(0.0, 1.0).min(crate::server::limits::toy_max(control));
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
        "open-shock-choice" if act == Act::Fire => {
            let within = |key: &str, wanted: f64| {
                let (min, max) = crate::openshock::bounds(control.get(key));
                wanted.clamp(min, max).round()
            };
            let (intensity, duration) = (within("intensity", devices.shock_power), within("duration", devices.shock_ms));
            let at = if control.get("mode").and_then(Value::as_str) == Some("Sound") { String::new() } else { format!(" at {intensity}%") };
            return Some((json!({ "type": kind, "intensity": intensity, "duration": duration }), format!("{name}{at} for {}", crate::duration::text(duration as u64))));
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
    let Some((command, what)) = order(&control, act, &devices, &playing) else {
        return Answer::Refused(format!("Not done: {name} can't do that"));
    };

    if target.control.kind != Kind::Shocker {
        if !crate::intiface::connected(app) {
            return refused("Not done: Intiface isn't connected");
        }
        crate::toys::holds::claim_as_host(app, &control, &command);
        crate::controls::run(app, &control, &command, None);
        return Answer::Done(what);
    }

    let wait = crate::openshock::cooldown_left(app, &target.control_id);
    if wait > 0 {
        return Answer::Refused(format!("Not done: {name} is cooling down, {} left", crate::duration::seconds(wait)));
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
        let say = |act, limit| order(&toy, act, &Devices { toy_limit: limit, ..Default::default() }, "off").map(|(command, what)| (command["value"].as_f64().unwrap(), what));
        assert_eq!(say(Act::Level(30), 0.5), Some((0.3, "Lush 30%".into())));
        assert_eq!(say(Act::Level(100), 0.5), Some((0.5, "Lush 50%, your limit".into())));
        assert_eq!(say(Act::On, 0.5), Some((0.5, "Lush 50%".into())));
        assert_eq!(say(Act::On, 7.0), Some((1.0, "Lush 100%".into())));
        assert_eq!(say(Act::Off, 0.5), Some((0.0, "Lush off".into())));
        assert_eq!(say(Act::Fire, 0.5), None);

        let capped = json!({ "type": "intiface-toy", "name": "Lush", "maxIntensity": 0.4 });
        let (command, what) = order(&capped, Act::On, &Devices { toy_limit: 1.0, ..Default::default() }, "off").unwrap();
        assert_eq!((command["value"].as_f64(), what.as_str()), (Some(0.4), "Lush 40%"));
    }

    #[test]
    fn patterns_are_picked_from_the_control() {
        let control = json!({ "type": "intiface-pattern", "name": "Fun", "allowedPatterns": [{ "id": "a", "name": "Wave" }, { "id": "b", "name": "Pulse" }] });
        let say = |act, playing| order(&control, act, &Devices::default(), playing).map(|(command, _)| command["value"].as_str().unwrap().to_owned());
        assert_eq!(say(Act::Pick(1), "off").as_deref(), Some("b"));
        assert_eq!(say(Act::Pick(2), "off"), None);
        assert_eq!(say(Act::Next, "off").as_deref(), Some("a"));
        assert_eq!(say(Act::Next, "b").as_deref(), Some("a"));
        assert_eq!(say(Act::Previous, "a").as_deref(), Some("b"));
        assert_eq!(say(Act::Off, "a").as_deref(), Some("off"));
    }

    #[test]
    fn a_shocker_with_a_choice_is_never_left_to_chance() {
        let control = |kind: &str, min: u32, max: u32| json!({ "type": kind, "name": "Leg", "intensity": { "min": min, "max": max }, "duration": { "min": 300, "max": 3000 } });
        let fire = |control: &Value, shock_power, shock_ms| order(control, Act::Fire, &Devices { shock_power, shock_ms, ..Default::default() }, "off").unwrap();
        let (command, what) = fire(&control("open-shock-choice", 0, 50), 10.0, 500.0);
        assert_eq!((command, what.as_str()), (json!({ "type": "open-shock-choice", "intensity": 10.0, "duration": 500.0 }), "Leg at 10% for 0.5s"));
        assert_eq!(fire(&control("open-shock-choice", 0, 50), 100.0, 9000.0).1, "Leg at 50% for 3s");
        assert_eq!(fire(&control("open-shock-choice", 20, 50), 10.0, 100.0).1, "Leg at 20% for 0.3s");
        assert_eq!(fire(&control("open-shock-fixed", 25, 25), 10.0, 500.0), (json!({ "type": "open-shock-fixed" }), "Leg".into()));
        assert_eq!(order(&control("open-shock-choice", 0, 50), Act::Level(100), &Devices::default(), "off"), None);
    }
}
