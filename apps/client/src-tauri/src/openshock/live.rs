use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tauri::AppHandle;
use tokio::time::{interval, MissedTickBehavior};
use tokio_tungstenite::tungstenite::Message;

use super::rest::Failure;
use super::{hub, openshock, rest};
use crate::bhaptics::control::{hold_step, Hold, HoldStep};
use crate::net::Socket;

const LEASE: Duration = Duration::from_millis(300);
const TICK: Duration = Duration::from_millis(100);
const IDLE: Duration = Duration::from_secs(60);
const RETRY_AFTER: Duration = Duration::from_secs(5);

struct Playing {
    shockers: Vec<String>,
    level: u8,
    until: Instant
}

#[derive(Default)]
pub struct Live {
    holds: HashMap<String, Hold>,
    playing: HashMap<String, Playing>,
    links: HashSet<String>
}

impl Live {
    pub fn clear(&mut self) {
        self.holds.clear();
        self.playing.clear();
    }

    fn levels(&mut self, shockers: &[String], now: Instant) -> BTreeMap<String, u8> {
        self.playing.retain(|_, playing| playing.until > now);
        let mut levels = BTreeMap::new();
        for playing in self.playing.values() {
            for id in playing.shockers.iter().filter(|id| shockers.contains(id)) {
                let level = levels.entry(id.clone()).or_insert(0);
                *level = playing.level.max(*level);
            }
        }
        levels
    }
}

fn frames(before: &BTreeMap<String, u8>, now: &BTreeMap<String, u8>) -> Vec<Value> {
    let ended = before.keys().filter(|id| !now.contains_key(*id)).map(|id| json!({ "Shocker": id, "Intensity": 0, "Type": "Stop" }));
    let held = now.iter().map(|(id, level)| json!({ "Shocker": id, "Intensity": level, "Type": "Vibrate" }));
    ended.chain(held).collect()
}

fn percent(control: &Value, command: &Value) -> u8 {
    let read = |from: &Value, key: &str| from.get(key).and_then(Value::as_f64).filter(|n| n.is_finite());
    let cap = read(control, "maxIntensity").unwrap_or(0.0).clamp(0.0, 1.0);
    (read(command, "level").unwrap_or(0.0).clamp(0.0, cap) * 100.0).round() as u8
}

pub fn run(app: &AppHandle, control: &Value, command: &Value) -> bool {
    let (Some(control_id), Some(hold_id)) = (control.get("id").and_then(Value::as_str), command.get("holdId").and_then(Value::as_f64)) else {
        return true;
    };
    let key = format!("{control_id}:{hold_id}");
    let holding = command.get("value").and_then(Value::as_bool).unwrap_or(false) && super::available(app);
    let longest = Duration::from_millis(control.get("maxHoldMs").and_then(Value::as_f64).unwrap_or(10_000.0).clamp(1_000.0, 30_000.0) as u64);
    let shockers: Vec<String> = control.get("shockers").cloned().and_then(|ids| serde_json::from_value(ids).ok()).unwrap_or_default();
    let now = Instant::now();

    let mut inner = openshock(app).inner.lock().unwrap();
    let first = match hold_step(&mut inner.vibrating.holds, &key, !holding, longest, now) {
        HoldStep::Play { first } => first,
        HoldStep::Early => return true,
        HoldStep::Over => {
            inner.vibrating.playing.remove(&key);
            return true;
        }
    };
    let hubs: Vec<String> = inner
        .hubs
        .iter()
        .filter(|hub| hub.shockers.iter().any(|shocker| shockers.contains(&shocker.id)))
        .map(|hub| hub.id.clone())
        .collect();
    inner.vibrating.playing.insert(key, Playing { shockers, level: percent(control, command), until: now + LEASE });
    for hub_id in hubs {
        if inner.vibrating.links.insert(hub_id.clone()) {
            tauri::async_runtime::spawn(link(app.clone(), hub_id));
        }
    }
    !first
}

async fn link(app: AppHandle, hub_id: String) {
    if let Err(err) = session(&app, &hub_id).await {
        super::emit_error(&app, format!("Couldn't vibrate live: {err}"));
        if matches!(err, Failure::Key(_)) {
            super::recheck(&app);
        }
        tokio::time::sleep(RETRY_AFTER).await;
    }
    openshock(&app).inner.lock().unwrap().vibrating.links.remove(&hub_id);
}

fn problem(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "ShockerNotFound" => "OpenShock doesn't know this shocker anymore",
        "ShockerMissingLivePermission" => "this shocker doesn't allow live control",
        "ShockerMissingPermission" => "this shocker doesn't allow vibrations",
        "ShockerPaused" => "the shocker is paused",
        "TokenPaused" => "your API key is paused",
        "DeviceNotConnected" => "the hub is offline",
        _ => return None
    })
}

