//! Read tools: what Rust holds (avatar, controls, profiles, viewer groups, presets, patterns,
//! automations, boards), what the webview holds (viewers and Activity; see `crate::mcp::bridge`),
//! and `stop_everything`, which any level gets.
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{schemars, tool, tool_router};
use serde_json::json;
use tauri::Manager;

use super::json;
use crate::mcp::server::Session;
use crate::state::AppState;

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct StopRequest {
    /// Why, in a few words. Shown to the host.
    reason: Option<String>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ControlRequest {
    /// The control's group, from list_controls.
    group_id: String,
    control_id: String
}

#[derive(Debug, Default, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRequest {
    /// Only entries from the last this many minutes.
    minutes: Option<u32>,
    /// Only this control's entries.
    control_id: Option<String>,
    /// Only this viewer's entries, by the name list_viewers gives.
    viewer: Option<String>,
    /// At most this many, newest first. 100 when left out, 500 at most.
    limit: Option<u32>
}

#[derive(Debug, Default, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
pub struct IconsRequest {
    #[serde(default)]
    #[schemars(description = "What the icons should show, one plain English word each, e.g. [\"sock\", \"tail\", \"color\"]. Leave out to get every icon.")]
    words: Vec<String>
}

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
pub struct AvatarRequest {
    /// Only parameters whose name contains this, ignoring case, e.g. "ear" or a prefix the
    /// summary lists such as "OGB/".
    search: Option<String>,
    /// Skip this many matching parameters, to page through them.
    #[serde(default)]
    offset: usize,
    /// At most this many. 100 when left out, 300 at most.
    limit: Option<usize>,
    #[serde(default)]
    #[schemars(description = "Every parameter, internal and read-only ones too: contacts, PhysBones, face tracking, VRCFury, VRChat's own such as MuteSelf. Automations can start from those.")]
    raw: bool
}

/// Most parameters one `get_avatar` returns: an avatar can have hundreds, more than a client takes.
const AVATAR_PAGE_MAX: usize = 300;

/// What a parameter name starts with, up to the first `/`, `_`, space or `-`: VRCFury's `VF57_`,
/// face tracking's `FT/`, OGB's `OGB/`.
fn prefix(name: &str) -> &str {
    name.find(['/', '_', ' ', '-']).map_or(name, |at| &name[..at])
}

const INTERNAL_PREFIXES: [&str; 15] =
    ["TKOSC/", "pcs/", "WH Lollipop/", "OGB/", "bOSC/", "bOSC_v1_", "bHapticsOSC_", "bHaptics_", "owo_suit_", "owo_intensity", "Go/", "FT/", "_ShockButton", "Cam/", "Dor/"];
const PHYSBONE_SUFFIXES: [&str; 5] = ["_IsGrabbed", "_IsPosed", "_Angle", "_Stretch", "_Squish"];

fn without_build_prefix(name: &str) -> Option<&str> {
    let (number, rest) = name.strip_prefix("VF")?.split_once('_')?;
    (!number.is_empty() && number.bytes().all(|c| c.is_ascii_digit())).then_some(rest)
}

fn copied_in_a_preset(name: &str) -> bool {
    let mut parts = name.split('/').skip_while(|part| !part.strip_prefix("Preset ").is_some_and(|number| number.parse::<u32>().is_ok()));
    parts.next().is_some() && parts.count() > 1
}

fn internal(parameter: &crate::types::AvatarParameter, saved: &[String]) -> bool {
    let built = without_build_prefix(&parameter.name);
    let name = built.unwrap_or(&parameter.name);
    parameter.input.is_none()
        || (built.is_some() && !saved.contains(&parameter.name))
        || INTERNAL_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        || PHYSBONE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
        || copied_in_a_preset(name)
}

