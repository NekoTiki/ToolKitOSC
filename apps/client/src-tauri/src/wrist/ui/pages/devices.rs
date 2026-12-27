use egui::{Rect, Sense, Ui, Vec2};

use super::Page;
use crate::addons::State as Status;
use crate::wrist::protocol::{AddonRow, Battery, BatteryKind, State, ToApp, ToyRow};
use crate::wrist::ui::theme::{icon, ROW_HEIGHT};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

/// A section's title; the room above it sets the sections apart. The first one needs less.
const TITLE_HEIGHT: f32 = 30.0;
const FIRST_TITLE_HEIGHT: f32 = 18.0;
const ICON_AT: Vec2 = Vec2::new(30.0, 0.0);
const ICON_SIZE: f32 = 32.0;
const ICON_INDENT: f32 = 56.0;

enum Item<'a> {
    /// With its height.
    Title(&'static str, f32),
    VrDevices(&'a [Battery]),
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
        let mut devices: Vec<Battery> = state.batteries.iter().filter(|battery| battery.kind != BatteryKind::Toy).cloned().collect();
        devices.sort_by(|a, b| (a.kind as u8, &a.name).cmp(&(b.kind as u8, &b.name)));
        if !devices.is_empty() {
            title(&mut items, "SteamVR");
            items.extend(devices.chunks(2).map(Item::VrDevices));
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
            Item::VrDevices(devices) => widgets::halves(ui, cx, ROW_HEIGHT, devices, device_card),
            Item::Toys(toys) => widgets::halves(ui, cx, ROW_HEIGHT, toys, toy_card)
        });
    }
}

fn device_card(ui: &mut Ui, cx: &mut Cx, rect: Rect, battery: &Battery) {
    let sub = if battery.charging {
        "Charging"
    } else if battery.level < widgets::LOW_BATTERY {
        "Low battery"
    } else {
        "On battery"
    };
    widgets::row_in(ui, cx, rect, ICON_INDENT, &battery.name, sub, |ui, cx| widgets::ring(ui, cx, battery.level, widgets::battery_color(cx.theme, battery)));
    widgets::battery_icon(ui, rect.left_center() + ICON_AT, battery, ICON_SIZE, cx.theme.fg);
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
    let doing = match (toy.touched, toy.level > 0.0) {
        (true, _) => "Touch",
        (false, true) => "Running",
        (false, false) => "Idle"
    };
    let sub = match toy.battery {
        Some(battery) if battery < widgets::LOW_BATTERY => format!("Low battery · {:.0} %", battery * 100.0),
        Some(battery) => format!("{doing} · battery {:.0} %", battery * 100.0),
        None => doing.to_owned()
    };
    widgets::row_in(ui, cx, rect, ICON_INDENT, &toy.name, &sub, |ui, cx| {
        let color = if toy.touched { cx.theme.hot } else { cx.theme.secondary };
        widgets::ring(ui, cx, toy.level, color);
    });
    widgets::toy_icon(ui, rect.left_center() + ICON_AT, &toy.name, ICON_SIZE, cx.theme.fg);
}
