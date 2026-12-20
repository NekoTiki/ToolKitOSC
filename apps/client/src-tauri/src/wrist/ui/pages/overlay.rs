use egui::Ui;

use super::Page;
use crate::overlay::model::{PANEL_OPACITY, PANEL_WIDTH_CM};
use crate::wrist::protocol::{State, ToApp};
use crate::wrist::ui::theme::icon;
use crate::wrist::ui::widgets;
use crate::wrist::ui::{Cx, Place};

#[derive(Default)]
pub struct Overlay;

impl Page for Overlay {
    fn icon(&self) -> &'static str {
        icon::OVERLAY
    }

    fn name(&self) -> &'static str {
        "Overlay"
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        widgets::header(ui, cx, "Overlay", "", |ui, cx| {
            if !state.panel.movable {
                return;
            }
            if widgets::icon_button(ui, cx, "Bring it here", "", "Bring it here", 160.0) {
                cx.place = Some(Place::Here);
            }
            let back = if cx.floating { "Back to wrist" } else { "Reset on wrist" };
            if widgets::icon_button(ui, cx, back, "", back, 160.0) {
                cx.place = Some(Place::Wrist);
            }
        });
        let on = state.hud.enabled;
        if widgets::switch(ui, cx, "HUD", if on { "Shown in a corner of your view" } else { "Hidden" }, on) {
            cx.actions.push(ToApp::Hud { on: !on });
        }
        if let Some(width_cm) = widgets::fader(ui, cx, "Panel size", state.panel.dock_width_cm, PANEL_WIDTH_CM, 1.0, |cm| format!("{cm:.0} cm")) {
            cx.actions.push(ToApp::Panel { width_cm: Some(width_cm), opacity: None, vr_batteries: None });
        }
        if let Some(opacity) = widgets::fader(ui, cx, "Panel opacity", state.panel.opacity, PANEL_OPACITY, 0.05, |share| format!("{:.0} %", share * 100.0)) {
            cx.actions.push(ToApp::Panel { width_cm: None, opacity: Some(opacity), vr_batteries: None });
        }
        let on = state.panel.vr_batteries;
        if widgets::switch(ui, cx, "Controller and tracker batteries", if on { "Shown with your toys' batteries" } else { "Hidden" }, on) {
            cx.actions.push(ToApp::Panel { width_cm: None, opacity: None, vr_batteries: Some(!on) });
        }
    }
}