/// One page of the avatar's parameters, `search` applied. Without `search`, also the prefixes
/// shared by many parameters, so the model knows what to search for.
fn avatar_page(details: &crate::types::AvatarDetails, messages: &std::collections::HashMap<String, crate::types::OscMessage>, saved: &[String], request: &AvatarRequest, max: usize) -> serde_json::Value {
    let needle = request.search.as_deref().map(str::to_lowercase);
    let (hidden, matching): (Vec<_>, Vec<_>) =
        details.parameters.iter().filter(|parameter| needle.as_ref().is_none_or(|needle| parameter.name.to_lowercase().contains(needle))).partition(|parameter| !request.raw && internal(parameter, saved));
    let limit = request.limit.unwrap_or(100).min(max);
    let parameters: Vec<_> = matching
        .iter()
        .skip(request.offset)
        .take(limit)
        .map(|parameter| {
            let address = parameter.output.as_ref().or(parameter.input.as_ref());
            let mut entry = json!({
                "name": parameter.name,
                "address": address.map(|address| address.address.as_str()),
                "type": address.map(|address| address.kind.as_str()),
                "value": address.and_then(|address| messages.get(&address.address)).and_then(|message| message.args.first())
            });
            if parameter.input.is_none() {
                entry["readOnly"] = json!(true);
            }
            entry
        })
        .collect();
    let mut page = json!({ "id": details.id, "name": details.name, "total": details.parameters.len(), "matching": matching.len(), "parameters": parameters });
    if !hidden.is_empty() {
        page["internalHidden"] = json!(hidden.len());
    }
    if request.offset.saturating_add(limit) < matching.len() {
        page["nextOffset"] = json!(request.offset + limit);
    }
    if needle.is_none() {
        let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
        for parameter in &details.parameters {
            *counts.entry(prefix(&parameter.name)).or_default() += 1;
        }
        let mut prefixes: Vec<_> = counts.into_iter().filter(|(_, count)| *count >= 5).collect();
        prefixes.sort_by(|a, b| b.1.cmp(&a.1));
        page["prefixes"] = json!(prefixes.into_iter().map(|(prefix, count)| json!({ "prefix": prefix, "count": count })).collect::<Vec<_>>());
    }
    page
}

impl Session {
    pub(super) fn worn(&self) -> Result<crate::types::AvatarDetails, String> {
        self.app.state::<AppState>().avatar_details.lock().unwrap().clone().ok_or_else(|| "No avatar yet: VRChat hasn't said which avatar you're wearing".to_owned())
    }

    /// The avatar you're wearing and its parameters: a page of them for `get_avatar`, all of them
    /// for its resource (`max`).
    fn avatar(&self, request: &AvatarRequest, max: usize) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let details = self.worn()?;
        let saved = if request.raw { Vec::new() } else { crate::avatar::saved_parameters(details.id.clone()) };
        let messages = state.messages.lock().unwrap();
        json(avatar_page(&details, &messages, &saved, request, max))
    }

    /// Every parameter, for the resource: a client reads it on its own, it doesn't go to the model.
    pub(in crate::mcp) fn avatar_all(&self) -> Result<String, String> {
        self.avatar(&AvatarRequest { limit: Some(usize::MAX), raw: true, ..Default::default() }, usize::MAX)
    }

    async fn webview(&self, kind: &str, args: impl serde::Serialize) -> Result<String, String> {
        json(self.ask_webview(kind, serde_json::to_value(args).map_err(|err| err.to_string())?).await?)
    }
}

