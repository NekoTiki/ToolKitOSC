//! OSCQuery discovery - the **sole receive path** for incoming OSC (see `osc::udp`'s module doc
//! comment for why its fixed-port `9001` receiver was removed). This module covers two distinct
//! needs, by two different mechanisms:
//! - Parameter updates (`/avatar/parameters/*`) arrive as ordinary OSCQuery *pushes*, same as any
//!   other OSC receiver registration - see `register()` below.
//! - Avatar changes (`/avatar/change`) are never pushed by VRChat to an OSCQuery-registered
//!   endpoint, confirmed live (toggling OSC off/on repeatedly against a real VRChat instance
//!   produced zero `/avatar/change` pushes, while `/avatar/parameters/*` kept flowing normally).
//!   VRChat does still expose the current avatar ID as a plain readable value in its OSCQuery tree
//!   (confirmed live: `curl http://127.0.0.1:<oscquery-port>/avatar/change` returns
//!   `{"ACCESS":3,"TYPE":"s","VALUE":["avtr_..."]}`), so `poll_avatar_changes` below actively polls
//!   that value on an interval instead of waiting for a push that will never come. Polling (not a
//!   one-shot fetch on discovery) is what covers switching avatars mid-session, not just the
//!   initial "what avatar is this" question on connect.
//!
//! On top of both of those, mDNS/OSCQuery silently doesn't work over VPNs or non-multicast
//! networks - there is no fixed-port fallback for that case; see `osc::udp`'s doc comment for that
//! trade-off. This module also discovers VRChat's real OSC address instead of assuming the fixed
//! send port 9000, which matters for multiple VRChat instances or a VRChat launched with custom
//! `--osc` args (`osc::udp` still owns that fixed-port *sender*, which this supplements rather
//! than replaces via `osc::commands::send_osc_message`'s automatic fallback).
//!
//! `VRChatOsc::new(None)` lets the crate auto-pick a non-loopback interface for its own mDNS
//! multicast join, rather than forcing loopback: VRChat's OSCQuery HTTP tree is loopback-only, but
//! its OSC transport (and the mDNS traffic advertising it) is bound to `0.0.0.0` and, on a machine
//! with a VPN/virtual adapter (e.g. Tailscale), actually observed reachable via that real
//! interface rather than `127.0.0.1` - binding our own multicast join to loopback instead means we
//! never see VRChat's announcements on the interface they're actually sent on. Confirmed by
//! testing against a live VRChat instance: `Some(LOCALHOST)` here silently discovered nothing.
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use vrchat_osc::{models::OscNode, models::OscRootNode, models::OscValue, ServiceType, VRChatOsc};

use super::udp::{flatten_packet, handle_message, Origin};
use super::codec;
use crate::state::AppState;
use crate::types::OscMessage;

#[derive(Default)]
struct Clients {
    found: Vec<Client>,
    followed: Option<String>,
    polled: Option<SocketAddr>
}

#[derive(Debug, Clone, PartialEq)]
struct Client {
    name: String,
    osc: Option<SocketAddr>,
    http: Option<SocketAddr>
}

impl Clients {
    fn found(&mut self, service: &str, osc: Option<SocketAddr>, http: Option<SocketAddr>) {
        let name = service.split('.').next().unwrap_or_default().to_owned();
        let known = self.found.iter().position(|client| client.name == name).map(|at| self.found.remove(at));
        let known = known.unwrap_or(Client { name, osc: None, http: None });
        self.found.push(Client { osc: osc.or(known.osc), http: http.or(known.http), ..known });
    }

    fn current(&self) -> Option<&Client> {
        self.found.iter().find(|client| Some(&client.name) == self.followed.as_ref()).or(self.found.last())
    }
}

static CLIENTS: Mutex<Clients> = Mutex::new(Clients { found: Vec::new(), followed: None, polled: None });

pub fn follow(app: &AppHandle, client: Option<String>) {
    {
        let mut clients = CLIENTS.lock().unwrap();
        if clients.followed == client {
            return;
        }
        clients.followed = client;
    }
    use_current(app);
}

