//! The host's link to the share server (`/host`). Rust owns the socket so it stays up while the
//! webview reloads, sits hidden in the tray or is busy. Viewer commands are checked and run here
//! (see `commands`), against the controls, groups and bans in `setup` and the share settings the
//! webview pushes (`policy`).
//! Other incoming messages go to the webview as `server-message` events, and it sends its own
//! through `server_send`. Avatar parameter values go straight from the OSC receive path to the
//! server (see `on_parameter`), for the parameters the webview asked for. The token it signs in
//! with stays here too (see `auth`).
pub mod auth;
pub mod viewer_commands;
pub mod limits;
mod link;
pub mod policy;
pub mod same_instance;
pub mod viewer;
pub mod commands;

use std::collections::HashSet;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

use crate::state::AppState;
use crate::types::OscMessage;
use crate::wrist::protocol::{Answer, Ask};

const JUST_THIS_TIME_MS: u64 = 4 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Closed,
    Connecting,
    Open,
    /// The server refused the token (`auth-error`). Not retried.
    Rejected,
    /// The server speaks another protocol version (`protocol-mismatch`). Not retried.
    Mismatch
}

pub enum LinkCommand {
    Send(String),
    Shutdown
}

struct Link {
    /// Tells a stale task (one being shut down) apart from the current one.
    id: u64,
    url: String,
    token: Option<String>,
    protocol_version: u32,
    tx: mpsc::UnboundedSender<LinkCommand>
}

#[derive(Default)]
struct Inner {
    link: Option<Link>,
    next_id: u64,
    status: Option<Status>,
    /// Set by `auth-success`. Until then the server takes nothing but `auth-token`.
    authed: bool,
    /// Avatar parameters whose values the share page shows (see `set_forwarded`).
    forwarded: HashSet<String>,
    /// The last `auth-success` and `client-list`, replayed to a webview that comes back to a link
    /// that's already up (a reload), so it learns what it missed.
    auth_success: Option<String>,
    client_list: Option<String>,
    vrchat_account: Option<serde_json::Value>,
    /// The viewers connected now, from the last `client-list`, with names kept up to date.
    clients: Vec<serde_json::Value>,
    waiting: Vec<serde_json::Value>,
    /// The rules viewer commands are checked against (see `policy`). Kept across
    /// reconnects and webview reloads.
    policy: Option<policy::Policy>
}

impl Inner {
    fn forget_session(&mut self) {
        self.authed = false;
        self.auth_success = None;
        self.client_list = None;
        self.vrchat_account = None;
        self.clients.clear();
        self.waiting.clear();
    }
}

#[derive(Default)]
pub struct Server {
    inner: Mutex<Inner>,
    pub auth: auth::Auth
}

fn server(app: &AppHandle) -> &Server {
    &app.state::<AppState>().inner().server
}

/// Connects to `url` (the server's `/host` socket), signed in with its token when there is one.
/// Asking again for the link that's already up keeps it and replays its state instead.
pub fn connect(app: &AppHandle, url: String, protocol_version: u32) {
    let token = auth::token(app, &url);
    let replay = {
        let mut inner = server(app).inner.lock().unwrap();
        let same = inner.link.as_ref().is_some_and(|link| link.url == url && link.token == token);

        if same {
            {
            let account = inner.vrchat_account.as_ref().map(|account| serde_json::json!({ "type": "vrchat-account", "message": account }).to_string());
            Some((inner.status, [inner.auth_success.clone(), account, inner.client_list.clone()]))
        }
        } else {
            if let Some(old) = inner.link.take() {
                let _ = old.tx.send(LinkCommand::Shutdown);
            }
            inner.next_id += 1;
            inner.forget_session();

            let id = inner.next_id;
            let app_version = app.package_info().version.to_string();
            let auth = token.as_deref().map(|token| auth_message(token, protocol_version, &app_version));
            let tx = link::spawn(app.clone(), id, url.clone(), auth);
            inner.link = Some(Link { id, url, token, protocol_version, tx });
            None
        }
    };

    if let Some((status, missed)) = replay {
        if let Some(status) = status {
            let _ = app.emit("server-status", status);
        }
        if status == Some(Status::Open) {
            for text in missed.into_iter().flatten() {
                let _ = app.emit("server-message", text);
            }
            emit_online(app);
        }
    }
}

/// The token for the linked server changed (signed in or out, or loaded at startup): connects
/// again with the new one. Nothing happens while it's the same.
pub fn refresh(app: &AppHandle) {
    let target = {
        let inner = server(app).inner.lock().unwrap();
        inner.link.as_ref().map(|link| (link.url.clone(), link.protocol_version))
    };
    if let Some((url, protocol_version)) = target {
        connect(app, url, protocol_version);
    }
}

