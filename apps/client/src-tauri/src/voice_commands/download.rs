use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::words::Language;

struct Package {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
    bytes: usize
}

#[cfg(windows)]
const ENGINE: Package = Package {
    name: "vosk-win64-0.3.45",
    url: "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip",
    sha256: "f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b",
    bytes: 14_882_445
};
#[cfg(not(windows))]
const ENGINE: Package = Package {
    name: "vosk-linux-x86_64-0.3.45",
    url: "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-linux-x86_64-0.3.45.zip",
    sha256: "bbdc8ed85c43979f6443142889770ea95cbfbc56cffb5c5dcd73afa875c5fbb2",
    bytes: 7_185_065
};

const LIBRARY: &str = if cfg!(windows) { "libvosk.dll" } else { "libvosk.so" };

fn model(language: Language) -> Package {
    match language {
        Language::English => Package {
            name: "vosk-model-small-en-us-0.15",
            url: "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip",
            sha256: "30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498",
            bytes: 41_205_931
        },
        Language::French => Package {
            name: "vosk-model-small-fr-0.22",
            url: "https://alphacephei.com/vosk/models/vosk-model-small-fr-0.22.zip",
            sha256: "cabf6180e177eb9b3a9a9d43a437bd5e549f3a7d09525e5d69a3fed787be12ad",
            bytes: 42_233_323
        }
    }
}

pub struct Files {
    pub library: PathBuf,
    pub model: PathBuf
}

pub async fn ready(dir: &Path, language: Language, on_progress: impl Fn(f64) -> bool) -> Result<Files, String> {
    let model = model(language);
    let missing: Vec<&Package> = [&ENGINE, &model].into_iter().filter(|package| !dir.join(package.name).is_dir()).collect();
    let total: usize = missing.iter().map(|package| package.bytes).sum();
    let mut done = 0;
    for package in missing {
        let bytes = fetch(package, |got| on_progress((done + got) as f64 / total as f64)).await?;
        let (dir, name, sha256) = (dir.to_owned(), package.name, package.sha256);
        tauri::async_runtime::spawn_blocking(move || install(&dir, name, sha256, &bytes)).await.map_err(|err| err.to_string())??;
        done += package.bytes;
    }
    Ok(Files { library: dir.join(ENGINE.name).join(LIBRARY), model: dir.join(model.name) })
}

async fn fetch(package: &Package, on_progress: impl Fn(usize) -> bool) -> Result<Vec<u8>, String> {
    let failed = |err: reqwest::Error| format!("The download failed: {err}");
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(30)).build().map_err(failed)?;
    let mut response = client.get(package.url).send().await.and_then(reqwest::Response::error_for_status).map_err(failed)?;
    let mut bytes = Vec::with_capacity(package.bytes);
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > package.bytes {
            return Err("The download isn't the expected file".into());
        }
        if !on_progress(bytes.len()) {
            return Err("The download was stopped".into());
        }
    }
    Ok(bytes)
}

fn install(dir: &Path, name: &str, sha256: &str, bytes: &[u8]) -> Result<(), String> {
    let hash: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    if hash != sha256 {
        return Err("The download isn't the expected file".into());
    }
    let unpacking = dir.join(format!("{name}.part"));
    let result = (|| {
        if unpacking.exists() {
            std::fs::remove_dir_all(&unpacking).map_err(|err| err.to_string())?;
        }
        std::fs::create_dir_all(&unpacking).map_err(|err| err.to_string())?;
        zip::ZipArchive::new(Cursor::new(bytes)).and_then(|mut archive| archive.extract(&unpacking)).map_err(|err| err.to_string())?;
        std::fs::rename(unpacking.join(name), dir.join(name)).map_err(|err| err.to_string())
    })();
    let _ = std::fs::remove_dir_all(&unpacking);
    result.map_err(|err| format!("Couldn't unpack the download: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn archive(file: &str) -> (Vec<u8>, String) {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file(file, zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(b"hello").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let hash = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        (bytes, hash)
    }

    #[test]
    fn only_the_expected_file_is_installed() {
        let dir = std::env::temp_dir().join(format!("tkosc-voice-{}", std::process::id()));
        let (bytes, hash) = archive("pack/file.txt");
        assert!(install(&dir, "pack", &"0".repeat(64), &bytes).is_err());
        assert!(!dir.join("pack").exists());
        install(&dir, "pack", &hash, &bytes).unwrap();
        assert_eq!(std::fs::read(dir.join("pack/file.txt")).unwrap(), b"hello");
        assert!(!dir.join("pack.part").exists());

        let (bytes, hash) = archive("../escaped.txt");
        assert!(install(&dir, "escape", &hash, &bytes).is_err());
        assert!(!dir.join("escaped.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[ignore]
    #[allow(deprecated)]
    fn the_real_engine_downloads_loads_and_hears_the_microphone() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let dir = std::env::temp_dir().join(format!("tkosc-voice-real-{}", std::process::id()));
        for language in [Language::English, Language::French] {
            let files = tauri::async_runtime::block_on(ready(&dir, language, |_| true)).unwrap();
            let model = super::super::vosk::Model::load(&files.library, &files.model).unwrap();
            assert!(model.knows("toolkit") && !model.knows("chatgpt"));
            let mut recognizer = model.recognizer(48_000.0, vec!["toolkit".into()]).unwrap();
            let (sender, samples) = std::sync::mpsc::channel();
            let _microphone = super::super::audio::open(None, sender).unwrap();
            for _ in 0..20 {
                recognizer.feed(&samples.recv_timeout(Duration::from_secs(3)).unwrap());
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
