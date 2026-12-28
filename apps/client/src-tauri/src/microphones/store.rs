use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::model::{Mutes, Settings};

const FILE: &str = "microphones.json";
const BEFORE_FILE: &str = "microphones-before.json";

fn path(app: &AppHandle, file: &str) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(file))
}

fn read_file<T: Default + DeserializeOwned>(app: &AppHandle, file: &str) -> T {
    let Some(data) = path(app, file).and_then(|path| std::fs::read_to_string(path).ok()) else {
        return T::default();
    };
    serde_json::from_str(&data).unwrap_or_else(|err| {
        tracing::error!("Couldn't read {file}: {err}");
        T::default()
    })
}

fn write_file(app: &AppHandle, file: &str, value: &impl Serialize) -> Result<(), String> {
    let path = path(app, file).ok_or("no app data folder")?;
    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())
}

pub fn get(app: &AppHandle) -> Settings {
    super::microphones(app).settings.lock().unwrap().get_or_insert_with(|| read_file(app, FILE)).clone()
}

pub fn before(app: &AppHandle) -> Mutes {
    read_file(app, BEFORE_FILE)
}

pub fn save_before(app: &AppHandle, before: &Mutes) {
    if let Err(err) = write_file(app, BEFORE_FILE, before) {
        tracing::error!("Couldn't save {BEFORE_FILE}: {err}");
    }
}

pub fn replace(app: &AppHandle, settings: Settings) -> Result<Settings, String> {
    let before = {
        let mut guard = super::microphones(app).settings.lock().unwrap();
        let current = guard.get_or_insert_with(|| read_file(app, FILE));
        write_file(app, FILE, &settings)?;
        std::mem::replace(current, settings.clone())
    };
    let _ = app.emit("microphones-settings", &settings);
    Ok(before)
}