pub fn disconnect(app: &AppHandle) {
    let link = {
        let mut inner = server(app).inner.lock().unwrap();
        inner.forget_session();
        inner.link.take()
    };

    if let Some(link) = link {
        let _ = link.tx.send(LinkCommand::Shutdown);
        set_status(app, link.id, Status::Closed);
    }
}

/// Sends one `{type, message}` envelope. Dropped while there's no open link, as the webview's
/// socket did.
pub fn send(app: &AppHandle, text: String) {
    if let Some(link) = server(app).inner.lock().unwrap().link.as_ref() {
        let _ = link.tx.send(LinkCommand::Send(text));
    }
}

pub fn url(app: &AppHandle) -> Option<String> {
    server(app).inner.lock().unwrap().link.as_ref().map(|link| link.url.clone())
}

/// The webview's rules, for checking viewer commands.
pub fn set_policy(app: &AppHandle, policy: policy::Policy) {
    let sharing = policy.toy_sharing.clone();
    let before = server(app).inner.lock().unwrap().policy.replace(policy).map(|policy| policy.toy_sharing);
    if !sharing.one_at_a_time && before.is_some_and(|before| before != sharing) {
        crate::toys::holds::clear(app);
    }
    crate::toys::holds::changed(app);
    same_instance::sync(app, false);
}

pub fn show_viewers(app: &AppHandle) -> bool {
    server(app).inner.lock().unwrap().policy.as_ref().is_some_and(|policy| policy.show_viewers)
}

pub fn toy_sharing(app: &AppHandle) -> crate::toys::holds::Sharing {
    server(app).inner.lock().unwrap().policy.as_ref().map(|policy| policy.toy_sharing.clone()).unwrap_or_default()
}

pub fn vrchat_id(app: &AppHandle) -> Option<String> {
    server(app).inner.lock().unwrap().vrchat_account.as_ref()?.get("id")?.as_str().map(str::to_owned)
}

/// Whether the server signed us in, so it takes more than `auth-token`.
pub fn authed(app: &AppHandle) -> bool {
    server(app).inner.lock().unwrap().authed
}

/// The link's state, None before the first connect.
pub fn status(app: &AppHandle) -> Option<Status> {
    server(app).inner.lock().unwrap().status
}

/// How many viewers are on the share page, and how many of them signed in.
pub fn viewer_counts(app: &AppHandle) -> (usize, usize) {
    let online = online(app);
    (online.len(), online.iter().filter(|viewer| viewer.discord_id.is_some()).count())
}

pub fn online(app: &AppHandle) -> Vec<viewer::Online> {
    let clients = server(app).inner.lock().unwrap().clients.clone();
    let mut online = viewer::online(&clients);
    if let Some(check) = same_instance::check(app) {
        for client in clients.iter().filter_map(viewer::describe) {
            if let Some(person) = online.iter_mut().find(|person| person.key == client.key) {
                person.access = Some(check.access(&client));
            }
        }
    }
    online
}

fn emit_online(app: &AppHandle) {
    let online = online(app);
    crate::toys::holds::present(app, &online.iter().map(|viewer| viewer.key.clone()).collect());
    let _ = app.emit("viewers-online", online);
}

/// The viewers on the share page now, each with the viewer groups they're in.
pub fn viewers(app: &AppHandle) -> Vec<(viewer::Online, Vec<String>)> {
    online(app)
        .into_iter()
        .map(|viewer| {
            let groups = crate::setup::viewers::groups_of(app, &viewer.key);
            (viewer, groups)
        })
        .collect()
}

/// The rules, and the connected viewer with this session id.
fn policy_and_client(app: &AppHandle, peer_id: &str) -> Option<(policy::Policy, serde_json::Value)> {
    let inner = server(app).inner.lock().unwrap();
    let client = inner
        .clients
        .iter()
        .find(|client| client.get("peerId").and_then(serde_json::Value::as_str) == Some(peer_id))?
        .clone();
    Some((inner.policy.clone()?, client))
}

fn ask_of(entry: &serde_json::Value) -> Ask {
    let text = |key: &str| entry.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    Ask { peer_id: text("peerId"), discord_id: text("discordId"), name: text("name"), avatar: text("avatar"), app: text("via") == "app" }
}

pub fn waiting(app: &AppHandle) -> Vec<Ask> {
    server(app).inner.lock().unwrap().waiting.iter().map(ask_of).collect()
}

