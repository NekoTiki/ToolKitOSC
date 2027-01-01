//! A viewer's command, checked and run here instead of in the webview, so it works the same while
//! the window is hidden, busy or reloading. The checks and their order are the ones
//! `useWebsocketHost.ts` had:
//! 1. Stop everything is on: dropped, not logged.
//! 2. The control is looked up and the command checked against it for this viewer (their groups
//!    open it up). An unknown control is still logged and accepted, without running anything; a
//!    command the checks refuse is dropped.
//! 3. A viewer's own pattern and an OWO control may need them signed in, and a hidden group is
//!    never reachable.
//! 4. Ban, then "who can use your controls", then the rate limit, each with its own reply.
//! 5. A live recording only moves the toy. Anything else runs, is accepted (shown to every
//!    viewer as the last action), may start automations, and is logged (see `activity`) and goes to
//!    the webview to be announced (`command-executed`).
//!
//! An AI assistant's command (see `crate::mcp`) goes through `assistant`: the same steps, as a
//! viewer in the built-in Assistants group, minus what only makes sense for the share page.
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use super::limits::{self, VIEWER_LIVE_ID, VIEWER_PATTERN_ID};
use super::same_instance::{self, Access};
use super::viewer;
use crate::controls::ByViewer;
use crate::toys::holds;

/// The same fixed window as the relay's: 20 commands a second, 50 when signed in. Only clears a
/// dragged slider, which the share page already slows to about 10 a second.
const RATE_WINDOW: Duration = Duration::from_secs(1);
const RATE_MAX: u32 = 20;
const RATE_MAX_SIGNED_IN: u32 = 50;

static LIVE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static RATE: Mutex<Option<HashMap<String, (u32, Instant)>>> = Mutex::new(None);

