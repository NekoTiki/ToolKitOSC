use serde_json::Value;
use tauri::AppHandle;

use super::avatar::RadialView;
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
pub fn remotes_ask(app: AppHandle, id: String, group_id: String, control_id: String) -> Result<(), String> {
    super::send(&app, &id, "toy-ask", serde_json::json!({ "groupId": group_id, "controlId": control_id }))
}

#[tauri::command]
pub fn remotes_radial(app: AppHandle) -> RadialView {
    super::avatar::view(&app)
}

#[tauri::command]
pub fn remotes_radial_bind(app: AppHandle, slot: String, group_id: Option<String>, control_id: Option<String>) -> Result<(), String> {
    super::avatar::bind(&app, &slot, group_id.zip(control_id))
}

#[tauri::command]
pub fn remotes_radial_person(app: AppHandle, person: u8, remote: Option<String>) -> Result<(), String> {
    super::avatar::set_person(&app, person, remote)
}

#[tauri::command]
pub fn remotes_radial_own(app: AppHandle, own: bool) -> Result<(), String> {
    super::avatar::set_own(&app, own)
}

#[tauri::command]
pub fn remotes_radial_copy(app: AppHandle, avatar_id: String) -> Result<(), String> {
    super::avatar::copy_from(&app, &avatar_id)
}
