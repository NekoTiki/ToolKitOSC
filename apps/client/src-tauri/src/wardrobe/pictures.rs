use std::path::PathBuf;
use std::time::Duration;

use base64::Engine;
use tauri::{AppHandle, Manager};
use tokio::sync::Semaphore;

const MAX_BYTES: usize = 5 * 1024 * 1024;
static DOWNLOADS: Semaphore = Semaphore::const_new(3);

fn dir(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_cache_dir().ok()?.join("avatar-pictures"))
}

pub fn forget(app: &AppHandle) {
    if let Some(dir) = dir(app).filter(|dir| dir.is_dir()) {
        if let Err(err) = std::fs::remove_dir_all(dir) {
            tracing::warn!("Couldn't delete the saved avatar pictures: {err}");
        }
    }
}

fn from_vrchat(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some_and(|host| host.ends_with(".vrchat.cloud")))
}

fn file_name(url: &str) -> String {
    url.trim_start_matches("https://").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

fn mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None
    }
}

async fn download(url: &str) -> Result<Vec<u8>, String> {
    let _slot = DOWNLOADS.acquire().await.map_err(|e| e.to_string())?;
    let mut response = crate::server::auth::client()
        .get(url)
        .header("User-Agent", crate::openshock::USER_AGENT)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_BYTES {
            return Err("the picture is too big".into());
        }
    }
    Ok(bytes)
}

pub async fn picture(app: &AppHandle, url: &str) -> Result<String, String> {
    if !from_vrchat(url) {
        return Err("not a VRChat picture".into());
    }
    let dir = dir(app).ok_or("no cache folder")?;
    let path = dir.join(file_name(url));
    let saved = tokio::fs::read(&path).await.ok().filter(|bytes| mime(bytes).is_some());
    let bytes = match saved {
        Some(bytes) => bytes,
        None => {
            let bytes = download(url).await?;
            mime(&bytes).ok_or("not a picture")?;
            if crate::vrcx::friends::read_data(app) != Some(true) {
                return Err("VRCX data isn't allowed anymore".into());
            }
            tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
            tokio::fs::write(&path, &bytes).await.map_err(|e| e.to_string())?;
            bytes
        }
    };
    let mime = mime(&bytes).ok_or("not a picture")?;
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_vrchats_own_pictures_are_downloaded() {
        assert!(from_vrchat("https://api.vrchat.cloud/api/1/image/file_a/1/256"));
        assert!(!from_vrchat("http://api.vrchat.cloud/api/1/image/file_a/1/256"));
        assert!(!from_vrchat("https://api.vrchat.cloud.example.com/a"));
        assert!(!from_vrchat("https://evilvrchat.cloud/a"));
        assert!(!from_vrchat("file:///etc/passwd"));
        assert_eq!(file_name("https://api.vrchat.cloud/a/../b"), "api_vrchat_cloud_a____b");
    }
}
