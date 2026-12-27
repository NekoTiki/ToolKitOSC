mod clock;
pub mod commands;
mod library;
pub mod panel;
pub mod pictures;

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::state::AppState;
use library::Library;

pub const ID: &str = "wardrobe";
const CHANGE_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Default)]
pub struct Wardrobe {
    library: Mutex<Option<Library>>,
    clock: Mutex<clock::Clock>,
    panel: Mutex<panel::Panel>,
    changing: Mutex<Option<String>>
}

fn wardrobe(app: &AppHandle) -> &Wardrobe {
    &app.state::<AppState>().inner().wardrobe
}

fn worn_id(app: &AppHandle) -> Option<String> {
    app.state::<AppState>().avatar_details.lock().unwrap().as_ref().map(|details| details.id.clone())
}

pub fn wearing(app: &AppHandle, avatar_id: &str) {
    if crate::addons::is_on(app, ID) && is_avatar_id(avatar_id) {
        let worn = wardrobe(app).clock.lock().unwrap().seen(avatar_id, Instant::now());
        save(app, worn);
    }
}

fn save(app: &AppHandle, worn: Option<(String, u64)>) {
    let Some((avatar_id, worn_ms)) = worn else { return };
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_millis() as u64);
    let saved = library::change(app, |library| {
        library.wear(&avatar_id, worn_ms, now_ms);
        Ok(())
    });
    if let Err(err) = saved {
        tracing::error!("Couldn't save how long you wore an avatar: {err}");
    }
}

fn is_avatar_id(id: &str) -> bool {
    id.strip_prefix("avtr_").is_some_and(|rest| !rest.is_empty() && rest.len() <= 64 && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WardrobeAvatar {
    id: String,
    name: String,
    mine: Option<bool>,
    picture: bool,
    description: Option<String>,
    controls: usize
}

fn merge(known: Vec<(String, String)>, mut vrcx: HashMap<String, crate::vrcx::avatars::VrcxAvatar>) -> Vec<WardrobeAvatar> {
    let mut avatars: Vec<WardrobeAvatar> = known
        .into_iter()
        .filter(|(id, _)| is_avatar_id(id))
        .map(|(id, name)| {
            let seen = vrcx.remove(&id);
            WardrobeAvatar {
                mine: seen.as_ref().map(|seen| seen.mine),
                picture: seen.as_ref().is_some_and(|seen| seen.picture.is_some()),
                description: seen.and_then(|seen| seen.description),
                id,
                name,
                controls: 0
            }
        })
        .collect();
    avatars.extend(
        vrcx.into_iter()
            .filter(|(id, seen)| seen.mine && is_avatar_id(id))
            .map(|(id, seen)| WardrobeAvatar { id, name: seen.name, mine: Some(true), picture: seen.picture.is_some(), description: seen.description, controls: 0 })
    );
    avatars
}

fn avatars(app: &AppHandle) -> Vec<WardrobeAvatar> {
    let vrcx = if crate::vrcx::friends::read_data(app) == Some(true) {
        crate::vrcx::avatars::all().unwrap_or_else(|err| {
            tracing::warn!("VRCX avatars: {err}");
            HashMap::new()
        })
    } else {
        HashMap::new()
    };
    let controls = crate::setup::saved_control_counts(app);
    let mut avatars = merge(crate::avatar::known_avatars(), vrcx);
    for avatar in &mut avatars {
        avatar.controls = controls.get(&avatar.id).copied().unwrap_or(0);
    }
    avatars
}

struct Changing<'a>(&'a AppHandle);

impl<'a> Changing<'a> {
    fn to(app: &'a AppHandle, avatar_id: &str) -> Result<Self, String> {
        let mut changing = wardrobe(app).changing.lock().unwrap();
        if changing.is_some() {
            return Err("Already changing to another avatar".into());
        }
        *changing = Some(avatar_id.to_owned());
        Ok(Self(app))
    }
}

impl Drop for Changing<'_> {
    fn drop(&mut self) {
        *wardrobe(self.0).changing.lock().unwrap() = None;
    }
}