fn use_current(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(vrchat_osc) = state.oscquery.lock().unwrap().clone() else {
        return;
    };
    let mut clients = CLIENTS.lock().unwrap();
    let Some(client) = clients.current().cloned() else {
        return;
    };
    *state.oscquery_target.lock().unwrap() = client.osc;
    *state.oscquery_http_target.lock().unwrap() = client.http;
    if clients.polled == client.http {
        return;
    }
    clients.polled = client.http;
    tracing::info!("Following {}", client.name);
    let task = client.http.map(|addr| {
        let tauri::async_runtime::JoinHandle::Tokio(task) = tauri::async_runtime::spawn(poll_avatar_changes(app.clone(), vrchat_osc, addr));
        task
    });
    let previous = std::mem::replace(&mut *state.avatar_poll_task.lock().unwrap(), task);
    if let Some(old) = previous {
        old.abort();
    }
}

const SERVICE_NAME: &str = "toolkitosc";
const VRCHAT_SERVICE_PREFIX: &str = "VRChat-Client-";

/// A few seconds of lag on detecting an avatar swap is an acceptable trade for a plain HTTP GET
/// on loopback instead of a full push subscription VRChat doesn't support here anyway.
const AVATAR_POLL_INTERVAL: Duration = Duration::from_secs(2);

/// How long `pull_on_avatar_load` waits after an avatar change before reading the parameter tree,
/// so VRChat has finished swapping it over to the new avatar, and how long it waits before each
/// retry.
const AVATAR_LOAD_PULL_DELAY: Duration = Duration::from_secs(1);
const AVATAR_LOAD_PULL_RETRY_DELAY: Duration = Duration::from_secs(2);
const AVATAR_LOAD_PULL_RETRIES: usize = 3;
const WORLD_JOIN_TRIES: usize = 30;

/// Runs until aborted (see `AppState::avatar_poll_task`). Deliberately has no special-cased retry
/// logic for VRChat's avatar still loading, a transient GET failure, etc. - the next tick a few
/// seconds later covers all of those, and `handle_message`'s own dedup means re-asserting an
/// unchanged value here is a no-op rather than something this loop needs to track separately.
async fn poll_avatar_changes(app: AppHandle, vrchat_osc: Arc<VRChatOsc>, addr: SocketAddr) {
    loop {
        if let Ok(node) = vrchat_osc.get_parameter_from_addr("/avatar/change", addr).await {
            // VRChat answered, so it's still there - even if no parameter has changed (and so
            // nothing was pushed) in a while. The frontend's connection status relies on this.
            let _ = app.emit("vrc-osc-alive", ());

            if let Some(OscValue::String(avatar_id)) = node.value.and_then(|v| v.into_iter().next()) {
                crate::wardrobe::wearing(&app, &avatar_id);
                // Feeds the exact same path as a real push (dedup, caching, emit) - see
                // osc::udp::handle_message.
                handle_message(
                    &app,
                    rosc::OscMessage {
                        addr: "/avatar/change".to_string(),
                        args: vec![rosc::OscType::String(avatar_id)]
                    },
                    Origin::Live
                );
            }
        }

        tokio::time::sleep(AVATAR_POLL_INTERVAL).await;
    }
}

pub async fn run(app: AppHandle) -> anyhow::Result<()> {
    let vrchat_osc = Arc::new(VRChatOsc::new(None).await?);

    let discovery_app = app.clone();
    vrchat_osc
        .on_connect(move |service| match service {
            ServiceType::Osc(service) if service.name().starts_with(VRCHAT_SERVICE_PREFIX) => {
                tracing::info!("Discovered VRChat OSC target via OSCQuery: {service}");
                CLIENTS.lock().unwrap().found(service.name(), Some(service.addr()), None);
                use_current(&discovery_app);
            }
            ServiceType::OscQuery(service) if service.name().starts_with(VRCHAT_SERVICE_PREFIX) => {
                tracing::info!("Discovered VRChat OSCQuery service: {service}");
                CLIENTS.lock().unwrap().found(service.name(), None, Some(service.addr()));
                use_current(&discovery_app);
            }
            _ => {}
        })
        .await;

    let handler_app = app.clone();
    let root_node = OscRootNode::new().with_avatar();
    vrchat_osc
        .register(SERVICE_NAME, root_node, move |packet| {
            crate::leash::packet_received(&handler_app);
            for message in flatten_packet(packet) {
                handle_message(&handler_app, message, Origin::Live);
            }
        })
        .await?;

    tracing::info!("OSCQuery service registered as {SERVICE_NAME}");

    // Kept alive for the app's lifetime - dropping it would tear down the mDNS advertisement and
    // OSCQuery HTTP server it owns.
    *app.state::<AppState>().oscquery.lock().unwrap() = Some(vrchat_osc);
    use_current(&app);

    Ok(())
}

