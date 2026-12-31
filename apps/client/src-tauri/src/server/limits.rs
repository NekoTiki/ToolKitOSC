//! The checks a viewer's command goes through. Only the desktop app runs them: the relay forwards
//! commands as they come, and viewers and its stats only see what this let through. The cases are in
//! `packages/shared-ui/src/utils/controlLimits.vectors.json`. Its `resolved` part is also what
//! `resolveControlForViewer` (shared-ui) shows each viewer, so that part must agree with
//! `resolve_control_for_viewer` here (vitest there, `cargo test` here).
//!
//! Controls and commands stay JSON (`serde_json::Value`), as they arrive: every control type
//! passes through without a Rust copy of its shape.
use std::collections::BTreeSet;

use serde_json::{json, Map, Value};

use crate::bhaptics::model::Position;
use crate::owo::model::Muscle;

pub const OFF_ID: &str = "off";
pub const VIEWER_PATTERN_ID: &str = "viewer";
pub const VIEWER_LIVE_ID: &str = "viewer-live";
pub const HOST_PATTERN_ID: &str = "host";
pub const PATTERN_SAMPLE_MS: f64 = 50.0;
pub const PATTERN_MIN_MS: f64 = 1000.0;
pub const PATTERN_MAX_MS: f64 = 60000.0;

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

/// JS `===` for the JSON values options are keyed by: numbers compare by value (1 and 1.0 are the
/// same), everything else exactly.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b
    }
}

fn number(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64)
}

/// JS `Number.isInteger`, as a usable index.
fn index(value: Option<&Value>) -> Option<usize> {
    let value = number(value)?;
    (value.fract() == 0.0 && value >= 0.0).then_some(value as usize)
}

pub fn is_option_disabled(limits: Option<&Value>, key: &Value) -> bool {
    limits
        .and_then(|limits| limits.get("disabledOptions"))
        .and_then(Value::as_array)
        .is_some_and(|options| options.iter().any(|option| same(option, key)))
}

/// The range a viewer may set on a Slider or Toy, 0–1.
pub fn limit_range(limits: Option<&Value>) -> (f64, f64) {
    let min = clamp(number(limits.and_then(|l| l.get("min"))).unwrap_or(0.0), 0.0, 1.0);
    let max = clamp(number(limits.and_then(|l| l.get("max"))).unwrap_or(1.0), min, 1.0);
    (min, max)
}

pub fn toy_max(control: &Value) -> f64 {
    number(control.get("maxIntensity")).unwrap_or(1.0).clamp(0.0, 1.0)
}

pub fn toy_range(control: &Value) -> (f64, f64) {
    let (min, max) = limit_range(control.get("limits"));
    let max = max.min(toy_max(control));
    (min.min(max), max)
}

/// Drops the parts that don't limit anything, so "no limits" is always `None`.
pub fn normalize_limits(limits: Option<&Value>) -> Option<Value> {
    let limits = limits.filter(|limits| limits.is_object())?;
    let mut normalized = Map::new();

    let min = number(limits.get("min")).filter(|min| *min > 0.0).map(|min| clamp(min, 0.0, 1.0));
    if let Some(min) = min {
        normalized.insert("min".into(), json!(min));
    }
    if let Some(max) = number(limits.get("max")).filter(|max| *max < 1.0) {
        normalized.insert("max".into(), json!(clamp(max, min.unwrap_or(0.0), 1.0)));
    }
    if let Some(options) = limits.get("disabledOptions").and_then(Value::as_array).filter(|options| !options.is_empty()) {
        normalized.insert("disabledOptions".into(), Value::Array(options.clone()));
    }
    for key in ["maxDurationMs", "stopsAfterMs", "minCooldownMs"] {
        if let Some(ms) = number(limits.get(key)).filter(|ms| *ms > 0.0) {
            normalized.insert(key.into(), json!(ms));
        }
    }
    for key in ["noViewerPatterns", "signedInOnly"] {
        if limits.get(key).and_then(Value::as_bool) == Some(true) {
            normalized.insert(key.into(), json!(true));
        }
    }

    (!normalized.is_empty()).then_some(Value::Object(normalized))
}

