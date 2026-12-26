use tauri::AppHandle;

use super::library::{self, Library};
use super::WardrobeAvatar;

fn on(app: &AppHandle) -> Result<(), String> {
    crate::addons::require(app, super::ID)
}

#[tauri::command(async)]
pub fn wardrobe_avatars(app: AppHandle) -> Result<Vec<WardrobeAvatar>, String> {
    on(&app)?;
    Ok(super::avatars(&app))
}

#[tauri::command(async)]
pub fn wardrobe_library(app: AppHandle) -> Result<Library, String> {
    on(&app)?;
    library::get(&app)
}

#[tauri::command]
pub async fn wardrobe_wear(app: AppHandle, avatar_id: String) -> Result<(), String> {
    on(&app)?;
    super::wear(&app, &avatar_id).await
}

#[tauri::command]
pub async fn wardrobe_picture(app: AppHandle, avatar_id: String) -> Result<Option<String>, String> {
    on(&app)?;
    if crate::vrcx::friends::read_data(&app) != Some(true) {
        return Ok(None);
    }
    match crate::vrcx::avatars::picture_url(&avatar_id)? {
        Some(url) => super::pictures::picture(&app, &url).await.map(Some),
        None => Ok(None)
    }
}

#[tauri::command(async)]
pub fn wardrobe_add_folder(app: AppHandle, name: String, parent: Option<String>) -> Result<String, String> {
    on(&app)?;
    let id = format!("{:016x}", rand::random::<u64>());
    library::change(&app, |library| library.add_folder(id.clone(), &name, parent))?;
    Ok(id)
}

#[tauri::command(async)]
pub fn wardrobe_rename_folder(app: AppHandle, id: String, name: String) -> Result<(), String> {
    on(&app)?;
    library::change(&app, |library| library.rename_folder(&id, &name))
}

#[tauri::command(async)]
pub fn wardrobe_move_folder(app: AppHandle, id: String, parent: Option<String>, before: Option<String>) -> Result<(), String> {
    on(&app)?;
    library::change(&app, |library| library.move_folder(&id, parent, before.as_deref()))
}

#[tauri::command(async)]
pub fn wardrobe_delete_folder(app: AppHandle, id: String) -> Result<(), String> {
    on(&app)?;
    library::change(&app, |library| library.delete_folder(&id))
}

#[tauri::command(async)]
pub fn wardrobe_place(app: AppHandle, avatar_ids: Vec<String>, folder: Option<String>, out_of: Vec<String>) -> Result<(), String> {
    on(&app)?;
    library::change(&app, |library| library.place(avatar_ids, folder, &out_of))
}
