//! Resolves avatar metadata by reading VRChat's own OSC config JSON, mirroring the original
//! `getAvatarDetails` from src/main/vrc-osc.ts. VRChat only ships a Windows client: on Windows
//! the files live under %LocalAppData%Low, on Linux they live inside the Proton prefix Steam
//! created for VRChat. macOS has no way to run it, so there's nothing to resolve there. Unlike
//! the original, this can't crash the whole process on a missing directory: it just returns
//! `None`.
use std::path::PathBuf;

use crate::types::AvatarDetails;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::vrchat_data_dir;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows::vrchat_data_dir;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn vrchat_data_dir() -> Option<PathBuf> {
    None
}

/// Manual override for setups none of the platform lookups cover (a non-default Wine/Proton prefix,
/// a Steam install somewhere unusual...). Points at VRChat's data folder, the one holding `OSC`.
const DATA_DIR_ENV: &str = "VRCHAT_DATA_DIR";

pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(DATA_DIR_ENV).map(PathBuf::from) {
        if dir.is_dir() {
            return Some(dir);
        }
        tracing::warn!("{DATA_DIR_ENV} is set to {dir:?}, which isn't a directory - ignoring it");
    }

    let dir = vrchat_data_dir();
    if dir.is_none() {
        tracing::warn!("VRChat's data folder wasn't found - avatar details won't be available");
    }
    dir
}

fn vrchat_osc_dir() -> Option<PathBuf> {
    Some(data_dir()?.join("OSC"))
}

pub fn get_avatar_details(avatar_id: &str) -> Option<AvatarDetails> {
    let osc_dir = vrchat_osc_dir()?;
    let user_dirs = std::fs::read_dir(&osc_dir).ok()?;

    for entry in user_dirs.flatten() {
        let candidate = entry.path().join("Avatars").join(format!("{avatar_id}.json"));

        if !candidate.exists() {
            continue;
        }

        let data = match std::fs::read_to_string(&candidate) {
            Ok(data) => data,
            Err(err) => {
                tracing::warn!("Failed to read avatar config at {candidate:?}: {err}");
                continue;
            }
        };

        // VRChat (a Unity/.NET app) writes these files with a leading UTF-8 BOM. JS's
        // `String.prototype.trim()` (used by the original Electron implementation) silently
        // strips it since ECMAScript classes U+FEFF as whitespace; Rust's `str::trim()` does not
        // (BOM is Unicode category "Format", not "Whitespace"), so `serde_json` would otherwise
        // fail on every file with "expected value at line 1 column 1".
        let trimmed = data.trim().trim_start_matches('\u{FEFF}').trim();

        match serde_json::from_str::<AvatarDetails>(trimmed) {
            Ok(details) => return Some(details),
            Err(err) => {
                tracing::warn!("Failed to parse avatar config at {candidate:?}: {err}");
                continue;
            }
        }
    }

    None
}

#[derive(serde::Deserialize)]
struct LocalAvatarData {
    #[serde(default, rename = "animationParameters")]
    parameters: Vec<SavedParameter>
}

#[derive(serde::Deserialize)]
struct SavedParameter {
    name: String
}

fn saved_names(data: &str) -> Option<Vec<String>> {
    let data = serde_json::from_str::<LocalAvatarData>(data.trim().trim_start_matches('\u{FEFF}').trim()).ok()?;
    Some(data.parameters.into_iter().map(|param| param.name).collect())
}

#[tauri::command(async)]
pub fn saved_parameters(avatar_id: String) -> Vec<String> {
    if !avatar_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Vec::new();
    }
    let Some(user_dirs) = data_dir().and_then(|dir| std::fs::read_dir(dir.join("LocalAvatarData")).ok()) else {
        return Vec::new();
    };
    user_dirs
        .flatten()
        .filter_map(|user| {
            let path = user.path().join(&avatar_id);
            Some((path.metadata().ok()?.modified().ok()?, path))
        })
        .max()
        .and_then(|(_, path)| saved_names(&std::fs::read_to_string(path).ok()?))
        .unwrap_or_default()
}

#[derive(serde::Deserialize)]
struct AvatarConfig {
    id: String,
    name: String,
    #[serde(default)]
    parameters: Vec<crate::types::AvatarParameter>
}

#[derive(serde::Serialize)]
pub struct AvatarSummary {
    pub id: String,
    pub name: String,
    pub matches: usize
}

#[tauri::command(async)]
pub fn list_avatars(addresses: Vec<String>) -> Vec<AvatarSummary> {
    let Some(user_dirs) = vrchat_osc_dir().and_then(|dir| std::fs::read_dir(dir).ok()) else {
        return Vec::new();
    };
    let wanted: std::collections::HashSet<&str> = addresses.iter().map(String::as_str).collect();
    let mut avatars: Vec<AvatarSummary> = user_dirs
        .flatten()
        .filter_map(|user| std::fs::read_dir(user.path().join("Avatars")).ok())
        .flat_map(|files| files.flatten())
        .filter_map(|file| {
            let data = std::fs::read_to_string(file.path()).ok()?;
            let config = serde_json::from_str::<AvatarConfig>(data.trim().trim_start_matches('\u{FEFF}').trim()).ok()?;
            let matches = config.parameters.iter().filter(|param| param.input.as_ref().is_some_and(|input| wanted.contains(input.address.as_str()))).count();
            Some(AvatarSummary { id: config.id, name: config.name, matches })
        })
        .collect();
    avatars.sort_by(|a, b| a.id.cmp(&b.id));
    avatars.dedup_by(|a, b| a.id == b.id);
    avatars.sort_by(|a, b| b.matches.cmp(&a.matches).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    avatars
}

#[derive(serde::Deserialize)]
struct NamedAvatar {
    id: String,
    name: String
}

fn last_used(dir: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::read_dir(dir).ok()?.flatten().filter_map(|file| file.metadata().ok()?.modified().ok()).max()
}

pub fn known_avatars() -> Vec<(String, String)> {
    let Some(data) = data_dir() else {
        return Vec::new();
    };
    let account = std::fs::read_dir(data.join("LocalAvatarData"))
        .ok()
        .and_then(|users| users.flatten().max_by_key(|user| last_used(&user.path())))
        .map(|user| data.join("OSC").join(user.file_name()).join("Avatars"));
    let Some(files) = account.and_then(|dir| std::fs::read_dir(dir).ok()) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter_map(|file| {
            let data = std::fs::read_to_string(file.path()).ok()?;
            let avatar = serde_json::from_str::<NamedAvatar>(data.trim().trim_start_matches('\u{FEFF}').trim()).ok()?;
            Some((avatar.id, avatar.name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::saved_names;

    #[test]
    fn reads_the_names_vrchat_saved() {
        let data = "\u{FEFF}{\"eyeHeight\":0, \"animationParameters\":[{\"name\":\"VF132_Boots\", \"value\":1}, {\"name\":\"LS\", \"value\":0.5}]}";
        assert_eq!(saved_names(data), Some(vec!["VF132_Boots".to_string(), "LS".to_string()]));
        assert_eq!(saved_names("{}"), Some(Vec::new()));
        assert_eq!(saved_names("not json"), None);
    }
}
