use std::f32::consts::TAU;

use egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2};

use super::Page;
use crate::wrist::protocol::{RemoteFolder, RemoteSlot, State, ToApp};
use crate::wrist::ui::theme::{icon, slot_color, LINE_HEIGHT, SLOT_INK, SMALL, TEXT};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

const KINDS: [&str; 4] = ["Toggle", "Slider", "Button", "Option"];
const LIT_FOR_MS: u64 = 8_000;

#[derive(Default)]
pub struct Remote {
    person: Option<u8>,
    kind: usize,
    rebinding: Option<String>,
    followed: Option<u64>,
    people: Scroll,
    kinds: Scroll,
    list: Scroll
}

enum Choice<'a> {
    Clear,
    Pick(&'a crate::wrist::protocol::RemoteChoice)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn shown_value(slot: &RemoteSlot) -> String {
    match (slot.kind.as_str(), slot.value) {
        (_, None) => String::new(),
        ("Slider", Some(value)) => format!("{}%", (value * 100.0).round()),
        ("Option", Some(value)) if value < 0.5 => "none".to_owned(),
        ("Option", Some(value)) => format!("#{}", value.round()),
        (_, Some(value)) => if value > 0.5 { "on" } else { "off" }.to_owned()
    }
}

impl Remote {
    fn follow(&mut self, state: &State) {
        let Some(last) = &state.remote.last else {
            return;
        };
        if self.followed == Some(last.at) {
            return;
        }
        self.followed = Some(last.at);
        if let Some(slot) = crate::remotes::avatar::parse(&format!("TKOSC/Remote/{}", last.key)) {
            self.person = Some(slot.person);
            self.kind = KINDS.iter().position(|kind| *kind == format!("{:?}", slot.kind)).unwrap_or(0);
        }
    }

    fn rebind(&mut self, ui: &mut Ui, cx: &mut Cx, folder: &RemoteFolder, key: &str) {
        let slot = folder.slots.iter().find(|slot| slot.key == key);
        let title = slot.map_or(key.to_owned(), |slot| format!("{} {}", slot.kind, slot.index));
        if widgets::back_header(ui, cx, &title, folder.who.as_deref().unwrap_or("")) {
            self.rebinding = None;
            return;
        }
        let kind = slot.map_or("", |slot| slot.kind.as_str());
        let mut items = vec![Choice::Clear];
        items.extend(folder.choices.iter().filter(|choice| choice.kinds.iter().any(|k| k == kind)).map(Choice::Pick));
        let current = slot.and_then(|slot| slot.control.clone());
        let mut picked = None;
        widgets::scroll_list(ui, cx, &mut self.list, &items, |_| LINE_HEIGHT, "", |ui, cx, item| {
            let (label, on) = match item {
                Choice::Clear => ("Not bound", current.is_none()),
                Choice::Pick(choice) => (choice.name.as_str(), current.as_deref() == Some(choice.name.as_str()))
            };
            if widgets::line(ui, cx, label, "", on) {
                picked = Some(match item {
                    Choice::Clear => ToApp::RemoteClear { slot: key.to_owned() },
                    Choice::Pick(choice) => ToApp::RemoteBind { slot: key.to_owned(), group_id: choice.group_id.clone(), control_id: choice.control_id.clone() }
                });
            }
        });
        if let Some(action) = picked {
            cx.actions.push(action);
            self.rebinding = None;
        }
    }

    fn wheel(&mut self, ui: &mut Ui, cx: &mut Cx, rect: Rect, slots: &[&RemoteSlot], lit: Option<&str>) {
        let painter = ui.painter();
        let center = rect.center();
        let radius = rect.height().min(rect.width()) / 2.0 - 4.0;
        let theme = cx.theme;
        painter.circle_filled(center, radius, theme.well);
        let count = slots.len().max(1);
        let step = TAU / count as f32;
        for (i, slot) in slots.iter().enumerate() {
            let start = -TAU / 4.0 + step * i as f32 - step / 2.0;
            let on = lit == Some(slot.key.as_str());
            if on {
                let mut points = vec![center];
                points.extend((0..=16).map(|n| center + Vec2::angled(start + step * n as f32 / 16.0) * radius));
                painter.add(Shape::convex_polygon(points, slot_color(slot.index).gamma_multiply(0.45), Stroke::NONE));
            }
            if count > 1 {
                painter.line_segment([center + Vec2::angled(start) * radius * 0.28, center + Vec2::angled(start) * radius], Stroke::new(1.5_f32, theme.line));
            }
            let at = center + Vec2::angled(start + step / 2.0) * radius * 0.64;
            let badge = at - Vec2::new(0.0, 9.0);
            painter.circle_filled(badge, 11.0, slot_color(slot.index));
            widgets::bold(ui, badge, Align2::CENTER_CENTER, &slot.index.to_string(), SMALL, SLOT_INK, 60.0);
            let name = slot.control.as_deref().unwrap_or("—");
            widgets::text(ui, at + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, name, SMALL, theme.muted, (radius * 0.9).min(96.0));
            let hit = Rect::from_center_size(at, Vec2::new(70.0, 44.0));
            cx.mark(&slot.key, hit);
            if cx.clicked(hit) {
                self.rebinding = Some(slot.key.clone());
            }
        }
        painter.circle_filled(center, radius * 0.24, theme.raised);
        widgets::icon(ui, center, icon::CONTROLLER, 22.0, theme.muted);
    }
}

