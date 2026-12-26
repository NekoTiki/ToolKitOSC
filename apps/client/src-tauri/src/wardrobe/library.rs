use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Emitter, Manager};

const FILE: &str = "wardrobe.json";
const AWAY_MS: u64 = 12 * 60 * 60 * 1000;
const NAME_MAX: usize = 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Wears {
    pub count: u32,
    pub time_ms: u64,
    pub last_at: u64
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Library {
    pub folders: Vec<Folder>,
    #[serde(deserialize_with = "read_placed")]
    pub placed: BTreeMap<String, Vec<String>>,
    pub wears: BTreeMap<String, Wears>,
    pub last_counted: Option<String>
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Placed {
    One(String),
    Many(Vec<String>)
}

fn read_placed<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, Vec<String>>, D::Error> {
    let placed = BTreeMap::<String, Placed>::deserialize(from)?;
    Ok(placed
        .into_iter()
        .map(|(avatar, folders)| match folders {
            Placed::One(folder) => (avatar, vec![folder]),
            Placed::Many(folders) => (avatar, folders)
        })
        .collect())
}

fn clean_name(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().take(NAME_MAX).collect();
    if name.is_empty() {
        return Err("Give the folder a name".into());
    }
    Ok(name)
}

impl Library {
    pub fn wear(&mut self, avatar: &str, worn_ms: u64, now_ms: u64) {
        let wears = self.wears.entry(avatar.to_owned()).or_default();
        if self.last_counted.as_deref() != Some(avatar) || now_ms.saturating_sub(wears.last_at) >= AWAY_MS {
            wears.count += 1;
        }
        wears.time_ms += worn_ms;
        wears.last_at = now_ms;
        self.last_counted = Some(avatar.to_owned());
    }

    fn folder(&mut self, id: &str) -> Result<&mut Folder, String> {
        self.folders.iter_mut().find(|folder| folder.id == id).ok_or_else(|| "This folder doesn't exist anymore".into())
    }

    pub fn add_folder(&mut self, id: String, name: &str, parent: Option<String>) -> Result<(), String> {
        let name = clean_name(name)?;
        if let Some(parent) = &parent {
            self.folder(parent)?;
        }
        self.folders.push(Folder { id, name, parent });
        Ok(())
    }

    pub fn rename_folder(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.folder(id)?.name = clean_name(name)?;
        Ok(())
    }

    pub fn move_folder(&mut self, id: &str, parent: Option<String>, before: Option<&str>) -> Result<(), String> {
        let mut above = parent.clone();
        let mut seen = HashSet::new();
        while let Some(current) = above {
            if current == id || !seen.insert(current.clone()) {
                return Err("A folder can't go inside itself".into());
            }
            above = self.folder(&current)?.parent.clone();
        }
        let from = self.folders.iter().position(|folder| folder.id == id).ok_or("This folder doesn't exist anymore")?;
        let mut folder = self.folders.remove(from);
        folder.parent = parent;
        let to = before.and_then(|before| self.folders.iter().position(|folder| folder.id == before)).unwrap_or(self.folders.len());
        self.folders.insert(to, folder);
        Ok(())
    }

    pub fn delete_folder(&mut self, id: &str) -> Result<(), String> {
        let parent = self.folder(id)?.parent.clone();
        self.folders.retain(|folder| folder.id != id);
        for folder in self.folders.iter_mut().filter(|folder| folder.parent.as_deref() == Some(id)) {
            folder.parent = parent.clone();
        }
        self.placed.retain(|_, folders| {
            if let Some(at) = folders.iter().position(|folder| folder == id) {
                folders.remove(at);
                if let Some(parent) = parent.as_ref().filter(|parent| !folders.contains(parent)) {
                    folders.push(parent.clone());
                }
            }
            !folders.is_empty()
        });
        Ok(())
    }

    pub fn place(&mut self, avatars: Vec<String>, folder: Option<String>, out_of: &[String]) -> Result<(), String> {
        if let Some(folder) = &folder {
            self.folder(folder)?;
        }
        for avatar in avatars {
            let mut folders = self.placed.remove(&avatar).unwrap_or_default();
            folders.retain(|current| !out_of.contains(current));
            if let Some(folder) = folder.as_ref().filter(|folder| !folders.contains(folder)) {
                folders.push(folder.clone());
            }
            if !folders.is_empty() {
                self.placed.insert(avatar, folders);
            }
        }
        Ok(())
    }
}

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(FILE))
}

fn read_file(app: &AppHandle) -> Result<Library, String> {
    let path = path(app)?;
    let data = match std::fs::read_to_string(&path) {
        Ok(data) => data,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Library::default()),
        Err(err) => return Err(format!("Couldn't read {FILE}: {err}"))
    };
    serde_json::from_str(&data).or_else(|err| {
        tracing::error!("{FILE} is damaged, starting over and keeping a copy: {err}");
        std::fs::rename(&path, path.with_extension("json.damaged")).map_err(|e| e.to_string())?;
        Ok(Library::default())
    })
}

fn write_file(app: &AppHandle, library: &Library) -> Result<(), String> {
    let path = path(app)?;
    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(library).map_err(|e| e.to_string())?;
    std::fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())
}

