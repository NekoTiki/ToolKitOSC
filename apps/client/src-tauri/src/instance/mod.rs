pub mod commands;

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::wrist::protocol::Location;

const TICK: Duration = Duration::from_secs(2);
const FRIENDS_EVERY: Duration = Duration::from_secs(60);
const JUST_LOADED_MS: u64 = 10_000;
const LOGS_READ: usize = 8;
const STILL_OPEN_WAIT: Duration = Duration::from_millis(200);

static SHOWN: Mutex<Option<Location>> = Mutex::new(None);
static PLAYERS: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static IDENTITY: Mutex<Option<Identity>> = Mutex::new(None);
static FRIENDS_STALE: AtomicBool = AtomicBool::new(false);

pub fn current() -> Option<Location> {
    SHOWN.lock().unwrap().clone()
}

pub fn is_here(vrchat_id: &str) -> bool {
    PLAYERS.lock().unwrap().as_ref().is_some_and(|players| players.contains(vrchat_id))
}

pub fn identity() -> Option<Identity> {
    IDENTITY.lock().unwrap().clone()
}

pub fn friends_changed() {
    FRIENDS_STALE.store(true, Ordering::Relaxed);
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut logs = Logs::default();
        let mut nothing = Log::default();
        let mut friends: Option<HashSet<String>> = None;
        let mut friends_at: Option<Instant> = None;
        let mut avatar_loaded: Option<u64> = None;
        loop {
            let hud = crate::overlay::hud_settings(&app);
            let hud = hud.enabled && hud.location;
            let voice = crate::voice_commands::follows_instance(&app);
            let log = logs.poll(crate::server::vrchat_id(&app).as_deref()).unwrap_or(&mut nothing);
            let joined = std::mem::take(&mut log.joined);
            crate::osc::oscquery::follow(&app, log.service.clone());
            if let Some(found) = log.identity.clone() {
                let changed = IDENTITY.lock().unwrap().replace(found.clone()).as_ref() != Some(&found);
                if changed {
                    let _ = app.emit("vrchat-identity", found);
                }
            }
            let same_instance = crate::server::same_instance::required(&app);
            let running = same_instance && {
                let names = crate::overlay::process_names();
                let running = names.iter().any(|name| is_vrchat(name));
                if !running && !names.is_empty() {
                    log.room = None;
                }
                running
            };
            let players = log.room.as_ref().filter(|_| running).map(|room| room.players.clone());
            let moved = {
                let mut known = PLAYERS.lock().unwrap();
                let moved = *known != players;
                *known = players;
                moved
            };
            if moved {
                crate::server::same_instance::sync(&app, false);
            }
            let loaded = log.room.as_ref().and_then(|room| room.avatar_loaded_at_ms);
            if loaded != avatar_loaded {
                avatar_loaded = loaded;
                if loaded.is_some_and(|at| now_ms().saturating_sub(at) < JUST_LOADED_MS) {
                    tauri::async_runtime::spawn(crate::presets::world_joined(app.clone()));
                }
            }
            crate::voice_commands::in_instance(&app, log.room.as_ref().filter(|_| voice).and_then(|room| room.access));
            let location = if hud {
                let stale = FRIENDS_STALE.swap(false, Ordering::Relaxed) || joined || friends_at.is_none_or(|at| at.elapsed() >= FRIENDS_EVERY);
                if log.room.is_some() && stale {
                    friends_at = Some(Instant::now());
                    friends = (crate::vrcx::friends::read_data(&app) == Some(true))
                        .then(|| crate::vrcx::friends::friend_ids().inspect_err(|err| tracing::debug!("VRCX friends: {err}")).ok())
                        .flatten();
                }
                log.room.as_ref().map(|room| room.location(friends.as_ref(), now_ms()))
            } else {
                friends = None;
                friends_at = None;
                None
            };
            let changed = {
                let mut shown = SHOWN.lock().unwrap();
                let changed = *shown != location;
                *shown = location;
                changed
            };
            if changed {
                crate::overlay::location_changed(&app);
            }
            std::thread::sleep(TICK);
        }
    });
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub name: String
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    Public,
    GroupPublic,
    GroupPlus,
    Group,
    FriendsPlus,
    Friends,
    InvitePlus,
    Invite
}

