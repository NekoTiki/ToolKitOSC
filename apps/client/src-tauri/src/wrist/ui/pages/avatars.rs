use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui::{Align2, Pos2, Ui, Vec2};

use super::Page;
use crate::wrist::protocol::{AvatarFolder, AvatarRow, Avatars as Wardrobe, State, ToApp};
use crate::wrist::ui::theme::{icon, ROW_HEIGHT, SMALL, TEXT, TILE_ROUND};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

const CONFIRM_FOR: Duration = Duration::from_secs(5);
pub const DOUBLE_PRESS: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Avatars {
    top: Scroll,
    open: Vec<(String, Scroll)>,
    armed: Option<(String, Instant)>
}

enum Row<'a> {
    Folder(&'a AvatarFolder),
    Avatar(&'a AvatarRow)
}

fn inside<'a>(folders: &'a [AvatarFolder], id: &'a str) -> HashSet<&'a str> {
    let mut found = HashSet::from([id]);
    let mut next = vec![id];
    while let Some(current) = next.pop() {
        next.extend(folders.iter().filter(|folder| folder.parent.as_deref() == Some(current)).map(|folder| folder.id.as_str()).filter(|id| found.insert(id)));
    }
    found
}

fn within<'a>(wardrobe: &'a Wardrobe, id: &str) -> Vec<&'a AvatarRow> {
    let inside = inside(&wardrobe.folders, id);
    wardrobe.avatars.iter().filter(|avatar| avatar.folders.iter().any(|folder| inside.contains(folder.as_str()))).collect()
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn worn_for(ms: u64) -> String {
    let minutes = ms / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, _) => format!("{} min", minutes.max(1)),
        (hours @ 1..=9, rest @ 1..) => format!("{hours} h {rest} min"),
        (hours, _) => format!("{hours} h")
    }
}

fn when(at: u64, now: u64) -> String {
    let minutes = now.saturating_sub(at) / 60_000;
    let days = minutes / (24 * 60);
    match minutes {
        0 => "just now".to_owned(),
        1..=59 => format!("{minutes} min ago"),
        60..=1439 => format!("{} h ago", minutes / 60),
        _ => match days {
            1 => "yesterday".to_owned(),
            2..=6 => format!("{days} days ago"),
            7..=30 => format!("{} ago", count(days as usize / 7, "week")),
            31..=364 => format!("{} ago", count(days as usize / 30, "month")),
            _ => format!("{} ago", count(days as usize / 365, "year"))
        }
    }
}

fn history(avatar: &AvatarRow) -> String {
    if avatar.count == 0 {
        return "No wear time yet".to_owned();
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_millis() as u64);
    format!("{}× · {} · {}", avatar.count, worn_for(avatar.time_ms), when(avatar.last_at, now))
}

fn folder_row(ui: &mut Ui, cx: &mut Cx, wardrobe: &Wardrobe, folder: &AvatarFolder) -> bool {
    let rect = widgets::take(ui, ui.available_width(), ROW_HEIGHT);
    let below = wardrobe.folders.iter().filter(|other| other.parent.as_deref() == Some(&folder.id)).count();
    let mut sub = count(within(wardrobe, &folder.id).len(), "avatar");
    if below > 0 {
        sub = format!("{sub} · {}", count(below, "subfolder"));
    }
    widgets::row_in(ui, cx, rect, 54.0, &folder.name, &sub, |ui, cx| {
        let next = widgets::take(ui, 22.0, 22.0);
        widgets::icon(ui, next.center(), icon::NEXT, 18.0, cx.theme.fg);
    });
    widgets::icon(ui, rect.left_center() + Vec2::new(28.0, 0.0), icon::FOLDER, 22.0, cx.theme.primary);
    cx.clicked(rect)
}

impl Avatars {
    fn avatar_row(&mut self, ui: &mut Ui, cx: &mut Cx, wardrobe: &Wardrobe, avatar: &AvatarRow) {
        let theme = cx.theme;
        let rect = widgets::take(ui, ui.available_width(), ROW_HEIGHT);
        let is = |id: &Option<String>| id.as_deref() == Some(avatar.id.as_str());
        let (changing, worn) = (is(&wardrobe.changing), is(&wardrobe.worn));
        let armed = self.armed.as_ref().is_some_and(|(id, _)| *id == avatar.id);
        let failed = wardrobe.failed.as_ref().filter(|failed| failed.id == avatar.id);
        if armed || changing {
            widgets::lit(ui, theme, rect, TILE_ROUND, theme.primary);
        } else {
            widgets::well(ui, theme, rect);
        }
        let (status, color) = match failed {
            _ if changing => ("Changing…".to_owned(), theme.hot),
            _ if armed => ("Press again to change".to_owned(), theme.fg),
            _ if worn => ("Wearing now".to_owned(), theme.ok),
            Some(failed) => (failed.why.clone(), theme.stop),
            None => (history(avatar), theme.muted)
        };
        let left = rect.left_center() + Vec2::new(16.0, 0.0);
        let width = rect.width() - 32.0;
        let name = if avatar.name.is_empty() { "Unnamed avatar" } else { &avatar.name };
        let title = widgets::bold(ui, left + Vec2::new(0.0, 1.0), Align2::LEFT_BOTTOM, name, TEXT, theme.fg, width);
        let room = width - title.width() - 10.0;
        if let Some(description) = avatar.description.as_deref().filter(|_| room > 40.0) {
            widgets::text(ui, Pos2::new(title.right() + 10.0, title.bottom() - 1.0), Align2::LEFT_BOTTOM, description, SMALL, theme.muted, room);
        }
        widgets::text(ui, left + Vec2::new(0.0, 3.0), Align2::LEFT_TOP, &status, SMALL, color, width);
        cx.mark(name, rect);
        if wardrobe.changing.is_none() && !worn && cx.clicked(rect) {
            self.press(cx, avatar);
        }
    }

