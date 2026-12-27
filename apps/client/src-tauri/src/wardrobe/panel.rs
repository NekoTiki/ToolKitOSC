use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use super::{library, wardrobe, worn_id, WardrobeAvatar};
use crate::wrist::protocol::{AvatarFolder, AvatarRow, Avatars, WearFailed};

const RELOAD_AFTER: Duration = Duration::from_secs(60);
const SHOW_FAILURE: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Panel {
    avatars: Arc<Vec<WardrobeAvatar>>,
    loaded_at: Option<Instant>,
    loading: bool,
    round: u64,
    failed: Option<(WearFailed, Instant)>
}

pub fn forget(app: &AppHandle) {
    let mut panel = wardrobe(app).panel.lock().unwrap();
    panel.avatars = Arc::default();
    panel.loaded_at = None;
    panel.loading = false;
    panel.round += 1;
}

fn known(app: &AppHandle) -> Arc<Vec<WardrobeAvatar>> {
    let mut panel = wardrobe(app).panel.lock().unwrap();
    if !panel.loading && panel.loaded_at.map_or(true, |at| at.elapsed() >= RELOAD_AFTER) {
        panel.loading = true;
        let (app, round) = (app.clone(), panel.round);
        tauri::async_runtime::spawn_blocking(move || {
            let mut avatars = super::avatars(&app);
            avatars.sort_by_cached_key(|avatar| (avatar.name.to_lowercase(), avatar.id.clone()));
            let mut panel = wardrobe(&app).panel.lock().unwrap();
            if panel.round == round {
                panel.avatars = Arc::new(avatars);
                panel.loaded_at = Some(Instant::now());
                panel.loading = false;
            }
        });
    }
    panel.avatars.clone()
}

fn description(avatar: &WardrobeAvatar) -> Option<String> {
    let text = avatar.description.as_deref()?.trim();
    let lower = text.to_lowercase();
    let placeholder = lower.trim_end_matches('.') == "loading" || lower == avatar.name.trim().to_lowercase();
    (!text.is_empty() && !placeholder).then(|| text.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn rows(library: &library::Library, avatars: &[WardrobeAvatar]) -> Vec<AvatarRow> {
    avatars
        .iter()
        .filter_map(|avatar| {
            let folders = library.placed.get(&avatar.id)?;
            let wears = library.wears.get(&avatar.id).cloned().unwrap_or_default();
            Some(AvatarRow {
                id: avatar.id.clone(),
                name: avatar.name.clone(),
                description: description(avatar),
                folders: folders.clone(),
                count: wears.count,
                time_ms: wears.time_ms,
                last_at: wears.last_at
            })
        })
        .collect()
}

pub fn view(app: &AppHandle) -> Option<Avatars> {
    if !crate::addons::is_on(app, super::ID) {
        return None;
    }
    let library = library::get(app).unwrap_or_default();
    let avatars = if library.folders.is_empty() { Vec::new() } else { rows(&library, &known(app)) };
    let failed = wardrobe(app).panel.lock().unwrap().failed.as_ref().filter(|(_, at)| at.elapsed() < SHOW_FAILURE).map(|(failed, _)| failed.clone());
    Some(Avatars {
        folders: library.folders.into_iter().map(|folder| AvatarFolder { id: folder.id, name: folder.name, parent: folder.parent }).collect(),
        avatars,
        worn: worn_id(app),
        changing: wardrobe(app).changing.lock().unwrap().clone(),
        failed
    })
}

pub fn wear(app: &AppHandle, avatar_id: &str) {
    wardrobe(app).panel.lock().unwrap().failed = None;
    let (app, avatar_id) = (app.clone(), avatar_id.to_owned());
    tauri::async_runtime::spawn(async move {
        let result = match crate::addons::require(&app, super::ID) {
            Ok(()) => super::wear(&app, &avatar_id).await,
            Err(err) => Err(err)
        };
        if let Err(why) = result {
            tracing::warn!("Panel: couldn't change avatar: {why}");
            wardrobe(&app).panel.lock().unwrap().failed = Some((WearFailed { id: avatar_id, why }, Instant::now()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avatar(id: &str, name: &str, description: Option<&str>) -> WardrobeAvatar {
        WardrobeAvatar { id: id.into(), name: name.into(), mine: None, picture: false, description: description.map(Into::into), controls: 0 }
    }

    #[test]
    fn only_avatars_in_a_folder_are_listed_with_their_wear_time() {
        let mut library = library::Library::default();
        library.add_folder("1".into(), "Fluffy", None).unwrap();
        library.place(vec!["a".into(), "gone".into()], Some("1".into()), &[]).unwrap();
        library.wear("a", 90_000, 5);
        let rows = rows(&library, &[avatar("a", "Kitsu", Some(" Winter\ncoat ")), avatar("b", "Loose", None)]);
        assert_eq!(rows, [AvatarRow { id: "a".into(), name: "Kitsu".into(), description: Some("Winter coat".into()), folders: vec!["1".into()], count: 1, time_ms: 90_000, last_at: 5 }]);
    }

    #[test]
    fn a_description_that_says_nothing_is_left_out() {
        for text in ["", "  ", "Loading...", "kitsu"] {
            assert_eq!(description(&avatar("a", "Kitsu", Some(text))), None, "{text}");
        }
    }
}