fn access(line: &str) -> Option<Access> {
    let (_, tags) = line[line.find("Joining wrld_")?..].split_once(':')?;
    let tags: Vec<&str> = tags.trim_end().split('~').skip(1).collect();
    let has = |name: &str| tags.iter().any(|tag| tag.split('(').next() == Some(name));
    let kinds = ["hidden", "friends", "private", "group"].into_iter().filter(|kind| has(kind)).collect::<Vec<_>>();
    match kinds.as_slice() {
        ["hidden"] => Some(Access::FriendsPlus),
        ["friends"] => Some(Access::Friends),
        ["private"] if has("canRequestInvite") => Some(Access::InvitePlus),
        ["private"] => Some(Access::Invite),
        ["group"] if tags.contains(&"groupAccessType(public)") => Some(Access::GroupPublic),
        ["group"] if tags.contains(&"groupAccessType(plus)") => Some(Access::GroupPlus),
        ["group"] if tags.contains(&"groupAccessType(members)") => Some(Access::Group),
        [] if !tags.is_empty() && tags.iter().all(|tag| tag.starts_with("region(") || *tag == "ageGate") => Some(Access::Public),
        _ => None
    }
}

#[derive(Debug, Default, PartialEq)]
struct Room {
    access: Option<Access>,
    joined_at_ms: u64,
    avatar_loaded_at_ms: Option<u64>,
    players: HashSet<String>
}

impl Room {
    fn location(&self, friends: Option<&HashSet<String>>, now_ms: u64) -> Location {
        Location {
            minutes: now_ms.saturating_sub(self.joined_at_ms) / 60_000,
            people: self.players.len(),
            friends: friends.map(|friends| self.players.iter().filter(|id| friends.contains(*id)).count())
        }
    }
}

#[derive(Default)]
struct Log {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
    room: Option<Room>,
    identity: Option<Identity>,
    joined: bool,
    service: Option<String>,
    port: Option<u16>,
    osc_failed: bool,
    closed: bool
}

#[derive(Default)]
struct Logs {
    logs: Vec<Log>,
    followed: PathBuf
}

impl Logs {
    fn poll(&mut self, mine: Option<&str>) -> Option<&mut Log> {
        let paths = newest_logs();
        self.logs.retain(|log| paths.contains(&log.path));
        for path in &paths {
            if !self.logs.iter().any(|log| log.path == *path) {
                self.logs.push(Log::at(path));
            }
        }
        self.logs.iter_mut().for_each(Log::poll);
        let newest = paths.last()?;
        if self.logs.iter().any(|log| !log.closed && log.path != *newest) {
            for log in self.logs.iter_mut().filter(|log| !log.closed) {
                log.closed = !log.still_open();
            }
        }
        let at = pick(&self.logs, &self.followed, mine)?;
        self.followed.clone_from(&self.logs[at].path);
        Some(&mut self.logs[at])
    }
}

fn pick(logs: &[Log], followed: &Path, mine: Option<&str>) -> Option<usize> {
    let newest = || logs.iter().enumerate().max_by_key(|(_, log)| &log.path);
    logs.iter()
        .enumerate()
        .filter(|(_, log)| !log.closed)
        .max_by_key(|(_, log)| {
            let is_mine = mine.is_some() && log.identity.as_ref().map(|identity| identity.id.as_str()) == mine;
            (is_mine, !log.osc_failed, log.path == followed, std::cmp::Reverse(&log.path))
        })
        .or_else(newest)
        .map(|(at, _)| at)
}

impl Log {
    fn at(path: &Path) -> Self {
        Log { path: path.to_owned(), ..Default::default() }
    }

