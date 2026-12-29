//! The OpenShock commands the webview calls (see `super`).

use tauri::AppHandle;

#[tauri::command]
pub fn openshock_state(app: AppHandle) -> super::View {
    super::view(&app)
}

/// Once, from the webview's old localStorage values (see `super::migrate`).
#[tauri::command]
pub async fn openshock_migrate(app: AppHandle, token: Option<String>, enabled: Option<bool>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || super::migrate(&app, token, enabled))
        .await
        .map_err(|e| e.to_string())?
}

/// An empty token removes it.
#[tauri::command]
pub async fn openshock_set_token(app: AppHandle, token: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || super::set_token(&app, token))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn openshock_recheck(app: AppHandle) {
    super::recheck(&app);
}

#[tauri::command]
pub async fn openshock_refresh(app: AppHandle) -> Result<(), String> {
    crate::addons::require(&app, "openshock")?;
    super::refresh_hubs(&app);
    super::update_key(&app).await
}

#[tauri::command]
pub async fn openshock_history(app: AppHandle) -> Result<Vec<super::log::Entry>, String> {
    crate::addons::require(&app, "openshock")?;
    super::history(&app).await
}

#[tauri::command]
pub async fn openshock_stats(app: AppHandle, tz: String, from: Option<String>) -> Result<serde_json::Value, String> {
    crate::addons::require(&app, "openshock")?;
    super::stats(&app, &tz, from.as_deref()).await
}

#[tauri::command]
pub async fn openshock_pause(app: AppHandle, shocker_id: String, paused: bool) -> Result<(), String> {
    crate::addons::require(&app, "openshock")?;
    super::pause(&app, shocker_id, paused).await
}

#[tauri::command]
pub async fn openshock_shockers(app: AppHandle) -> Result<Vec<super::Hub>, String> {
    crate::addons::require(&app, "openshock")?;
    super::shockers(&app).await
}

/// Rejects when OpenShock isn't available. Failures while sending arrive as `openshock-error`.
#[tauri::command]
pub fn openshock_fire(app: AppHandle, fire: super::Fire) -> Result<(), String> {
    crate::addons::require(&app, "openshock")?;
    super::fire(&app, fire)
}

#[tauri::command]
pub async fn openshock_stop_all(app: AppHandle) -> Result<(), String> {
    super::stop_all(&app).await
}
