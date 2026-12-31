use egui::Ui;

use super::Page;
use crate::server::viewer::Source;
use crate::wrist::protocol::{Answer, Ask, State, SyncAsk, ToApp, ToyAsk, Viewer};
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

    fn badge(&self, state: &State) -> usize {
        state.asking.len() + state.toy_asks.len() + state.sync_asks.len()
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let home = &state.home;
        widgets::header(ui, cx, "Users", &format!("{} here · {} signed in", home.watching, home.signed_in), |_, _| {});
        let rows: Vec<Row> = state.toy_asks.iter().map(Row::ToyAsk).chain(state.sync_asks.iter().map(Row::SyncAsk)).chain(state.asking.iter().map(Row::Ask)).chain(state.viewers.iter().map(Row::Viewer)).collect();
        widgets::scroll_list(ui, cx, &mut self.scroll, &rows, |_| ROW_HEIGHT, "Nobody on your share page", |ui, cx, row| match row {
            Row::ToyAsk(ask) => asking_for_toy(ui, cx, ask),
            Row::SyncAsk(ask) => asking_to_sync(ui, cx, ask),
            Row::Ask(ask) => asking(ui, cx, ask),
            Row::Viewer(viewer) => here(ui, cx, viewer)
        });
    }
}

enum Row<'a> {
    ToyAsk(&'a ToyAsk),
    SyncAsk(&'a SyncAsk),
    Ask(&'a Ask),
    Viewer(&'a Viewer)
}

fn asking(ui: &mut Ui, cx: &mut Cx, ask: &Ask) {
    widgets::initial_row(ui, cx, &ask.name, ask.wants(), |ui, cx| {
        for (label, width, answer) in [("No", 48.0, Answer::No), ("Once", 58.0, Answer::Once), ("Let in", 70.0, Answer::Always)] {
            if widgets::button(ui, cx, label, width) {
                cx.actions.push(ToApp::Answer { peer_id: ask.peer_id.clone(), answer });
            }
        }
    });
}

fn asking_for_toy(ui: &mut Ui, cx: &mut Cx, ask: &ToyAsk) {
    widgets::initial_row(ui, cx, &ask.name, &ask.wants(), |ui, cx| {
        for (label, width, yes) in [("Not now", 76.0, false), ("Let them", 82.0, true)] {
            if widgets::button(ui, cx, label, width) {
                cx.actions.push(ToApp::AnswerToy { id: ask.id, yes });
            }
        }
    });
}

fn asking_to_sync(ui: &mut Ui, cx: &mut Cx, ask: &SyncAsk) {
    widgets::initial_row(ui, cx, &ask.name, &ask.wants, |ui, cx| {
        for (label, width, yes) in [(&ask.no, 48.0, false), (&ask.yes, 88.0, true)] {
            if widgets::button(ui, cx, label, width) {
                cx.actions.push(ToApp::AnswerSync { id: ask.id.clone(), yes });
            }
        }
    });
}

fn here(ui: &mut Ui, cx: &mut Cx, viewer: &Viewer) {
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
        for source in viewer.sources.iter().rev() {
            let (name, symbol) = match source {
                Source::Web => ("Website", icon::WEBSITE),
                Source::App => ("App", icon::APP)
            };
            let rect = widgets::take(ui, 20.0, 20.0);
            widgets::icon(ui, rect.center(), symbol, 18.0, cx.theme.fg);
            cx.mark(name, rect);
        }
        if let Some(last) = &viewer.last {
            widgets::note(ui, cx, &ago(last.at));
        }
    });
}
