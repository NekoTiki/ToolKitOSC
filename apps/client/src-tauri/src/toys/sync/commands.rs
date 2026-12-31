use tauri::AppHandle;

use super::View;

#[tauri::command]
pub fn sync_view(app: AppHandle) -> View {
    super::view(&app)
}

#[tauri::command]
pub fn sync_create(app: AppHandle, minutes: Option<u32>) -> Result<(), String> {
    super::create(&app, minutes)
}

#[tauri::command]
pub fn sync_join(app: AppHandle, link: String) -> Result<(), String> {
    super::join(&app, &link)
}

#[tauri::command]
pub fn sync_leave(app: AppHandle) {
    super::leave(&app);
}

#[tauri::command]
pub fn sync_extend(app: AppHandle, minutes: Option<u32>) -> Result<(), String> {
    super::send(&app, "extend", serde_json::json!({ "minutes": minutes }))
}

#[tauri::command]
pub fn sync_remove(app: AppHandle, id: String) -> Result<(), String> {
    super::send(&app, "remove", serde_json::json!({ "id": id }))
}

#[tauri::command]
pub fn sync_answer(app: AppHandle, id: String, yes: bool) -> Result<(), String> {
    super::answer(&app, &id, yes)
}

#[tauri::command]
pub fn sync_trust(app: AppHandle, on: bool) -> Result<(), String> {
    super::set_trust(&app, on)
}

#[tauri::command]
pub fn sync_max(app: AppHandle, toy: String, level: f64) -> Result<(), String> {
    super::set_max(&app, toy, level)
}

#[tauri::command]
pub fn sync_link(app: AppHandle, mine: String, member: String, toy: String, way: super::Way) -> Result<(), String> {
    super::link(&app, &mine, member, toy, way)
}

#[tauri::command]
pub fn sync_unlink(app: AppHandle, id: String) -> Result<(), String> {
    super::send(&app, "unlink", serde_json::json!({ "id": id }))
}

#[tauri::command]
pub fn sync_invite(app: AppHandle, id: String, minutes: Option<u32>) -> Result<(), String> {
    super::people::invite(&app, id, minutes)
}

#[tauri::command]
pub fn sync_forget(app: AppHandle, id: String) -> Result<(), String> {
    super::people::forget(&app, &id)
}

#[tauri::command]
pub fn sync_resume(app: AppHandle) -> Result<(), String> {
    super::resume(&app)
}

#[tauri::command]
pub fn sync_share_all(app: AppHandle, on: bool) -> Result<(), String> {
    super::share_all(&app, on)
}

#[tauri::command]
pub fn sync_share(app: AppHandle, toy: String, on: bool) -> Result<(), String> {
    super::share(&app, toy, on)
}