/// Recursively collects every leaf node's first value, keyed by its full OSC address. VRChat's
/// `/avatar/parameters` tree nests some parameters under sub-paths (e.g. animator layers), so this
/// can't assume every child of the root is itself a parameter.
fn collect_leaf_values(node: &OscNode, out: &mut Vec<(String, OscValue)>) {
    if node.contents.is_empty() {
        if let Some(value) = node.value.as_ref().and_then(|values| values.first()) {
            out.push((node.full_path.clone(), value.clone()));
        }
    } else {
        for child in node.contents.values() {
            collect_leaf_values(child, out);
        }
    }
}

fn osc_value_to_rosc_type(value: OscValue) -> Option<rosc::OscType> {
    match value {
        OscValue::Int(i) => Some(rosc::OscType::Int(i)),
        OscValue::Float(f) => Some(rosc::OscType::Float(f as f32)),
        OscValue::Bool(b) => Some(rosc::OscType::Bool(b)),
        OscValue::String(s) => Some(rosc::OscType::String(s)),
        // Color/Array/Empty/Nil don't map onto VRChat avatar parameters (which are always a
        // single bool/int/float) - nothing meaningful to feed through as an OSC message.
        _ => None
    }
}

/// Fetches every current avatar parameter value from VRChat's OSCQuery tree in a single HTTP
/// request and feeds each one through the exact same path a real push takes (dedup, caching,
/// emit - see `handle_message`). This exists because a plain OSCQuery *subscription* only ever
/// delivers a parameter once its value actually changes - a parameter that's stayed at its
/// default since the avatar loaded may never arrive on its own, leaving the UI showing nothing
/// for it even though VRChat has a perfectly good current value for it right now.
///
/// `missing_only`: when true, skips any address this session has already received a value for
/// (via a push or an earlier pull) - lets the frontend offer "fill in what's missing" as a
/// cheap, non-disruptive default alongside a "re-pull everything" option.
pub async fn force_pull_parameters(app: &AppHandle, missing_only: bool) -> Result<usize, String> {
    let state = app.state::<AppState>();
    let values = fetch_parameter_values(app).await?;

    let already_known: Option<HashSet<String>> =
        missing_only.then(|| state.messages.lock().unwrap().keys().cloned().collect());

    let mut pulled = 0usize;
    for message in values {
        if already_known.as_ref().is_some_and(|known| known.contains(&message.addr)) {
            continue;
        }

        handle_message(app, message, Origin::Pull);
        pulled += 1;
    }

    tracing::info!(
        "Force-pulled {pulled} parameter(s) via OSCQuery{}",
        if missing_only { " (missing only)" } else { " (all)" }
    );

    Ok(pulled)
}

/// Every current avatar parameter value in VRChat's OSCQuery tree, in one HTTP request.
async fn fetch_parameter_values(app: &AppHandle) -> Result<Vec<rosc::OscMessage>, String> {
    let state = app.state::<AppState>();

    let vrchat_osc =
        state.oscquery.lock().unwrap().clone().ok_or_else(|| "OSCQuery is not ready yet".to_string())?;
    let addr = state
        .oscquery_http_target
        .lock()
        .unwrap()
        .ok_or_else(|| "VRChat's OSCQuery service hasn't been discovered yet".to_string())?;

    let root = vrchat_osc
        .get_parameter_from_addr("/avatar/parameters", addr)
        .await
        .map_err(|err| format!("Failed to fetch parameters from VRChat: {err:?}"))?;

    let mut leaves = Vec::new();
    collect_leaf_values(&root, &mut leaves);

    Ok(leaves
        .into_iter()
        .filter_map(|(address, value)| {
            osc_value_to_rosc_type(value).map(|osc_type| rosc::OscMessage { addr: address, args: vec![osc_type] })
        })
        .collect())
}

fn is_current_avatar(app: &AppHandle, avatar_id: &str) -> bool {
    app.state::<AppState>().avatar_details.lock().unwrap().as_ref().is_some_and(|d| d.id == avatar_id)
}

async fn avatar_in_vrchat(app: &AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let vrchat_osc = state.oscquery.lock().unwrap().clone()?;
    let addr = (*state.oscquery_http_target.lock().unwrap())?;
    let node = vrchat_osc.get_parameter_from_addr("/avatar/change", addr).await.ok()?;
    match node.value?.into_iter().next()? {
        OscValue::String(avatar_id) => Some(avatar_id),
        _ => None
    }
}