pub fn answer_request(app: &AppHandle, peer_id: &str, answer: Answer) -> Result<(), String> {
    use crate::setup::viewers;
    let ask = waiting(app).into_iter().find(|ask| ask.peer_id == peer_id).ok_or("They're not waiting any more")?;
    let duration = (answer == Answer::Once).then_some(JUST_THIS_TIME_MS);
    match (answer, ask.app) {
        (Answer::No, _) => send_message(app, "viewer-declined", serde_json::json!({ "peerId": peer_id })),
        (_, true) => viewers::add_to_group(app, &format!("discord:{}", ask.discord_id), viewers::REMOTE, duration)?,
        (_, false) => viewers::set_approved(app, &ask.discord_id, true, duration)?
    }
    let _ = app.emit("request-answered", serde_json::json!({ "ask": ask, "answer": answer }));
    Ok(())
}

/// Sends a `{type, message}` envelope Rust built itself.
pub(crate) fn send_message(app: &AppHandle, kind: &str, message: serde_json::Value) {
    let text = serde_json::json!({ "type": kind, "message": message }).to_string();
    debug_out(app, &text);
    send(app, text);
}

/// The avatar parameters the visible controls use. Their values go to the server as they change,
/// and every one that has a value is sent now, after the `controls-update` that asked for them.
pub fn set_forwarded(app: &AppHandle, addresses: Vec<String>) {
    let forwarded: HashSet<String> = addresses.into_iter().collect();
    let state = app.state::<AppState>();
    let values: Vec<OscMessage> = {
        let messages = state.messages.lock().unwrap();
        forwarded.iter().filter_map(|address| messages.get(address).cloned()).collect()
    };

    let mut inner = state.server.inner.lock().unwrap();
    inner.forwarded = forwarded;

    if let (true, Some(link)) = (inner.authed, inner.link.as_ref()) {
        for value in values {
            let text = args_update(&value);
            debug_out(app, &text);
            let _ = link.tx.send(LinkCommand::Send(text));
        }
    }
}

/// A parameter changed in VRChat: shows it on the share page when a visible control uses it.
pub fn on_parameter(app: &AppHandle, msg: &OscMessage) {
    let inner = server(app).inner.lock().unwrap();

    if !inner.authed || !inner.forwarded.contains(&msg.address) {
        return;
    }
    if let Some(link) = inner.link.as_ref() {
        let text = args_update(msg);
        debug_out(app, &text);
        let _ = link.tx.send(LinkCommand::Send(text));
    }
}

fn args_update(msg: &OscMessage) -> String {
    serde_json::json!({ "type": "args-update", "message": msg }).to_string()
}

/// The app's version (from tauri.conf.json, which the release build sets from the tag) and OS let
/// the server's admins see which versions are still in use.
fn auth_message(token: &str, protocol_version: u32, app_version: &str) -> String {
    serde_json::json!({
        "type": "auth-token",
        "message": { "token": token, "protocolVersion": protocol_version, "appVersion": app_version, "os": std::env::consts::OS }
    })
    .to_string()
}

fn is_current(inner: &Inner, id: u64) -> bool {
    inner.link.as_ref().is_some_and(|link| link.id == id)
}

/// From link task `id`. Ignored once that task has been replaced.
fn set_status(app: &AppHandle, id: u64, status: Status) {
    {
        let mut inner = server(app).inner.lock().unwrap();
        // `disconnect` takes the link before reporting Closed for it.
        if !is_current(&inner, id) && !(status == Status::Closed && inner.link.is_none()) {
            return;
        }
        if status != Status::Open {
            inner.forget_session();
        }
        if inner.status == Some(status) {
            return;
        }
        inner.status = Some(status);
    }

    let _ = app.emit("server-status", status);
    if status != Status::Open {
        emit_online(app);
    }
}

/// What the link should do after a message from the server.
enum After {
    Continue,
    /// The server won't take us as we are: stop and don't retry.
    Stop(Status)
}

