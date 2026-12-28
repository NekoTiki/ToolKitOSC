use std::sync::atomic::Ordering;

use tauri::AppHandle;

use super::model::Settings;
use super::{voice_commands, ControlView, View, ID};

#[tauri::command]
pub fn voice_commands_settings(app: AppHandle) -> Result<Settings, String> {
    crate::addons::require(&app, ID)?;
    Ok(super::store::get(&app))
}

#[tauri::command]
pub fn voice_commands_save(app: AppHandle, settings: Settings) -> Result<(), String> {
    crate::addons::require(&app, ID)?;
    super::store::with(&app, |current| {
        let changed = *current != settings;
        *current = settings;
        ((), changed)
    });
    super::controls_changed(&app);
    crate::addons::changed(&app);
    Ok(())
}

#[tauri::command]
pub fn voice_commands_state(app: AppHandle) -> Result<View, String> {
    crate::addons::require(&app, ID)?;
    Ok(voice_commands(&app).view.lock().unwrap().clone())
}

#[tauri::command]
pub fn voice_commands_controls(app: AppHandle) -> Result<Vec<ControlView>, String> {
    crate::addons::require(&app, ID)?;
    Ok(voice_commands(&app).controls.lock().unwrap().clone())
}

#[tauri::command]
pub async fn voice_commands_microphones(app: AppHandle) -> Result<Vec<String>, String> {
    crate::addons::require(&app, ID)?;
    tauri::async_runtime::spawn_blocking(|| crate::voicefx::devices().inputs).await.map_err(|err| err.to_string())
}

#[tauri::command]
pub fn voice_commands_talk(app: AppHandle, on: bool) -> Result<(), String> {
    crate::addons::require(&app, ID)?;
    voice_commands(&app).talk_hotkey.store(on, Ordering::Relaxed);
    Ok(())
}