pub async fn wait_for_avatar(app: &AppHandle) -> Option<String> {
    for _ in 0..WORLD_JOIN_TRIES {
        tokio::time::sleep(AVATAR_LOAD_PULL_DELAY).await;
        let ready = avatar_in_vrchat(app)
            .await
            .filter(|avatar_id| is_current_avatar(app, avatar_id) && app.state::<AppState>().avatar_values_loaded.load(Ordering::Relaxed));
        if ready.is_some() {
            return ready;
        }
    }
    None
}

/// Run (spawned) on every avatar change: reads every parameter's current value from VRChat, so the
/// app shows the avatar's real state - including parameters that never change and so would never be
/// pushed.
///
/// Merged quietly rather than fed through `handle_message`: that would emit one
/// `vrc-osc-message` per parameter, and the frontend's Parameter Log would record each one as a
/// change. Only values that differ from what's already known are emitted, in a single
/// `vrc-osc-message-merge` event that the frontend merges into its store (unlike
/// `vrc-osc-message-bulk`, which replaces it).
pub async fn pull_on_avatar_load(app: AppHandle, avatar_id: String) {
    load_values(&app, &avatar_id).await;
    if is_current_avatar(&app, &avatar_id) && !app.state::<AppState>().avatar_values_loaded.swap(true, Ordering::Relaxed) {
        crate::automations::avatar_worn(&app, &avatar_id);
    }
}

async fn load_values(app: &AppHandle, avatar_id: &str) {
    tokio::time::sleep(AVATAR_LOAD_PULL_DELAY).await;

    let mut retries = 0;
    let values = loop {
        // Switched again while waiting: these values would belong to the wrong avatar.
        if !is_current_avatar(app, avatar_id) {
            return;
        }

        match fetch_parameter_values(app).await {
            Ok(values) => break values,
            Err(err) if retries < AVATAR_LOAD_PULL_RETRIES => {
                tracing::debug!("Avatar-load parameter pull failed, retrying: {err}");
                retries += 1;
                tokio::time::sleep(AVATAR_LOAD_PULL_RETRY_DELAY).await;
            }
            Err(err) => {
                tracing::warn!("Couldn't load current parameter values for {avatar_id}: {err}");
                return;
            }
        }
    };

    // Checked again after the request: the avatar may have changed while it was in flight.
    if !is_current_avatar(app, avatar_id) {
        return;
    }

    let state = app.state::<AppState>();
    let decoded: Vec<OscMessage> = values.iter().map(codec::decode_message).collect();
    for message in &decoded {
        crate::haptics::on_avatar_setting(app, message);
        crate::microphones::on_parameter(app, message);
    }
    let (changed, snapshot) = {
        let mut messages = state.messages.lock().unwrap();
        let changed: Vec<OscMessage> = decoded.into_iter().filter(|message| messages.get(&message.address) != Some(message)).collect();

        for message in &changed {
            messages.insert(message.address.clone(), message.clone());
        }

        (changed, messages.clone())
    };

    tracing::info!("Loaded {} current parameter value(s) for {avatar_id} ({} changed)", values.len(), changed.len());

    crate::presets::keep_original_state(app, avatar_id, &snapshot);

    if changed.is_empty() {
        return;
    }

    let _ = app.emit("vrc-osc-message-merge", &changed);
    for message in &changed {
        crate::server::on_parameter(app, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_vrchat_does_not_take_over() {
        let addr = |port: u16| Some(SocketAddr::from(([127, 0, 0, 1], port)));
        let mut clients = Clients::default();
        clients.found("VRChat-Client-A._osc._udp.local.", addr(9000), None);
        clients.found("VRChat-Client-A._oscjson._tcp.local.", None, addr(1));
        assert_eq!(clients.current(), Some(&Client { name: "VRChat-Client-A".into(), osc: addr(9000), http: addr(1) }));

        clients.followed = Some("VRChat-Client-A".into());
        clients.found("VRChat-Client-B._oscjson._tcp.local.", None, addr(2));
        assert_eq!(clients.current().unwrap().http, addr(1));

        clients.followed = Some("VRChat-Client-B".into());
        assert_eq!(clients.current().unwrap().http, addr(2));
        clients.followed = Some("VRChat-Client-Gone".into());
        assert_eq!(clients.current().unwrap().http, addr(2), "the latest one found, as with no log to go by");
    }
}
