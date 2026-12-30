//! Per-avatar preset storage, persisted to a JSON file under the app's data dir - same location
//! and shape of module as `osc::cache`, but for durable user data (created/edited explicitly via
//! the Presets UI) rather than a disposable last-known-value cache, hence the two differences from
//! it: writes are atomic (tmp file + rename, so a crash mid-write can't corrupt a saved preset) and
//! unthrottled (a preset is only ever saved in response to an explicit user action, never a hot
//! OSC-receive loop).
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::types::{OscArg, OscMessage};

/// The id of the session's "Original state" preset (see `keep_original_state`).
pub const ORIGINAL_STATE_ID: &str = "original";

#[derive(Deserialize)]
struct Noisy {
    prefixes: Vec<String>,
    suffixes: Vec<String>
}

static NOISY: LazyLock<Noisy> = LazyLock::new(|| serde_json::from_str(include_str!("../../src/utils/noisyAddresses.json")).expect("noisyAddresses.json"));

fn is_noisy(name: &str) -> bool {
    let build_prefix = name.match_indices("VF").any(|(at, _)| {
        let rest = &name[at + 2..];
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        after.len() < rest.len() && after.starts_with('_')
    });
    build_prefix || NOISY.prefixes.iter().any(|prefix| name.starts_with(prefix.as_str())) || NOISY.suffixes.iter().any(|suffix| name.ends_with(suffix.as_str()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetParameter {
    pub address: String,
    pub name: String,
    pub kind: String, // 'Bool' | 'Float' | 'Int'
    pub value: OscArg
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub avatar_id: String,
    pub avatar_name: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub parameters: Vec<PresetParameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_with: Vec<String>
}

/// One file per avatar (`presets-<avatarId>.json`) holds both this avatar's presets and its
/// custom parameter exclude list - the exclude list only ever matters alongside the presets it
/// filters, so there's no reason to split it into a second file/command pair.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PresetStore {
    #[serde(default)]
    pub excluded_addresses: Vec<String>,
    #[serde(default)]
    pub presets: Vec<Preset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_preset_id: Option<String>
}

fn store_path(app: &AppHandle, avatar_id: &str) -> Result<PathBuf, String> {
    if !crate::setup::valid_avatar_id(avatar_id) {
        return Err(format!("Not an avatar id: {avatar_id}"));
    }
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(format!("presets-{avatar_id}.json")))
}

fn shared_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("presets-shared.json"))
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: &PathBuf) -> Result<T, String> {
    let Ok(data) = std::fs::read_to_string(path) else {
        return Ok(T::default());
    };
    if data.trim().is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(&data).map_err(|e| e.to_string())
}

fn write_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<(), String> {
    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, path).map_err(|e| e.to_string())
}

pub fn load(app: &AppHandle, avatar_id: &str) -> Result<PresetStore, String> {
    let mut store: PresetStore = read_json(&store_path(app, avatar_id)?)?;
    let shared: Vec<Preset> = read_json(&shared_path(app)?)?;
    store.presets.extend(shared.into_iter().filter(|preset| preset.shared_with.iter().any(|id| id == avatar_id)));
    let order = std::mem::take(&mut store.order);
    sort_by_order(&mut store.presets, &order);
    Ok(store)
}

fn sort_by_order(presets: &mut [Preset], order: &[String]) {
    presets.sort_by_key(|preset| order.iter().position(|id| *id == preset.id).unwrap_or(order.len()));
}

pub fn save(app: &AppHandle, avatar_id: &str, store: &PresetStore) -> Result<(), String> {
    let path = store_path(app, avatar_id)?;
    let shared_path = shared_path(app)?;
    let old_shared: Vec<Preset> = read_json(&shared_path)?;

    let (shared, own): (Vec<Preset>, Vec<Preset>) = store.presets.iter().cloned().partition(|preset| !preset.shared_with.is_empty());
    let shared = merge_shared(old_shared, &store.presets, shared, avatar_id);

    write_json(
        &path,
        &PresetStore {
            excluded_addresses: store.excluded_addresses.clone(),
            presets: own,
            order: store.presets.iter().map(|preset| preset.id.clone()).collect(),
            world_preset_id: store.world_preset_id.clone()
        }
    )?;
    write_json(&shared_path, &shared)
}

fn merge_shared(old: Vec<Preset>, current: &[Preset], shared: Vec<Preset>, avatar_id: &str) -> Vec<Preset> {
    let mut merged: Vec<Preset> = old
        .into_iter()
        .filter_map(|mut preset| {
            if let Some(now) = current.iter().find(|p| p.id == preset.id) {
                return (!now.shared_with.is_empty()).then(|| now.clone());
            }
            if preset.shared_with.iter().any(|id| id == avatar_id) {
                preset.shared_with.retain(|id| id != avatar_id);
            }
            (!preset.shared_with.is_empty()).then_some(preset)
        })
        .collect();
    let known: Vec<String> = merged.iter().map(|p| p.id.clone()).collect();
    merged.extend(shared.into_iter().filter(|p| !known.contains(&p.id)));
    merged
}

#[tauri::command]
pub fn load_presets(app: AppHandle, avatar_id: String) -> Result<PresetStore, String> {
    load(&app, &avatar_id)
}

#[tauri::command]
pub fn save_presets(app: AppHandle, avatar_id: String, store: PresetStore) -> Result<(), String> {
    save(&app, &avatar_id, &store)?;
    crate::voice_commands::controls_changed(&app);
    // A preset control is unavailable without its preset.
    crate::setup::refresh(&app);
    Ok(())
}

