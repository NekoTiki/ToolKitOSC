use std::time::{Duration, Instant};

use egui::{Align, Align2, Layout, Pos2, Rect, Ui, UiBuilder, Vec2};

use super::controls::FIRE_HOLD;
use super::recorder::LONGEST_GAP;
use crate::owo::model::{Muscle, Side};
use crate::wrist::protocol::{Part, Tile, TileKind, ToApp};
use crate::wrist::ui::theme::{GAP, LINE_HEIGHT, LIST_GAP, TEXT, TILE_ROUND};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

const COLUMN_WIDTH: f32 = 168.0;
const TITLE_HEIGHT: f32 = 22.0;
const ACTION_HEIGHT: f32 = 72.0;
const TALLEST_CELL: f32 = 112.0;
const TAP: Duration = Duration::from_millis(220);
const SEND_EVERY: Duration = Duration::from_millis(100);
const STOPPED: &str = "Everything is stopped";

const FRONT: [Muscle; 6] = [Muscle::PectoralR, Muscle::PectoralL, Muscle::AbdominalR, Muscle::AbdominalL, Muscle::ArmR, Muscle::ArmL];
const BACK: [Muscle; 4] = [Muscle::DorsalL, Muscle::DorsalR, Muscle::LumbarL, Muscle::LumbarR];

struct Touch {
    id: u32,
    started: Instant,
    seen: Instant,
    sent: Option<Instant>,
    first: Option<usize>,
    cell: Option<usize>,
    moved: bool
}

#[derive(Default)]
pub struct Body {
    control: String,
    part: usize,
    scroll: Scroll,
    touch: Option<Touch>,
    note: String,
    back: bool,
    sensation: usize,
    muscles: Vec<Muscle>
}

enum Item<'a> {
    Part(usize, &'a str),
    Title,
    Effect(usize, &'a str)
}

fn name(muscle: Muscle) -> &'static str {
    match muscle {
        Muscle::PectoralR => "Right chest",
        Muscle::PectoralL => "Left chest",
        Muscle::AbdominalR => "Right belly",
        Muscle::AbdominalL => "Left belly",
        Muscle::ArmR => "Right arm",
        Muscle::ArmL => "Left arm",
        Muscle::DorsalR => "Upper right",
        Muscle::DorsalL => "Upper left",
        Muscle::LumbarR => "Lower right",
        Muscle::LumbarL => "Lower left"
    }
}

fn cell_rect(grid: Rect, columns: usize, rows: usize, cell: usize) -> Rect {
    let size = Vec2::new(grid.width() / columns as f32, grid.height() / rows as f32);
    let at = Vec2::new((cell % columns) as f32, (cell / columns) as f32) * size;
    Rect::from_min_size(grid.min + at, size)
}

fn cell_at(grid: Rect, part: &Part, pos: Pos2) -> Option<usize> {
    (0..part.cells.len()).find(|cell| cell_rect(grid, part.columns, part.rows(), *cell).contains(pos))
}

impl Body {
    pub fn open(&mut self, control: &str) {
        if self.control != control {
            *self = Self { control: control.to_owned(), ..Self::default() };
        }
        self.touch = None;
        self.note.clear();
    }