fn rate_limited(peer_id: &str, max: u32) -> bool {
    let mut guard = RATE.lock().unwrap();
    let buckets = guard.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    let bucket = buckets.entry(peer_id.to_owned()).or_insert((0, now));
    if now.duration_since(bucket.1) >= RATE_WINDOW {
        *bucket = (1, now);
        return false;
    }
    bucket.0 += 1;
    bucket.0 > max
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn lets_go(command: &Value, was_live: bool) -> bool {
    let value = command.get("value");
    match text(command, "type") {
        Some(crate::openshock::HOLD_TYPE) => value == Some(&json!(false)),
        Some("bhaptics") => value == Some(&json!("hold")) && command.get("motors").and_then(Value::as_array).is_some_and(Vec::is_empty),
        Some("intiface-pattern") => was_live && value == Some(&json!(VIEWER_LIVE_ID)) && command.get("level").and_then(Value::as_f64) == Some(0.0),
        _ => false
    }
}

/// One `{type: 'command', from, message}` from the server.
pub fn handle(app: &AppHandle, envelope: &Value) {
    if crate::automations::is_paused(app) {
        return;
    }
    let Some(peer_id) = text(envelope, "from") else {
        return;
    };
    let message = envelope.get("message").cloned().unwrap_or(Value::Null);
    let (Some(group_id), Some(control_id)) = (text(&message, "groupId"), text(&message, "controlId")) else {
        return;
    };

    // Nothing is decided before the webview has said what the controls and rules are.
    let Some((policy, client)) = super::policy_and_client(app, peer_id) else {
        tracing::debug!("Viewer command before the controls are known, dropped");
        return;
    };
    let Some(viewer) = viewer::describe(&client) else {
        return;
    };

    let groups = crate::setup::viewers::groups_of(app, &viewer.key);
    let control = crate::setup::find_control(app, group_id, control_id).map(|control| limits::resolve_control_for_viewer(&control, &groups));
    let command = match &control {
        Some(control) => match limits::sanitize_command(control, &message) {
            Some(command) => Some(command),
            // A lock, a limit or a cooldown held it back: automations can say so.
            None => {
                let name = text(control, "name").unwrap_or_default();
                crate::automations::note_viewer(app, &viewer.display_name, name, None, &groups);
                crate::automations::event(app, &crate::automations::model::AppEvent::ViewerHeldBack);
                return;
            }
        },
        None => None
    };

    let kind = command.as_ref().and_then(|c| text(c, "type"));
    let pattern_id = command.as_ref().and_then(|c| text(c, "value"));
    let viewer_pattern = kind == Some("intiface-pattern") && matches!(pattern_id, Some(VIEWER_PATTERN_ID | VIEWER_LIVE_ID));
    let signed_in_only = control.as_ref().and_then(|c| c.pointer("/viewerPatterns/signedInOnly")).and_then(Value::as_bool).unwrap_or(false);
    // The OWO Skin is kept to signed-in viewers unless the control says otherwise.
    let owo_signed_in_only = kind == Some("owo") && control.as_ref().and_then(|c| c.get("signedInOnly")).and_then(Value::as_bool).unwrap_or(true);
    let needs_sign_in = (viewer_pattern && signed_in_only) || owo_signed_in_only;
    if (needs_sign_in && viewer.discord_id.is_none()) || crate::setup::is_group_hidden(app, group_id) {
        return;
    }

    if !admitted(app, &policy, &viewer) {
        return;
    }
    let live = format!("{peer_id}:{control_id}");
    let letting_go = command.as_ref().is_some_and(|command| lets_go(command, LIVE.lock().unwrap().contains(&live)));
    if !letting_go && same_instance::check(app).is_some_and(|check| check.access(&viewer) != Access::Ok) {
        return;
    }
    // Deliberately no delay before this: a dragged slider's position on the share page waits for
    // this round trip.
    if too_fast(app, &viewer) {
        return;
    }

    if let (Some(control), Some(command)) = (&control, &command) {
        if !holds::claim(app, &holds::Who::Viewer(viewer.key.clone()), &viewer.display_name, control, command) {
            if letting_go {
                LIVE.lock().unwrap().remove(&live);
            }
            return;
        }
    }

    let viewer_name = policy.show_viewers.then(|| viewer.display_name.clone());

    // Live values while a viewer records only move the toy: nothing to log, announce or show.
    if kind == Some("intiface-pattern") && pattern_id == Some(VIEWER_LIVE_ID) {
        if let (Some(control), Some(command)) = (&control, &command) {
            if command.get("level").and_then(Value::as_f64) == Some(0.0) {
                LIVE.lock().unwrap().remove(&live);
            } else {
                LIVE.lock().unwrap().insert(live);
            }
            crate::controls::run(app, control, command, Some(ByViewer { name: viewer_name }));
        }
        return;
    }

    let Some(accepted) = execute(app, peer_id, Some(&viewer), &viewer.display_name, viewer_name, control.as_ref(), command.as_ref(), &message, viewer_pattern, &groups) else {
        return;
    };

    // Shown to every viewer as the share page's last action.
    let mut reply = accepted;
    reply["peerId"] = json!(peer_id);
    super::send_message(app, "command-accepted", reply);
}

fn admitted(app: &AppHandle, policy: &super::policy::Policy, viewer: &viewer::Viewer) -> bool {
    let peer_id = &viewer.peer_id;
    if let Some(ban) = crate::setup::viewers::banned(app, &viewer.ip, viewer.discord_id.as_deref()) {
        super::send_message(app, "client-banned", json!({ "peerId": peer_id, "scope": ban.scope, "reason": ban.reason }));
        return false;
    }
    // The server keeps everyone else waiting; this holds if it didn't (an older server).
    let not_let_in = policy.client_type == "approved" && !viewer.discord_id.as_deref().is_some_and(|id| crate::setup::viewers::is_approved(app, id));
    let refused = if viewer.from_app { !remote_allowed(app, &policy.remote_access, viewer) } else { !viewer::passes_client_check(&policy.client_type, viewer) || not_let_in };
    if refused {
        super::send_message(
            app,
            "client-invalid",
            json!({ "peerId": peer_id, "reason": "Client failed validation", "type": policy.client_type })
        );
    }
    !refused
}

fn too_fast(app: &AppHandle, viewer: &viewer::Viewer) -> bool {
    let max = if viewer.discord_id.is_some() { RATE_MAX_SIGNED_IN } else { RATE_MAX };
    let limited = rate_limited(&viewer.peer_id, max);
    if limited {
        super::send_message(app, "rate-limited", json!({ "peerId": viewer.peer_id, "reason": "You are sending commands too quickly - slow down." }));
    }
    limited
}

pub fn ask_for_toy(app: &AppHandle, envelope: &Value) {
    if crate::automations::is_paused(app) {
        return;
    }
    let message = envelope.get("message").unwrap_or(&Value::Null);
    let (Some(peer_id), Some(group_id), Some(control_id)) = (text(envelope, "from"), text(message, "groupId"), text(message, "controlId")) else {
        return;
    };
    let Some((policy, client)) = super::policy_and_client(app, peer_id) else {
        return;
    };
    let Some(viewer) = viewer::describe(&client) else {
        return;
    };
    if !admitted(app, &policy, &viewer) || same_instance::check(app).is_some_and(|check| check.access(&viewer) != Access::Ok) || too_fast(app, &viewer) || crate::setup::is_group_hidden(app, group_id) {
        return;
    }
    let groups = crate::setup::viewers::groups_of(app, &viewer.key);
    let control = crate::setup::find_control(app, group_id, control_id).map(|control| limits::resolve_control_for_viewer(&control, &groups));
    if let Some(control) = control.filter(|control| !crate::overlay::panel::pinned::is_locked(control)) {
        holds::ask(app, &viewer, &control);
    }
}

/// Remote access, checked again here in case the server didn't (an older one).
fn remote_allowed(app: &AppHandle, remote_access: &str, viewer: &viewer::Viewer) -> bool {
    let Some(id) = viewer.discord_id.as_deref() else {
        return false;
    };
    match remote_access {
        "discord" => true,
        "ask" => crate::setup::viewers::remote_members(app).iter().any(|member| member == id),
        _ => false
    }
}

/// The id an assistant's commands are logged under, like a viewer's session id.
pub fn assistant_peer_id(name: &str) -> String {
    format!("assistant:{name}")
}

/// An AI assistant's command, checked as a viewer's in the built-in Assistants group: Stop
/// everything, hidden groups, and the control's locks and limits for that group in the active
/// profile. Bans, "who can use your controls", sign-in and the share page's rate limit are about
/// share page viewers and don't apply; the MCP server has its own rate limit. Returns what ran, or
/// why not, as the assistant reads it.
pub fn assistant(app: &AppHandle, name: &str, message: &Value) -> Result<Value, String> {
    if crate::automations::is_paused(app) {
        return Err("Stopped by host: Stop everything is on, and only the host can resume".to_owned());
    }
    let (Some(group_id), Some(control_id)) = (text(message, "groupId"), text(message, "controlId")) else {
        return Err("Needs groupId and controlId".to_owned());
    };
    if crate::setup::is_group_hidden(app, group_id) {
        return Err("That control's group is hidden".to_owned());
    }
    let control = crate::setup::find_control(app, group_id, control_id).ok_or("No such control: get the ids from list_controls")?;
    let groups = [crate::mcp::ASSISTANTS_GROUP.to_owned()];
    let control = limits::resolve_control_for_viewer(&control, &groups);
    let command = limits::sanitize_command(&control, message)
        .ok_or("Refused: the control is locked for assistants or unavailable, or the value isn't one it takes")?;
    if !holds::claim(app, &holds::Who::Assistant(name.to_owned()), name, &control, &command) {
        return Err("Someone else is using that toy right now: try again later".to_owned());
    }
    let kind = text(&command, "type");
    let pattern_id = text(&command, "value");
    let viewer_pattern = kind == Some("intiface-pattern") && matches!(pattern_id, Some(VIEWER_PATTERN_ID | VIEWER_LIVE_ID));
    execute(app, &assistant_peer_id(name), None, name, Some(name.to_owned()), Some(&control), Some(&command), message, viewer_pattern, &groups)
        .ok_or_else(|| "Played live, nothing to report".to_owned())
}

/// Runs a checked command and logs it and tells the rest of the app: the webview announces it
/// (`command-executed`), the headset toast names `who`, and automations may start. Returns what
/// was accepted, or None for a live recording, which only moves the toy.
#[allow(clippy::too_many_arguments)]
fn execute(
    app: &AppHandle,
    peer_id: &str,
    viewer: Option<&viewer::Viewer>,
    who: &str,
    viewer_name: Option<String>,
    control: Option<&Value>,
    command: Option<&Value>,
    message: &Value,
    viewer_pattern: bool,
    groups: &[String]
) -> Option<Value> {
    let group_id = text(message, "groupId").unwrap_or_default();
    let control_id = text(message, "controlId").unwrap_or_default();
    let kind = command.and_then(|c| text(c, "type"));
    let outcome = match (control, command) {
        (Some(control), Some(command)) => crate::controls::run(app, control, command, Some(ByViewer { name: viewer_name })),
        _ => Default::default()
    };
    if outcome.live {
        return None;
    }

    let sent = command.unwrap_or(message);
    let control_name = control
        .and_then(|c| text(c, "name"))
        .filter(|name| !name.is_empty())
        .or_else(|| text(message, "controlName").filter(|name| !name.is_empty()))
        .unwrap_or(control_id);
    let accepted = json!({
        "groupId": group_id,
        "controlId": control_id,
        "controlName": control_name,
        "type": message.get("type"),
        "value": outcome.shock.clone().or_else(|| sent.get("value").cloned())
    });

    crate::activity::add(
        app,
        crate::activity::Command {
            peer_id: peer_id.to_owned(),
            discord_id: viewer.and_then(|viewer| viewer.discord_id.clone()),
            ip: viewer.map(|viewer| viewer.ip.clone()).unwrap_or_default(),
            group_id: group_id.to_owned(),
            control_id: control_id.to_owned(),
            control_name: control_name.to_owned(),
            kind: text(message, "type").unwrap_or_default().to_owned(),
            value: accepted.get("value").cloned(),
            samples: command.filter(|_| viewer_pattern).and_then(|c| c.get("samples")).cloned(),
            created_at: crate::setup::viewers::now_ms() as i64,
            ..Default::default()
        },
        outcome.pattern_run.filter(|_| viewer_pattern)
    );

    // The webview notes who used the control last and posts to the chatbox.
    let mut executed = accepted.clone();
    executed["peerId"] = json!(peer_id);
    let _ = app.emit("command-executed", executed);

    // Toasts are only for you, so they name the viewer whatever the share page shows.
    let value = outcome.shock.as_ref().or_else(|| sent.get("value"));
    crate::overlay::viewer_command(app, who, control, kind.unwrap_or_default(), control_name, value);
    crate::automations::note_viewer(app, who, control_name, value, groups);

    // Automations can start from it. A shock that didn't go out (cooldown) doesn't count.
    if let Some(control) = control {
        let control_type = text(control, "type").map(str::to_owned);
        if !control_type.as_deref().is_some_and(crate::openshock::is_shocker) || outcome.shock.is_some() {
            crate::automations::event(
                app,
                &crate::automations::model::AppEvent::ViewerCommand { control_id: Some(control_id.to_owned()), control_type }
            );
        }
    }
    Some(accepted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_letting_go_gets_past_the_instance_check() {
        assert!(lets_go(&json!({ "type": "open-shock-hold", "value": false, "holdId": 1.0 }), true));
        assert!(lets_go(&json!({ "type": "bhaptics", "value": "hold", "motors": [] }), true));
        assert!(lets_go(&json!({ "type": "intiface-pattern", "value": "viewer-live", "level": 0.0 }), true));
        assert!(!lets_go(&json!({ "type": "open-shock-hold", "value": true, "holdId": 1.0, "level": 0.1 }), true));
        assert!(!lets_go(&json!({ "type": "bhaptics", "value": "hold", "motors": [1] }), true));
        assert!(!lets_go(&json!({ "type": "bhaptics", "value": "tap", "motors": [] }), true));
        assert!(!lets_go(&json!({ "type": "intiface-pattern", "value": "viewer-live", "level": 0.2 }), true));
        assert!(!lets_go(&json!({ "type": "intiface-pattern", "value": "viewer-live", "level": 0.0 }), false));
        assert!(!lets_go(&json!({ "type": "boolean", "value": false }), true));
    }

    #[test]
    fn rate_limit_counts_per_peer_and_window() {
        for _ in 0..3 {
            assert!(!rate_limited("test-peer-a", 3));
        }
        assert!(rate_limited("test-peer-a", 3));
        assert!(!rate_limited("test-peer-b", 3));
    }
}
