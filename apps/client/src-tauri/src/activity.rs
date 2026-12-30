use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

const FILE: &str = "activity.db";
const DRAGGED: [&str; 2] = ["slider", "intiface-toy"];
const DRAG_GAP: Duration = Duration::from_secs(3);
const DRAG_SAVE: Duration = Duration::from_millis(500);

const SCHEMA: &str = "
    PRAGMA journal_mode = WAL;
    PRAGMA synchronous = NORMAL;
    CREATE TABLE IF NOT EXISTS commands (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        peer_id TEXT NOT NULL,
        discord_id TEXT,
        ip TEXT NOT NULL,
        group_id TEXT NOT NULL,
        control_id TEXT NOT NULL,
        control_name TEXT NOT NULL,
        type TEXT NOT NULL,
        value TEXT,
        samples TEXT,
        ended_at INTEGER,
        created_at INTEGER NOT NULL,
        peak REAL
    );
    CREATE INDEX IF NOT EXISTS commands_created ON commands (created_at);
    CREATE INDEX IF NOT EXISTS commands_control ON commands (control_id, created_at);
";

const COLUMNS: &str = "id, peer_id, discord_id, ip, group_id, control_id, control_name, type, value, samples, ended_at, created_at, peak";

const MATCHES: &str = "created_at >= ?1
    AND (?2 IS NULL OR control_id = ?2)
    AND (?3 IS NULL OR type = ?3)
    AND (?4 IS NULL OR EXISTS (
        SELECT 1 FROM json_each(?4) AS viewer
        WHERE CASE
            WHEN commands.discord_id IS NOT NULL THEN commands.discord_id = viewer.value ->> 'discordId'
            WHEN viewer.value ->> 'legacyIp' IS NOT NULL THEN commands.ip = viewer.value ->> 'legacyIp'
            ELSE commands.peer_id IN (SELECT peer.value FROM json_each(viewer.value, '$.peerIds') AS peer)
        END
    ))";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    #[serde(default)]
    pub id: Option<i64>,
    pub peer_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discord_id: Option<String>,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub group_id: String,
    pub control_id: String,
    #[serde(default)]
    pub control_name: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samples: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<i64>,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak: Option<f64>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewer {
    discord_id: Option<String>,
    peer_ids: Vec<String>,
    legacy_ip: Option<String>
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Filter {
    from: i64,
    control_id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    viewers: Option<Vec<Viewer>>,
    limit: Option<u32>
}

impl Filter {
    fn viewers(&self) -> Option<String> {
        self.viewers.as_ref().map(|viewers| serde_json::json!(viewers).to_string())
    }
}

#[derive(Clone)]
struct Drag {
    id: i64,
    value: Option<Value>,
    peak: Option<f64>,
    last: Instant,
    moved_at: i64,
    unsaved: bool
}

impl Drag {
    fn over(&self, now: Instant) -> bool {
        now.duration_since(self.last) > DRAG_GAP
    }

    fn step(&mut self, command: &Command, now: Instant) {
        let level = command.value.as_ref().and_then(Value::as_f64);
        self.peak = level.into_iter().chain(self.peak).reduce(f64::max);
        self.value = command.value.clone();
        self.last = now;
        self.moved_at = command.created_at;
        self.unsaved = true;
    }
}

#[derive(Default)]
pub struct Activity {
    db: Mutex<Option<Connection>>,
    drags: Mutex<HashMap<(String, String), Drag>>,
    runs: Mutex<HashMap<u64, i64>>
}

fn activity(app: &AppHandle) -> &Activity {
    &app.state::<AppState>().inner().activity
}

fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(SCHEMA)?;
    if !db.prepare("SELECT 1 FROM pragma_table_info('commands') WHERE name = 'peak'")?.exists([])? {
        db.execute_batch("ALTER TABLE commands ADD COLUMN peak REAL")?;
    }
    Ok(db)
}

