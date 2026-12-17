use egui::{Rect, Sense, Ui, Vec2};

use super::Page;
use crate::addons::State as Status;
use crate::wrist::protocol::{AddonRow, Battery, State, ToApp, ToyRow};
use crate::wrist::ui::theme::{icon, GAP, ROW_HEIGHT};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

/// A section's title; the room above it sets the sections apart. The first one needs less.
const TITLE_HEIGHT: f32 = 30.0;
const FIRST_TITLE_HEIGHT: f32 = 18.0;

enum Item<'a> {
    /// With its height.
    Title(&'static str, f32),
    Batteries(&'a [Battery]),
    Toys(&'a [ToyRow]),
    Addon(&'a AddonRow)
}

#[derive(Default)]
pub struct Devices {
    scroll: Scroll
}

impl Page for Devices {
    fn icon(&self) -> &'static str {
        icon::DEVICES
    }

    fn name(&self) -> &'static str {
        "Devices"
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        widgets::header(ui, cx, "Devices", "", |_, _| {});
        let mut items = Vec::new();
        let title = |items: &mut Vec<Item>, name| items.push(Item::Title(name, if items.is_empty() { FIRST_TITLE_HEIGHT } else { TITLE_HEIGHT }));
        if !state.batteries.is_empty() {
            title(&mut items, "Batteries");
            items.extend(state.batteries.chunks(2).map(Item::Batteries));
        }
        if !state.toys.is_empty() {
            title(&mut items, "Toys");
            items.extend(state.toys.chunks(2).map(Item::Toys));
        }
        if !state.addons.is_empty() {
            title(&mut items, "Add-ons");
            items.extend(state.addons.iter().map(Item::Addon));
        }
        let height = |item: &Item| if let Item::Title(_, height) = item { *height } else { ROW_HEIGHT };
        widgets::scroll_list(ui, cx, &mut self.scroll, &items, height, "No devices, and no add-ons are on", |ui, cx, item| match item {
            Item::Title(title, height) => widgets::section(ui, cx, title, *height),
            Item::Addon(addon) => addon_row(ui, cx, addon),
            Item::Batteries(batteries) => halves(ui, cx, batteries, battery_card),
            Item::Toys(toys) => halves(ui, cx, toys, toy_card)
        });
    }
}

fn halves<T>(ui: &mut Ui, cx: &mut Cx, items: &[T], card: impl Fn(&mut Ui, &mut Cx, Rect, &T)) {
    let rect = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::hover()).0;
    let width = (rect.width() - GAP) / 2.0;
    for (i, item) in items.iter().enumerate() {
        card(ui, cx, Rect::from_min_size(rect.min + Vec2::new(i as f32 * (width + GAP), 0.0), Vec2::new(width, ROW_HEIGHT)), item);
    }
}

fn battery_card(ui: &mut Ui, cx: &mut Cx, rect: Rect, battery: &Battery) {
    let sub = if battery.charging {
        "Charging"
    } else if battery.level < widgets::LOW_BATTERY {
        "Low battery"
    } else {
        "On battery"
    };
    widgets::row_in(ui, cx, rect, 44.0, &battery.name, sub, |ui, cx| widgets::ring(ui, cx, battery.level, widgets::battery_color(cx.theme, battery)));
    widgets::icon(ui, rect.left_center() + Vec2::new(24.0, 0.0), widgets::battery_icon(battery.kind), 19.0, cx.theme.muted);
}

fn addon_row(ui: &mut Ui, cx: &mut Cx, addon: &AddonRow) {
    // The colors of the dots on the add-ons' cards in the app.
    let dot = match addon.state {
        Status::Ok => cx.theme.ok,
        Status::Warn | Status::Busy => cx.theme.hot,
        Status::Error => cx.theme.stop,
        Status::Off => cx.theme.muted
    };
    widgets::dot_row(ui, cx, dot, &addon.name, &addon.status, |ui, cx| {
        if addon.launch && widgets::button(ui, cx, "Launch", 88.0) {
            cx.actions.push(ToApp::LaunchIntiface);
        }
        // The leash: how hard it pulls.
        if let Some(level) = addon.level {
            let rect = ui.allocate_exact_size(Vec2::new(66.0, 30.0), Sense::hover()).0;
            widgets::bar(ui, cx, Rect::from_min_size(rect.left_center() - Vec2::new(0.0, 3.0), Vec2::new(rect.width(), 6.0)), level, cx.theme.secondary);
        }
    });
}

fn toy_card(ui: &mut Ui, cx: &mut Cx, rect: Rect, toy: &ToyRow) {
    let sub = match (toy.touched, toy.level > 0.0) {
        (true, _) => "Touch is driving it",
        (false, true) => "Running",
        (false, false) => "Idle"
    };
    widgets::row_in(ui, cx, rect, 14.0, &toy.name, sub, |ui, cx| {
        let color = if toy.touched { cx.theme.hot } else { cx.theme.secondary };
        widgets::ring(ui, cx, toy.level, color);
    });
}