    fn still_open(&self) -> bool {
        self.port.is_some_and(|port| TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), STILL_OPEN_WAIT).is_ok())
    }

    fn poll(&mut self) {
        let Ok(mut file) = std::fs::File::open(&self.path) else { return };
        let length = file.metadata().map_or(0, |meta| meta.len());
        if length < self.offset {
            *self = Log::at(&self.path);
        }
        if length == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }
        let mut bytes = std::mem::take(&mut self.partial);
        let Ok(read) = file.read_to_end(&mut bytes) else { return };
        self.offset += read as u64;
        let end = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |at| at + 1);
        self.partial = bytes.split_off(end);
        self.closed = false;
        for line in String::from_utf8_lossy(&bytes).lines() {
            self.read(line);
        }
    }

    fn read(&mut self, line: &str) {
        if self.room.is_none() {
            self.identity = signed_in(line).or(self.identity.take());
        }
        if let Some((service, port)) = advertised(line) {
            self.service = Some(service);
            self.port = Some(port);
        }
        self.osc_failed |= line.contains("Could not Start OSC");
        self.closed |= line.contains("VRCApplication: HandleApplicationQuit");
        self.joined |= read_line(&mut self.room, line);
    }
}

fn is_vrchat(process: &str) -> bool {
    matches!(process, "vrchat.exe" | "vrchat")
}

fn newest_logs() -> Vec<PathBuf> {
    let Some(files) = crate::avatar::data_dir().and_then(|dir| std::fs::read_dir(dir).ok()) else { return Vec::new() };
    let mut logs: Vec<PathBuf> = files
        .flatten()
        .filter(|entry| entry.file_name().to_str().is_some_and(|name| name.starts_with("output_log_") && name.ends_with(".txt")))
        .map(|entry| entry.path())
        .collect();
    logs.sort();
    logs.split_off(logs.len().saturating_sub(LOGS_READ))
}

fn advertised(line: &str) -> Option<(String, u16)> {
    let (service, port) = line.split_once("Advertising Service ")?.1.split_once(" of type OSCQuery on ")?;
    Some((service.to_owned(), port.trim_end().parse().ok()?))
}

fn read_line(room: &mut Option<Room>, line: &str) -> bool {
    if line.contains("[Behaviour] Joining wrld_") {
        *room = Some(Room { access: access(line), joined_at_ms: timestamp(line).unwrap_or_else(now_ms), ..Default::default() });
        return true;
    }
    if line.contains("[Behaviour] OnLeftRoom") || line.contains("VRCApplication: HandleApplicationQuit") {
        *room = None;
    } else if let Some(room) = room {
        if line.contains("[Behaviour] OnPlayerJoined ") {
            room.players.extend(user_id(line));
        } else if line.contains("[Behaviour] OnPlayerLeft ") {
            user_id(line).map(|id| room.players.remove(&id));
        } else if room.avatar_loaded_at_ms.is_none() && is_own_avatar(line) {
            room.avatar_loaded_at_ms = Some(timestamp(line).unwrap_or_else(now_ms));
        }
    }
    false
}

fn signed_in(line: &str) -> Option<Identity> {
    let entry = line.get(19..)?.trim_start().strip_prefix("Debug")?.trim_start().strip_prefix("-")?.trim_start();
    let (_, player) = entry.strip_prefix("[Authentication - ")?.split_once("] ")?.1.split_once("post login checks for ")?;
    let id = user_id(player)?;
    let name = player.trim_end().strip_suffix(&format!(" ({id})"))?.to_string();
    Some(Identity { id, name })
}

fn is_own_avatar(line: &str) -> bool {
    line.contains("[Behaviour] Initialize ") && line.contains(" Avatar VRCPlayer[Local] ") && !line.trim_end().ends_with(" 1")
}

fn user_id(line: &str) -> Option<String> {
    let id = line.trim_end().strip_suffix(')')?;
    Some(id[id.rfind('(')? + 1..].to_string()).filter(|id| !id.is_empty())
}

