use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const PERMISSION_FILE: &str = "vrcx.json";

pub(super) fn database() -> Option<PathBuf> {
    Some(directories::BaseDirs::new()?.data_dir().join("VRCX").join("VRCX.sqlite3"))
}

pub fn friend_ids() -> Result<HashSet<String>, String> {
    let path = database().filter(|path| path.is_file()).ok_or("VRCX's database wasn't found")?;
    read(&path)
}

fn read(path: &Path) -> Result<HashSet<String>, String> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(|e| e.to_string())?;
    let me: String = db
        .query_row("SELECT value FROM configs WHERE key = 'config:lastuserloggedin'", [], |row| row.get(0))
        .map_err(|e| format!("no signed-in user in VRCX: {e}"))?;
    let table = format!("{}_friend_log_current", me.replace(['-', '_'], ""));
    if !table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("unexpected user ID in VRCX".into());
    }
    let mut query = db.prepare(&format!("SELECT user_id FROM \"{table}\"")).map_err(|e| e.to_string())?;
    let ids = query.query_map([], |row| row.get(0)).map_err(|e| e.to_string())?;
    ids.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Permission {
    read_data: Option<bool>
}

fn permission_path(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_data_dir().ok()?.join(PERMISSION_FILE))
}

pub fn read_data(app: &AppHandle) -> Option<bool> {
    let data = std::fs::read_to_string(permission_path(app)?).ok()?;
    serde_json::from_str::<Permission>(&data).ok()?.read_data
}

pub fn set_read_data(app: &AppHandle, allow: bool) -> Result<(), String> {
    let path = permission_path(app).ok_or("no app data folder")?;
    std::fs::create_dir_all(path.parent().ok_or("no app data folder")?).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&Permission { read_data: Some(allow) }).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_signed_in_users_friends() {
        let path = std::env::temp_dir().join(format!("tkosc-vrcx-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE configs (key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO configs VALUES ('config:lastuserloggedin', 'usr_ab-12');
             CREATE TABLE usrab12_friend_log_current (user_id TEXT PRIMARY KEY, display_name TEXT);
             INSERT INTO usrab12_friend_log_current VALUES ('usr_f1', 'A'), ('usr_f2', 'B');
             CREATE TABLE usrzz_friend_log_current (user_id TEXT PRIMARY KEY, display_name TEXT);
             INSERT INTO usrzz_friend_log_current VALUES ('usr_other', 'C');"
        )
        .unwrap();
        assert_eq!(read(&path).unwrap(), HashSet::from(["usr_f1".to_string(), "usr_f2".to_string()]));
        drop(db);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}