    pub fn draw_on(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile, paused: bool) -> bool {
        let TileKind::Body { parts, effects, longest } = &tile.kind else {
            return true;
        };
        self.part = self.part.min(parts.len().saturating_sub(1));
        let Some(part) = parts.get(self.part) else {
            return true;
        };
        let sub = if paused { STOPPED } else if self.note.is_empty() { "Hold and draw, or tap" } else { &self.note };
        let back = widgets::back_header(ui, cx, &tile.name, sub);
        let room = ui.available_rect_before_wrap();
        let mut items: Vec<Item> = Vec::new();
        if parts.len() > 1 {
            items.extend(parts.iter().enumerate().map(|(i, part)| Item::Part(i, &part.name)));
        }
        if !effects.is_empty() {
            items.push(Item::Title);
            items.extend(effects.iter().enumerate().map(|(i, effect)| Item::Effect(i, effect)));
        }
        let mut pad = room;
        if !items.is_empty() {
            let column = room.with_max_x(room.left() + COLUMN_WIDTH);
            pad = room.with_min_x(column.right() + GAP);
            let mut side = ui.new_child(UiBuilder::new().max_rect(column).layout(Layout::top_down(Align::Min)));
            let current = self.part;
            let mut picked = None;
            widgets::scroll_list(&mut side, cx, &mut self.scroll, &items, |item| if matches!(item, Item::Title) { TITLE_HEIGHT } else { LINE_HEIGHT }, "", |ui, cx, item| match item {
                Item::Part(i, name) => {
                    if widgets::line(ui, cx, name, "", *i == current) {
                        picked = Some(*i);
                    }
                }
                Item::Title => widgets::section(ui, cx, "Effects", TITLE_HEIGHT),
                Item::Effect(i, name) => {
                    if widgets::line(ui, cx, name, "", false) && !paused {
                        cx.actions.push(ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: None, pick: Some(*i), time: None });
                    }
                }
            });
            if let Some(picked) = picked {
                self.part = picked;
                self.note.clear();
            }
        }
        widgets::well(ui, cx.theme, pad);
        let inner = pad.shrink(10.0);
        let grid = Rect::from_center_size(inner.center(), Vec2::new(inner.width(), inner.height().min(TALLEST_CELL * part.rows() as f32)));
        self.follow(ui, cx, tile, part, grid, *longest, paused);
        let playing = self.touch.as_ref().and_then(|touch| touch.cell);
        for cell in 0..part.cells.len() {
            let target = cell_rect(grid, part.columns, part.rows(), cell);
            let shown = target.shrink(3.0);
            if playing == Some(cell) {
                widgets::lit(ui, cx.theme, shown, TILE_ROUND.min(shown.height() / 3.0), cx.theme.secondary);
            } else {
                widgets::pressable(ui, cx.theme, shown, TILE_ROUND.min(shown.height() / 3.0));
            }
            cx.mark(&format!("Motor {cell}"), target);
            if !paused {
                cx.pressable(target);
            }
        }
        back
    }

    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, ui: &Ui, cx: &mut Cx, tile: &Tile, part: &Part, grid: Rect, longest: u64, paused: bool) {
        let send = |motors: &[usize], hold: Option<u32>| ToApp::Touch { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), position: part.position, motors: motors.to_vec(), hold };
        let now = Instant::now();
        let held = cx.held(ui, grid, false).filter(|_| !paused);
        let late = self.touch.as_ref().is_some_and(|touch| now.duration_since(touch.seen) > LONGEST_GAP);
        let over = self.touch.as_ref().is_some_and(|touch| now.duration_since(touch.started) > Duration::from_millis(longest));
        let Some(pos) = held.filter(|_| !late && !over) else {
            let Some(touch) = self.touch.take() else {
                return;
            };
            let let_go = held.is_none() && !late && !paused && ui.input(|i| i.pointer.hover_pos().is_some());
            if touch.sent.is_some() {
                cx.actions.push(send(&[], Some(touch.id)));
            } else if let Some(cell) = touch.first.filter(|_| let_go) {
                cx.actions.push(send(&part.cells[cell], None));
            }
            if over {
                self.note = format!("Stopped after {}, press again", crate::duration::text(longest));
            }
            return cx.forget_press();
        };
        let cell = cell_at(grid, part, pos);
        let touch = self.touch.get_or_insert_with(|| Touch { id: rand::random(), started: now, seen: now, sent: None, first: cell, cell, moved: false });
        self.note.clear();
        touch.seen = now;
        touch.cell = cell;
        touch.moved |= cell != touch.first;
        cx.again = true;
        let maybe_tap = touch.sent.is_none() && !touch.moved && now.duration_since(touch.started) < TAP;
        let due = touch.sent.map_or(true, |sent| now.duration_since(sent) >= SEND_EVERY);
        if let Some(cell) = cell.filter(|_| due && !maybe_tap) {
            touch.sent = Some(now);
            cx.actions.push(send(&part.cells[cell], Some(touch.id)));
        }
    }

    pub fn pick_muscles(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile, paused: bool) -> bool {
        let TileKind::Muscles { muscles, sensations, power, wait } = &tile.kind else {
            return true;
        };
        self.muscles.retain(|muscle| muscles.contains(muscle));
        self.sensation = self.sensation.min(sensations.len().saturating_sub(1));
        let sides = [Side::Front, Side::Back].map(|side| muscles.iter().any(|muscle| muscle.side() == side));
        self.back = if sides[0] && sides[1] { self.back } else { sides[1] };
        let back = widgets::back_header(ui, cx, &tile.name, if paused { STOPPED } else { "Pick muscles, then hold to play" });

        let room = ui.available_rect_before_wrap();
        let column = room.with_max_x(room.left() + COLUMN_WIDTH);
        let right = room.with_min_x(column.right() + GAP);
        let mut top = column.top();
        if sides[0] && sides[1] {
            let switch = column.with_max_y(top + LINE_HEIGHT);
            let middle = switch.center().x;
            for (rect, label, side) in [(switch.with_max_x(middle - 3.0), "Front", false), (switch.with_min_x(middle + 3.0), "Back", true)] {
                if widgets::line_in(ui, cx, rect, label, "", self.back == side) {
                    self.back = side;
                }
            }
            top = switch.bottom() + LIST_GAP;
        }
        let mut list = ui.new_child(UiBuilder::new().max_rect(column.with_min_y(top)).layout(Layout::top_down(Align::Min)));
        list.spacing_mut().item_spacing.y = LIST_GAP;
        widgets::section(&mut list, cx, "Sensation", TITLE_HEIGHT);
        for (i, sensation) in sensations.iter().enumerate() {
            if widgets::line(&mut list, cx, sensation, "", i == self.sensation) {
                self.sensation = i;
            }
        }

        let grid = right.with_max_y(right.bottom() - ACTION_HEIGHT - GAP + 3.0);
        let shown: &[Muscle] = if self.back { &BACK } else { &FRONT };
        for (i, muscle) in shown.iter().enumerate() {
            let rect = cell_rect(grid.expand2(Vec2::new(3.0, 0.0)), 2, shown.len() / 2, i).shrink(3.0);
            if !muscles.contains(muscle) {
                widgets::well(ui, cx.theme, rect);
                widgets::text(ui, rect.left_center() + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, name(*muscle), TEXT, cx.theme.line.gamma_multiply(2.0), rect.width() - 28.0);
                continue;
            }
            let at = self.muscles.iter().position(|picked| picked == muscle);
            if widgets::line_in(ui, cx, rect, name(*muscle), "", at.is_some()) {
                match at {
                    Some(at) => {
                        self.muscles.remove(at);
                    }
                    None => self.muscles.push(*muscle)
                }
            }
        }

        let action = right.with_min_y(right.bottom() - ACTION_HEIGHT);
        let sensation = sensations.get(self.sensation).map_or("", String::as_str);
        let count = self.muscles.len();
        if paused || count == 0 || sensations.is_empty() {
            widgets::action(ui, cx, action, "Hold to play", if paused { STOPPED } else { "Pick a muscle first" }, false, false);
        } else {
            let hint = format!("{sensation} on {count} {} at {:.0} %", if count == 1 { "muscle" } else { "muscles" }, power * 100.0);
            if widgets::hold_action(ui, cx, action, "Hold to play", &hint, cx.theme.stop, FIRE_HOLD, *wait) {
                cx.actions.push(ToApp::Sensation { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), sensation: self.sensation, muscles: self.muscles.clone() });
            }
        }
        back
    }
}
