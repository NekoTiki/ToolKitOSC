//! The panel's SteamVR Input actions: `click` (the trigger by default), `grab` (the grip), `push`
//! (the stick, or the trackpad on Vive wands) and `pointer` (each controller's tip pose, which
//! SteamVR places where that controller model points from). Written
//! to the app's data folder at start, so SteamVR's controller settings can rebind them.
use std::path::PathBuf;

const MANIFEST: &str = r#"{
  "default_bindings": [
    { "controller_type": "knuckles", "binding_url": "bindings_knuckles.json" },
    { "controller_type": "oculus_touch", "binding_url": "bindings_oculus_touch.json" },
    { "controller_type": "vive_controller", "binding_url": "bindings_vive_controller.json" }
  ],
  "actions": [
    { "name": "/actions/wrist/in/click", "type": "boolean" },
    { "name": "/actions/wrist/in/grab", "type": "boolean" },
    { "name": "/actions/wrist/in/push", "type": "vector2" },
    { "name": "/actions/wrist/in/pointer", "type": "pose" },
    { "name": "/actions/wrist/out/haptic", "type": "vibration" }
  ],
  "action_sets": [{ "name": "/actions/wrist", "usage": "leftright" }],
  "localization": [{
    "language_tag": "en_US",
    "/actions/wrist": "ToolKitOSC wrist panel",
    "/actions/wrist/in/click": "Press on the panel",
    "/actions/wrist/in/grab": "Grab the panel",
    "/actions/wrist/in/push": "Push or pull the panel you hold",
    "/actions/wrist/in/pointer": "Point at the panel",
    "/actions/wrist/out/haptic": "Buzz over what you can press"
  }]
}"#;

fn bindings(controller_type: &str) -> String {
    let (grip_mode, grip_input, stick, stick_mode) = match controller_type {
        "knuckles" => ("grab", "grab", "thumbstick", "joystick"),
        "oculus_touch" => ("button", "click", "joystick", "joystick"),
        _ => ("button", "click", "trackpad", "trackpad")
    };
    let hand = |side: &str| {
        format!(
            r#"{{ "path": "/user/hand/{side}/input/trigger", "mode": "trigger", "inputs": {{ "click": {{ "output": "/actions/wrist/in/click" }} }} }}, {{ "path": "/user/hand/{side}/input/grip", "mode": "{grip_mode}", "inputs": {{ "{grip_input}": {{ "output": "/actions/wrist/in/grab" }} }} }}, {{ "path": "/user/hand/{side}/input/{stick}", "mode": "{stick_mode}", "inputs": {{ "position": {{ "output": "/actions/wrist/in/push" }} }} }}"#
        )
    };
    let pose = |side: &str| format!(r#"{{ "output": "/actions/wrist/in/pointer", "path": "/user/hand/{side}/pose/tip" }}"#);
    let haptic = |side: &str| format!(r#"{{ "output": "/actions/wrist/out/haptic", "path": "/user/hand/{side}/output/haptic" }}"#);
    format!(
        r#"{{ "controller_type": "{controller_type}", "bindings": {{ "/actions/wrist": {{ "sources": [{}, {}], "poses": [{}, {}], "haptics": [{}, {}] }} }} }}"#,
        hand("left"),
        hand("right"),
        pose("left"),
        pose("right"),
        haptic("left"),
        haptic("right")
    )
}

fn with_gaze(headset: &str) -> (String, String) {
    let mut manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["default_bindings"].as_array_mut().unwrap().push(serde_json::json!({ "controller_type": headset, "binding_url": format!("bindings_{headset}.json") }));
    manifest["actions"].as_array_mut().unwrap().push(serde_json::json!({ "name": "/actions/wrist/in/gaze", "type": "eyetracking", "requirement": "optional" }));
    manifest["localization"][0]["/actions/wrist/in/gaze"] = "Where you look, for the HUD".into();
    let bindings = serde_json::json!({
        "controller_type": headset,
        "bindings": { "/actions/wrist": { "sources": [], "eyetracking": [{ "output": "/actions/wrist/in/gaze", "path": "/user/head/eyetracking" }] } }
    });
    (manifest.to_string(), bindings.to_string())
}

/// Writes the manifest and its default bindings, and returns the manifest's path.
pub fn write_manifest(headset: Option<&str>) -> Result<PathBuf, String> {
    let dir = directories::BaseDirs::new().ok_or("no home folder")?.config_dir().join("io.github.nekotiki.toolkitosc").join("steamvr-input");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for controller_type in ["knuckles", "oculus_touch", "vive_controller"] {
        std::fs::write(dir.join(format!("bindings_{controller_type}.json")), bindings(controller_type)).map_err(|e| e.to_string())?;
    }
    let named = |headset: &&str| !headset.is_empty() && headset.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let manifest = match headset.map(|headset| Some(headset).filter(named).unwrap_or("frame_hmd")) {
        Some(headset) => {
            let (manifest, bindings) = with_gaze(headset);
            std::fs::write(dir.join(format!("bindings_{headset}.json")), bindings).map_err(|e| e.to_string())?;
            manifest
        }
        None => MANIFEST.to_owned()
    };
    let path = dir.join("actions.json");
    std::fs::write(&path, manifest).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headset_that_tracks_eyes_gets_its_own_binding() {
        let (manifest, bindings) = with_gaze("frame_hmd");
        let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(manifest["default_bindings"].as_array().unwrap().len(), 4);
        assert_eq!(manifest["actions"][5]["type"], "eyetracking");
        let bindings: serde_json::Value = serde_json::from_str(&bindings).unwrap();
        assert_eq!(bindings.pointer("/bindings/~1actions~1wrist/eyetracking/0/path").unwrap(), "/user/head/eyetracking");
    }

    #[test]
    fn the_files_are_json() {
        serde_json::from_str::<serde_json::Value>(MANIFEST).unwrap();
        let bindings: serde_json::Value = serde_json::from_str(&bindings("knuckles")).unwrap();
        assert_eq!(bindings.pointer("/bindings/~1actions~1wrist/poses/1/path").unwrap(), "/user/hand/right/pose/tip");
        assert_eq!(bindings.pointer("/bindings/~1actions~1wrist/haptics/0/path").unwrap(), "/user/hand/left/output/haptic");
        assert_eq!(bindings.pointer("/bindings/~1actions~1wrist/sources/1/mode").unwrap(), "grab");
        let wand: serde_json::Value = serde_json::from_str(&super::bindings("vive_controller")).unwrap();
        assert_eq!(wand.pointer("/bindings/~1actions~1wrist/sources/5/path").unwrap(), "/user/hand/right/input/trackpad");
    }
}