async fn wear(app: &AppHandle, avatar_id: &str) -> Result<(), String> {
    if !is_avatar_id(avatar_id) {
        return Err("This isn't an avatar VRChat can load".into());
    }
    if app.state::<AppState>().oscquery_http_target.lock().unwrap().is_none() {
        return Err("VRChat isn't running, or OSC is off in its Action Menu".into());
    }
    if worn_id(app).as_deref() == Some(avatar_id) {
        return Ok(());
    }
    let _changing = Changing::to(app, avatar_id)?;
    crate::osc::send_message(
        app.state::<AppState>().inner(),
        rosc::OscMessage { addr: "/avatar/change".into(), args: vec![rosc::OscType::String(avatar_id.to_owned())] }
    )?;
    let sent = Instant::now();
    while sent.elapsed() < CHANGE_TIMEOUT {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if worn_id(app).as_deref() == Some(avatar_id) {
            return Ok(());
        }
    }
    Err("VRChat didn't change to it. The avatar may have been deleted or made private, or it's still downloading.".into())
}

pub struct Addon;

impl crate::addons::Addon for Addon {
    fn manifest(&self) -> crate::addons::Manifest {
        crate::addons::Manifest {
            id: ID,
            name: "Avatar change",
            group: "avatar",
            pitch: "Change avatar from here, sort yours into folders and see which ones you wear most",
            platforms: &["windows", "linux"],
            badges: &[],
            needs: &[],
            needs_any: &[],
            control_types: &[],
            automation_kinds: &[],
            pages: &["avatars"]
        }
    }

    fn start(&self, _app: &AppHandle) {}

    fn stop(&self, app: &AppHandle) {
        let worn = wardrobe(app).clock.lock().unwrap().stop();
        save(app, worn);
    }

    fn status(&self, _app: &AppHandle) -> crate::addons::Status {
        crate::addons::Status::new(crate::addons::State::Ok, "Ready")
    }

    fn stop_everything(&self, _app: &AppHandle) -> crate::addons::StopFuture {
        Box::pin(async { Ok(()) })
    }

    fn was_in_use(&self, _app: &AppHandle) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vrcx::avatars::VrcxAvatar;

    #[test]
    fn vrcx_adds_your_own_avatars_and_nobody_elses() {
        let seen = |name: &str, mine, picture: Option<&str>| VrcxAvatar { name: name.into(), mine, picture: picture.map(Into::into), description: picture.map(|_| "Base".into()) };
        let known = vec![("avtr_1".into(), "Worn".into()), ("avtr_2".into(), "Unknown".into()), ("local:x".into(), "Test build".into())];
        let vrcx = HashMap::from([
            ("avtr_1".to_string(), seen("Worn", false, Some("url"))),
            ("avtr_3".to_string(), seen("Never worn", true, None)),
            ("avtr_4".to_string(), seen("Someone else's", false, None))
        ]);
        let mut avatars = merge(known, vrcx);
        avatars.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            avatars,
            [
                WardrobeAvatar { id: "avtr_1".into(), name: "Worn".into(), mine: Some(false), picture: true, description: Some("Base".into()), controls: 0 },
                WardrobeAvatar { id: "avtr_2".into(), name: "Unknown".into(), mine: None, picture: false, description: None, controls: 0 },
                WardrobeAvatar { id: "avtr_3".into(), name: "Never worn".into(), mine: Some(true), picture: false, description: None, controls: 0 }
            ]
        );
    }

    #[test]
    fn only_real_avatar_ids_are_sent() {
        assert!(is_avatar_id("avtr_0ff244a9-dcea-482a-862d-f9a891e41e22"));
        for id in ["", "avtr_", "local:avtr_1", "avtr_../x", "usr_1"] {
            assert!(!is_avatar_id(id), "{id}");
        }
    }
}
