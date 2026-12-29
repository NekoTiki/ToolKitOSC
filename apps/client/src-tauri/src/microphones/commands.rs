use tauri::AppHandle;

use super::model::Settings;

#[tauri::command]
pub fn microphones_settings(app: AppHandle) -> Result<Settings, String> {
    crate::addons::require(&app, super::ID)?;
    Ok(super::store::get(&app))
}

#[tauri::command]
pub fn microphones_save(app: AppHandle, settings: Settings) -> Result<(), String> {
    crate::addons::require(&app, super::ID)?;
    super::save(&app, settings)
}

#[tauri::command]
pub fn microphones_state(app: AppHandle) -> Result<super::View, String> {
    crate::addons::require(&app, super::ID)?;
    Ok(super::view(&app))
}