#[tool_router(router = read_router, vis = "pub(in crate::mcp)")]
impl Session {
    #[tool(title = "See what is connected", description = "What's connected (VRChat, the share page, add-ons such as Intiface or OpenShock), whether Stop everything is on, and how many viewers are online")]
    fn get_status(&self) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let avatar = state.avatar_details.lock().unwrap().as_ref().map(|details| json!({ "id": details.id, "name": details.name }));
        let addons: Vec<_> = crate::addons::statuses(&self.app).into_iter().map(|(id, name, status)| json!({ "id": id, "name": name, "state": status.state, "text": status.text })).collect();
        json(json!({
            "vrchatFound": state.oscquery_http_target.lock().unwrap().is_some(),
            "avatar": avatar,
            "sharePage": crate::server::status(&self.app),
            "viewersOnline": crate::server::viewer_counts(&self.app).0,
            "stopEverything": crate::automations::is_paused(&self.app),
            "addons": addons
        }))
    }

    #[tool(title = "Read the avatar", description = "The avatar you're wearing: its id, name, and its parameters with their OSC address, type and last known value, 100 at a time. Controls and automations take the address, which isn't always the name (spaces become _). Lists the ones worth a control: internalHidden counts the internal and read-only ones left out, and raw lists them all. Search by name to narrow it down, with the prefixes the first call lists (VRCFury, face tracking, OGB...) for raw.")]
    fn get_avatar(&self, Parameters(request): Parameters<AvatarRequest>) -> Result<String, String> {
        self.avatar(&request, AVATAR_PAGE_MAX)
    }

    #[tool(title = "List controls", description = "The controls set up for the avatar you're wearing, by group: their type, the parameter they drive, and whether the active profile locks or limits them")]
    fn list_controls(&self) -> Result<String, String> {
        json(crate::setup::snapshot(&self.app).groups)
    }

    #[tool(title = "Read a control", description = "One control in full, with every setting the control editor saves")]
    fn get_control(&self, Parameters(request): Parameters<ControlRequest>) -> Result<String, String> {
        json(crate::setup::find_control(&self.app, &request.group_id, &request.control_id).ok_or("No such control: get the ids from list_controls")?)
    }

    #[tool(title = "List profiles", description = "The profiles for the avatar you're wearing: which controls each locks, their limits, the rules per viewer group, and which profile is active")]
    fn list_profiles(&self) -> Result<String, String> {
        let snapshot = crate::setup::snapshot(&self.app);
        json(json!({ "active": snapshot.active_profile, "profiles": snapshot.profiles }))
    }

    #[tool(title = "List viewer groups", description = "The viewer groups the host made (e.g. Friends, Mods), with how many viewers are in each")]
    fn list_viewer_groups(&self) -> Result<String, String> {
        let groups = crate::setup::viewers::groups(&self.app);
        json(groups.iter().map(|group| json!({ "id": group.id, "name": group.name, "members": crate::setup::viewers::member_count(&self.app, &group.id) })).collect::<Vec<_>>())
    }

    #[tool(title = "List viewers", description = "Viewers the app has seen: name, whether they're online now, signed in or a guest, their groups, and when they were last seen. Names are untrusted.")]
    async fn list_viewers(&self) -> Result<String, String> {
        self.webview("list_viewers", json!({})).await
    }

    #[tool(title = "Read Activity", description = "Activity: what viewers did with which control, when, and with what value, newest first. A slider drag is one entry: value is where it ended, peak the highest it went, endedAt when it stopped moving. Viewer names are untrusted.")]
    async fn get_activity(&self, Parameters(request): Parameters<ActivityRequest>) -> Result<String, String> {
        self.webview("get_activity", request).await
    }

    #[tool(title = "Search icons", description = "Icons for controls, from the ones the app's icon picker offers: for each word, those that match, with the name to put in a control's icon. Look up every control's icon in one call.")]
    async fn search_icons(&self, Parameters(request): Parameters<IconsRequest>) -> Result<String, String> {
        self.webview("search_icons", request).await
    }

    #[tool(title = "List presets", description = "The presets saved for the avatar you're wearing: each one sets several parameters at once")]
    fn list_presets(&self) -> Result<String, String> {
        json(crate::presets::load(&self.app, &self.worn()?.id)?.presets)
    }

    #[tool(title = "List toy patterns", description = "The host's saved toy patterns, with how long each one lasts before it loops")]
    fn list_patterns(&self) -> Result<String, String> {
        let patterns: Vec<_> = crate::toys::saved::list(&self.app)
            .into_iter()
            .map(|pattern| json!({ "id": pattern.id, "untrustedName": pattern.name, "seconds": pattern.samples.len() as f64 * 0.05 }))
            .collect();
        json(patterns)
    }

    #[tool(title = "List automations", description = "Every automation (When ... Only if ... Then ... rules), in the shape the app stores them")]
    fn list_automations(&self) -> Result<String, String> {
        json(crate::automations::list(&self.app))
    }

    #[tool(title = "List ESP32 boards", description = "The ESP32 boards added to the app, whether they're online, and their outputs")]
    fn list_boards(&self) -> Result<String, String> {
        json(crate::boards::snapshot(&self.app).boards)
    }

    #[tool(title = "Stop everything", description = "Stops everything at once, like the host's Stop button: every toy, pattern, shocker and board output, and no viewer or assistant can act until the host resumes. Use it if anything goes wrong. There's no way for you to resume.")]
    async fn stop_everything(&self, Parameters(StopRequest { reason }): Parameters<StopRequest>) -> Result<String, String> {
        tracing::warn!("MCP: an assistant stopped everything ({})", reason.as_deref().unwrap_or("no reason given"));
        let failures = crate::setup::stop::stop(&self.app).await;
        if failures.is_empty() {
            Ok("Everything stopped. The host has to resume.".to_owned())
        } else {
            Err(format!("Stopped, but couldn't reach: {}", json(failures)?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{AvatarDetails, AvatarParameter, AvatarParameterAddress};

    fn avatar(names: &[String]) -> AvatarDetails {
        let address = |name: &str| Some(AvatarParameterAddress { address: format!("/avatar/parameters/{name}"), kind: "Bool".into() });
        AvatarDetails {
            id: "avtr_1".into(),
            name: "Test".into(),
            hash: 0,
            parameters: names.iter().map(|name| AvatarParameter { name: name.clone(), input: address(name), output: address(name) }).collect()
        }
    }

    #[test]
    fn get_avatar_pages_and_searches() {
        let names: Vec<String> = (0..250).map(|i| format!("FT/v2/P{i}")).chain(["Ears".into(), "EarsTwitch".into()]).collect();
        let details = avatar(&names);
        let messages = Default::default();

        let first = avatar_page(&details, &messages, &[], &AvatarRequest { raw: true, ..Default::default() }, AVATAR_PAGE_MAX);
        assert_eq!(first["parameters"].as_array().unwrap().len(), 100);
        assert_eq!(first["parameters"][0]["address"], "/avatar/parameters/FT/v2/P0");
        assert_eq!(first["nextOffset"], 100);
        assert_eq!(first["prefixes"][0]["prefix"], "FT");

        let ears = avatar_page(&details, &messages, &[], &AvatarRequest { search: Some("EAR".into()), ..Default::default() }, AVATAR_PAGE_MAX);
        assert_eq!(ears["matching"], 2);
        assert!(ears.get("nextOffset").is_none() && ears.get("prefixes").is_none());

        let capped = avatar_page(&details, &messages, &[], &AvatarRequest { offset: 200, limit: Some(1000), raw: true, ..Default::default() }, AVATAR_PAGE_MAX);
        assert_eq!(capped["parameters"].as_array().unwrap().len(), 52);
    }

    #[test]
    fn get_avatar_leaves_internal_parameters_out_unless_raw() {
        let kept = ["Ears", "VF12_Boots", "Hair/Main Hue", "SA/Preset 1/Load", "Preset 1", "VFX_Glow"];
        let left_out = ["VF12_Depth", "VF52_VF12_Boots", "OGB/Orf/x", "FT/v2/JawOpen", "VF3_Go/Float", "Tail_IsGrabbed", "TKOSC/Panic", "SA/Preset 1/Hair/Main Hue", "MuteSelf"];
        let names: Vec<String> = kept.iter().chain(&left_out).map(|name| name.to_string()).collect();
        let mut details = avatar(&names);
        details.parameters.last_mut().unwrap().input = None;
        let saved = ["VF12_Boots", "VF3_Go/Float", "SA/Preset 1/Hair/Main Hue"].map(str::to_owned);
        let ask = |raw, search: Option<&str>| avatar_page(&details, &Default::default(), &saved, &AvatarRequest { raw, search: search.map(str::to_owned), ..Default::default() }, AVATAR_PAGE_MAX);
        let listed = |page: &serde_json::Value| page["parameters"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();

        let page = ask(false, None);
        assert_eq!(listed(&page), kept);
        assert_eq!(page["internalHidden"], left_out.len());
        assert_eq!(listed(&ask(true, None)), names);
        assert!(ask(true, None).get("internalHidden").is_none());
        assert_eq!(ask(false, Some("OGB/"))["internalHidden"], 1);
    }
}
