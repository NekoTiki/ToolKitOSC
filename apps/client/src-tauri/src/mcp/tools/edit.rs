//! Edit tools: the assistant makes drafts. New automations are saved turned off, new controls go
//! into hidden groups it names, and everything it makes carries `createdBy` until you
//! press Keep or edit it yourself. It may change or delete only its own drafts, except
//! `move_to_shown_groups`, which also takes the ones you kept, and `update_control`, which shows you the change first when it needs approval.
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{schemars, tool, tool_router};
use serde_json::{json, Value};

use super::{check, fix_addresses, json};
use crate::automations::model::{Action, Automation, Guard, Retrigger, Step, Trigger};
use crate::mcp::server::Session;
use crate::server::limits::{PATTERN_MAX_MS, PATTERN_MIN_MS, PATTERN_SAMPLE_MS};
use crate::types::{AvatarDetails, CreatedBy};

const MIN_PATTERN_SAMPLES: usize = (PATTERN_MIN_MS / PATTERN_SAMPLE_MS) as usize;
const MAX_PATTERN_SAMPLES: usize = (PATTERN_MAX_MS / PATTERN_SAMPLE_MS) as usize;

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRequest {
    /// Leave out for a new one. Only automations you made, and the host hasn't kept, can be changed.
    id: Option<String>,
    name: String,
    when: Trigger,
    /// Up to 8 steps, run together, each after its own delay.
    then: Vec<Step>,
    #[serde(default)]
    cooldown_ms: u32,
    #[serde(default)]
    retrigger: Retrigger,
    /// Up to 4 conditions that all have to be true for it to start.
    #[serde(default)]
    only_if: Vec<Guard>,
    /// One of the onlyIf conditions is enough, instead of all of them.
    #[serde(default)]
    only_if_any: bool
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct IdRequest {
    id: String
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PatternRequest {
    /// Leave out for a new one. Only patterns you made, and the host hasn't kept, can be changed.
    id: Option<String>,
    name: String,
    /// Intensities from 0 to 1, one every 50 ms, from 1 to 60 seconds' worth. It loops.
    samples: Vec<f64>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
pub struct NewGroup {
    #[schemars(description = "What the group is called, e.g. \"Hair\". Your hidden group with that name gets the controls; otherwise a new hidden one is made.")]
    name: String,
    #[schemars(description = "New controls, shaped as tkosc://docs/control-types describes, without ids: they get new ones. Icons go on the controls, groups have none.")]
    controls: Vec<Value>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
pub struct ControlsRequest {
    #[schemars(description = "Every group to add, in one call: the host then approves them together. They stay hidden from viewers until the host shows them.")]
    groups: Vec<NewGroup>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveGroup {
    #[schemars(description = "The group to move them to. Your hidden group with that name gets them; otherwise a new hidden one is made.")]
    name: String,
    #[schemars(description = "Ids of your draft controls, from list_controls, in the order they should have.")]
    control_ids: Vec<String>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
pub struct MoveRequest {
    #[schemars(description = "Every group to fill, in one call.")]
    groups: Vec<MoveGroup>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShownGroup {
    #[schemars(description = "Id of a group viewers already see, from list_controls.")]
    group_id: String,
    #[schemars(description = "Ids of controls you made, from list_controls, in the order they should have. They go after the ones already there.")]
    control_ids: Vec<String>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
pub struct MoveToShownRequest {
    #[schemars(description = "Every group to add to, in one call: the host then approves them together.")]
    groups: Vec<ShownGroup>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateControlRequest {
    group_id: String,
    control_id: String,
    /// Fields to change, merged into the control. id and type can't change.
    changes: serde_json::Map<String, Value>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShowRequest {
    #[schemars(description = "Ids of the hidden groups to show, from list_controls.")]
    group_ids: Vec<String>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KeepRequest {
    #[schemars(description = "Ids of the groups whose drafts are ready, from list_controls.")]
    group_ids: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Also shows these groups to viewers, who can then use their controls. Only when the host asked for that too.")]
    show: bool
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRequest {
    /// Leave out for a new one. Only profiles you made, and the host hasn't kept, can be changed.
    id: Option<String>,
    name: String,
    /// Control id -> true to lock it for everyone.
    #[serde(default)]
    locked_controls: serde_json::Map<String, Value>,
    /// Control id -> limits, as list_profiles shows them.
    #[serde(default)]
    limits: serde_json::Map<String, Value>,
    /// Viewer group id -> control id -> rule, as list_profiles shows them.
    #[serde(default)]
    group_overrides: serde_json::Map<String, Value>
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum DraftKind {
    Control,
    Profile,
    Automation,
    Pattern
}

#[derive(Debug, serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRequest {
    kind: DraftKind,
    id: String,
    /// For a control: its group.
    group_id: Option<String>
}

/// A stored control of these groups, to change.
fn find_mut<'a>(groups: &'a mut [Value], group_id: &str, control_id: &str) -> Option<&'a mut Value> {
    groups
        .iter_mut()
        .find(|group| group.get("id").and_then(Value::as_str) == Some(group_id))?
        .get_mut("controls")?
        .as_array_mut()?
        .iter_mut()
        .find(|control| control.get("id").and_then(Value::as_str) == Some(control_id))
}

fn new_id() -> String {
    format!("{:016x}", rand::random::<u64>())
}

fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis() as u64
}

/// Whether this draft is still this assistant's.
fn mine(created_by: Option<&CreatedBy>, name: &str) -> bool {
    created_by.is_some_and(|created_by| created_by.assistant == name)
}

fn str_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn hidden(group: &Value) -> bool {
    group.get("hidden").and_then(Value::as_bool).unwrap_or(false)
}

fn draft_of(control: &Value) -> Option<CreatedBy> {
    control.get("createdBy").cloned().and_then(|value| serde_json::from_value(value).ok())
}

fn put_in_hidden_group(groups: &mut Vec<Value>, name: &str, added: Vec<Value>) -> Result<Value, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Every group needs a name".to_owned());
    }
    if added.is_empty() {
        return Err(format!("The group {name} has no controls"));
    }
    let at = groups.iter().position(|group| hidden(group) && str_of(group, "name") == Some(name)).unwrap_or_else(|| {
        groups.push(json!({ "id": new_id(), "name": name, "hidden": true, "controls": [] }));
        groups.len() - 1
    });
    let ids: Vec<Value> = added.iter().map(|control| control["id"].clone()).collect();
    let group = &mut groups[at];
    group.get_mut("controls").and_then(Value::as_array_mut).ok_or("That group has no controls list")?.extend(added);
    Ok(json!({ "groupId": group["id"], "name": name, "controlIds": ids }))
}

fn add_drafts(groups: &mut Vec<Value>, requested: Vec<NewGroup>, created_by: &CreatedBy, avatar: &AvatarDetails) -> Result<Vec<Value>, String> {
    if requested.is_empty() {
        return Err("Give at least one group with controls".to_owned());
    }
    let created_by = serde_json::to_value(created_by).map_err(|err| err.to_string())?;
    let mut made = Vec::new();
    let mut wrong = Vec::new();
    for NewGroup { name, mut controls } in requested {
        for (at, control) in controls.iter_mut().enumerate() {
            crate::setup::strip_derived(control);
            fix_addresses(control);
            if let Some(fields) = control.as_object_mut() {
                fields.remove("ai");
                fields.insert("id".into(), json!(new_id()));
                fields.insert("createdBy".into(), created_by.clone());
            }
            let label = str_of(control, "name").map(|control| format!(" ({control})")).unwrap_or_default();
            wrong.extend(check::problems(control, avatar).into_iter().map(|problem| format!("Control {} of {name}{label}: {problem}", at + 1)));
        }
        made.push(put_in_hidden_group(groups, &name, controls)?);
    }
    if !wrong.is_empty() {
        return Err(format!("Nothing was saved. Fix these, then send every group again:\n{}", wrong.join("\n")));
    }
    Ok(made)
}

type Ids = std::collections::BTreeSet<String>;

fn take_controls(groups: &mut [Value], ids: Vec<String>, taken: &mut Ids, left: &mut Ids, allowed: impl Fn(&Value) -> Result<(), &'static str>) -> Result<Vec<Value>, String> {
    let mut controls = Vec::new();
    for id in ids {
        if !taken.insert(id.clone()) {
            return Err(format!("{id} is listed twice"));
        }
        let found = groups.iter_mut().find_map(|group| {
            let group_id = str_of(group, "id")?.to_owned();
            let list = group.get_mut("controls")?.as_array_mut()?;
            let at = list.iter().position(|control| str_of(control, "id") == Some(&id))?;
            Some((group_id, list.remove(at)))
        });
        let (group_id, control) = found.ok_or_else(|| format!("No control {id}: get the ids from list_controls"))?;
        allowed(&control).map_err(|why| format!("{} {why}", str_of(&control, "name").unwrap_or(&id)))?;
        left.insert(group_id);
        controls.push(control);
    }
    Ok(controls)
}

fn made_by(control: &Value, assistant: &str) -> bool {
    let kept = control.get("ai").is_some_and(|ai| str_of(ai, "action") == Some("created") && str_of(ai, "assistant") == Some(assistant));
    kept || mine(draft_of(control).as_ref(), assistant)
}

fn move_to_shown(groups: &mut Vec<Value>, requested: Vec<ShownGroup>, assistant: &str) -> Result<usize, String> {
    if requested.is_empty() {
        return Err("Give at least one group with control ids".to_owned());
    }
    let mut taken = Ids::new();
    let mut left = Ids::new();
    for ShownGroup { group_id, control_ids } in requested {
        let at = groups.iter().position(|group| str_of(group, "id") == Some(&group_id)).ok_or_else(|| format!("No group {group_id}: get the ids from list_controls"))?;
        let name = str_of(&groups[at], "name").unwrap_or(&group_id).to_owned();
        if hidden(&groups[at]) {
            return Err(format!("{name} is hidden: sort drafts into it with move_drafts"));
        }
        if control_ids.is_empty() {
            return Err(format!("Give the ids of the controls to move to {name}"));
        }
        let controls = take_controls(groups, control_ids, &mut taken, &mut left, |control| if made_by(control, assistant) { Ok(()) } else { Err("wasn't made by you, so only the host can move it") })?;
        groups[at].get_mut("controls").and_then(Value::as_array_mut).ok_or("That group has no controls list")?.extend(controls);
    }
    drop_emptied(groups, &left);
    Ok(taken.len())
}

fn regroup_drafts(groups: &mut Vec<Value>, requested: Vec<MoveGroup>, assistant: &str) -> Result<Vec<Value>, String> {
    if requested.is_empty() {
        return Err("Give at least one group with control ids".to_owned());
    }
    let mut left = Ids::new();
    let mut taken = Ids::new();
    let mut moves = Vec::new();
    for MoveGroup { name, control_ids } in requested {
        let controls = take_controls(groups, control_ids, &mut taken, &mut left, |control| if mine(draft_of(control).as_ref(), assistant) { Ok(()) } else { Err("isn't your draft") })?;
        moves.push((name, controls));
    }
    let made = moves.into_iter().map(|(name, controls)| put_in_hidden_group(groups, &name, controls)).collect::<Result<_, _>>()?;
    drop_emptied(groups, &left);
    Ok(made)
}

fn drop_emptied(groups: &mut Vec<Value>, touched: &Ids) {
    groups.retain(|group| {
        let emptied = group.get("controls").and_then(Value::as_array).is_some_and(Vec::is_empty) && str_of(group, "id").is_some_and(|id| touched.contains(id));
        !(emptied && hidden(group))
    });
}

fn remove_draft(groups: &mut Vec<Value>, group_id: &str, control_id: &str, assistant: &str) -> Result<(), String> {
    let control = find_mut(groups, group_id, control_id).ok_or("No such control")?;
    if !mine(draft_of(control).as_ref(), assistant) {
        return Err("That one isn't your draft".to_owned());
    }
    for group in groups.iter_mut().filter(|group| str_of(group, "id") == Some(group_id)) {
        if let Some(controls) = group.get_mut("controls").and_then(Value::as_array_mut) {
            controls.retain(|control| str_of(control, "id") != Some(control_id));
        }
    }
    drop_emptied(groups, &[group_id.to_owned()].into());
    Ok(())
}

fn show(groups: &mut [Value], ids: &[String]) -> Result<(), String> {
    if ids.is_empty() {
        return Err("Give at least one group id".to_owned());
    }
    for id in ids {
        let group = groups.iter_mut().find(|group| str_of(group, "id") == Some(id)).ok_or_else(|| format!("No group {id}: get the ids from list_controls"))?;
        group["hidden"] = json!(false);
    }
    Ok(())
}

fn keep(groups: &mut [Value], request: &KeepRequest, assistant: &str) -> Result<usize, String> {
    if request.group_ids.is_empty() {
        return Err("Give at least one group id".to_owned());
    }
    let mut kept = 0;
    for id in &request.group_ids {
        let group = groups.iter_mut().find(|group| str_of(group, "id") == Some(id)).ok_or_else(|| format!("No group {id}: get the ids from list_controls"))?;
        for control in group.get_mut("controls").and_then(Value::as_array_mut).into_iter().flatten() {
            let Some(draft) = draft_of(control).filter(|draft| mine(Some(draft), assistant)) else { continue };
            if let Some(fields) = control.as_object_mut() {
                fields.remove("createdBy");
                fields.entry("ai").or_insert_with(|| json!({ "assistant": draft.assistant, "at": draft.at, "action": "created" }));
                kept += 1;
            }
        }
    }
    if kept == 0 {
        return Err("None of your drafts are in those groups".to_owned());
    }
    if request.show {
        show(groups, &request.group_ids)?;
    }
    Ok(kept)
}

fn apply_changes(control: &mut Value, changes: serde_json::Map<String, Value>, by: &CreatedBy, avatar: &AvatarDetails) -> Result<(), String> {
    let before = check::problems(control, avatar);
    let fields = control.as_object_mut().ok_or("That control isn't an object")?;
    for (key, value) in changes {
        if !matches!(key.as_str(), "id" | "type" | "createdBy" | "ai") {
            fields.insert(key, value);
        }
    }
    let made_by_ai = fields.contains_key("createdBy") || fields.get("ai").and_then(|ai| str_of(ai, "action")) == Some("created");
    if !made_by_ai {
        fields.insert("ai".into(), json!({ "assistant": by.assistant, "at": by.at, "action": "edited" }));
    }
    crate::setup::strip_derived(control);
    fix_addresses(control);
    let wrong: Vec<String> = check::problems(control, avatar).into_iter().filter(|problem| !before.contains(problem)).collect();
    if !wrong.is_empty() {
        return Err(format!("Nothing was changed. Fix these:\n{}", wrong.join("\n")));
    }
    Ok(())
}

impl Session {
    fn created_by(&self) -> CreatedBy {
        CreatedBy { assistant: self.name(), at: now_ms() }
    }

    /// The id to save under: a new one, or `id` when it's one of this assistant's drafts.
    fn draft_id(&self, id: Option<String>, existing: impl FnOnce(&str) -> Option<Option<CreatedBy>>) -> Result<String, String> {
        let Some(id) = id else {
            return Ok(new_id());
        };
        match existing(&id) {
            Some(created_by) if mine(created_by.as_ref(), &self.name()) => Ok(id),
            Some(_) => Err("That one isn't your draft: the host made it, or kept it".to_owned()),
            None => Err("No such id: leave id out to make a new one".to_owned())
        }
    }
}

#[tool_router(router = edit_router, vis = "pub(in crate::mcp)")]
impl Session {
    #[tool(title = "Save an automation as a draft", description = "Saves an automation as a draft, turned off: the host turns it on after looking at it. Read tkosc://docs/automations for the shapes of when, then and onlyIf.")]
    fn save_automation(&self, Parameters(request): Parameters<AutomationRequest>) -> Result<String, String> {
        // Raw OSC can do anything and nothing checks it: only the host adds those.
        let osc = |action: &Action| matches!(action, Action::OscMessage { .. });
        if request.then.iter().any(|step| osc(&step.action) || matches!(&step.action, Action::OneOf { options } if options.iter().any(osc))) {
            return Err("OSC message steps can only be added by the host".to_owned());
        }
        let id = self.draft_id(request.id, |id| crate::automations::list(&self.app).into_iter().find(|a| a.id == id).map(|a| a.created_by))?;
        let automation = Automation {
            id: id.clone(),
            name: request.name,
            enabled: false,
            when: request.when,
            then: request.then,
            cooldown_ms: request.cooldown_ms,
            retrigger: request.retrigger,
            only_if: request.only_if,
            only_if_any: request.only_if_any,
            created_by: Some(self.created_by())
        };
        let mut automation = serde_json::to_value(automation).map_err(|err| err.to_string())?;
        fix_addresses(&mut automation);
        crate::automations::save(&self.app, serde_json::from_value(automation).map_err(|err| err.to_string())?)?;
        json(json!({ "id": id, "enabled": false }))
    }

    #[tool(title = "Test a draft automation", description = "Runs one of your draft automations' steps once, like the Test button, to check it does what you meant")]
    fn test_automation(&self, Parameters(IdRequest { id }): Parameters<IdRequest>) -> Result<String, String> {
        let automation = crate::automations::list(&self.app).into_iter().find(|a| a.id == id).ok_or("No such automation")?;
        if !mine(automation.created_by.as_ref(), &self.name()) {
            return Err("Only your own drafts can be tested".to_owned());
        }
        crate::automations::test(&self.app, &id)?;
        Ok("Ran its steps once".to_owned())
    }

    #[tool(title = "Save a toy pattern as a draft", description = "Saves a toy pattern as a draft, from intensities every 50 ms. Toy pattern controls can then offer it.")]
    fn save_pattern(&self, Parameters(request): Parameters<PatternRequest>) -> Result<String, String> {
        if request.samples.len() < MIN_PATTERN_SAMPLES || request.samples.len() > MAX_PATTERN_SAMPLES {
            return Err(format!("From {MIN_PATTERN_SAMPLES} to {MAX_PATTERN_SAMPLES} samples: 1 to {} seconds", PATTERN_MAX_MS / 1000.0));
        }
        let id = self.draft_id(request.id, |id| crate::toys::saved::list(&self.app).into_iter().find(|p| p.id == id).map(|p| p.created_by))?;
        let samples = request.samples.iter().map(|sample| (sample.clamp(0.0, 1.0) * 100.0).round()).collect();
        crate::toys::saved::save(
            &self.app,
            crate::toys::saved::SavedPattern { id: id.clone(), name: request.name, icon: None, samples, updated_at: now_ms(), created_by: Some(self.created_by()) }
        );
        json(json!({ "id": id }))
    }

    #[tool(title = "Add draft controls", description = "Adds controls for the avatar you're wearing, sorted into the groups you name, as drafts. The groups are hidden, so viewers don't see them until the host shows them. Saves all of them or none: when something is wrong, the answer lists every problem.")]
    fn create_controls(&self, Parameters(request): Parameters<ControlsRequest>) -> Result<String, String> {
        let avatar = self.worn()?;
        json(crate::setup::edit_worn(&self.app, |file| add_drafts(&mut file.groups, request.groups, &self.created_by(), &avatar))?)
    }

    #[tool(title = "Sort drafts into groups", description = "Sorts draft controls you made into other hidden groups, by name. Controls the host made or kept can't be moved. Moves all of them or none, and removes a hidden group this leaves empty. For a group viewers already see, use move_to_shown_groups.")]
    fn move_drafts(&self, Parameters(request): Parameters<MoveRequest>) -> Result<String, String> {
        json(crate::setup::edit_worn(&self.app, |file| regroup_drafts(&mut file.groups, request.groups, &self.name()))?)
    }

    #[tool(title = "Move controls to shown groups", description = "Moves controls you made, drafts or kept, into groups viewers already see, who can then use them. Only once the host has tried them and said viewers may use them. Controls the host made can't be moved. Moves all of them or none, and removes a hidden group this leaves empty.")]
    fn move_to_shown_groups(&self, Parameters(request): Parameters<MoveToShownRequest>) -> Result<String, String> {
        let moved = crate::setup::edit_worn(&self.app, |file| move_to_shown(&mut file.groups, request.groups, &self.name()))?;
        json(json!({ "moved": moved }))
    }

    #[tool(title = "Keep drafts", description = "Marks your draft controls in these groups as kept, and shows the groups to viewers if asked. Only once the host has reviewed them and said they're fine. Kept controls are the host's: you can't move or delete them anymore.")]
    fn keep_drafts(&self, Parameters(request): Parameters<KeepRequest>) -> Result<String, String> {
        let kept = crate::setup::edit_worn(&self.app, |file| keep(&mut file.groups, &request, &self.name()))?;
        json(json!({ "kept": kept, "shown": request.show }))
    }

    #[tool(title = "Show groups to viewers", description = "Shows hidden groups to viewers, who can then use their controls. Only when the host asked for it. Hiding a group again is up to the host.")]
    fn show_groups(&self, Parameters(request): Parameters<ShowRequest>) -> Result<String, String> {
        crate::setup::edit_worn(&self.app, |file| show(&mut file.groups, &request.group_ids))?;
        Ok("Shown to viewers".to_owned())
    }

    #[tool(title = "Change a control", description = "Changes some settings of a control. When it needs approval, the host sees the control and your changes before allowing it.")]
    fn update_control(&self, Parameters(request): Parameters<UpdateControlRequest>) -> Result<String, String> {
        let avatar = self.worn()?;
        crate::setup::edit_worn(&self.app, |file| {
            let control = find_mut(&mut file.groups, &request.group_id, &request.control_id).ok_or("No such control: get the ids from list_controls")?;
            apply_changes(control, request.changes, &self.created_by(), &avatar)
        })?;
        json(Value::Null)
    }

    #[tool(title = "Save a profile as a draft", description = "Saves a profile as a draft: which controls it locks, their limits, and the rules per viewer group. It isn't active until the host switches to it.")]
    fn save_profile(&self, Parameters(request): Parameters<ProfileRequest>) -> Result<String, String> {
        let snapshot = crate::setup::snapshot(&self.app);
        let id = self.draft_id(request.id, |id| snapshot.profiles.iter().find(|p| p.id == id).map(|p| p.created_by.clone()))?;
        let group_overrides = request
            .group_overrides
            .into_iter()
            .map(|(group, rules)| Ok((group, serde_json::from_value(rules).map_err(|_| "groupOverrides is viewer group id -> control id -> rule")?)))
            .collect::<Result<_, String>>()?;
        let profile = crate::setup::Profile {
            id: id.clone(),
            name: request.name,
            locked_controls: request.locked_controls.into_iter().filter_map(|(control, locked)| Some((control, locked.as_bool()?))).collect(),
            limits: request.limits.into_iter().collect(),
            group_overrides,
            created_by: Some(self.created_by()),
            same_instance: false
        };
        crate::setup::edit_worn(&self.app, |file| {
            match file.profiles.iter_mut().find(|existing| existing.id == profile.id) {
                Some(existing) => *existing = profile,
                None => file.profiles.push(profile)
            }
            Ok(())
        })?;
        json(json!({ "id": id }))
    }

    #[tool(title = "Delete a draft", description = "Deletes one of your drafts. Anything the host made, kept or edited stays.")]
    async fn delete_draft(&self, Parameters(request): Parameters<DeleteRequest>) -> Result<String, String> {
        let name = self.name();
        match request.kind {
            DraftKind::Automation => {
                let automation = crate::automations::list(&self.app).into_iter().find(|a| a.id == request.id).ok_or("No such automation")?;
                if !mine(automation.created_by.as_ref(), &name) {
                    return Err("That one isn't your draft".to_owned());
                }
                crate::automations::delete(&self.app, &request.id);
            }
            DraftKind::Pattern => {
                let pattern = crate::toys::saved::list(&self.app).into_iter().find(|p| p.id == request.id).ok_or("No such pattern")?;
                if !mine(pattern.created_by.as_ref(), &name) {
                    return Err("That one isn't your draft".to_owned());
                }
                crate::toys::saved::delete(&self.app, &request.id);
            }
            DraftKind::Control => {
                let group_id = request.group_id.as_deref().ok_or("A control needs its groupId")?;
                crate::setup::edit_worn(&self.app, |file| {
                    remove_draft(&mut file.groups, group_id, &request.id, &name)
                })?;
            }
            DraftKind::Profile => {
                let active = crate::setup::snapshot(&self.app).active_profile;
                crate::setup::edit_worn(&self.app, |file| {
                    let profile = file.profiles.iter().find(|p| p.id == request.id).ok_or("No such profile")?;
                    if !mine(profile.created_by.as_ref(), &name) {
                        return Err("That one isn't your draft".to_owned());
                    }
                    file.profiles.retain(|p| p.id != request.id);
                    if file.default_profile.as_deref() == Some(request.id.as_str()) {
                        file.default_profile = None;
                    }
                    Ok(())
                })?;
                // Deleting the profile that's on leaves none on.
                if active.as_deref() == Some(request.id.as_str()) {
                    crate::setup::switch_profile(&self.app, None)?;
                }
            }
        }
        Ok("Deleted".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::tools::check::tests::avatar;

    fn by(assistant: &str) -> CreatedBy {
        CreatedBy { assistant: assistant.into(), at: 1 }
    }

    fn toggle(name: &str) -> Value {
        json!({ "type": "boolean", "name": name, "inputAddress": "/avatar/parameters/Ears" })
    }

    fn shape(groups: &[Value]) -> Vec<(String, bool, Vec<String>)> {
        groups
            .iter()
            .map(|group| {
                let names = group["controls"].as_array().unwrap().iter().map(|control| control["name"].as_str().unwrap().to_owned()).collect();
                (group["name"].as_str().unwrap().to_owned(), hidden(group), names)
            })
            .collect()
    }

    fn row(name: &str, hidden: bool, controls: &[&str]) -> (String, bool, Vec<String>) {
        (name.into(), hidden, controls.iter().map(|control| control.to_string()).collect())
    }

    #[test]
    fn drafts_never_land_in_a_group_viewers_see() {
        let mut groups = vec![json!({ "id": "g", "name": "Body", "controls": [{ "id": "own", "name": "Own" }] })];
        let asked = |name: &str, control: &str| vec![NewGroup { name: name.into(), controls: vec![toggle(control)] }];
        add_drafts(&mut groups, asked("Body", "A"), &by("x"), &avatar()).unwrap();
        add_drafts(&mut groups, asked(" Body ", "B"), &by("x"), &avatar()).unwrap();
        assert_eq!(shape(&groups), [row("Body", false, &["Own"]), row("Body", true, &["A", "B"])]);
        assert_eq!(draft_of(&groups[1]["controls"][0]), Some(by("x")));
    }

    #[test]
    fn a_bad_control_or_group_is_refused() {
        let mut groups = Vec::new();
        assert!(add_drafts(&mut groups, vec![], &by("x"), &avatar()).is_err());
        assert!(add_drafts(&mut groups, vec![NewGroup { name: " ".into(), controls: vec![toggle("A")] }], &by("x"), &avatar()).is_err());
        assert!(add_drafts(&mut groups, vec![NewGroup { name: "Body".into(), controls: vec![] }], &by("x"), &avatar()).is_err());
        assert!(add_drafts(&mut groups, vec![NewGroup { name: "Body".into(), controls: vec![json!({ "type": "nope", "name": "A" })] }], &by("x"), &avatar()).is_err());
    }

    #[test]
    fn every_problem_comes_back_at_once() {
        let slider = json!({ "type": "slider", "name": "Ears", "inputAddress": "/avatar/parameters/Ears" });
        let asked = vec![NewGroup { name: "Body".into(), controls: vec![toggle("A"), slider] }, NewGroup { name: "Hair".into(), controls: vec![json!({ "type": "boolean" })] }];
        let said = add_drafts(&mut Vec::new(), asked, &by("x"), &avatar()).unwrap_err();
        assert!(said.contains("Control 2 of Body (Ears): ") && said.contains("Control 1 of Hair: name is missing"), "{said}");
    }

    #[test]
    fn an_edit_cant_break_a_control_but_can_change_a_broken_one() {
        let changes = |value: Value| value.as_object().unwrap().clone();
        let mut own = json!({ "id": "a", "type": "boolean", "name": "A", "inputAddress": "/avatar/parameters/Ears" });
        assert!(apply_changes(&mut own, changes(json!({ "inputAddress": "/avatar/parameters/Hue" })), &by("x"), &avatar()).is_err());
        let mut broken = json!({ "id": "a", "type": "boolean", "name": "A", "inputAddress": "/avatar/parameters/Gone" });
        assert!(apply_changes(&mut broken, changes(json!({ "name": "B" })), &by("x"), &avatar()).is_ok());
    }

    #[test]
    fn moving_sorts_only_your_drafts_and_drops_the_emptied_group() {
        let draft = |id: &str, assistant: &str| json!({ "id": id, "name": id, "createdBy": { "assistant": assistant, "at": 1 } });
        let start = vec![
            json!({ "id": "from", "name": "From x", "hidden": true, "controls": [draft("a", "x"), draft("b", "x"), draft("c", "x")] }),
            json!({ "id": "mine", "name": "Mine", "controls": [{ "id": "kept", "name": "kept" }, draft("other", "y")] })
        ];
        let ask = |name: &str, ids: &[&str]| MoveGroup { name: name.into(), control_ids: ids.iter().map(|id| id.to_string()).collect() };

        let mut groups = start.clone();
        regroup_drafts(&mut groups, vec![ask("Body", &["c", "a"]), ask("Hair", &["b"])], "x").unwrap();
        assert_eq!(shape(&groups), [row("Mine", false, &["kept", "other"]), row("Body", true, &["c", "a"]), row("Hair", true, &["b"])]);

        let mut groups = start.clone();
        regroup_drafts(&mut groups, vec![ask("From x", &["c", "b", "a"])], "x").unwrap();
        assert_eq!(shape(&groups)[0], row("From x", true, &["c", "b", "a"]));

        for refused in [vec!["kept"], vec!["other"], vec!["missing"], vec!["a", "a"], vec![]] {
            assert!(regroup_drafts(&mut start.clone(), vec![ask("Body", &refused)], "x").is_err(), "{refused:?}");
        }
    }

    #[test]
    fn only_what_the_assistant_made_moves_to_a_shown_group() {
        let draft = |id: &str, assistant: &str| json!({ "id": id, "name": id, "createdBy": { "assistant": assistant, "at": 1 } });
        let marked = |id: &str, action: &str| json!({ "id": id, "name": id, "ai": { "assistant": "x", "at": 1, "action": action } });
        let start = vec![
            json!({ "id": "shown", "name": "Clothes", "controls": [{ "id": "own", "name": "own" }] }),
            json!({ "id": "new", "name": "New", "hidden": true, "controls": [draft("a", "x"), marked("kept", "created")] }),
            json!({ "id": "rest", "name": "Rest", "hidden": true, "controls": [draft("other", "y"), marked("edited", "edited")] })
        ];
        let ask = |id: &str, ids: &[&str]| vec![ShownGroup { group_id: id.into(), control_ids: ids.iter().map(|id| id.to_string()).collect() }];

        let mut groups = start.clone();
        assert_eq!(move_to_shown(&mut groups, ask("shown", &["kept", "a"]), "x"), Ok(2));
        assert_eq!(shape(&groups), [row("Clothes", false, &["own", "kept", "a"]), row("Rest", true, &["other", "edited"])]);

        for (group, ids) in [("rest", vec!["a"]), ("nope", vec!["a"]), ("shown", vec![]), ("shown", vec!["own"]), ("shown", vec!["other"]), ("shown", vec!["edited"]), ("shown", vec!["a", "a"]), ("shown", vec!["missing"])] {
            assert!(move_to_shown(&mut start.clone(), ask(group, &ids), "x").is_err(), "{group} {ids:?}");
        }
    }

    #[test]
    fn deleting_the_last_draft_drops_only_a_hidden_group() {
        let group = |id: &str, hidden: bool| json!({ "id": id, "hidden": hidden, "controls": [{ "id": "a", "createdBy": { "assistant": "x", "at": 1 } }] });
        let mut groups = vec![group("shown", false), group("hidden", true)];
        assert!(remove_draft(&mut groups, "hidden", "a", "y").is_err());
        remove_draft(&mut groups, "hidden", "a", "x").unwrap();
        remove_draft(&mut groups, "shown", "a", "x").unwrap();
        assert_eq!(groups, [json!({ "id": "shown", "hidden": false, "controls": [] })]);
    }

    #[test]
    fn keeping_takes_only_your_drafts_and_shows_only_when_asked() {
        let draft = |id: &str, assistant: &str| json!({ "id": id, "createdBy": { "assistant": assistant, "at": 1 } });
        let start = vec![json!({ "id": "g", "hidden": true, "controls": [draft("a", "x"), draft("b", "y")] })];
        let ask = |ids: &[&str], show| KeepRequest { group_ids: ids.iter().map(|id| id.to_string()).collect(), show };

        let mut groups = start.clone();
        assert_eq!(keep(&mut groups, &ask(&["g"], false), "x"), Ok(1));
        assert_eq!(groups[0]["controls"], json!([{ "id": "a", "ai": { "assistant": "x", "at": 1, "action": "created" } }, draft("b", "y")]));
        assert!(hidden(&groups[0]));

        let mut groups = start.clone();
        keep(&mut groups, &ask(&["g"], true), "x").unwrap();
        assert!(!hidden(&groups[0]));

        for (ids, assistant) in [(vec![], "x"), (vec!["nope"], "x"), (vec!["g"], "z")] {
            assert!(keep(&mut start.clone(), &ask(&ids, true), assistant).is_err());
        }
    }

    #[test]
    fn showing_changes_only_the_groups_asked_for() {
        let mut groups = vec![json!({ "id": "a", "hidden": true }), json!({ "id": "b", "hidden": true })];
        show(&mut groups, &["a".to_owned()]).unwrap();
        assert_eq!(groups.iter().map(hidden).collect::<Vec<_>>(), [false, true]);
        assert!(show(&mut groups, &[]).is_err());
        assert!(show(&mut groups, &["nope".to_owned()]).is_err());
    }

    #[test]
    fn an_edit_is_tagged_unless_ai_made_the_control() {
        let changes = |value: Value| value.as_object().unwrap().clone();
        let mut own = json!({ "id": "a", "name": "A" });
        apply_changes(&mut own, changes(json!({ "name": "B", "id": "z", "ai": null })), &by("x"), &avatar()).unwrap();
        assert_eq!(own, json!({ "id": "a", "name": "B", "ai": { "assistant": "x", "at": 1, "action": "edited" } }));

        let made = json!({ "id": "a", "name": "A", "ai": { "assistant": "y", "at": 0, "action": "created" } });
        let mut edited = made.clone();
        apply_changes(&mut edited, changes(json!({ "name": "A" })), &by("x"), &avatar()).unwrap();
        assert_eq!(edited, made);
    }

    #[test]
    fn only_the_assistant_that_made_a_draft_owns_it() {
        let draft = CreatedBy { assistant: "claude-code".into(), at: 0 };
        assert!(mine(Some(&draft), "claude-code"));
        assert!(!mine(Some(&draft), "cursor"));
        assert!(!mine(None, "claude-code"), "kept or made by the host");
    }
}
