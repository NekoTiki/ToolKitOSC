//! What the panel shows, built from what the app knows now: one function per section of
//! `protocol::State`. A new page gets its section here.
use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::{overlay, pinned, store};
use crate::wrist::protocol::{AddonRow, Battery, BatteryKind, Home, Pinned, Profile, Pull, State, ToyRow, Viewer};

const RECENT: Duration = Duration::from_secs(60);

pub fn build(app: &AppHandle) -> State {
    let settings = store::get(app);
    let viewers = viewers(app);
    let pinned = pinned(app, &settings.pinned);
    let addons = addons(app);
    let toys = toys(app);
    let (watching, signed_in) = crate::server::viewer_counts(app);
    let paused = crate::automations::is_paused(app);
    let setup = crate::setup::snapshot(app);
    let profiles = setup.profiles.iter().map(|profile| Profile { id: profile.id.clone(), name: profile.name.clone() }).collect();
    let mut panel = overlay(app).panel.lock().unwrap();
    while panel.recent.front().is_some_and(|at| at.elapsed() > RECENT) {
        panel.recent.pop_front();
    }
    State {
        paused,
        panel: settings.panel,
        theme: panel.theme.clone(),
        home: Home { watching, signed_in, recent: panel.recent.len(), profile: setup.active_profile, profiles },
        activity: panel.activity.iter().cloned().collect(),
        viewers,
        pinned,
        addons,
        toys,
        batteries: toy_batteries(app),
        leash: pull(app),
        location: crate::instance::current(),
        remote: crate::remotes::avatar::panel(app),
        asking: crate::server::waiting(app),
        toy_asks: crate::toys::holds::asks(app),
        sync_asks: crate::toys::sync::asks(app),
        avatars: crate::wardrobe::panel::view(app),
        voice: crate::voice_commands::hud(app),
        calibrations: panel.calibrations,
        hud: settings.hud,
        notify: settings.notify
    }
}

/// Who pulls your leash right now, if anyone.
fn pull(app: &AppHandle) -> Option<Pull> {
    let view = crate::leash::view(app);
    view.active.map(|who| Pull { who, stretch: view.stretch, right: view.output.horizontal, forward: view.output.vertical })
}

/// Who's on the share page, with their groups' names and what they did last.
fn viewers(app: &AppHandle) -> Vec<Viewer> {
    let viewers = crate::server::viewers(app);
    let names = crate::setup::viewers::groups(app);
    let panel = overlay(app).panel.lock().unwrap();
    viewers
        .into_iter()
        .map(|(viewer, groups)| Viewer {
            last: panel.activity.iter().find(|entry| entry.who == viewer.display_name).cloned(),
            groups: groups.iter().filter_map(|id| names.iter().find(|group| &group.id == id).map(|group| group.name.clone())).collect(),
            signed_in: viewer.discord_id.is_some(),
            sources: viewer.sources,
            name: viewer.display_name
        })
        .collect()
}

fn pinned(app: &AppHandle, by_avatar: &std::collections::BTreeMap<String, Vec<String>>) -> Pinned {
    let avatar = app.state::<crate::state::AppState>().avatar_details.lock().unwrap().as_ref().map(|details| (details.id.clone(), details.name.clone()));
    let ids = avatar.as_ref().and_then(|(id, _)| by_avatar.get(id)).map_or(&[][..], Vec::as_slice);
    let (groups, tiles) = pinned::tiles(app);
    let favorites = ids.iter().filter(|id| tiles.iter().any(|tile| &tile.control_id == *id)).cloned().collect();
    Pinned { avatar: avatar.map(|(_, name)| name), groups, tiles, favorites }
}

/// The add-ons that are on, as their cards say.
fn addons(app: &AppHandle) -> Vec<AddonRow> {
    crate::addons::statuses(app)
        .into_iter()
        .filter(|(id, _, _)| *id != "overlay")
        .map(|(id, name, status)| {
            // The leash says who pulls and how hard.
            let leash = (id == "leash").then(|| crate::leash::view(app)).filter(|view| view.active.is_some());
            AddonRow {
                name: name.to_owned(),
                state: status.state,
                status: leash.as_ref().and_then(|view| view.active.clone()).map_or(status.text.clone(), |active| format!("{active} · {}", status.text)),
                level: leash.map(|view| view.stretch),
                // Like the add-on's card in the app.
                launch: id == "intiface" && crate::intiface::can_launch(app)
            }
        })
        .collect()
}

/// A row per connected toy, with the power it gets now, whatever drives it.
fn toys(app: &AppHandle) -> Vec<ToyRow> {
    let touched = crate::toys::touched(app);
    let mut toys: Vec<ToyRow> = crate::intiface::devices(app)
        .into_iter()
        .map(|toy| ToyRow {
            level: crate::toys::power(app, &toy.server, toy.index),
            touched: touched.iter().any(|t| t.server == toy.server && t.device_index == toy.index),
            battery: toy.battery,
            name: toy.name
        })
        .collect();
    toys.sort_by(|a, b| a.name.cmp(&b.name));
    toys
}

fn toy_batteries(app: &AppHandle) -> Vec<Battery> {
    crate::intiface::devices(app).into_iter().filter_map(|toy| Some(Battery { level: Some(toy.battery?), name: toy.name, kind: BatteryKind::Toy, charging: false, icon: None })).collect()
}
