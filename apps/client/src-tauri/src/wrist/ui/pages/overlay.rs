use egui::Ui;

use super::Page;
use crate::overlay::model::{Corner, Follow, Hand, HudSettings, NotifySettings, PanelSettings, Target, PANEL_OPACITY, PANEL_WIDTH_CM};
use crate::wrist::protocol::{State, ToApp};
use crate::wrist::ui::theme::{icon, FADER_HEIGHT, LINE_HEIGHT, ROW_HEIGHT};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::{Cx, Place};

const SECTION: f32 = 30.0;

#[derive(Default)]
pub struct Overlay {
    scroll: Scroll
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
    TestToast
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Section(_) => SECTION,
            Row::Switch(..) => ROW_HEIGHT,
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
        switch(c, "HUD", "A small display in a corner of your view", |s| &mut s.hud.enabled),
    ];
    if c.hud.enabled {
        let corner = |s: &mut Settings, corner| s.hud.corner = corner;
        rows.extend([
            pick(c, c.hud.corner, [(Corner::TopLeft, "Top left"), (Corner::TopRight, "Top right")], corner),
            pick(c, c.hud.corner, [(Corner::BottomLeft, "Bottom left"), (Corner::BottomRight, "Bottom right")], corner),
            Row::Fader("Away from the corner", c.hud.inset_deg, 0.0..=25.0, 1.0, |deg| format!("{deg:.0}°"), |s, deg| s.hud.inset_deg = deg),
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
            Row::Section("On the HUD"),
            switch(c, "Sharing or Stopped", "Whether viewers can use your controls", |s| &mut s.hud.status),
            switch(c, "Viewers", "How many are on your share page", |s| &mut s.hud.viewers),
            switch(c, "Last action", "\"Sam set Lush to 60 %\" for a few seconds", |s| &mut s.hud.last_action),
            switch(c, "Toys", "Each toy's level", |s| &mut s.hud.toys),
            switch(c, "Leash", "Who pulls, where and how hard", |s| &mut s.hud.leash),
            switch(c, "Warnings", "An add-on that needs you", |s| &mut s.hud.warnings),
            switch(c, "Location", "Time in this instance, people and friends here", |s| &mut s.hud.location),
            switch(c, "Radial helper", "The radial slot you touched and what it does", |s| &mut s.hud.radial_helper),
            switch(c, "Remotes", "A person in your radial who isn't connected", |s| &mut s.hud.remotes),
            switch(c, "Controlling you", "Who asks to control you from their app", |s| &mut s.hud.controlled_by),
        ]);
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

impl Page for Overlay {
    fn icon(&self) -> &'static str {
        icon::OVERLAY
    }

    fn name(&self) -> &'static str {
        "Overlay"
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        widgets::header(ui, cx, "Overlay", "", |ui, cx| {
            if state.panel.movable && widgets::icon_button(ui, cx, "Bring it here", "", "Bring it here", 160.0) {
                cx.place = Some(Place::Here);
            }
            let back = if cx.floating { "Back to wrist" } else { "Reset on wrist" };
            if (state.panel.movable || cx.floating) && widgets::icon_button(ui, cx, back, "", back, 160.0) {
                cx.place = Some(Place::Wrist);
            }
        });
        let current = Settings { panel: state.panel.clone(), hud: state.hud.clone(), notify: state.notify.clone() };
        let rows = rows(&current);
        let mut changed: Option<Settings> = None;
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
            Row::TestToast => {
                if widgets::line(ui, cx, "Send a test toast", "", false) {
                    cx.actions.push(ToApp::TestToast);
                }
            }
        });
        if let Some(Settings { panel, hud, notify }) = changed {
            cx.actions.push(ToApp::Settings { panel, hud, notify });
        }
    }
}