impl Page for Remote {
    fn icon(&self) -> &'static str {
        icon::CONTROLLER
    }

    fn name(&self) -> &'static str {
        "Remote"
    }

    fn leave(&mut self) {
        self.rebinding = None;
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        self.follow(state);
        let remote = &state.remote;
        for ask in &remote.asking {
            widgets::initial_row(ui, cx, &ask.name, "Asks to control you from their app", |ui, cx| {
                if widgets::button(ui, cx, "Let in", 84.0) {
                    cx.actions.push(ToApp::RemoteAnswer { peer_id: ask.peer_id.clone(), discord_id: ask.discord_id.clone(), let_in: true });
                }
                if widgets::button(ui, cx, "No", 60.0) {
                    cx.actions.push(ToApp::RemoteAnswer { peer_id: ask.peer_id.clone(), discord_id: ask.discord_id.clone(), let_in: false });
                }
            });
        }
        if remote.folders.is_empty() {
            widgets::header(ui, cx, "Remote", "", |_, _| {});
            return widgets::empty(ui, cx, "No radial on this avatar");
        }
        let person = self.person.filter(|p| remote.folders.iter().any(|f| f.person == *p)).unwrap_or(remote.folders[0].person);
        let Some(folder) = remote.folders.iter().find(|f| f.person == person) else {
            return;
        };
        if let Some(key) = self.rebinding.clone() {
            return self.rebind(ui, cx, folder, &key);
        }
        widgets::header(ui, cx, "Remote", &format!("{} · {}", folder.who.as_deref().unwrap_or("Nobody"), folder.status), |_, _| {});

        let names: Vec<String> = remote.folders.iter().map(|f| format!("P{} {}", f.person, f.who.as_deref().unwrap_or(""))).collect();
        let chips: Vec<(&str, bool)> = names.iter().zip(&remote.folders).map(|(name, f)| (name.trim(), f.person == person)).collect();
        if let Some(i) = widgets::scroll_row(ui, cx, &mut self.people, &chips) {
            self.person = Some(remote.folders[i].person);
        }
        let counts: Vec<String> = KINDS.iter().map(|kind| format!("{kind}s {}", folder.slots.iter().filter(|slot| slot.kind == *kind).count())).collect();
        let kind_chips: Vec<(&str, bool)> = counts.iter().enumerate().map(|(i, label)| (label.as_str(), i == self.kind)).collect();
        if let Some(i) = widgets::scroll_row(ui, cx, &mut self.kinds, &kind_chips) {
            self.kind = i;
        }

        let slots: Vec<&RemoteSlot> = folder.slots.iter().filter(|slot| slot.kind == KINDS[self.kind]).collect();
        let lit = remote.last.as_ref().filter(|last| now_ms().saturating_sub(last.at) < LIT_FOR_MS).map(|last| last.key.as_str());
        let area = widgets::take(ui, ui.available_width(), ui.available_height());
        let wheel = Rect::from_min_size(area.min, Vec2::splat(area.height()));
        if slots.is_empty() {
            widgets::text(ui, area.left_center(), Align2::LEFT_CENTER, &format!("No {} slots for P{person}", KINDS[self.kind].to_lowercase()), TEXT, cx.theme.muted, area.width());
            return;
        }
        self.wheel(ui, cx, wheel, &slots, lit);

        let side = Rect::from_min_max(Pos2::new(wheel.right() + 16.0, area.top()), area.max);
        let mut y = side.top() + 6.0;
        let line = |ui: &Ui, y: &mut f32, label: &str, size: f32, color: Color32| {
            widgets::text(ui, Pos2::new(side.left(), *y), Align2::LEFT_TOP, label, size, color, side.width());
            *y += size + 8.0;
        };
        match lit.and_then(|key| folder.slots.iter().find(|slot| slot.key == key)) {
            Some(slot) => {
                line(ui, &mut y, "Last slot", SMALL, cx.theme.muted);
                line(ui, &mut y, &format!("{} {} → {}", slot.kind, slot.index, slot.control.as_deref().unwrap_or("not bound")), TEXT, slot_color(slot.index));
                let value = shown_value(slot);
                if !value.is_empty() {
                    line(ui, &mut y, &value, TEXT, cx.theme.primary);
                }
            }
            None => {
                line(ui, &mut y, "Touch a slot in your radial to see it here,", SMALL, cx.theme.muted);
                line(ui, &mut y, "or tap a wedge to bind it.", SMALL, cx.theme.muted);
            }
        }
        if !folder.online {
            line(ui, &mut y, "Not connected: binding waits until they're online.", SMALL, cx.theme.hot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: &str, value: Option<f64>) -> RemoteSlot {
        RemoteSlot { key: "P1/x/1".into(), kind: kind.into(), index: 1, control: None, value, hold: false }
    }

    #[test]
    fn slot_values_read_like_the_tiles() {
        assert_eq!(shown_value(&slot("Slider", Some(0.42))), "42%");
        assert_eq!(shown_value(&slot("Option", Some(0.0))), "none");
        assert_eq!(shown_value(&slot("Option", Some(2.0))), "#2");
        assert_eq!(shown_value(&slot("Toggle", Some(1.0))), "on");
        assert_eq!(shown_value(&slot("Button", None)), "");
    }
}
