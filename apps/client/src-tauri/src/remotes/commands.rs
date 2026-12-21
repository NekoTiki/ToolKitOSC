use serde_json::Value;
use tauri::AppHandle;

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