    fn press(&mut self, cx: &mut Cx, avatar: &AvatarRow) {
        match &self.armed {
            Some((id, at)) if *id == avatar.id => {
                if at.elapsed() >= DOUBLE_PRESS {
                    self.armed = None;
                    cx.actions.push(ToApp::Wear { avatar_id: avatar.id.clone() });
                }
            }
            _ => self.armed = Some((avatar.id.clone(), Instant::now()))
        }
        cx.again = true;
    }
}

impl Page for Avatars {
    fn icon(&self) -> &'static str {
        icon::AVATARS
    }

    fn name(&self) -> &'static str {
        "Avatars"
    }

    fn shown(&self, state: &State) -> bool {
        state.avatars.is_some()
    }

    fn leave(&mut self) {
        *self = Self::default();
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let Some(wardrobe) = &state.avatars else { return };
        let folders = &wardrobe.folders;
        if self.armed.as_ref().is_some_and(|(_, at)| at.elapsed() >= CONFIRM_FOR) {
            self.armed = None;
        }
        while self.open.last().is_some_and(|(id, _)| !folders.iter().any(|folder| folder.id == *id)) {
            self.open.pop();
        }
        let current = self.open.last().and_then(|(id, _)| folders.iter().find(|folder| folder.id == *id));
        let mut rows: Vec<Row> = folders.iter().filter(|folder| folder.parent.as_deref() == current.map(|current| current.id.as_str())).map(Row::Folder).collect();
        let mut back = false;
        match current {
            None => widgets::header(ui, cx, "Avatars", &if folders.is_empty() { String::new() } else { count(folders.len(), "folder") }, |_, _| {}),
            Some(folder) => {
                let avatars = within(wardrobe, &folder.id);
                back = widgets::back_header(ui, cx, &folder.name, &format!("{} · press one twice to change", count(avatars.len(), "avatar")));
                rows.extend(avatars.into_iter().map(Row::Avatar));
            }
        }
        let empty = if current.is_some() { "Nothing in this folder yet" } else { "No folders yet. Create some on the Avatars page of the desktop app" };
        let mut scroll = std::mem::take(self.open.last_mut().map_or(&mut self.top, |(_, scroll)| scroll));
        let mut opened = None;
        widgets::scroll_list(ui, cx, &mut scroll, &rows, |_| ROW_HEIGHT, empty, |ui, cx, row| match row {
            Row::Folder(folder) => {
                if folder_row(ui, cx, wardrobe, folder) {
                    opened = Some(folder.id.clone());
                }
            }
            Row::Avatar(avatar) => self.avatar_row(ui, cx, wardrobe, avatar)
        });
        *self.open.last_mut().map_or(&mut self.top, |(_, scroll)| scroll) = scroll;
        if back {
            self.open.pop();
        } else if let Some(id) = opened {
            self.open.push((id, Scroll::default()));
        } else {
            return;
        }
        self.armed = None;
        cx.again = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wear_times_read_like_the_desktop_ones() {
        const MIN: u64 = 60_000;
        for (ms, text) in [(1, "1 min"), (59 * MIN, "59 min"), (60 * MIN, "1 h"), (125 * MIN, "2 h 5 min"), (605 * MIN, "10 h")] {
            assert_eq!(worn_for(ms), text);
        }
        let now = 1_000 * 24 * 60 * MIN;
        for (minutes, text) in [(0, "just now"), (5, "5 min ago"), (180, "3 h ago"), (1500, "yesterday"), (3 * 1440, "3 days ago"), (8 * 1440, "1 week ago"), (70 * 1440, "2 months ago"), (800 * 1440, "2 years ago")] {
            assert_eq!(when(now - minutes * MIN, now), text);
        }
    }

    #[test]
    fn folders_that_hold_each_other_dont_hang() {
        let folder = |id: &str, parent: &str| AvatarFolder { id: id.into(), name: id.into(), parent: Some(parent.into()) };
        assert_eq!(inside(&[folder("a", "b"), folder("b", "a")], "a").len(), 2);
    }
}
