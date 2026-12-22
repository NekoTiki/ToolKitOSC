use std::f32::consts::TAU;

use egui::epaint::Mesh;
use egui::{Align2, Color32, Pos2, Rect, Rounding, Shape, Stroke, Ui, Vec2};

use super::controls::Grid;
use super::Page;
use crate::wrist::protocol::{RemoteFolder, RemotePerson, RemoteSlot, State, ToApp};
use crate::wrist::ui::theme::{icon, slot_color, LINE_HEIGHT, ROW_HEIGHT, SLOT_INK, SMALL, TEXT, TILE_ROUND};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

const KINDS: [&str; 4] = ["Toggle", "Slider", "Button", "Option"];
const LIT_FOR_MS: u64 = 8_000;
const ROW_GAP: f32 = 4.0;
const ROW_ROUND: f32 = 12.0;

#[derive(Clone, Default)]
enum At {
    #[default]
    People,
    Controls(String),
    Bindings(u8)
}

#[derive(Default)]
pub struct Remote {
    at: At,
    grid: Grid,
    kind: usize,
    rebinding: Option<String>,
    followed: Option<u64>,
    people: Scroll,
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
    fn follow(&mut self, remote: &crate::wrist::protocol::Remote) {
        let Some(last) = remote.last.as_ref().filter(|last| matches!(self.at, At::Bindings(_)) && self.followed != Some(last.at)) else {
            return;
        };
        self.followed = Some(last.at);
        let Some(slot) = crate::remotes::avatar::parse(&format!("TKOSC/Remote/{}", last.key)).filter(|_| self.rebinding.is_none()) else {
            return;
        };
        if remote.folders.iter().any(|folder| folder.person == slot.person && folder.remote.is_some()) {
            self.at = At::Bindings(slot.person);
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

    fn bindings(&mut self, ui: &mut Ui, cx: &mut Cx, slots: &[&RemoteSlot], lit: Option<&str>) {
        let area = widgets::take(ui, ui.available_width(), ui.available_height());
        let wheel = Wheel::new(Rect::from_min_size(area.min, Vec2::splat(area.height())), slots.len());
        let list = area.with_min_x(area.left() + area.height() + 14.0);
        let height = ((list.height() + ROW_GAP) / slots.len() as f32 - ROW_GAP).min(LINE_HEIGHT);
        let row = |i: usize| Rect::from_min_size(list.min + Vec2::new(0.0, i as f32 * (height + ROW_GAP)), Vec2::new(list.width(), height));
        let pointed = cx.pointer().and_then(|pos| (0..slots.len()).find(|i| wheel.contains(*i, pos) || row(*i).contains(pos)));

        ui.painter().circle_filled(wheel.center, wheel.radius, cx.theme.well);
        for (i, slot) in slots.iter().enumerate() {
            let color = slot_color(slot.index);
            let on = lit == Some(slot.key.as_str());
            let fill = match (on, pointed == Some(i)) {
                (true, _) => color.gamma_multiply(0.45),
                (false, true) => cx.theme.raised.gamma_multiply(1.8),
                (false, false) => Color32::TRANSPARENT
            };
            wheel.fill(ui, i, fill);
            if slots.len() > 1 {
                let edge = Vec2::angled(wheel.start(i));
                ui.painter().line_segment([wheel.center + edge * wheel.hub(), wheel.center + edge * wheel.radius], Stroke::new(1.5_f32, cx.theme.line));
            }
            let at = wheel.middle(i);
            let value = shown_value(slot);
            let badge = if value.is_empty() { at } else { at - Vec2::new(0.0, 10.0) };
            ui.painter().circle_filled(badge, 14.0, color);
            widgets::bold(ui, badge, Align2::CENTER_CENTER, &slot.index.to_string(), TEXT, SLOT_INK, 28.0);
            widgets::text(ui, at + Vec2::new(0.0, 15.0), Align2::CENTER_CENTER, &value, SMALL, cx.theme.fg, 48.0);
            cx.mark(&slot.key, Rect::from_center_size(at, Vec2::splat(2.0)));

            let rect = row(i);
            let bound = slot.control.is_some();
            ui.painter().rect_filled(rect, Rounding::same(ROW_ROUND), if fill == Color32::TRANSPARENT { cx.theme.well } else { fill });
            ui.painter().circle_filled(rect.left_center() + Vec2::new(17.0, 0.0), 10.0, color);
            widgets::bold(ui, rect.left_center() + Vec2::new(17.0, 0.0), Align2::CENTER_CENTER, &slot.index.to_string(), SMALL, SLOT_INK, 20.0);
            widgets::two_line_text(ui, rect.left_center() + Vec2::new(34.0, 0.0), Align2::LEFT_CENTER, slot.control.as_deref().unwrap_or("Not bound"), SMALL, if bound { cx.theme.fg } else { cx.theme.muted }, rect.width() - 42.0);
            cx.mark(&format!("row {}", slot.key), rect);

            if cx.clicked_shape(&wheel.outline(i), |pos| wheel.contains(i, pos)) || cx.clicked(rect) {
                self.rebinding = Some(slot.key.clone());
            }
        }
        widgets::icon(ui, wheel.center, icon::CONTROLLER, 22.0, cx.theme.muted);
    }
}

struct Wheel {
    center: Pos2,
    radius: f32,
    count: usize
}

impl Wheel {
    fn new(rect: Rect, count: usize) -> Self {
        Self { center: rect.center(), radius: rect.width() / 2.0 - 2.0, count }
    }

    fn hub(&self) -> f32 {
        self.radius * 0.26
    }

    fn step(&self) -> f32 {
        TAU / self.count as f32
    }

    fn start(&self, i: usize) -> f32 {
        -TAU / 4.0 + self.step() * (i as f32 - 0.5)
    }

    fn middle(&self, i: usize) -> Pos2 {
        self.center + Vec2::angled(self.start(i) + self.step() / 2.0) * self.radius * 0.66
    }

    fn contains(&self, i: usize, pos: Pos2) -> bool {
        let from = pos - self.center;
        let at = (from.angle() - self.start(i)).rem_euclid(TAU);
        (self.hub()..=self.radius).contains(&from.length()) && at < self.step()
    }

    fn arc(&self, i: usize, radius: f32) -> impl DoubleEndedIterator<Item = Pos2> + '_ {
        let steps = (64 / self.count).max(8);
        (0..=steps).map(move |n| self.center + Vec2::angled(self.start(i) + self.step() * n as f32 / steps as f32) * radius)
    }

    fn outline(&self, i: usize) -> Vec<Pos2> {
        self.arc(i, self.radius).chain(self.arc(i, self.hub()).rev()).collect()
    }

    fn fill(&self, ui: &Ui, i: usize, color: Color32) {
        if color == Color32::TRANSPARENT {
            return;
        }
        let mut mesh = Mesh::default();
        for (outer, inner) in self.arc(i, self.radius).zip(self.arc(i, self.hub())) {
            let n = mesh.vertices.len() as u32;
            mesh.colored_vertex(outer, color);
            mesh.colored_vertex(inner, color);
            if n > 0 {
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        ui.painter().add(Shape::mesh(mesh));
    }
}

impl Remote {
    fn people(&mut self, ui: &mut Ui, cx: &mut Cx, remote: &crate::wrist::protocol::Remote) {
        let connected = remote.people.iter().filter(|person| person.connected).count();
        let sub = if remote.people.is_empty() { String::new() } else { format!("{connected} of {} connected", remote.people.len()) };
        widgets::header(ui, cx, "Remote", &sub, |_, _| {});
        let mut opened = None;
        widgets::scroll_list(ui, cx, &mut self.people, &remote.people, |_| ROW_HEIGHT, "Add people on the Remotes page of the app", |ui, cx, person| {
            let rect = Rect::from_min_size(ui.next_widget_position(), Vec2::new(ui.available_width(), ROW_HEIGHT));
            widgets::initial_row(ui, cx, &person.name, &person.status, |ui, cx| {
                let next = widgets::take(ui, 22.0, 22.0);
                if person.connected {
                    widgets::icon(ui, next.center(), icon::NEXT, 18.0, cx.theme.fg);
                }
                for folder in folders_of(remote, &person.id).into_iter().rev() {
                    widgets::note(ui, cx, &format!("P{}", folder.person));
                }
            });
            if !person.connected {
                ui.painter().rect_filled(rect, Rounding::same(TILE_ROUND), Color32::from_black_alpha(110));
            } else if cx.clicked(rect) {
                opened = Some(person.id.clone());
            }
        });
        if let Some(id) = opened {
            self.at = At::Controls(id);
            self.grid = Grid::default();
        }
    }

    fn controls(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx, person: &RemotePerson) {
        let before = cx.actions.len();
        let paused = state.paused || person.paused;
        if !self.grid.open_control(ui, cx, &person.controls, paused) {
            let folder = folders_of(&state.remote, &person.id).first().map(|folder| folder.person);
            let mut bindings = false;
            let back = widgets::back_header_with(ui, cx, &person.name, &person.status, |ui, cx| {
                bindings = folder.is_some() && widgets::icon_button(ui, cx, "Bindings", icon::CONTROLLER, "Bindings", 96.0);
            });
            if !person.connected {
                widgets::empty(ui, cx, "They aren't connected right now");
            } else if person.controls.tiles.is_empty() {
                widgets::empty(ui, cx, "They share no controls right now");
            } else {
                self.grid.theirs(ui, cx, &person.controls);
            }
            if back {
                self.at = At::People;
            } else if let Some(folder) = folder.filter(|_| bindings) {
                self.at = At::Bindings(folder);
                self.followed = state.remote.last.as_ref().map(|last| last.at);
            }
        }
        let pressed = cx.actions.split_off(before);
        cx.actions.extend(pressed.into_iter().map(|action| ToApp::Remote { id: person.id.clone(), action: Box::new(action) }));
    }

    fn wheel(&mut self, ui: &mut Ui, cx: &mut Cx, remote: &crate::wrist::protocol::Remote, folder: &RemoteFolder) {
        if let Some(key) = self.rebinding.clone() {
            return self.rebind(ui, cx, folder, &key);
        }
        let back = widgets::back_header_with(ui, cx, folder.who.as_deref().unwrap_or("Nobody"), &format!("P{}", folder.person), |ui, cx| {
            for (i, kind) in KINDS.iter().enumerate().rev() {
                if widgets::tab(ui, cx, &format!("{kind}s"), i == self.kind) {
                    self.kind = i;
                }
            }
        });
        let slots: Vec<&RemoteSlot> = folder.slots.iter().filter(|slot| slot.kind == KINDS[self.kind]).collect();
        let lit = remote.last.as_ref().filter(|last| now_ms().saturating_sub(last.at) < LIT_FOR_MS).map(|last| last.key.as_str());
        if slots.is_empty() {
            widgets::empty(ui, cx, &format!("No {} slots for P{}", KINDS[self.kind].to_lowercase(), folder.person));
        } else {
            self.bindings(ui, cx, &slots, lit);
        }
        if back {
            self.at = folder.remote.clone().map_or(At::People, At::Controls);
        }
    }
}

fn folders_of<'a>(remote: &'a crate::wrist::protocol::Remote, id: &str) -> Vec<&'a RemoteFolder> {
    remote.folders.iter().filter(|folder| folder.remote.as_deref() == Some(id)).collect()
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
        self.grid.close();
        self.at = At::People;
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let remote = &state.remote;
        self.follow(remote);
        match self.at.clone() {
            At::Bindings(person) => {
                if let Some(folder) = remote.folders.iter().find(|folder| folder.person == person && folder.remote.is_some()) {
                    return self.wheel(ui, cx, remote, folder);
                }
            }
            At::Controls(id) => {
                if let Some(person) = remote.people.iter().find(|person| person.id == id) {
                    return self.controls(ui, state, cx, person);
                }
            }
            At::People => {}
        }
        self.leave();
        self.people(ui, cx, remote);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: &str, value: Option<f64>) -> RemoteSlot {
        RemoteSlot { key: "P1/x/1".into(), kind: kind.into(), index: 1, control: None, value, hold: false }
    }

    #[test]
    fn each_point_of_the_wheel_is_on_one_slice() {
        for count in [1, 4, 8] {
            let wheel = Wheel::new(Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0)), count);
            for i in 0..count {
                assert_eq!((0..count).filter(|j| wheel.contains(*j, wheel.middle(i))).collect::<Vec<_>>(), [i]);
            }
            assert!((0..count).all(|i| !wheel.contains(i, wheel.center) && !wheel.contains(i, Pos2::ZERO)));
        }
        let wheel = Wheel::new(Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0)), 8);
        assert!(wheel.middle(0).y < wheel.center.y && (wheel.middle(0).x - wheel.center.x).abs() < 0.01, "slot 1 is at the top");
        assert!(wheel.middle(2).x > wheel.center.x, "then clockwise");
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
