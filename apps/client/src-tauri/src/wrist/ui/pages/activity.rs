use egui::Ui;

use super::Page;
use crate::wrist::protocol::State;
use crate::wrist::ui::theme::{icon, LINE_HEIGHT};
use crate::wrist::ui::widgets::{self, ago, entry_text, Scroll};
use crate::wrist::ui::Cx;

#[derive(Default)]
pub struct Activity {
    scroll: Scroll
}

impl Page for Activity {
    fn icon(&self) -> &'static str {
        icon::ACTIVITY
    }

    fn name(&self) -> &'static str {
        "Activity"
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let recent = match state.home.recent {
            1 => "1 action in the last minute".to_owned(),
            count => format!("{count} actions in the last minute")
        };
        widgets::header(ui, cx, "Activity", &recent, |_, _| {});
        widgets::scroll_list(ui, cx, &mut self.scroll, &state.activity, |_| LINE_HEIGHT, "Nothing yet", |ui, cx, entry| {
            widgets::line(ui, cx, &entry_text(entry), &ago(entry.at), false);
        });
    }
}
