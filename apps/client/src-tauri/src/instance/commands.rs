use super::Identity;

#[tauri::command]
pub fn vrchat_identity() -> Option<Identity> {
    super::identity()
}
