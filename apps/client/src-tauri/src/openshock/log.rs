use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ControlType, LOG_NAME};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub shocker_id: String,
    pub shocker: String,
    pub at: String,
    pub mode: ControlType,
    pub intensity: u8,
    pub duration: u32,
    pub live: bool,
    pub by: String,
    pub ours: bool,
    pub via: Option<String>
}

impl Entry {
    pub fn is_outside_shock(&self) -> bool {
        !self.ours && self.mode == ControlType::Shock
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sender {
    name: String,
    #[serde(default)]
    custom_name: Option<String>
}

impl Sender {
    fn who(&self) -> (String, bool, Option<String>) {
        match self.custom_name.as_deref() {
            Some(LOG_NAME) => (LOG_NAME.to_owned(), true, None),
            Some(custom) => match custom.strip_prefix(LOG_NAME).and_then(|rest| rest.strip_prefix(" · ")) {
                Some(viewer) => (viewer.to_owned(), true, None),
                None => (self.name.clone(), false, Some(custom.to_owned()))
            },
            None => (self.name.clone(), false, None)
        }
    }
}

#[derive(Debug, Deserialize)]
struct Named {
    id: String,
    name: String
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiveLog {
    shocker: Named,
    #[serde(rename = "type")]
    kind: Value,
    intensity: u8,
    duration: u32,
    executed_at: String,
    #[serde(default)]
    live_control: bool
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedLog {
    shocker_id: String,
    shocker_name: String,
    created_on: String,
    #[serde(rename = "type")]
    kind: Value,
    controlled_by: Sender,
    intensity: u8,
    duration: u32,
    #[serde(default)]
    live_control: bool
}

#[derive(Debug, Deserialize)]
pub struct Page {
    items: Vec<Value>
}

fn mode(kind: &Value) -> Option<ControlType> {
    match kind.as_u64() {
        Some(0) => Some(ControlType::Stop),
        Some(1) => Some(ControlType::Shock),
        Some(2) => Some(ControlType::Vibrate),
        Some(3) => Some(ControlType::Sound),
        _ => serde_json::from_value(kind.clone()).ok()
    }
}

pub fn live(arguments: &[Value]) -> Vec<Entry> {
    let [sender, logs, ..] = arguments else {
        return Vec::new();
    };
    let Ok(sender) = serde_json::from_value::<Sender>(sender.clone()) else {
        return Vec::new();
    };
    let (by, ours, via) = sender.who();
    logs.as_array()
        .into_iter()
        .flatten()
        .filter_map(|log| {
            let log: LiveLog = serde_json::from_value(log.clone()).ok()?;
            Some(Entry {
                mode: mode(&log.kind)?,
                shocker_id: log.shocker.id,
                shocker: log.shocker.name,
                at: log.executed_at,
                intensity: log.intensity,
                duration: log.duration,
                live: log.live_control,
                by: by.clone(),
                ours,
                via: via.clone()
            })
        })
        .collect()
}

pub fn saved(page: Page) -> Vec<Entry> {
    page.items
        .into_iter()
        .filter_map(|log| {
            let log: SavedLog = serde_json::from_value(log).ok()?;
            let (by, ours, via) = log.controlled_by.who();
            Some(Entry {
                mode: mode(&log.kind)?,
                shocker_id: log.shocker_id,
                shocker: log.shocker_name,
                at: log.created_on,
                intensity: log.intensity,
                duration: log.duration,
                live: log.live_control,
                by,
                ours,
                via
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sent(custom_name: Value, kind: Value) -> Vec<Entry> {
        live(&[
            json!({ "id": "u", "name": "Kim", "image": "x", "customName": custom_name, "connectionId": "c", "additionalItems": {} }),
            json!([{ "shocker": { "id": "s1", "name": "Leg" }, "type": kind, "intensity": 32, "duration": 1000, "executedAt": "2026-12-29T21:43:00.1234567Z", "liveControl": false }])
        ])
    }

    #[test]
    fn a_viewer_is_named_and_other_apps_are_not_ours() {
        let ours = sent(json!("ToolKitOSC · Sam"), json!(1));
        assert_eq!((ours[0].by.as_str(), ours[0].ours, ours[0].mode), ("Sam", true, ControlType::Shock));
        assert_eq!(sent(json!("ToolKitOSC"), json!(3))[0].by, "ToolKitOSC");
        let website = sent(Value::Null, json!("Vibrate"));
        assert_eq!((website[0].by.as_str(), website[0].ours, website[0].mode), ("Kim", false, ControlType::Vibrate));
        assert_eq!(sent(json!("ShockOSC"), json!(1))[0].via.as_deref(), Some("ShockOSC"));
        assert!(!sent(json!("ToolKitOSCish"), json!(1))[0].ours);
        assert!(sent(Value::Null, json!(1))[0].is_outside_shock());
        assert!(!ours[0].is_outside_shock() && !website[0].is_outside_shock());
        assert!(sent(Value::Null, json!(99)).is_empty());
    }

    #[test]
    fn history_reads_like_the_live_log() {
        let page: Page = serde_json::from_value(json!({ "page": 1, "pageSize": 50, "totalCount": 1, "totalPages": 1, "items": [{
            "id": "l", "hubId": "h", "hubName": "Hub", "shockerId": "s1", "shockerName": "Leg", "createdOn": "2026-12-29T21:43:00.123456Z",
            "type": "Shock", "controlledBy": { "id": "u", "name": "Kim", "image": "x", "customName": "ToolKitOSC · Sam" },
            "intensity": 32, "duration": 1000, "liveControl": false
        }] }))
        .unwrap();
        let entry = saved(page).remove(0);
        assert_eq!((entry.by.as_str(), entry.shocker.as_str(), entry.intensity), ("Sam", "Leg", 32));
    }
}
