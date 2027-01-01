use std::ops::RangeInclusive;

use egui::{Rect, Ui, Vec2};

use super::Page;
use crate::overlay::model::{Follow, Hand, HudCard, HudSettings, NotifySettings, PanelSettings, Spot, Target, PANEL_OPACITY, PANEL_WIDTH_CM};
use crate::wrist::protocol::{State, ToApp};
use crate::wrist::ui::theme::{icon, FADER_HEIGHT, GAP, LINE_HEIGHT, LIST_GAP, ROW_HEIGHT};
use crate::wrist::ui::widgets;
use crate::wrist::ui::{Cx, Place};

const CHARGE_POINT: RangeInclusive<f32> = 70.0..=100.0;
const CHARGE_STEP: f32 = 5.0;
const CHARGE_HEIGHT: f32 = 62.0;
const TABS: [&str; 4] = ["Wrist", "HUD", "Cards", "Toasts"];

#[derive(Default)]
pub struct Overlay {
    tab: usize,
    placing: Option<HudCard>
}

#[derive(Clone, PartialEq)]
struct Settings {
    panel: PanelSettings,
    hud: HudSettings,
    notify: NotifySettings
}

fn with(current: &Settings, edit: impl FnOnce(&mut Settings)) -> Settings {
    let mut settings = current.clone();
    edit(&mut settings);
    settings
}

fn switch(ui: &mut Ui, cx: &mut Cx, rect: Rect, title: &str, sub: &str, on: &mut bool) {
    *on ^= widgets::switch_in(ui, cx, rect, title, sub, *on);
}

fn pick<T: PartialEq>(ui: &Ui, cx: &mut Cx, rect: Rect, label: &str, now: &mut T, option: T) {
    if widgets::action(ui, cx, rect, label, "", *now == option, true) {
        *now = option;
    }
}

#[allow(clippy::too_many_arguments)]
fn fader(ui: &Ui, cx: &mut Cx, rect: Rect, name: &str, value: &mut f32, range: RangeInclusive<f32>, step: f32, show: fn(f32) -> String) {
    if let Some(picked) = widgets::fader_in(ui, cx, rect, name, *value, range, step, show) {
        *value = picked;
    }
}