async fn send(socket: &mut Socket, kind: &str, data: Value) -> Result<(), Failure> {
    let message = json!({ "RequestType": kind, "Data": data });
    socket.send(Message::text(message.to_string())).await.map_err(|err| Failure::Other(err.to_string()))
}

async fn session(app: &AppHandle, hub_id: &str) -> Result<(), Failure> {
    let token = openshock(app).inner.lock().unwrap().token.clone().ok_or_else(|| Failure::Other("no API key".into()))?;
    let url = rest::live_url(&openshock(app).client, &token, hub_id).await?;
    let mut socket = hub::connect(&url, &token).await?;

    let mut ticker = interval(TICK);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut before = BTreeMap::new();
    let mut last_used = Instant::now();
    let mut told = false;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                let (levels, usable) = {
                    let mut inner = openshock(app).inner.lock().unwrap();
                    let usable = inner.enabled && inner.token.as_ref() == Some(&token);
                    let shockers: Vec<String> = inner.hubs.iter().filter(|hub| hub.id == hub_id).flat_map(|hub| &hub.shockers).map(|shocker| shocker.id.clone()).collect();
                    let levels = if usable { inner.vibrating.levels(&shockers, Instant::now()) } else { BTreeMap::new() };
                    (levels, usable)
                };
                let frames = frames(&before, &levels);
                if !frames.is_empty() {
                    send(&mut socket, "BulkFrame", Value::Array(frames)).await?;
                    last_used = Instant::now();
                }
                before = levels;
                if !usable || last_used.elapsed() > IDLE {
                    let _ = socket.close(None).await;
                    return Ok(());
                }
            }
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    let message: Value = serde_json::from_str(&text).unwrap_or_default();
                    let field = |name: &str, other: &str| message.get(name).or_else(|| message.get(other)).cloned();
                    let kind = field("responseType", "ResponseType").and_then(|kind| kind.as_str().map(str::to_owned)).unwrap_or_default();
                    if kind == "Ping" {
                        let data = field("data", "Data").filter(|data| !data.is_null()).unwrap_or_else(|| json!({}));
                        send(&mut socket, "Pong", data).await?;
                    } else if let Some(problem) = problem(&kind).filter(|_| !told) {
                        told = true;
                        super::emit_error(app, format!("Couldn't vibrate live: {problem}"));
                    }
                }
                Some(Ok(Message::Close(_))) | None if before.is_empty() => return Ok(()),
                Some(Ok(Message::Close(_))) | None => return Err(Failure::Other("the connection closed".into())),
                Some(Err(err)) => return Err(Failure::Other(err.to_string())),
                Some(Ok(_)) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(shockers: &[&str], level: u8, until: Instant) -> Playing {
        Playing { shockers: shockers.iter().map(|id| (*id).to_owned()).collect(), level, until }
    }

    #[test]
    fn the_strongest_hold_wins_and_a_silent_one_ends() {
        let now = Instant::now();
        let ids = ["leg".to_owned(), "arm".to_owned()];
        let mut live = Live::default();
        live.playing.insert("a".into(), playing(&["leg"], 20, now + LEASE));
        live.playing.insert("b".into(), playing(&["leg", "arm", "elsewhere"], 35, now + LEASE * 2));
        live.playing.insert("c".into(), playing(&["leg"], 90, now));
        assert_eq!(live.levels(&ids, now), BTreeMap::from([("arm".to_owned(), 35), ("leg".to_owned(), 35)]));
        assert_eq!(live.levels(&ids[..1], now + LEASE), BTreeMap::from([("leg".to_owned(), 35)]));
        assert!(live.levels(&ids, now + LEASE * 2).is_empty());
    }

    #[test]
    fn letting_go_sends_one_stop() {
        let held = BTreeMap::from([("leg".to_owned(), 30)]);
        let none = BTreeMap::new();
        assert_eq!(frames(&none, &held), vec![json!({ "Shocker": "leg", "Intensity": 30, "Type": "Vibrate" })]);
        assert_eq!(frames(&held, &none), vec![json!({ "Shocker": "leg", "Intensity": 0, "Type": "Stop" })]);
        assert!(frames(&none, &none).is_empty());
    }

    #[test]
    fn the_level_never_passes_the_control_maximum() {
        let control = json!({ "maxIntensity": 0.3 });
        assert_eq!(percent(&control, &json!({ "level": 1 })), 30);
        assert_eq!(percent(&control, &json!({ "level": 0.12 })), 12);
        assert_eq!(percent(&control, &json!({})), 0);
        assert_eq!(percent(&json!({}), &json!({ "level": 1 })), 0);
    }
}
