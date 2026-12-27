use std::sync::atomic::Ordering;

use tauri::AppHandle;

use super::model::{Choice, Correction, Settings};
use super::sounds::{self, Pack, Sound};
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
        let settings = Settings { corrections: std::mem::take(&mut current.corrections), ..settings };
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
pub fn voice_commands_correct(app: AppHandle, group_id: String, control_id: String, choice: Choice) -> Result<(), String> {
    crate::addons::require(&app, ID)?;
    let avatar_id = crate::setup::avatar_id(&app).ok_or("No avatar yet")?;
    let targets = super::run::all_targets(&app);
    let target = targets.into_iter().find(|target| target.group_id == group_id && target.control_id == control_id).ok_or("That control isn't on this avatar anymore")?;
    super::store::with(&app, |current| {
        current.correct(Correction { avatar_id, control_id, parameters: target.control.parameters, choice });
        ((), true)
    });
    super::controls_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn voice_commands_try_sound(app: AppHandle, pack: Pack, sound: Sound) -> Result<(), String> {
    crate::addons::require(&app, ID)?;
    let cable = crate::voicefx::output(&app);
    tauri::async_runtime::spawn_blocking(move || sounds::play_now(pack, sound, cable.as_deref())).await.map_err(|err| err.to_string())?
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