fn card_name(card: HudCard) -> (&'static str, &'static str) {
    match card {
        HudCard::Status => ("Sharing", "Whether viewers can use your controls"),
        HudCard::Location => ("Location", "Time in this instance, people and friends here"),
        HudCard::LastAction => ("Last action", "\"Sam set Lush to 60 %\" for a few seconds"),
        HudCard::RadialHelper => ("Radial helper", "The radial slot you touched and what it does"),
        HudCard::Remotes => ("Remotes", "A person in your radial who isn't connected"),
        HudCard::ControlledBy => ("Requests", "Who asks to join, to control you or for a toy"),
        HudCard::Leash => ("Leash", "Who pulls, where and how hard"),
        HudCard::Toys => ("Toys", "Each toy's level"),
        HudCard::Warnings => ("Warnings", "An add-on that needs you"),
        HudCard::VoiceCommands => ("Voice commands", "What your voice changed, and when to say yes")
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

fn degrees(deg: f32) -> String {
    format!("{deg:.0}°")
}

fn wrist(ui: &mut Ui, cx: &mut Cx, panel: &mut PanelSettings) {
    let [hands, look] = widgets::columns(ui, FADER_HEIGHT);
    let [left, right] = widgets::split(hands);
    pick(ui, cx, left, "Left wrist", &mut panel.hand, Hand::Left);
    pick(ui, cx, right, "Right wrist", &mut panel.hand, Hand::Right);
    fader(ui, cx, look, "Show when looking within", &mut panel.show_within_deg, 15.0..=60.0, 5.0, degrees);
    let [size, opacity] = widgets::columns(ui, FADER_HEIGHT);
    fader(ui, cx, size, "Size", &mut panel.dock_width_cm, PANEL_WIDTH_CM, 1.0, |cm| format!("{cm:.0} cm"));
    fader(ui, cx, opacity, "Opacity", &mut panel.opacity, PANEL_OPACITY, 0.05, percent);
    let [batteries, movable] = widgets::columns(ui, ROW_HEIGHT);
    switch(ui, cx, batteries, "Batteries", "SteamVR devices", &mut panel.vr_batteries);
    switch(ui, cx, movable, "Move the panel", "Point at it, hold grip", &mut panel.movable);
    if !panel.movable && !cx.floating {
        return;
    }
    let [here, back] = widgets::columns(ui, LINE_HEIGHT);
    if widgets::action(ui, cx, here, "Bring it here", "", false, panel.movable) {
        cx.place = Some(Place::Here);
    }
    if widgets::action(ui, cx, back, if cx.floating { "Back to wrist" } else { "Reset on wrist" }, "", false, true) {
        cx.place = Some(Place::Wrist);
    }
}

fn hud_switch(ui: &mut Ui, cx: &mut Cx, rect: Rect, hud: &mut HudSettings) {
    switch(ui, cx, rect, "Show the HUD", "Cards around your view", &mut hud.enabled);
}

fn hud(ui: &mut Ui, cx: &mut Cx, hud: &mut HudSettings) {
    ui.spacing_mut().item_spacing.y = LIST_GAP;
    let [enabled, hide] = widgets::columns(ui, ROW_HEIGHT);
    hud_switch(ui, cx, enabled, hud);
    if !hud.enabled {
        return;
    }
    switch(ui, cx, hide, "Hide with the panel", "While it shows on your wrist", &mut hud.hide_with_panel);
    let [size, opacity] = widgets::columns(ui, FADER_HEIGHT);
    fader(ui, cx, size, "Size", &mut hud.size, 0.5..=2.0, 0.1, percent);
    fader(ui, cx, opacity, "Opacity", &mut hud.opacity, 0.3..=1.0, 0.05, percent);
    let [inset, distance] = widgets::columns(ui, FADER_HEIGHT);
    fader(ui, cx, inset, "Away from the edges", &mut hud.inset_deg, 0.0..=25.0, 1.0, degrees);
    fader(ui, cx, distance, "Distance", &mut hud.distance, 0.5..=3.0, 0.25, |m| format!("{m:.2} m"));
    let [follow, catch_up] = widgets::columns(ui, FADER_HEIGHT);
    let [lazy, glued] = widgets::split(follow);
    pick(ui, cx, lazy, "Lazy", &mut hud.follow, Follow::Lazy);
    pick(ui, cx, glued, "Glued", &mut hud.follow, Follow::Glued);
    if hud.follow == Follow::Lazy {
        fader(ui, cx, catch_up, "How fast it catches up", &mut hud.catch_up, 0.1..=1.0, 0.1, percent);
    }
}

fn cards(ui: &mut Ui, cx: &mut Cx, hud: &mut HudSettings) -> Option<HudCard> {
    if !hud.enabled {
        let [enabled] = widgets::columns(ui, ROW_HEIGHT);
        hud_switch(ui, cx, enabled, hud);
        return None;
    }
    let rows = HudCard::ALL.len().div_ceil(3) as f32;
    let height = (ui.available_height() - (rows - 1.0) * GAP) / rows;
    let mut opened = None;
    for row in HudCard::ALL.chunks(3) {
        for (card, rect) in row.iter().zip(widgets::columns::<3>(ui, height)) {
            if widgets::action(ui, cx, rect, card_name(*card).0, &card_place(hud, *card), hud.is_on(*card), true) {
                opened = Some(*card);
            }
        }
    }
    opened
}

fn toasts(ui: &mut Ui, cx: &mut Cx, notify: &mut NotifySettings) {
    let targets = [("Auto", Target::Auto, 0.17), ("XSOverlay", Target::Xsoverlay, 0.24), ("OVR Toolkit", Target::Ovrtoolkit, 0.26), ("Off", Target::Off, 0.15)];
    let mut line = widgets::take(ui, ui.available_width(), LINE_HEIGHT);
    let width = line.width() - targets.len() as f32 * GAP;
    for (label, target, share) in targets {
        let rect = line.with_max_x(line.left() + width * share);
        pick(ui, cx, rect, label, &mut notify.to, target);
        line.min.x = rect.right() + GAP;
    }
    if widgets::action(ui, cx, line, "Test", "", false, notify.to != Target::Off) {
        cx.actions.push(ToApp::TestToast);
    }
    if notify.to == Target::Off {
        return;
    }
    let [shocks, toys] = widgets::columns(ui, ROW_HEIGHT);
    switch(ui, cx, shocks, "Shocks and OWO", "\"Sam fired Shocker\"", &mut notify.shocks);
    switch(ui, cx, toys, "Toys", "\"Sam set Lush to 80 %\"", &mut notify.toys);
    let [controls, viewers] = widgets::columns(ui, ROW_HEIGHT);
    switch(ui, cx, controls, "Other controls", "\"Alex turned on Ears\"", &mut notify.controls);
    switch(ui, cx, viewers, "Viewers joining", "\"Mika joined\"", &mut notify.viewers);
    let [stop, automations] = widgets::columns(ui, ROW_HEIGHT);
    switch(ui, cx, stop, "Stop everything", "\"Everything stopped\"", &mut notify.stop);
    switch(ui, cx, automations, "Automations", "\"Headpat ran\"", &mut notify.automations);
    let [requests, headset] = widgets::columns(ui, CHARGE_HEIGHT);
    switch(ui, cx, requests, "Toy requests", "\"Kim wants a turn on Lush\"", &mut notify.requests);
    let off = CHARGE_POINT.start() - CHARGE_STEP;
    let mut point = notify.headset_charge.map_or(off, f32::from);
    fader(ui, cx, headset, "Headset charge", &mut point, off..=*CHARGE_POINT.end(), CHARGE_STEP, |point| if point < *CHARGE_POINT.start() { "Off".to_owned() } else { format!("{point:.0} %") });
    notify.headset_charge = (point > off).then_some(point as u8);
}

impl Overlay {
    fn place(&mut self, ui: &mut Ui, cx: &mut Cx, current: &Settings, card: HudCard) -> Option<Settings> {
        let hud = &current.hud;
        if widgets::back_header(ui, cx, card_name(card).0, card_name(card).1) {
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
        if let Some(tab) = widgets::tabs(ui, cx, &TABS, self.tab) {
            self.tab = tab;
            cx.again = true;
            return;
        }
        let mut next = current.clone();
        match self.tab {
            0 => wrist(ui, cx, &mut next.panel),
            1 => hud(ui, cx, &mut next.hud),
            2 => {
                self.placing = cards(ui, cx, &mut next.hud);
                cx.again |= self.placing.is_some();
            }
            _ => toasts(ui, cx, &mut next.notify)
        }
        if next != current {
            let Settings { panel, hud, notify } = next;
            cx.actions.push(ToApp::Settings { panel, hud, notify });
        }
    }
}
