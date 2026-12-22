use serde_json::Value;
use tauri::AppHandle;

use super::avatar::{AvatarBindings, RadialView};
use super::View;

#[tauri::command]
pub fn remotes_list(app: AppHandle) -> Vec<View> {
    super::list(&app)
}

#[tauri::command]
pub fn remotes_add(app: AppHandle, link: String) -> Result<View, String> {
    super::add(&app, &link)
}

#[tauri::command]
pub fn remotes_remove(app: AppHandle, id: String) -> Result<(), String> {
    super::remove(&app, &id)
}

#[tauri::command]
pub fn remotes_reconnect(app: AppHandle, id: String) -> Result<(), String> {
    super::reconnect(&app, &id)
}

#[tauri::command]
pub fn remotes_command(app: AppHandle, id: String, command: Value) -> Result<(), String> {
    super::send_command(&app, &id, command)
}

#[tauri::command]
pub fn remotes_radial(app: AppHandle) -> RadialView {
    super::avatar::view(&app)
}

#[tauri::command]
pub fn remotes_radial_save(app: AppHandle, bindings: AvatarBindings) -> Result<(), String> {
    super::avatar::save(&app, bindings)
}

#[tauri::command]
pub fn remotes_radial_copy(app: AppHandle, avatar_id: String) -> Result<(), String> {
    super::avatar::copy_from(&app, &avatar_id)
}