/// A message from the server, from link task `id`: noted here, then handed to the webview.
fn on_message(app: &AppHandle, id: u64, text: String) -> After {
    let value = serde_json::from_str::<serde_json::Value>(&text).unwrap_or_default();
    let kind = value.get("type").and_then(serde_json::Value::as_str).map(str::to_owned);
    let mut joined = Vec::new();
    let mut watching = 0;

    {
        let mut inner = server(app).inner.lock().unwrap();
        if !is_current(&inner, id) {
            return After::Continue;
        }
        match kind.as_deref() {
            Some("auth-success") => {
                inner.authed = true;
                inner.auth_success = Some(text.clone());
            }
            Some("client-list") => {
                // The first list after connecting isn't anyone joining.
                let first = inner.client_list.replace(text.clone()).is_none();
                let clients = value.get("message").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
                let online = viewer::online(&clients);
                watching = online.len();
                if !first {
                    let before = viewer::online(&inner.clients);
                    joined = online.into_iter().filter(|viewer| !before.iter().any(|old| old.key == viewer.key)).map(|viewer| viewer.display_name).collect();
                }
                inner.clients = clients;
            }
            Some("vrchat-account") => inner.vrchat_account = value.get("message").cloned(),
            Some("viewers-waiting") => {
                let list = value.get("message").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
                inner.waiting = list;
            }
            Some("update-username") => {
                let from = value.get("from").and_then(serde_json::Value::as_str);
                let name = value.pointer("/message/displayName").cloned();
                let client = inner.clients.iter_mut().find(|client| client.get("peerId").and_then(serde_json::Value::as_str) == from);
                if let (Some(client), Some(name)) = (client, name) {
                    if !client.get("user").is_some_and(serde_json::Value::is_object) {
                        client["user"] = serde_json::json!({});
                    }
                    client["user"]["userDefinedDisplayName"] = name;
                }
            }
            _ => {}
        }
    }

    if matches!(kind.as_deref(), Some("client-list" | "update-username")) {
        emit_online(app);
    }
    if !joined.is_empty() {
        crate::overlay::viewers_joined(app, joined, watching);
    }
    if kind.as_deref() == Some("client-list") {
        // A guest who signed in with Discord keeps the groups they were in as a guest.
        let clients = value.get("message").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
        for client in &clients {
            let guest = client.get("guestId").and_then(serde_json::Value::as_str);
            if let (Some(viewer), Some(guest)) = (viewer::describe(client), guest) {
                if viewer.discord_id.is_some() {
                    crate::setup::viewers::fold_guest(app, &format!("guest:{guest}"), &viewer.key);
                }
            }
        }
        crate::overlay::viewers_changed(app);
        crate::setup::sync(app, false);
    }
    if kind.as_deref() == Some("viewers-waiting") {
        crate::overlay::viewers_changed(app);
    }
    if kind.as_deref() == Some("auth-success") {
        crate::setup::sync(app, true);
        crate::toys::holds::tell_server_again(app);
        same_instance::sync(app, true);
        crate::addons::send_stats(app, true);
    }

    if matches!(kind.as_deref(), Some("client-list" | "vrchat-account")) {
        same_instance::sync(app, false);
    }

    if kind.as_deref() == Some("command") {
        viewer_commands::handle(app, &value);
        return After::Continue;
    }
    if kind.as_deref() == Some("toy-ask") {
        viewer_commands::ask_for_toy(app, &value);
        return After::Continue;
    }
    if kind.as_deref() == Some("sync-invite") {
        crate::toys::sync::people::invited(app, value.get("message").cloned().unwrap_or_default());
        return After::Continue;
    }
    if kind.as_deref() == Some("admin-stop") {
        // An admin of the server stopped everything for you; the webview says so.
        tracing::warn!("A server admin stopped everything");
        crate::setup::stop::stop_now(app);
    }

    let _ = app.emit("server-message", text);

    match kind.as_deref() {
        Some("auth-error") => {
            // The token is no good any more: forget it, which connects again signed out.
            let url = server(app).inner.lock().unwrap().link.as_ref().map(|link| link.url.clone());
            if let Some(url) = url {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(err) = auth::set_token(&app, &url, None) {
                        tracing::error!("Couldn't forget the rejected token: {err}");
                    }
                });
            }
            After::Stop(Status::Rejected)
        }
        Some("protocol-mismatch") => After::Stop(Status::Mismatch),
        _ => After::Continue
    }
}

/// Messages Rust sends by itself, for the webview's `[⇧ WS]` DevTools log. Dev builds only, with
/// the token blanked out.
fn debug_out(app: &AppHandle, text: &str) {
    if cfg!(debug_assertions) {
        let _ = app.emit("server-debug", redact(text));
    }
}

fn redact(text: &str) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text) else {
        return text.to_owned();
    };
    if let Some(token) = value.pointer_mut("/message/token") {
        *token = serde_json::Value::String("•••".into());
    }
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_message_shape() {
        let value: serde_json::Value = serde_json::from_str(&auth_message("jwt", 2, "1.4.0")).unwrap();
        assert_eq!(value["type"], "auth-token");
        assert_eq!(value["message"]["token"], "jwt");
        assert_eq!(value["message"]["protocolVersion"], 2);
        assert_eq!(value["message"]["appVersion"], "1.4.0");
        assert_eq!(value["message"]["os"], std::env::consts::OS);
    }

    #[test]
    fn redact_blanks_the_token() {
        let text = redact(&auth_message("secret", 2, "1.4.0"));
        assert!(!text.contains("secret"));
        assert!(text.contains("protocolVersion"));
    }

    #[test]
    fn redact_leaves_other_messages_alone() {
        let msg = OscMessage { address: "/avatar/parameters/A".into(), args: vec![] };
        let text = args_update(&msg);
        assert_eq!(redact(&text), text);
    }
}