fn timestamp(line: &str) -> Option<u64> {
    let at = NaiveDateTime::parse_from_str(line.get(..19)?, "%Y.%m.%d %H:%M:%S").ok()?;
    Some(Local.from_local_datetime(&at).earliest()?.timestamp_millis() as u64)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
2026.12.20 22:09:54 Debug      -  [Behaviour] Entering Room: Somewhere
2026.12.20 22:09:54 Debug      -  [Behaviour] Joining wrld_a:1~private(usr_me)~region(eu)
2026.12.20 22:10:04 Debug      -  [Behaviour] OnPlayerJoined Me (usr_me)
2026.12.20 22:10:04 Debug      -  [PlayerLog] OnPlayerJoined: Me (VR=True)
2026.12.20 22:10:05 Debug      -  [Behaviour] OnPlayerJoined Sam (Tall) (usr_sam)
2026.12.20 22:10:06 Debug      -  [Behaviour] OnPlayerJoined Alex (usr_alex)
2026.12.20 22:10:07 Debug      -  [Behaviour] OnPlayerJoined Old Timer (lAwh4huAC9)
2026.12.20 22:10:30 Debug      -  [Behaviour] OnPlayerLeft Alex (usr_alex)
";

    #[test]
    fn it_follows_who_is_in_the_room() {
        let mut room = None;
        let joined = LOG.lines().map(|line| read_line(&mut room, line)).filter(|&joined| joined).count() == 1;
        let room = room.unwrap();
        assert!(joined);
        assert_eq!(room.players, HashSet::from(["usr_me".to_string(), "usr_sam".to_string(), "lAwh4huAC9".to_string()]));
        assert_eq!(room.joined_at_ms, timestamp("2026.12.20 22:09:54").unwrap());

        let friends = HashSet::from(["usr_sam".to_string(), "usr_alex".to_string()]);
        let location = room.location(Some(&friends), room.joined_at_ms + 12 * 60_000 + 5_000);
        assert_eq!(location, Location { minutes: 12, people: 3, friends: Some(1) });
        assert_eq!(room.location(None, room.joined_at_ms).friends, None);
    }

    fn client(path: &str, lines: &[&str]) -> Log {
        let mut log = Log::at(Path::new(path));
        lines.iter().for_each(|line| log.read(&format!("2026.12.30 16:03:36 Debug      -  {line}")));
        log
    }

    #[test]
    fn a_second_vrchat_is_told_apart() {
        const ME: &str = "[Authentication - A] Preforming post login checks for Me (usr_me)";
        const ALT: &str = "[Authentication - A] Preforming post login checks for Alt (usr_alt)";
        const TAKEN: &str = "Could not Start OSC: Address already in use";
        let first = || client("1", &["Advertising Service VRChat-Client-A of type OSCQuery on 59589", "Advertising Service VRChat-Client-A of type OSC on 9000", ME]);
        let second = |line: &str| client("2", &["Advertising Service VRChat-Client-B of type OSCQuery on 52739", TAKEN, ME, line]);
        assert_eq!((first().service.as_deref(), first().port), (Some("VRChat-Client-A"), Some(59589)));
        let none = Path::new("");

        assert_eq!(pick(&[first(), second("")], none, Some("usr_me")), Some(0), "both start on the same account");
        assert_eq!(pick(&[first(), second(ALT)], none, None), Some(0));
        assert_eq!(pick(&[first(), second(ALT)], Path::new("2"), None), Some(0), "the one OSC works in");
        assert_eq!(pick(&[first(), second(ALT)], none, Some("usr_alt")), Some(1));

        let quit = || client("1", &[ME, "VRCApplication: HandleApplicationQuit at 8449.102"]);
        assert_eq!(pick(&[quit(), second(ALT)], Path::new("1"), Some("usr_me")), Some(1));
        assert_eq!(pick(&[quit(), client("2", &["VRCApplication: HandleApplicationQuit at 1"])], none, None), Some(1));
        assert_eq!(pick(&[client("1", &[ME]), client("2", &[ALT])], Path::new("2"), None), Some(1), "no jumping between two that both work");
        assert_eq!(pick(&[], none, None), None);
    }

    #[test]
    fn signing_in_names_your_account() {
        let identity = |text: &str| signed_in(&format!("2026.12.30 16:03:36 Debug      -  {text}"));
        let me = |name: &str| Some(Identity { id: "usr_me".into(), name: name.into() });
        assert_eq!(identity("[Authentication - ÍÌÏÌ] Preforming post login checks for Me (usr_me)"), me("Me"));
        assert_eq!(identity("[Authentication - ÍÌÏÌ] Performing post login checks for Sam (Tall) (usr_me)\r"), me("Sam (Tall)"));
        assert_eq!(identity("[Behaviour] OnPlayerJoined Alex (usr_alex)"), None);
        assert_eq!(identity("[Behaviour] post login checks for Alex (usr_alex)"), None);
    }

    #[test]
    fn your_avatar_has_loaded_once_the_placeholder_is_gone() {
        let mut room = None;
        let mut loaded_after = |time: &str, text: &str| {
            read_line(&mut room, &format!("2026.12.20 {time} Debug      -  [Behaviour] {text}"));
            room.as_ref().and_then(|room| room.avatar_loaded_at_ms)
        };
        let first = timestamp("2026.12.20 22:10:09");
        assert_eq!(loaded_after("22:09:54", "Joining wrld_a:1~region(eu)"), None);
        assert_eq!(loaded_after("22:10:04", "Initialize Limb Avatar VRCPlayer[Local] 21 True 1"), None);
        assert_eq!(loaded_after("22:10:06", "Initialize ThreePoint Avatar VRCPlayer[Remote] 18 False 8"), None);
        assert_eq!(loaded_after("22:10:09", "Initialize SixPoint Avatar VRCPlayer[Local] 21 True 8"), first);
        assert_eq!(loaded_after("22:30:00", "Initialize ThreePoint Avatar VRCPlayer[Local] 21 True 8"), first, "changing avatar isn't a new world");
        assert_eq!(loaded_after("22:40:00", "Joining wrld_b:1~region(eu)"), None);
    }

    #[test]
    fn the_kind_of_instance_comes_from_its_tags() {
        let of = |tags: &str| access(&format!("2026.12.20 22:09:54 Debug      -  [Behaviour] Joining wrld_a:1{tags}"));
        assert_eq!(of("~region(eu)"), Some(Access::Public));
        assert_eq!(of("~group(grp_a)~groupAccessType(public)~region(eu)"), Some(Access::GroupPublic));
        assert_eq!(of("~group(grp_a)~groupAccessType(plus)~ageGate~region(eu)"), Some(Access::GroupPlus));
        assert_eq!(of("~group(grp_a)~groupAccessType(members)~region(us)"), Some(Access::Group));
        assert_eq!(of("~hidden(usr_me)~region(eu)"), Some(Access::FriendsPlus));
        assert_eq!(of("~friends(usr_me)~region(eu)"), Some(Access::Friends));
        assert_eq!(of("~private(usr_me)~canRequestInvite~region(eu)"), Some(Access::InvitePlus));
        assert_eq!(of("~private(usr_me)~region(eu)"), Some(Access::Invite));
        for unknown in ["", "~party(usr_me)~region(eu)", "~group(grp_a)~region(eu)", "~group(grp_a)~groupAccessType(new)", "~private(usr_me)~group(grp_a)"] {
            assert_eq!(of(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn leaving_or_quitting_ends_the_room() {
        for end in ["2026.12.20 22:10:34 Debug      -  [Behaviour] OnLeftRoom", "2026.12.20 22:11:00 Debug      -  VRCApplication: HandleApplicationQuit at 8449.102"] {
            let mut room = None;
            for line in LOG.lines().chain([end]) {
                read_line(&mut room, line);
            }
            assert_eq!(room, None);
        }
    }
}
