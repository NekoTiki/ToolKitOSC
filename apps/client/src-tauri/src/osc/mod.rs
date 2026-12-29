pub mod codec;
pub mod oscquery;
pub mod udp;
pub mod commands;

use tauri::{AppHandle, Manager};

use crate::state::AppState;
use crate::types::OscCommand;

pub fn remove_old_caches(app: &AppHandle) {
    let Some(files) = app.path().app_data_dir().ok().and_then(|dir| std::fs::read_dir(dir).ok()) else { return };
    let old: Vec<_> = files.flatten().filter(|file| is_old_cache(&file.file_name().to_string_lossy())).collect();
    let removed = old.iter().filter(|file| std::fs::remove_file(file.path()).is_ok()).count();
    if !old.is_empty() {
        tracing::info!("Removed {removed} of {} saved avatar value files the app no longer uses", old.len());
    }
}

fn is_old_cache(name: &str) -> bool {
    name.starts_with("avatar-args-cache-avtr_") && name.ends_with(".json")
}

/// Sends one message to VRChat, typed by the worn avatar's parameters when it's one of them.
pub fn send(state: &AppState, msg: &OscCommand) -> Result<(), String> {
    let avatar_details = state.avatar_details.lock().unwrap().clone();
    send_message(state, codec::encode_command(msg, avatar_details.as_ref()))
}

/// Sends a message already typed by the caller, e.g. `/input/Vertical`, which must be a Float even
/// at exactly 0 or 1 (`send` would guess Int there).
pub fn send_message(state: &AppState, message: rosc::OscMessage) -> Result<(), String> {
    let socket = state.sender_socket.lock().unwrap().clone();
    let Some(socket) = socket else {
        return Err("OSC sender not ready yet".into());
    };

    let packet = rosc::OscPacket::Message(message);
    let bytes = rosc::encoder::encode(&packet).map_err(|e| e.to_string())?;

    // OSCQuery discovery (osc::oscquery) may know VRChat's real address, which can differ from
    // the fixed send port 9000 (multiple VRChat instances, custom --osc launch args); fall back
    // to the socket's pre-connected fixed target when discovery hasn't found anything (yet, or
    // ever, on a network where mDNS doesn't work).
    let target = *state.oscquery_target.lock().unwrap();

    // send()/send_to() on a UDP socket is a plain non-blocking syscall in practice; spawn it so
    // callers never have to be async just to satisfy the socket API.
    tauri::async_runtime::spawn(async move {
        let result = match target {
            Some(addr) => socket.send_to(&bytes, addr).await.map(|_| ()),
            None => socket.send(&bytes).await.map(|_| ()),
        };
        if let Err(err) = result {
            tracing::warn!("Failed to send OSC message: {err}");
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_old_value_files_are_removed() {
        assert!(is_old_cache("avatar-args-cache-avtr_1234.json"));
        assert!(!is_old_cache("microphones.json"));
        assert!(!is_old_cache("avatar-args-cache-avtr_1234.json.bak"));
        assert!(!is_old_cache("presets-avtr_1234.json"));
    }
}