pub fn change(app: &AppHandle, edit: impl FnOnce(&mut Library) -> Result<(), String>) -> Result<(), String> {
    let library = {
        let mut guard = super::wardrobe(app).library.lock().unwrap();
        let current = match guard.take() {
            Some(library) => library,
            None => read_file(app)?
        };
        let mut next = current.clone();
        let saved = edit(&mut next).and_then(|()| if next == current { Ok(()) } else { write_file(app, &next) });
        if let Err(err) = saved {
            *guard = Some(current);
            return Err(err);
        }
        *guard = Some(next.clone());
        next
    };
    let _ = app.emit("wardrobe-library", &library);
    Ok(())
}

pub fn get(app: &AppHandle) -> Result<Library, String> {
    let mut guard = super::wardrobe(app).library.lock().unwrap();
    if guard.is_none() {
        *guard = Some(read_file(app)?);
    }
    Ok(guard.clone().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * 60 * 1000;

    fn wears(library: &Library, avatar: &str) -> (u32, u64) {
        library.wears.get(avatar).map_or((0, 0), |wears| (wears.count, wears.time_ms))
    }

    #[test]
    fn keeping_or_reloading_an_avatar_counts_once() {
        let mut library = Library::default();
        let start = 1000 * HOUR;
        for hour in 0..15 {
            library.wear("a", 10, start + hour * HOUR);
        }
        assert_eq!(wears(&library, "a"), (1, 150));
        library.wear("a", 10, start + 34 * HOUR);
        assert_eq!(wears(&library, "a"), (2, 160));
    }

    #[test]
    fn coming_back_to_an_avatar_counts_again() {
        let mut library = Library::default();
        for (minute, avatar) in ["a", "b", "a"].into_iter().enumerate() {
            library.wear(avatar, 5, 1000 * HOUR + minute as u64);
        }
        assert_eq!((wears(&library, "a"), wears(&library, "b")), ((2, 10), (1, 5)));
    }

    fn nested() -> Library {
        let mut library = Library::default();
        library.add_folder("1".into(), " Fluffy ", None).unwrap();
        library.add_folder("2".into(), "Winter", Some("1".into())).unwrap();
        library.add_folder("3".into(), "Snow", Some("2".into())).unwrap();
        library
    }

    #[test]
    fn a_folder_cant_go_inside_itself() {
        let mut library = nested();
        assert_eq!(library.folders[0].name, "Fluffy");
        assert!(library.move_folder("1", Some("3".into()), None).is_err());
        assert!(library.move_folder("1", Some("1".into()), None).is_err());
        assert!(library.move_folder("1", Some("gone".into()), None).is_err());
        library.move_folder("3", None, None).unwrap();
        library.move_folder("1", Some("3".into()), None).unwrap();
        assert!(library.add_folder("4".into(), "  ", None).is_err());
    }

    #[test]
    fn an_avatar_can_be_in_several_folders() {
        let mut library = nested();
        let avatar = || vec!["a".to_string()];
        library.place(avatar(), Some("1".into()), &[]).unwrap();
        library.place(avatar(), Some("3".into()), &[]).unwrap();
        library.place(avatar(), Some("3".into()), &[]).unwrap();
        assert_eq!(library.placed["a"], ["1", "3"]);
        library.place(avatar(), Some("2".into()), &["3".into()]).unwrap();
        assert_eq!(library.placed["a"], ["1", "2"]);
        library.place(avatar(), None, &["1".into(), "2".into(), "3".into()]).unwrap();
        assert!(library.placed.is_empty());
    }

    #[test]
    fn it_reads_one_folder_per_avatar_from_before() {
        let library: Library = serde_json::from_str(r#"{"folders":[],"placed":{"a":"1","b":["1","2"]}}"#).unwrap();
        assert_eq!((library.placed["a"].len(), library.placed["b"].len()), (1, 2));
        let again: Library = serde_json::from_str(&serde_json::to_string(&library).unwrap()).unwrap();
        assert_eq!(again, library);
        assert_eq!(serde_json::from_str::<Library>("{}").unwrap(), Library::default());
    }

    #[test]
    fn folders_keep_the_order_you_give_them() {
        let mut library = Library::default();
        for id in ["1", "2", "3"] {
            library.add_folder(id.into(), id, None).unwrap();
        }
        let order = |library: &Library| library.folders.iter().map(|folder| folder.id.clone()).collect::<String>();
        library.move_folder("3", None, Some("1")).unwrap();
        assert_eq!(order(&library), "312");
        library.move_folder("3", None, Some("2")).unwrap();
        assert_eq!(order(&library), "132");
        library.move_folder("1", None, None).unwrap();
        assert_eq!(order(&library), "321");
        assert!(library.move_folder("gone", None, None).is_err());
        assert_eq!(library.folders.len(), 3);
    }

    #[test]
    fn deleting_a_folder_moves_what_it_held_up() {
        let mut library = nested();
        library.place(vec!["a".into(), "b".into()], Some("2".into()), &[]).unwrap();
        library.place(vec!["b".into()], Some("1".into()), &[]).unwrap();
        library.delete_folder("2").unwrap();
        assert_eq!((&library.placed["a"], &library.placed["b"]), (&vec!["1".to_string()], &vec!["1".to_string()]));
        assert_eq!(library.folders.iter().find(|folder| folder.id == "3").unwrap().parent.as_deref(), Some("1"));
        library.delete_folder("1").unwrap();
        assert!(library.placed.is_empty());
        assert_eq!(library.folders, [Folder { id: "3".into(), name: "Snow".into(), parent: None }]);
        assert!(library.place(vec!["a".into()], Some("1".into()), &[]).is_err());
    }
}
