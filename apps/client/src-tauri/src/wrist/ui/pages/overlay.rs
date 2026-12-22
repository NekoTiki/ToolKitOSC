use egui::{Rect, Ui, Vec2};

use super::Page;
use crate::overlay::model::{Follow, Hand, HudCard, HudSettings, NotifySettings, PanelSettings, Spot, Target, PANEL_OPACITY, PANEL_WIDTH_CM};
use crate::wrist::protocol::{State, ToApp};
use crate::wrist::ui::theme::{icon, FADER_HEIGHT, GAP, LINE_HEIGHT, ROW_HEIGHT};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::{Cx, Place};

const SECTION: f32 = 30.0;

#[derive(Default)]
pub struct Overlay {
    scroll: Scroll,
    placing: Option<HudCard>
}

#[derive(Clone)]
struct Settings {
    panel: PanelSettings,
    hud: HudSettings,
    notify: NotifySettings
}

enum Row {
    Section(&'static str),
    Switch(&'static str, &'static str, bool, Settings),
    Fader(&'static str, f32, std::ops::RangeInclusive<f32>, f32, fn(f32) -> String, fn(&mut Settings, f32)),
    Pick([(&'static str, bool, Settings); 2]),
    Card(HudCard, String),
    TestToast
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Section(_) => SECTION,
            Row::Switch(..) | Row::Card(..) => ROW_HEIGHT,
            Row::Fader(..) => FADER_HEIGHT,
            Row::Pick(_) | Row::TestToast => LINE_HEIGHT
        }
    }
}

fn with(current: &Settings, edit: impl FnOnce(&mut Settings)) -> Settings {
    let mut settings = current.clone();
    edit(&mut settings);
    settings
}

fn switch(current: &Settings, title: &'static str, sub: &'static str, field: impl Fn(&mut Settings) -> &mut bool) -> Row {
    let on = *field(&mut current.clone());
    Row::Switch(title, sub, on, with(current, |s| *field(s) = !on))
}

fn pick<T: PartialEq + Copy>(current: &Settings, now: T, [(a, a_label), (b, b_label)]: [(T, &'static str); 2], set: impl Fn(&mut Settings, T)) -> Row {
    Row::Pick([(a_label, now == a, with(current, |s| set(s, a))), (b_label, now == b, with(current, |s| set(s, b)))])
}

fn card_name(card: HudCard) -> (&'static str, &'static str) {
    match card {
        HudCard::Status => ("Sharing", "Whether viewers can use your controls"),
        HudCard::Location => ("Location", "Time in this instance, people and friends here"),
        HudCard::LastAction => ("Last action", "\"Sam set Lush to 60 %\" for a few seconds"),
        HudCard::RadialHelper => ("Radial helper", "The radial slot you touched and what it does"),
        HudCard::Remotes => ("Remotes", "A person in your radial who isn't connected"),
        HudCard::ControlledBy => ("Requests", "Who asks to join or to control you"),
        HudCard::Leash => ("Leash", "Who pulls, where and how hard"),
        HudCard::Toys => ("Toys", "Each toy's level"),
        HudCard::Warnings => ("Warnings", "An add-on that needs you")
    }
}

fn card_place(hud: &HudSettings, card: HudCard) -> String {
    if !hud.is_on(card) {
        return "Hidden".to_owned();
    }
    let spot = hud.spot_of(card);
    let there = hud.cards_at(spot);
    match there.iter().position(|other| *other == card) {
        Some(at) if there.len() > 1 => format!("{} · {} of {}", spot.name(), at + 1, there.len()),
        _ => spot.name().to_owned()
    }
}

fn percent(share: f32) -> String {
    format!("{:.0} %", share * 100.0)
}

fn rows(c: &Settings) -> Vec<Row> {
    let mut rows = vec![
        Row::Section("Wrist panel"),
        pick(c, c.panel.hand, [(Hand::Left, "Left wrist"), (Hand::Right, "Right wrist")], |s, hand| s.panel.hand = hand),
        Row::Fader("Panel size", c.panel.dock_width_cm, PANEL_WIDTH_CM, 1.0, |cm| format!("{cm:.0} cm"), |s, cm| s.panel.dock_width_cm = cm),
        Row::Fader("Panel opacity", c.panel.opacity, PANEL_OPACITY, 0.05, percent, |s, share| s.panel.opacity = share),
        Row::Fader("Show when looking within", c.panel.show_within_deg, 15.0..=60.0, 5.0, |deg| format!("{deg:.0}°"), |s, deg| s.panel.show_within_deg = deg),
        switch(c, "Controller and tracker batteries", "Shown with your toys' batteries", |s| &mut s.panel.vr_batteries),
        switch(c, "Move the panel", "Point at it and hold grip. Off keeps it where it is", |s| &mut s.panel.movable),
        Row::Section("HUD"),
        switch(c, "HUD", "Small cards at the edges of your view", |s| &mut s.hud.enabled),
    ];
    if c.hud.enabled {
        rows.extend([
            Row::Fader("Away from the edges", c.hud.inset_deg, 0.0..=25.0, 1.0, |deg| format!("{deg:.0}°"), |s, deg| s.hud.inset_deg = deg),
            Row::Fader("HUD size", c.hud.size, 0.5..=2.0, 0.1, percent, |s, size| s.hud.size = size),
            Row::Fader("HUD opacity", c.hud.opacity, 0.3..=1.0, 0.05, percent, |s, share| s.hud.opacity = share),
            Row::Fader("Distance", c.hud.distance, 0.5..=3.0, 0.25, |m| format!("{m:.2} m"), |s, m| s.hud.distance = m),
            pick(c, c.hud.follow, [(Follow::Lazy, "Lazy"), (Follow::Glued, "Glued")], |s, follow| s.hud.follow = follow),
        ]);
        if c.hud.follow == Follow::Lazy {
            rows.push(Row::Fader("How fast it catches up", c.hud.catch_up, 0.1..=1.0, 0.1, percent, |s, share| s.hud.catch_up = share));
        }
        rows.extend([
            switch(c, "Hide while the wrist panel shows", "The panel shows the same things", |s| &mut s.hud.hide_with_panel),
            Row::Section("HUD cards: tap one to move, hide or show it"),
        ]);
        rows.extend(HudCard::ALL.map(|card| Row::Card(card, card_place(&c.hud, card))));
    }
    let to = |s: &mut Settings, to| s.notify.to = to;
    rows.extend([
        Row::Section("Toasts"),
        pick(c, c.notify.to, [(Target::Auto, "Auto"), (Target::Xsoverlay, "XSOverlay")], to),
        pick(c, c.notify.to, [(Target::Ovrtoolkit, "OVR Toolkit"), (Target::Off, "Off")], to),
    ]);
    if c.notify.to != Target::Off {
        rows.extend([
            switch(c, "Shocks and OWO", "\"Sam fired Shocker · 40 % · 1.0 s\"", |s| &mut s.notify.shocks),
            switch(c, "Toys", "\"Sam set Lush to 80 %\"", |s| &mut s.notify.toys),
            switch(c, "Other controls", "\"Alex turned on Ears\"", |s| &mut s.notify.controls),
            switch(c, "Viewers joining", "\"Mika joined · 4 watching\"", |s| &mut s.notify.viewers),
            switch(c, "Stop everything", "\"Everything stopped\" and \"Controls resumed\"", |s| &mut s.notify.stop),
            switch(c, "Automations", "\"Automation Headpat ran\"", |s| &mut s.notify.automations),
            Row::TestToast,
        ]);
    }
    rows
}

impl Overlay {
    fn place(&mut self, ui: &mut Ui, cx: &mut Cx, current: &Settings, card: HudCard) -> Option<Settings> {
        let hud = &current.hud;
        if widgets::back_header(ui, cx, card_name(card).0, &card_place(hud, card)) {
            self.placing = None;
            return None;
        }
        let on = hud.is_on(card);
        let now = hud.spot_of(card);
        let mut changed = None;
        let area = widgets::take(ui, ui.available_width(), ui.available_height());
        let bottom = Rect::from_min_max(area.left_bottom() - Vec2::new(0.0, ROW_HEIGHT), area.right_bottom());
        let grid = area.with_max_y(bottom.top() - GAP);
        let tile = Vec2::new((grid.width() - 2.0 * GAP) / 3.0, (grid.height() - GAP) / 2.0);
        for (i, spot) in Spot::ALL.into_iter().enumerate() {
            let rect = Rect::from_min_size(grid.min + Vec2::new((i % 3) as f32 * (tile.x + GAP), (i / 3) as f32 * (tile.y + GAP)), tile);
            let others: Vec<&str> = hud.cards_at(spot).into_iter().filter(|other| *other != card).map(|other| card_name(other).0).collect();
            let hint = if others.is_empty() { "Empty".to_owned() } else { others.join(", ") };
            let here = on && spot == now;
            if widgets::action(ui, cx, rect, spot.name(), &hint, here, true) && !here {
                changed = Some(with(current, |s| {
                    *s.hud.on(card) = true;
                    s.hud.put(card, spot);
                }));
            }
        }

        let there = hud.cards_at(now);
        let at = there.iter().position(|other| *other == card);
        let above = at.and_then(|at| at.checked_sub(1)).map(|at| there[at]);
        let below = at.and_then(|at| there.get(at + 1)).copied();
        let count = if card == HudCard::Status { 4 } else { 3 };
        let width = (bottom.width() - (count - 1) as f32 * GAP) / count as f32;
        let button = |i: usize| Rect::from_min_size(bottom.min + Vec2::new(i as f32 * (width + GAP), 0.0), Vec2::new(width, ROW_HEIGHT));
        for (i, label, other) in [(0, "Move up", above), (1, "Move down", below)] {
            if widgets::action(ui, cx, button(i), label, "", false, other.is_some()) {
                changed = other.map(|other| with(current, |s| s.hud.swap(card, other)));
            }
        }
        if widgets::action(ui, cx, button(2), if on { "Hide" } else { "Show" }, "", false, true) {
            changed = Some(with(current, |s| *s.hud.on(card) = !on));
        }
        if card == HudCard::Status && widgets::action(ui, cx, button(3), "Viewers", if hud.viewers { "Counted" } else { "Not counted" }, hud.viewers, true) {
            changed = Some(with(current, |s| s.hud.viewers = !hud.viewers));
        }
        changed
    }
}

impl Page for Overlay {
    fn icon(&self) -> &'static str {
        icon::OVERLAY
    }

    fn name(&self) -> &'static str {
        "Overlay"
    }

    fn leave(&mut self) {
        self.placing = None;
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let current = Settings { panel: state.panel.clone(), hud: state.hud.clone(), notify: state.notify.clone() };
        if let Some(card) = self.placing.filter(|_| state.hud.enabled) {
            if let Some(Settings { panel, hud, notify }) = self.place(ui, cx, &current, card) {
                cx.actions.push(ToApp::Settings { panel, hud, notify });
            }
            return;
        }
        widgets::header(ui, cx, "Overlay", "", |ui, cx| {
            if state.panel.movable && widgets::icon_button(ui, cx, "Bring it here", "", "Bring it here", 160.0) {
                cx.place = Some(Place::Here);
            }
            let back = if cx.floating { "Back to wrist" } else { "Reset on wrist" };
            if (state.panel.movable || cx.floating) && widgets::icon_button(ui, cx, back, "", back, 160.0) {
                cx.place = Some(Place::Wrist);
            }
        });
        let rows = rows(&current);
        let mut changed: Option<Settings> = None;
        let mut placing = None;
        widgets::scroll_list(ui, cx, &mut self.scroll, &rows, Row::height, "", |ui, cx, row| match row {
            Row::Section(title) => widgets::section(ui, cx, title, SECTION),
            Row::Switch(title, sub, on, toggled) => {
                if widgets::switch(ui, cx, title, sub, *on) {
                    changed = Some(toggled.clone());
                }
            }
            Row::Fader(name, value, range, step, show, set) => {
                if let Some(value) = widgets::fader(ui, cx, name, *value, range.clone(), *step, show) {
                    changed = Some(with(&current, |s| set(s, value)));
                }
            }
            Row::Pick(options) => widgets::halves(ui, cx, LINE_HEIGHT, options, |ui, cx, rect, (label, on, picked)| {
                if widgets::line_in(ui, cx, rect, label, "", *on) {
                    changed = Some(picked.clone());
                }
            }),
            Row::Card(card, place) => {
                let (name, sub) = card_name(*card);
                let rect = widgets::take(ui, ui.available_width(), ROW_HEIGHT);
                widgets::row_in(ui, cx, rect, 14.0, name, sub, |ui, cx| widgets::note(ui, cx, place));
                cx.mark(name, rect);
                if cx.clicked(rect) {
                    placing = Some(*card);
                }
            }
            Row::TestToast => {
                if widgets::line(ui, cx, "Send a test toast", "", false) {
                    cx.actions.push(ToApp::TestToast);
                }
            }
        });
        self.placing = placing;
        if let Some(Settings { panel, hud, notify }) = changed {
            cx.actions.push(ToApp::Settings { panel, hud, notify });
        }
    }
}
