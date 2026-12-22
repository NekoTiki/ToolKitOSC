//! `overlay.json` in the app data folder: what sends a toast to XSOverlay or OVR Toolkit.
//! Rust owns it so toasts keep coming while the window is closed.
use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager};

use super::model::{OverlaySettings, Spot, PANEL_WIDTH_CM};

const FILE: &str = "overlay.json";

pub fn path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(FILE))
}

fn read_file(app: &AppHandle) -> OverlaySettings {
    let Some(data) = path(app).and_then(|path| std::fs::read_to_string(path).ok()) else {
        return OverlaySettings::default();
    };
    parse(&data).unwrap_or_else(|err| {
        tracing::error!("Couldn't read {FILE}: {err}");
        OverlaySettings::default()
    })
}

fn parse(data: &str) -> serde_json::Result<OverlaySettings> {
    let mut json: serde_json::Value = serde_json::from_str(data)?;
    if let Some(panel) = json.get_mut("panel").and_then(serde_json::Value::as_object_mut) {
        let old = panel.get("widthCm").and_then(serde_json::Value::as_f64);
        if let Some(old) = old.filter(|_| !panel.contains_key("dockWidthCm")) {
            let scaled = (old as f32 * 1.5).round().clamp(*PANEL_WIDTH_CM.start(), *PANEL_WIDTH_CM.end());
            panel.insert("dockWidthCm".into(), scaled.into());
        }
    }
    let old_corner = json.get_mut("hud").and_then(serde_json::Value::as_object_mut).and_then(|hud| hud.remove("corner").filter(|_| !hud.contains_key("cards")));
    let mut settings: OverlaySettings = serde_json::from_value(json)?;
    if let Some(corner) = old_corner {
        let spot: Spot = serde_json::from_value(corner)?;
        settings.hud.cards.iter_mut().for_each(|at| at.spot = spot);
        settings.hud.status |= settings.hud.viewers;
    }
    settings.hud.complete();
    Ok(settings)
}

fn write_file(app: &AppHandle, settings: &OverlaySettings) {
    let result = (|| -> Result<(), String> {
        let path = path(app).ok_or("no app data folder")?;
        let tmp_path = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
        std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())
    })();

    if let Err(err) = result {
        tracing::error!("Couldn't save {FILE}: {err}");
    }
}

/// Runs `change` on the settings (read from disk the first time), then saves and announces them
/// when `change` says something changed.
pub fn with<T>(app: &AppHandle, change: impl FnOnce(&mut OverlaySettings) -> (T, bool)) -> T {
    let (result, changed) = {
        let mut guard = super::overlay(app).settings.lock().unwrap();
        let settings = guard.get_or_insert_with(|| read_file(app));
        let (result, changed) = change(settings);
        (result, changed.then(|| settings.clone()))
    };
    if let Some(settings) = changed {
        write_file(app, &settings);
        let _ = app.emit("overlay-settings", &settings);
    }
    result
}

pub fn get(app: &AppHandle) -> OverlaySettings {
    with(app, |settings| (settings.clone(), false))
}

#[cfg(test)]
mod tests {
    use super::super::model::HudCard;
    use super::*;

    #[test]
    fn a_size_set_before_the_dock_grows_with_it() {
        let width = |json: &str| parse(json).unwrap().panel.dock_width_cm;
        assert_eq!(width(r#"{"panel":{"widthCm":16.0}}"#), 24.0);
        assert_eq!(width(r#"{"panel":{"widthCm":30.0}}"#), 45.0);
        assert_eq!(width(r#"{"panel":{"widthCm":16.0,"dockWidthCm":31.0}}"#), 31.0);
        assert_eq!(width("{}"), 24.0);
    }

    #[test]
    fn a_hud_set_in_a_corner_keeps_every_card_there() {
        let hud = parse(r#"{"hud":{"corner":"top-right","status":false,"viewers":true,"toys":true}}"#).unwrap().hud;
        assert_eq!(hud.cards.len(), HudCard::ALL.len());
        assert!(hud.cards.iter().all(|at| at.spot == Spot::TopRight));
        assert!(hud.status && hud.viewers && hud.toys);
        assert_eq!(parse("{}").unwrap(), OverlaySettings::default());
    }

    #[test]
    fn placed_cards_keep_their_place_and_order() {
        let mut settings = OverlaySettings::default();
        settings.hud.put(HudCard::Status, Spot::TopCenter);
        settings.hud.swap(HudCard::Location, HudCard::Warnings);
        assert_eq!(parse(&serde_json::to_string(&settings).unwrap()).unwrap(), settings);
        let hud = parse(r#"{"hud":{"cards":[{"card":"toys","spot":"top-left"},{"card":"toys","spot":"top-right"}]}}"#).unwrap().hud;
        assert_eq!((hud.cards.len(), hud.spot_of(HudCard::Toys)), (HudCard::ALL.len(), Spot::TopLeft));
    }
}