pub async fn world_joined(app: AppHandle) {
    let Some(avatar_id) = crate::osc::oscquery::wait_for_avatar(&app).await else {
        tracing::warn!("Joined a world, but VRChat's OSC didn't come back");
        return;
    };
    match load(&app, &avatar_id) {
        Ok(PresetStore { world_preset_id: Some(preset_id), .. }) => {
            let writes = crate::controls::preset_writes(&app, &preset_id);
            tracing::info!("Joined a world: applying a preset of {} parameter(s)", writes.len());
            crate::controls::write(&app, &writes);
        }
        Ok(_) => {}
        Err(err) => tracing::error!("Couldn't read the presets of {avatar_id}: {err}")
    }
}

/// Keeps the avatar's values from its first load this session as an unsaved preset, "Original
/// state", so you can go back to how it looked. Called once VRChat's real values are in
/// (`osc::oscquery::pull_on_avatar_load`); a later load of the same avatar keeps the first one.
pub fn keep_original_state(app: &AppHandle, avatar_id: &str, values: &HashMap<String, OscMessage>) {
    let state = app.state::<AppState>();
    if state.original_states.lock().unwrap().contains_key(avatar_id) {
        return;
    }
    let Some(details) = state.avatar_details.lock().unwrap().clone().filter(|d| d.id == avatar_id) else {
        return;
    };

    // Only what can be sent back: the parameters the avatar takes as input.
    let parameters: Vec<PresetParameter> = details
        .parameters
        .iter()
        .filter(|param| !is_noisy(&param.name))
        .filter_map(|param| {
            let input = param.input.as_ref()?;
            let value = values.get(&input.address)?.args.first()?.clone();
            Some(PresetParameter { address: input.address.clone(), name: param.name.clone(), kind: input.kind.clone(), value })
        })
        .collect();
    let now = chrono::Utc::now().to_rfc3339();
    let preset = Preset {
        id: ORIGINAL_STATE_ID.to_owned(),
        avatar_id: avatar_id.to_owned(),
        avatar_name: details.name,
        name: "Original state".to_owned(),
        icon: Some("i-lucide-history".to_owned()),
        created_at: now.clone(),
        updated_at: now,
        parameters,
        shared_with: Vec::new()
    };

    state.original_states.lock().unwrap().insert(avatar_id.to_owned(), preset.clone());
    let _ = app.emit("original-state", &preset);
    crate::voice_commands::controls_changed(app);
}

pub fn with_original(app: &AppHandle, avatar_id: &str) -> Result<Vec<Preset>, String> {
    let store = load(app, avatar_id)?;
    let original = original_state(app.clone(), avatar_id.to_owned()).map(|mut preset| {
        preset.parameters.retain(|parameter| !store.excluded_addresses.contains(&parameter.address));
        preset
    });
    Ok(original.into_iter().chain(store.presets).collect())
}

#[tauri::command]
pub fn original_state(app: AppHandle, avatar_id: String) -> Option<Preset> {
    app.state::<AppState>().original_states.lock().unwrap().get(&avatar_id).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(id: &str, shared_with: &[&str]) -> Preset {
        Preset {
            id: id.into(),
            avatar_id: "avtr_a".into(),
            avatar_name: String::new(),
            name: id.into(),
            icon: None,
            created_at: String::new(),
            updated_at: String::new(),
            parameters: Vec::new(),
            shared_with: shared_with.iter().map(|s| s.to_string()).collect()
        }
    }

    fn ids(presets: &[Preset]) -> Vec<(String, Vec<String>)> {
        presets.iter().map(|p| (p.id.clone(), p.shared_with.clone())).collect()
    }

    #[test]
    fn original_state_leaves_out_what_isnt_yours_to_set() {
        for name in ["FT/v2/JawOpen", "OGB/Orf/x", "Tail_IsGrabbed", "VF_abc/Latched", "Menu/VF12_Coat"] {
            assert!(is_noisy(name), "{name}");
        }
        for name in ["Tops", "Bottom", "Hair Back", "MyVFX_On"] {
            assert!(!is_noisy(name), "{name}");
        }
    }

    #[test]
    fn keeps_the_order_and_puts_new_ones_last() {
        let mut presets = vec![preset("own_a", &[]), preset("own_b", &[]), preset("new_shared", &["avtr_a", "avtr_b"]), preset("shared", &["avtr_a", "avtr_b"])];
        sort_by_order(&mut presets, &["shared".into(), "deleted".into(), "own_b".into(), "own_a".into()]);
        assert_eq!(presets.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["shared", "own_b", "own_a", "new_shared"]);
    }

    #[test]
    fn merges_shared_presets() {
        let old = vec![preset("edited", &["avtr_a", "avtr_b"]), preset("deleted", &["avtr_a", "avtr_b"]), preset("only_a", &["avtr_a"]), preset("unshared", &["avtr_a", "avtr_b"]), preset("other", &["avtr_b", "avtr_c"])];
        let mut edited = preset("edited", &["avtr_a", "avtr_b", "avtr_c"]);
        edited.name = "new name".into();
        let current = vec![edited, preset("unshared", &[]), preset("new", &["avtr_a", "avtr_c"]), preset("own", &[])];
        let shared: Vec<Preset> = current.iter().filter(|p| !p.shared_with.is_empty()).cloned().collect();

        let merged = merge_shared(old, &current, shared, "avtr_a");

        assert_eq!(
            ids(&merged),
            vec![
                ("edited".into(), vec!["avtr_a".into(), "avtr_b".into(), "avtr_c".into()]),
                ("deleted".into(), vec!["avtr_b".into()]),
                ("other".into(), vec!["avtr_b".into(), "avtr_c".into()]),
                ("new".into(), vec!["avtr_a".into(), "avtr_c".into()])
            ]
        );
        assert_eq!(merged[0].name, "new name");
    }
}