fn with<T>(app: &AppHandle, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Result<T, String> {
    let mut guard = activity(app).db.lock().unwrap();
    if guard.is_none() {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        *guard = Some(open(&dir.join(FILE)).map_err(|e| e.to_string())?);
    }
    f(guard.as_mut().unwrap()).map_err(|e| e.to_string())
}

fn changed(app: &AppHandle) {
    let _ = app.emit("activity-changed", ());
}

fn json_text(value: &Option<Value>) -> Option<String> {
    value.as_ref().filter(|value| !value.is_null()).map(Value::to_string)
}

fn read(row: &Row) -> rusqlite::Result<Command> {
    let json = |index: usize| Ok::<_, rusqlite::Error>(row.get::<_, Option<String>>(index)?.and_then(|text| serde_json::from_str(&text).ok()));
    Ok(Command {
        id: row.get(0)?,
        peer_id: row.get(1)?,
        discord_id: row.get(2)?,
        ip: row.get(3)?,
        group_id: row.get(4)?,
        control_id: row.get(5)?,
        control_name: row.get(6)?,
        kind: row.get(7)?,
        value: json(8)?,
        samples: json(9)?,
        ended_at: row.get(10)?,
        created_at: row.get(11)?,
        peak: row.get(12)?
    })
}

fn insert(db: &Connection, command: &Command) -> rusqlite::Result<i64> {
    db.prepare_cached(
        "INSERT INTO commands (peer_id, discord_id, ip, group_id, control_id, control_name, type, value, samples, ended_at, created_at, peak)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
    )?
    .insert(params![
        command.peer_id,
        command.discord_id.as_ref().filter(|id| !id.is_empty()),
        command.ip,
        command.group_id,
        command.control_id,
        command.control_name,
        command.kind,
        json_text(&command.value),
        json_text(&command.samples),
        command.ended_at,
        command.created_at,
        command.peak
    ])
}

fn save_drag(db: &Connection, drag: &Drag) -> rusqlite::Result<usize> {
    db.prepare_cached("UPDATE commands SET value = ?1, peak = ?2, ended_at = ?3 WHERE id = ?4")?
        .execute(params![json_text(&drag.value), drag.peak, drag.moved_at, drag.id])
}

fn import(db: &mut Connection, commands: &[Command]) -> rusqlite::Result<()> {
    let transaction = db.transaction()?;
    for command in commands {
        let known = transaction
            .prepare_cached("SELECT 1 FROM commands WHERE control_id = ?1 AND created_at = ?2 AND peer_id = ?3 AND value IS ?4")?
            .exists(params![command.control_id, command.created_at, command.peer_id, json_text(&command.value)])?;
        if !known {
            insert(&transaction, command)?;
        }
    }
    transaction.commit()
}

fn list(db: &Connection, filter: &Filter) -> rusqlite::Result<Vec<Command>> {
    let limit = filter.limit.map_or(-1, i64::from);
    db.prepare_cached(&format!("SELECT {COLUMNS} FROM commands WHERE {MATCHES} ORDER BY created_at DESC, id DESC LIMIT ?5"))?
        .query_map(params![filter.from, filter.control_id, filter.kind, filter.viewers(), limit], read)?
        .collect()
}

fn count(db: &Connection, filter: &Filter) -> rusqlite::Result<u32> {
    db.query_row(&format!("SELECT COUNT(*) FROM commands WHERE {MATCHES}"), params![filter.from, filter.control_id, filter.kind, filter.viewers()], |row| row.get(0))
}

fn last_used(db: &Connection, control_ids: &[String]) -> rusqlite::Result<Vec<Command>> {
    db.prepare_cached(&format!("SELECT {COLUMNS}, MAX(created_at) FROM commands WHERE control_id IN (SELECT value FROM json_each(?1)) GROUP BY control_id"))?
        .query_map([serde_json::json!(control_ids).to_string()], read)?
        .collect()
}

fn delete_viewer(db: &Connection, viewer: Viewer) -> rusqlite::Result<usize> {
    let filter = Filter { viewers: Some(vec![viewer]), ..Default::default() };
    db.execute(&format!("DELETE FROM commands WHERE {MATCHES}"), params![filter.from, filter.control_id, filter.kind, filter.viewers()])
}

fn write(app: &AppHandle, command: &Command) -> Option<i64> {
    match with(app, |db| insert(db, command)) {
        Ok(id) => {
            changed(app);
            Some(id)
        }
        Err(err) => {
            tracing::error!("Couldn't log a viewer's action: {err}");
            None
        }
    }
}

pub fn add(app: &AppHandle, command: Command, pattern_run: Option<u64>) {
    if DRAGGED.contains(&command.kind.as_str()) {
        drag(app, command);
        return;
    }
    let Some(id) = write(app, &command) else {
        return;
    };
    if let Some(run) = pattern_run {
        activity(app).runs.lock().unwrap().insert(run, id);
        if !crate::toys::patterns::is_running(app, run) {
            pattern_ended(app, run);
        }
    }
}

fn drag(app: &AppHandle, mut command: Command) {
    let key = (command.peer_id.clone(), command.control_id.clone());
    let now = Instant::now();
    {
        let mut drags = activity(app).drags.lock().unwrap();
        if let Some(drag) = drags.get_mut(&key).filter(|drag| !drag.over(now)) {
            drag.step(&command, now);
            return;
        }
        command.peak = command.value.as_ref().and_then(Value::as_f64);
        let Some(id) = write(app, &command) else {
            return;
        };
        drags.insert(key.clone(), Drag { id, value: command.value, peak: command.peak, last: now, moved_at: command.created_at, unsaved: false });
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(DRAG_SAVE).await;
            let (unsaved, over) = {
                let mut drags = activity(&app).drags.lock().unwrap();
                let Some(drag) = drags.get_mut(&key) else {
                    return;
                };
                let unsaved = drag.unsaved.then(|| drag.clone());
                drag.unsaved = false;
                let over = drag.over(Instant::now());
                if over {
                    drags.remove(&key);
                }
                (unsaved, over)
            };
            if let Some(drag) = unsaved {
                match with(&app, |db| save_drag(db, &drag)) {
                    Ok(_) => changed(&app),
                    Err(err) => tracing::error!("Couldn't log a viewer's drag: {err}")
                }
            }
            if over {
                return;
            }
        }
    });
}

