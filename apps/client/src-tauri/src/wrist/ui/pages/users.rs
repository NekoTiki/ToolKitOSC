use egui::Ui;

use super::Page;
use crate::wrist::protocol::State;
use crate::wrist::ui::theme::{icon, ROW_HEIGHT};
use crate::wrist::ui::widgets::{self, ago, Scroll};
use crate::wrist::ui::Cx;

#[derive(Default)]
pub struct Users {
    scroll: Scroll
}

impl Page for Users {
    fn icon(&self) -> &'static str {
        icon::USERS
    }

    fn name(&self) -> &'static str {
        "Users"
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let home = &state.home;
        widgets::header(ui, cx, "Users", &format!("{} here · {} signed in", home.watching, home.signed_in), |_, _| {});
        widgets::scroll_list(ui, cx, &mut self.scroll, &state.viewers, |_| ROW_HEIGHT, "Nobody on your share page", |ui, cx, viewer| {
            let groups = match (viewer.groups.is_empty(), viewer.signed_in) {
                (false, _) => viewer.groups.join(", "),
                (true, true) => "Signed in".to_owned(),
                (true, false) => "Guest".to_owned()
            };
            let sub = match &viewer.last {
                Some(last) => format!("{groups} · {}", last.what),
                None => groups
            };
            widgets::initial_row(ui, cx, &viewer.name, &sub, |ui, cx| {
                if let Some(last) = &viewer.last {
                    widgets::note(ui, cx, &ago(last.at));
                }
            });
        });
    }
}