/// The most generous of several limits: the lowest min, the highest max, and only the options
/// every one blocks. Any "no limits" wins outright.
pub fn most_generous_limits(list: &[Option<Value>]) -> Option<Value> {
    if list.is_empty() || list.iter().any(|limits| normalize_limits(limits.as_ref()).is_none()) {
        return None;
    }

    let ranges: Vec<_> = list.iter().map(|limits| limit_range(limits.as_ref())).collect();
    let options: Vec<Vec<Value>> = list
        .iter()
        .map(|limits| limits.as_ref().and_then(|l| l.get("disabledOptions")).and_then(Value::as_array).cloned().unwrap_or_default())
        .collect();
    let (first, rest) = options.split_first()?;
    let disabled: Vec<Value> = first.iter().filter(|key| rest.iter().all(|keys| keys.iter().any(|k| same(k, key)))).cloned().collect();

    let longest = |key: &str| {
        let all: Option<Vec<f64>> = list.iter().map(|limits| number(limits.as_ref()?.get(key))).collect();
        all.map(|all| all.into_iter().fold(0.0, f64::max))
    };
    let every = |key: &str| list.iter().all(|limits| limits.as_ref().and_then(|l| l.get(key)).and_then(Value::as_bool) == Some(true));

    normalize_limits(Some(&json!({
        "min": ranges.iter().map(|r| r.0).fold(f64::INFINITY, f64::min),
        "max": ranges.iter().map(|r| r.1).fold(f64::NEG_INFINITY, f64::max),
        "disabledOptions": disabled,
        "maxDurationMs": longest("maxDurationMs"),
        "stopsAfterMs": longest("stopsAfterMs"),
        "noViewerPatterns": every("noViewerPatterns"),
        "signedInOnly": every("signedInOnly")
    })))
}

fn with_cooldown(limits: Option<Value>, cooldown: Option<f64>) -> Option<Value> {
    let mut limits = limits.unwrap_or_else(|| json!({}));
    let map = limits.as_object_mut()?;
    match cooldown {
        Some(ms) => map.insert("minCooldownMs".into(), json!(ms)),
        None => map.remove("minCooldownMs")
    };
    normalize_limits(Some(&limits))
}

fn at_most(map: &mut Map<String, Value>, key: &str, most: Option<f64>) {
    if let Some(most) = most {
        let lowest = number(map.get(key)).map_or(most, |value| value.min(most));
        map.insert(key.into(), json!(lowest));
    }
}

fn range_at_most(map: &mut Map<String, Value>, key: &str, most: Option<f64>) {
    if let Some(range) = map.get_mut(key).and_then(Value::as_object_mut) {
        at_most(range, "min", most);
        at_most(range, "max", most);
    }
}

fn without(map: &mut Map<String, Value>, key: &str, limits: &Value) {
    if let Some(list) = map.get_mut(key).and_then(Value::as_array_mut) {
        list.retain(|item| !is_option_disabled(Some(limits), item));
    }
}

const COOLDOWN_KEPT: &str = "yourCooldown";

fn longer_cooldown(map: &mut Map<String, Value>, least: Option<f64>) {
    if let Some(least) = least {
        let yours = number(map.get(COOLDOWN_KEPT)).or_else(|| number(map.get("cooldown"))).unwrap_or(0.0);
        map.insert(COOLDOWN_KEPT.into(), json!(yours));
        map.insert("cooldown".into(), json!(yours.max(least)));
    }
}

pub fn cooldowns(control: &Value) -> (f64, f64) {
    let yours = number(control.get(COOLDOWN_KEPT)).or_else(|| number(control.get("cooldown"))).unwrap_or(0.0).max(0.0);
    let unit = if control.get("type").and_then(Value::as_str) == Some("voice-fx") { 1000.0 } else { 1.0 };
    let least = number(control.pointer("/limits/minCooldownMs")).unwrap_or(0.0) / unit;
    (yours, yours.max(least))
}