pub fn pattern_ended(app: &AppHandle, run: u64) {
    let Some(id) = activity(app).runs.lock().unwrap().remove(&run) else {
        return;
    };
    let ended_at = crate::setup::viewers::now_ms() as i64;
    match with(app, |db| db.execute("UPDATE commands SET ended_at = ?1 WHERE id = ?2", params![ended_at, id])) {
        Ok(_) => changed(app),
        Err(err) => tracing::error!("Couldn't log when a viewer's pattern stopped: {err}")
    }
}

#[tauri::command(async)]
pub fn activity_list(app: AppHandle, filter: Filter) -> Result<Vec<Command>, String> {
    with(&app, |db| list(db, &filter))
}

#[tauri::command(async)]
pub fn activity_count(app: AppHandle, filter: Filter) -> Result<u32, String> {
    with(&app, |db| count(db, &filter))
}

#[tauri::command(async)]
pub fn activity_get(app: AppHandle, id: i64) -> Result<Option<Command>, String> {
    with(&app, |db| db.query_row(&format!("SELECT {COLUMNS} FROM commands WHERE id = ?1"), [id], read).optional())
}

#[tauri::command(async)]
pub fn activity_last_used(app: AppHandle, control_ids: Vec<String>) -> Result<Vec<Command>, String> {
    with(&app, |db| last_used(db, &control_ids))
}

#[tauri::command(async)]
pub fn activity_delete_viewer(app: AppHandle, viewer: Viewer) -> Result<usize, String> {
    let deleted = with(&app, |db| delete_viewer(db, viewer))?;
    activity(&app).drags.lock().unwrap().clear();
    changed(&app);
    Ok(deleted)
}

