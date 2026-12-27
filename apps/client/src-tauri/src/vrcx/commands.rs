//! The VRCX auto-launch commands the webview calls (see `super`).

use crate::app::Availability;

#[tauri::command]
pub fn vrcx_available() -> Availability {
    Availability::new(super::is_supported(), super::is_vrcx_installed())
}

#[tauri::command]
pub fn vrcx_set_auto_launch(enable: bool) -> Result<(), String> {
    super::set_auto_launch(enable)
}

#[tauri::command]
pub fn vrcx_get_auto_launch() -> bool {
    super::get_auto_launch()
}

#[tauri::command]
pub fn vrcx_get_read_data(app: tauri::AppHandle) -> Option<bool> {
    super::friends::read_data(&app)
}

#[tauri::command]
pub fn vrcx_set_read_data(app: tauri::AppHandle, allow: bool) -> Result<(), String> {
    super::friends::set_read_data(&app, allow)?;
    if !allow {
        crate::wardrobe::pictures::forget(&app);
    }
    crate::wardrobe::panel::forget(&app);
    crate::instance::friends_changed();
    Ok(())
}
