//! The share page settings viewer commands are checked against, as the webview last pushed them
//! (`server_set_policy`). Controls are in `setup`, and so are viewer groups and bans.
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    /// Who may use controls: `everyone`, `username`, `discord` or `approved`.
    #[serde(default)]
    pub client_type: String,
    /// Whether viewers see each other's names (a viewer's pattern says whose it is).
    #[serde(default)]
    pub show_viewers: bool,
    /// Who may control you from their app: `off`, `discord` or `ask`.
    #[serde(default)]
    pub remote_access: String,
    #[serde(default)]
    pub same_instance: bool,
    #[serde(default)]
    pub toy_sharing: crate::toys::holds::Sharing
}

/// The widest limits any viewer gets on a control: the profile's, opened up by every group rule.
fn widest_limits(control: &Value) -> Option<Value> {
    let groups: Vec<String> = control.get("groupRules").and_then(Value::as_object).map(|rules| rules.keys().cloned().collect()).unwrap_or_default();
    super::limits::resolve_control_for_viewer(control, &groups).get("limits").cloned().filter(|limits| !limits.is_null())
}

fn controls(groups: &[Value]) -> impl Iterator<Item = &Value> {
    groups.iter().filter_map(|group| group.get("controls")?.as_array()).flatten()
}

fn started_by(app: &AppHandle, control: &Value) -> Option<crate::controls::ByViewer> {
    crate::toys::viewer_asks(app, &crate::controls::actuators(control)).then(Default::default)
}

/// A profile turned on, or its limits changed while on: running toys are brought within the new
/// limits. A toy above its new max drops to it, and a pattern that's now blocked stops (a viewer's
/// own pattern too: it was clamped to the old limits). Only ever lowers, so it can't start
/// anything; avatar parameters are left alone. Uses the most any group gets, so a friend's toy
/// isn't cut to what everyone else may set.
pub fn clamp_running(app: &AppHandle, previous: Option<&[Value]>, groups: &[Value]) {
    for control in controls(groups) {
        let Some(id) = control.get("id").and_then(Value::as_str) else {
            continue;
        };
        if control.get("type").and_then(Value::as_str) == Some("intiface-toy") {
            let max = super::limits::toy_max(control);
            if crate::controls::toy_level(id) > max {
                crate::controls::run(app, control, &json!({ "type": "intiface-toy", "value": max }), started_by(app, control));
            }
        }
        let Some(limits) = widest_limits(control) else {
            continue;
        };
        let before = previous
            .and_then(|previous| controls(previous).find(|c| c.get("id").and_then(Value::as_str) == Some(id)))
            .and_then(widest_limits);
        if before.as_ref() == Some(&limits) {
            continue;
        }

        match control.get("type").and_then(Value::as_str) {
            Some("intiface-toy") => {
                let (_, max) = super::limits::limit_range(Some(&limits));
                if crate::controls::toy_level(id) > max {
                    crate::controls::run(app, control, &json!({ "type": "intiface-toy", "value": max }), started_by(app, control));
                }
            }
            Some("intiface-pattern") => {
                let current = crate::toys::patterns::value(app, id);
                let blocked = current == super::limits::VIEWER_PATTERN_ID || super::limits::is_option_disabled(Some(&limits), &json!(current));
                if current != super::limits::OFF_ID && blocked {
                    crate::controls::run(app, control, &json!({ "type": "intiface-pattern", "value": super::limits::OFF_ID }), None);
                }
            }
            _ => {}
        }
    }
}