#[tauri::command(async)]
pub fn activity_clear(app: AppHandle) -> Result<(), String> {
    with(&app, |db| db.execute("DELETE FROM commands", []))?;
    activity(&app).drags.lock().unwrap().clear();
    changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn activity_purge(app: AppHandle, before: i64) -> Result<(), String> {
    if with(&app, |db| db.execute("DELETE FROM commands WHERE created_at < ?1", [before]))? > 0 {
        changed(&app);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn activity_import(app: AppHandle, commands: Vec<Command>) -> Result<(), String> {
    with(&app, |db| import(db, &commands))?;
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn command(peer: &str, discord: Option<&str>, control: &str, at: i64) -> Command {
        Command {
            peer_id: peer.into(),
            discord_id: discord.map(str::to_owned),
            ip: "1.2.3.4".into(),
            control_id: control.into(),
            kind: "boolean".into(),
            value: Some(json!(true)),
            created_at: at,
            ..Default::default()
        }
    }

    fn log() -> Connection {
        let mut db = open(Path::new(":memory:")).unwrap();
        import(
            &mut db,
            &[command("p1", None, "a", 10), command("p1", Some("d1"), "a", 20), command("p2", None, "b", 30), command("p3", Some("d2"), "b", 40)]
        )
        .unwrap();
        db
    }

    fn times(db: &Connection, filter: Value) -> Vec<i64> {
        let filter: Filter = serde_json::from_value(filter).unwrap();
        let rows = list(db, &filter).unwrap();
        if filter.limit.is_none() {
            assert_eq!(count(db, &filter).unwrap() as usize, rows.len());
        }
        rows.iter().map(|row| row.created_at).collect()
    }

    #[test]
    fn filters_newest_first() {
        let db = log();
        assert_eq!(times(&db, json!({})), [40, 30, 20, 10]);
        assert_eq!(times(&db, json!({ "from": 20, "limit": 2 })), [40, 30]);
        assert_eq!(times(&db, json!({ "controlId": "a", "type": "boolean" })), [20, 10]);
        assert!(times(&db, json!({ "type": "slider" })).is_empty());
        let last: Vec<i64> = last_used(&db, &["a".into(), "b".into(), "c".into()]).unwrap().iter().map(|row| row.created_at).collect();
        assert_eq!(last, [20, 40]);
    }

    #[test]
    fn a_viewer_owns_their_account_and_guest_commands() {
        let db = log();
        let viewer = |discord: Value, peers: Value, ip: Value| json!({ "viewers": [{ "discordId": discord, "peerIds": peers, "legacyIp": ip }] });
        assert_eq!(times(&db, viewer(json!("d1"), json!(["p1"]), Value::Null)), [20, 10]);
        assert_eq!(times(&db, viewer(Value::Null, json!(["p1", "p3"]), Value::Null)), [10]);
        assert_eq!(times(&db, viewer(Value::Null, json!([]), json!("1.2.3.4"))), [30, 10]);
        assert!(times(&db, json!({ "viewers": [] })).is_empty());
        let deleted = delete_viewer(&db, Viewer { discord_id: Some("d1".into()), peer_ids: vec!["p1".into()], legacy_ip: None }).unwrap();
        assert_eq!((deleted, times(&db, json!({}))), (2, vec![40, 30]));
    }

    #[test]
    fn importing_twice_adds_nothing_and_keeps_every_field() {
        let mut db = log();
        let row: Command = serde_json::from_value(json!({
            "id": 99, "peerId": "p", "discordId": "", "ip": "::1", "groupId": "g", "controlId": "c", "controlName": "Hush",
            "type": "intiface-pattern", "value": "viewer", "samples": [0, 50], "endedAt": 60, "createdAt": 50
        }))
        .unwrap();
        let old: Command = serde_json::from_value(json!({ "peerId": "p", "ip": "::1", "controlId": "c", "createdAt": 5 })).unwrap();
        for _ in 0..2 {
            import(&mut db, &[row.clone(), old.clone()]).unwrap();
        }
        let rows = list(&db, &Filter::default()).unwrap();
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0], Command { id: rows[0].id, discord_id: None, ..row });
        assert_eq!(rows[5], Command { id: rows[5].id, ..old });
    }

    #[test]
    fn a_drag_is_one_row_with_its_peak_and_end() {
        let mut db = log();
        let start = Instant::now();
        let step = |value: f64, at: i64| Command { value: Some(json!(value)), ..command("p1", None, "toy", at) };
        let id = insert(&db, &Command { peak: Some(0.2), ..step(0.2, 100) }).unwrap();
        let mut drag = Drag { id, value: Some(json!(0.2)), peak: Some(0.2), last: start, moved_at: 100, unsaved: false };
        drag.step(&step(0.8, 1100), start + Duration::from_secs(1));
        drag.step(&step(0.0, 4100), start + Duration::from_secs(4));
        assert!(drag.unsaved && !drag.over(start + Duration::from_secs(7)));
        assert!(drag.over(start + Duration::from_millis(7001)));
        assert_eq!(save_drag(&db, &drag).unwrap(), 1);
        let rows = list(&db, &Filter { control_id: Some("toy".into()), ..Default::default() }).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].value.clone(), rows[0].peak, rows[0].created_at, rows[0].ended_at), (Some(json!(0.0)), Some(0.8), 100, Some(4100)));
        import(&mut db, &rows).unwrap();
        assert_eq!(count(&db, &Filter::default()).unwrap(), 5);
    }

    #[test]
    fn a_log_from_before_peaks_keeps_its_rows() {
        let path = std::env::temp_dir().join(format!("tkosc-activity-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(&SCHEMA.replace("created_at INTEGER NOT NULL,\n        peak REAL", "created_at INTEGER NOT NULL")).unwrap();
        assert!(db.prepare("SELECT peak FROM commands").is_err());
        db.execute("INSERT INTO commands (peer_id, ip, group_id, control_id, control_name, type, created_at) VALUES ('p', '', '', 'c', '', 'slider', 7)", []).unwrap();
        drop(db);
        for _ in 0..2 {
            let db = open(&path).unwrap();
            assert_eq!(times(&db, json!({})), [7]);
        }
        let _ = std::fs::remove_file(&path);
    }
}
