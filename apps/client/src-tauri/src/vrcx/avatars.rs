use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension};

pub struct VrcxAvatar {
    pub name: String,
    pub mine: bool,
    pub picture: Option<String>,
    pub description: Option<String>
}

fn open(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(|e| e.to_string())
}

fn database() -> Result<PathBuf, String> {
    super::friends::database().filter(|path| path.is_file()).ok_or_else(|| "VRCX's database wasn't found".into())
}

pub fn all() -> Result<HashMap<String, VrcxAvatar>, String> {
    read(&database()?)
}

fn read(path: &Path) -> Result<HashMap<String, VrcxAvatar>, String> {
    let db = open(path)?;
    let mut query = db
        .prepare(
            "SELECT id, COALESCE(name, ''), COALESCE(author_id = (SELECT value FROM configs WHERE key = 'config:lastuserloggedin'), 0), NULLIF(thumbnail_image_url, ''), NULLIF(TRIM(description), '')
             FROM cache_avatar"
        )
        .map_err(|e| e.to_string())?;
    let avatars = query
        .query_map([], |row| Ok((row.get(0)?, VrcxAvatar { name: row.get(1)?, mine: row.get(2)?, picture: row.get(3)?, description: row.get(4)? })))
        .map_err(|e| e.to_string())?;
    avatars.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

pub fn picture_url(avatar_id: &str) -> Result<Option<String>, String> {
    open(&database()?)?
        .query_row("SELECT NULLIF(thumbnail_image_url, '') FROM cache_avatar WHERE id = ?1", [avatar_id], |row| row.get(0))
        .optional()
        .map(Option::flatten)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tells_your_avatars_from_the_others() {
        let path = std::env::temp_dir().join(format!("tkosc-vrcx-avatars-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE configs (key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO configs VALUES ('config:lastuserloggedin', 'usr_me');
             CREATE TABLE cache_avatar (id TEXT PRIMARY KEY, author_id TEXT, name TEXT, thumbnail_image_url TEXT, description TEXT);
             INSERT INTO cache_avatar VALUES ('avtr_1', 'usr_me', 'Mine', 'https://a', 'Flexuh - Lyria'), ('avtr_2', 'usr_x', 'Theirs', '', ' '), ('avtr_3', NULL, NULL, NULL, NULL);"
        )
        .unwrap();
        drop(db);
        let avatars = read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!((avatars["avtr_1"].mine, avatars["avtr_1"].picture.as_deref()), (true, Some("https://a")));
        assert_eq!((avatars["avtr_2"].mine, avatars["avtr_2"].picture.as_deref()), (false, None));
        assert!(!avatars["avtr_3"].mine);
        assert_eq!((avatars["avtr_1"].description.as_deref(), avatars["avtr_2"].description.as_deref()), (Some("Flexuh - Lyria"), None));
    }
}