fn lower_control(control: &mut Value) {
    let Some(limits) = normalize_limits(control.get("limits")) else {
        return;
    };
    let kind = control.get("type").and_then(Value::as_str).unwrap_or_default().to_owned();
    let Some(map) = control.as_object_mut() else {
        return;
    };
    let top = number(limits.get("max"));
    let longest = number(limits.get("maxDurationMs"));
    let cooldown = number(limits.get("minCooldownMs"));
    let signed_in_only = limits.get("signedInOnly").is_some();

    match kind.as_str() {
        "open-shock-shocker" | "open-shock-fixed" | "open-shock-choice" => {
            range_at_most(map, "intensity", top.map(|top| (top * 100.0).round()));
            range_at_most(map, "duration", longest);
            longer_cooldown(map, cooldown);
        }
        crate::openshock::HOLD_TYPE => {
            at_most(map, "maxIntensity", top);
            at_most(map, "maxHoldMs", longest);
        }
        "bhaptics" => {
            at_most(map, "maxIntensity", top);
            at_most(map, "maxHoldMs", longest);
            without(map, "effects", &limits);
        }
        "owo" => {
            at_most(map, "maxIntensity", top);
            at_most(map, "maxDurationMs", longest);
            longer_cooldown(map, cooldown);
            without(map, "muscles", &limits);
            without(map, "sensations", &limits);
            if signed_in_only {
                map.insert("signedInOnly".into(), json!(true));
            }
        }
        "voice-fx" => {
            at_most(map, "level", top);
            at_most(map, "seconds", longest.map(|ms| ms / 1000.0));
            longer_cooldown(map, cooldown.map(|ms| ms / 1000.0));
            without(map, "effects", &limits);
        }
        "intiface-pattern" => {
            if let Some(options) = map.get_mut("viewerPatterns").and_then(Value::as_object_mut) {
                at_most(options, "maxIntensity", top);
                at_most(options, "maxMs", longest);
                at_most(options, "stopsAfterMs", number(limits.get("stopsAfterMs")));
                if limits.get("noViewerPatterns").is_some() {
                    options.insert("enabled".into(), json!(false));
                }
                if signed_in_only {
                    options.insert("signedInOnly".into(), json!(true));
                }
            }
        }
        _ => {}
    }
}

/// One viewer's copy of a control: the profile's rules for everyone, opened up by the rules of the
/// groups they're in, the most generous winning. Leaves out `groupRules` and `viaGroup` (the
/// share page's badge, which the host doesn't need). `unavailable` is kept: no group can use a toy
/// that's offline.
pub fn resolve_control_for_viewer(control: &Value, group_ids: &[String]) -> Value {
    let mut base = control.clone();
    let group_rules = base.as_object_mut().and_then(|map| {
        map.remove("viaGroup");
        map.remove("groupRules")
    });

    let everyone_locked = control.get("locked").and_then(Value::as_bool).unwrap_or(false);
    let everyone_limits = normalize_limits(control.get("limits"));
    let candidates: Vec<Option<Value>> = group_ids
        .iter()
        .filter_map(|id| group_rules.as_ref()?.get(id).filter(|rule| rule.is_object()))
        .filter_map(|rule| {
            let locked = rule.get("locked").and_then(Value::as_bool).unwrap_or(everyone_locked);
            let limits = match rule.get("limits") {
                Some(limits) if !limits.is_null() => normalize_limits(Some(limits)),
                _ => everyone_limits.clone()
            };
            (!locked).then_some(limits)
        })
        .collect();

    if candidates.is_empty() {
        lower_control(&mut base);
        return base;
    }

    let cooldown = number(everyone_limits.as_ref().and_then(|limits| limits.get("minCooldownMs")));
    let mut open = Vec::with_capacity(candidates.len() + 1);
    if !everyone_locked {
        open.push(everyone_limits);
    }
    open.extend(candidates);
    let open: Vec<_> = open.into_iter().map(|limits| with_cooldown(limits, None)).collect();

    if let Some(map) = base.as_object_mut() {
        map.insert("locked".into(), Value::Bool(false));
        match with_cooldown(most_generous_limits(&open), cooldown) {
            Some(limits) => map.insert("limits".into(), limits),
            None => map.remove("limits")
        };
    }
    lower_control(&mut base);
    base
}

pub fn is_unnamed(option: &Value) -> bool {
    option.get("name").and_then(Value::as_str).is_some_and(|name| name.trim().is_empty())
}

/// Checks a viewer's command against the control it targets (locks, availability and limits
/// included). Returns the command to run, with slider and toy values clamped into range, or `None`
/// to drop it.
pub fn sanitize_command(control: &Value, command: &Value) -> Option<Value> {
    let kind = command.get("type")?.as_str()?;
    if control.get("type").and_then(Value::as_str) != Some(kind)
        || control.get("locked").and_then(Value::as_bool).unwrap_or(false)
        || control.get("unavailable").and_then(Value::as_bool).unwrap_or(false)
    {
        return None;
    }

    let limits = control.get("limits").filter(|limits| !limits.is_null());
    let value = command.get("value");

    match kind {
        "boolean" | "boolean-group" => {
            let value = value?.as_bool()?;
            Some(json!({ "type": kind, "value": value }))
        }
        "boolean-enum" => {
            let at = index(value)?;
            let input = control.get("inputs")?.as_array()?.get(at)?;
            let id = input.get("id").cloned().unwrap_or(Value::Null);
            (!is_option_disabled(limits, &id)).then(|| json!({ "type": kind, "value": value }))
        }
        "enum" | "step-enum" => {
            let at = index(value)?;
            let option = control.get("options")?.as_array()?.get(at).filter(|option| !is_unnamed(option))?;
            let key = option.get("value").cloned().unwrap_or(Value::Null);
            (!is_option_disabled(limits, &key)).then(|| json!({ "type": kind, "value": value }))
        }
        "slider" | "intiface-toy" => {
            let value = number(value)?;
            let (min, max) = if kind == "intiface-toy" { toy_range(control) } else { limit_range(limits) };
            Some(json!({ "type": kind, "value": clamp(value, min, max) }))
        }
        "intiface-pattern" => {
            let id = value?.as_str()?;
            if id == OFF_ID {
                return Some(json!({ "type": kind, "value": id }));
            }

            if id == VIEWER_PATTERN_ID || id == VIEWER_LIVE_ID {
                let options = control.get("viewerPatterns").filter(|options| !options.is_null())?;
                if !options.get("enabled").and_then(Value::as_bool).unwrap_or(false) {
                    return None;
                }
                // Nothing above the control's own cap or the profile's max is ever played.
                let cap = number(options.get("maxIntensity")).map(|cap| clamp(cap, 0.0, 1.0)).unwrap_or(f64::NAN);
                let top = cap.min(limit_range(limits).1);

                if id == VIEWER_LIVE_ID {
                    let level = number(command.get("level"))?;
                    return Some(json!({ "type": kind, "value": id, "level": clamp(level, 0.0, top) }));
                }

                let samples = command.get("samples")?.as_array()?;
                let max_ms = number(options.get("maxMs")).unwrap_or(f64::NAN).min(PATTERN_MAX_MS);
                let max_samples = (max_ms / PATTERN_SAMPLE_MS).floor();
                let count = samples.len() as f64;
                if count * PATTERN_SAMPLE_MS < PATTERN_MIN_MS || count > max_samples {
                    return None;
                }
                let samples: Option<Vec<f64>> = samples.iter().map(Value::as_f64).collect();
                // JS Math.round: halves go up. Every sample is 0 or more here, so `round` agrees.
                let samples: Vec<f64> = samples?.into_iter().map(|sample| clamp(sample, 0.0, top * 100.0).round()).collect();
                return Some(json!({ "type": kind, "value": id, "samples": samples }));
            }

            let allowed = control
                .get("allowedPatterns")
                .and_then(Value::as_array)
                .is_some_and(|patterns| patterns.iter().any(|pattern| pattern.get("id").and_then(Value::as_str) == Some(id)));
            (allowed && !is_option_disabled(limits, &json!(id))).then(|| json!({ "type": kind, "value": id }))
        }
        // Only a control that lets viewers choose passes their choice on; fire_control keeps it within
        // the control's ranges.
        "open-shock-shocker" | "open-shock-fixed" | "open-shock-choice" => {
            let mut sanitized = json!({ "type": kind });
            if kind == "open-shock-choice" {
                for key in ["intensity", "duration"] {
                    if let Some(choice) = command.get(key).filter(|choice| choice.as_f64().is_some_and(f64::is_finite)) {
                        sanitized[key] = choice.clone();
                    }
                }
            }
            Some(sanitized)
        }
        crate::openshock::HOLD_TYPE => {
            let holding = value?.as_bool()?;
            let hold_id = number(command.get("holdId"))?;
            if !holding {
                return Some(json!({ "type": kind, "value": false, "holdId": hold_id }));
            }
            let cap = number(control.get("maxIntensity")).map(|cap| clamp(cap, 0.0, 1.0))?;
            let level = clamp(number(command.get("level"))?, 0.0, cap);
            Some(json!({ "type": kind, "value": true, "holdId": hold_id, "level": level }))
        }
        "preset" | "button" => Some(json!({ "type": kind })),
        "bhaptics" => {
            let action = value?.as_str()?;
            // Nothing above the control's own cap or the profile's max is ever played.
            let cap = number(control.get("maxIntensity")).map(|cap| clamp(cap, 0.0, 1.0)).unwrap_or(f64::NAN);
            let level = cap.min(limit_range(limits).1);
            if action == "effect" {
                let effect = command.get("effect")?.as_str()?;
                let allowed = control.get("effects").and_then(Value::as_array).is_some_and(|effects| effects.iter().any(|e| e.as_str() == Some(effect)));
                return (allowed && crate::bhaptics::effects::exists(effect)).then(|| json!({ "type": kind, "value": action, "effect": effect, "level": level }));
            }
            if action != "hold" && action != "tap" {
                return None;
            }
            let position_name = command.get("position")?.as_str()?;
            let offered = control.get("positions")?.as_array()?.iter().any(|p| p.as_str() == Some(position_name));
            let position: Position = serde_json::from_value(json!(position_name)).ok().filter(|_| offered)?;
            let count = position.motors();
            let list = command.get("motors")?.as_array()?;
            if list.len() > count {
                return None;
            }
            let motors: Option<BTreeSet<usize>> = list.iter().map(|m| index(Some(m)).filter(|m| *m < count)).collect();
            let motors: Vec<usize> = motors?.into_iter().collect();
            if action == "tap" && motors.is_empty() {
                return None;
            }
            if action == "tap" {
                return Some(json!({ "type": kind, "value": action, "position": position_name, "motors": motors, "level": level }));
            }
            let hold_id = number(command.get("holdId"))?;
            let start = command.get("start").and_then(Value::as_bool).unwrap_or(false);
            Some(json!({ "type": kind, "value": action, "position": position_name, "motors": motors, "holdId": hold_id, "start": start, "level": level }))
        }
        "owo" => {
            let sensation = value?.as_str()?;
            let offered = control.get("sensations")?.as_array()?.iter().any(|s| s.as_str() == Some(sensation));
            if !offered || !crate::owo::sensations::exists(sensation) {
                return None;
            }
            let reachable = control.get("muscles")?.as_array()?;
            let list = command.get("muscles")?.as_array()?;
            if list.is_empty() || !list.iter().all(|muscle| reachable.contains(muscle)) {
                return None;
            }
            // In OWO's order, each once.
            let muscles: Vec<Value> = Muscle::ALL.iter().map(|muscle| json!(muscle)).filter(|muscle| list.contains(muscle)).collect();
            // Nothing above the control's own cap or the profile's max is ever played.
            let cap = number(control.get("maxIntensity")).map(|cap| clamp(cap, 0.0, 1.0)).unwrap_or(f64::NAN);
            let level = cap.min(limit_range(limits).1);
            Some(json!({ "type": kind, "value": sensation, "muscles": muscles, "level": level }))
        }
        "voice-fx" => {
            let on = value?.as_bool()?;
            // Only All in one lets the viewer say what plays: an effect it offers, within the
            // profile's range.
            if !on || control.get("kind").and_then(Value::as_str) != Some("pick") {
                return Some(json!({ "type": kind, "value": on }));
            }
            let effect = command.get("effect")?.as_str()?;
            let offered = control.get("effects")?.as_array()?.iter().any(|e| e.as_str() == Some(effect));
            if !offered || crate::voicefx::model::Effect::parse(effect).is_none() {
                return None;
            }
            let (min, max) = limit_range(limits);
            let level = clamp(number(command.get("level"))?, min, max);
            let timed = command.get("timed").and_then(Value::as_bool).unwrap_or(false);
            Some(json!({ "type": kind, "value": true, "effect": effect, "level": level, "timed": timed }))
        }
        _ => None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers compare by value at any depth (the TypeScript side writes 50, Rust 50.0).
    fn equal(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b)),
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len() && a.iter().all(|(key, value)| b.get(key).is_some_and(|other| equal(value, other)))
            }
            _ => match (a.as_f64(), b.as_f64()) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-12,
                _ => a == b
            }
        }
    }

    #[test]
    fn a_longer_profile_cooldown_is_only_for_viewers() {
        let control = json!({ "id": "c", "type": "open-shock-fixed", "cooldown": 1000, "limits": { "minCooldownMs": 5000 } });
        assert_eq!(cooldowns(&control), (1000.0, 5000.0));
        let resolved = resolve_control_for_viewer(&control, &[]);
        assert_eq!(resolved["cooldown"], json!(5000.0));
        assert_eq!(cooldowns(&resolved), (1000.0, 5000.0));

        let voice = json!({ "id": "v", "type": "voice-fx", "cooldown": 30, "limits": { "minCooldownMs": 60000 } });
        assert_eq!(cooldowns(&voice), (30.0, 60.0));
    }

    #[test]
    fn shared_vectors() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../../../../packages/shared-ui/src/utils/controlLimits.vectors.json")).unwrap();
        assert!(!cases.is_empty());

        for case in cases {
            let name = case["name"].as_str().unwrap();
            let groups: Vec<String> = serde_json::from_value(case.get("groupIds").cloned().unwrap_or(json!([]))).unwrap();
            let resolved = resolve_control_for_viewer(&case["control"], &groups);

            if let Some(expected) = case.get("resolved") {
                let got = json!({
                    "locked": resolved.get("locked").and_then(Value::as_bool).unwrap_or(false),
                    "limits": resolved.get("limits").cloned().unwrap_or(Value::Null)
                });
                assert!(equal(&got, expected), "{name}: resolved {got} vs {expected}");
            }
            for (key, expected) in case.get("lowered").and_then(Value::as_object).into_iter().flatten() {
                let got = resolved.get(key).unwrap_or(&Value::Null);
                assert!(equal(got, expected), "{name}: {key} is {got} vs {expected}");
            }

            let got = sanitize_command(&resolved, &case["command"]).unwrap_or(Value::Null);
            assert!(equal(&got, &case["expected"]), "{name}: {got} vs {}", case["expected"]);
        }
    }
}
