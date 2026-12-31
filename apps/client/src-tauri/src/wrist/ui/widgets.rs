//! The pieces pages are made of. Each takes its room from the page's layout (top to bottom) and
//! paints itself in the theme's look.
//!
//! Presses don't go through egui's widget interaction: egui only knows where widgets were the frame
//! before, while the panel draws a frame only when something changes, and its clicks give up after
//! a few points of movement, less than a finger shakes. Things act on a click (`Cx::clicked`):
//! pressed and let go on them. Stop acts the moment it's poked (`pressed`).
use crate::duration;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::epaint::{tessellator::path, Mesh, RectShape, RoundedRect, Vertex, WHITE_UV};
use egui::{Align, Align2, Color32, FontFamily, FontId, Layout, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, Vec2};

use super::theme::*;
use super::{pictures, Cx};
use crate::wrist::protocol::{Battery, BatteryKind, Entry, ToyRow};

/// Pressed this frame on `rect`: a poke going in or a trigger pull. Only for Stop: everything else
/// acts when it's let go (`Cx::clicked`).
pub fn pressed(ui: &Ui, rect: Rect) -> bool {
    ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
}

pub fn hovered(ui: &Ui, rect: Rect) -> bool {
    ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)))
}

/// One line of text at `pos`, cut to `width` with an ellipsis. Returns where it went.
pub fn text(ui: &Ui, pos: Pos2, anchor: Align2, text: &str, size: f32, color: Color32, width: f32) -> Rect {
    text_in(ui, pos, anchor, text, FontId::proportional(size), color, width)
}

pub fn bold(ui: &Ui, pos: Pos2, anchor: Align2, text: &str, size: f32, color: Color32, width: f32) -> Rect {
    text_in(ui, pos, anchor, text, FontId::new(size, FontFamily::Name(BOLD.into())), color, width)
}

pub fn two_line_text(ui: &Ui, pos: Pos2, anchor: Align2, text: &str, size: f32, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(size), color, width.max(0.0));
    job.wrap.max_rows = 2;
    job.halign = anchor.x();
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let at = Align2([Align::Min, anchor.y()]).anchor_size(pos, galley.size()).min;
    ui.painter().galley(at, galley, color);
}

pub fn icon(ui: &Ui, center: Pos2, icon: &str, size: f32, color: Color32) {
    text_in(ui, center, Align2::CENTER_CENTER, icon, FontId::new(size, FontFamily::Name(ICONS.into())), color, f32::INFINITY);
}

fn text_in(ui: &Ui, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), width.max(0.0), font);
    let rect = anchor.anchor_size(pos, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

pub fn bold_width(ui: &Ui, text: &str, size: f32) -> f32 {
    egui::WidgetText::from(text).into_galley(ui, None, f32::INFINITY, FontId::new(size, FontFamily::Name(BOLD.into()))).size().x
}

pub fn wheel(input: &egui::InputState) -> f32 {
    input.events.iter().map(|event| if let egui::Event::MouseWheel { delta, .. } = event { delta.y } else { 0.0 }).sum()
}

pub fn pane(ui: &Ui, theme: &Theme, rect: Rect, round: f32) {
    ui.painter().rect_filled(rect, round, theme.base.gamma_multiply(theme.glass));
    sheen(ui, rect, round, theme.sheen);
}

fn sheen(ui: &Ui, rect: Rect, round: f32, [top, bottom]: [Color32; 2]) {
    let mut outline = Vec::new();
    path::rounded_rectangle(&mut outline, RoundedRect::new(rect, round));
    let vertex = |pos: Pos2| Vertex { pos, uv: WHITE_UV, color: top.lerp_to_gamma(bottom, ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0)) };
    let mut mesh = Mesh::default();
    mesh.vertices.push(vertex(rect.center() + Vec2::new(0.137, 0.271)));
    mesh.vertices.extend(outline.iter().map(|pos| vertex(*pos)));
    let count = outline.len() as u32;
    (0..count).for_each(|i| mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count));
    ui.painter().add(Shape::mesh(mesh));
}

pub fn well(ui: &Ui, theme: &Theme, rect: Rect) {
    ui.painter().rect_filled(rect, TILE_ROUND, theme.well);
}

pub fn lit(ui: &Ui, theme: &Theme, rect: Rect, round: f32, color: Color32) {
    ui.painter().add(RectShape::filled(rect.expand(2.0), round + 2.0, color.gamma_multiply(0.22)).with_blur_width(12.0));
    ui.painter().rect_filled(rect, round, color.gamma_multiply(0.42));
    sheen(ui, rect, round, theme.sheen);
}

pub fn pressable(ui: &Ui, theme: &Theme, rect: Rect, round: f32) {
    let fill = if hovered(ui, rect) { theme.raised.gamma_multiply(1.8) } else { theme.raised };
    ui.painter().rect_filled(rect, round, fill);
    sheen(ui, rect, round, theme.sheen);
}

/// Takes the page's full width, `height` tall.
pub(crate) fn take(ui: &mut Ui, width: f32, height: f32) -> Rect {
    ui.allocate_exact_size(Vec2::new(width, height), Sense::hover()).0
}

/// Lays out `add` right to left inside `rect`; returns how wide it came out.
fn right_side(ui: &mut Ui, cx: &mut Cx, rect: Rect, add: impl FnOnce(&mut Ui, &mut Cx)) -> f32 {
    let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    right.spacing_mut().item_spacing = Vec2::splat(GAP);
    add(&mut right, cx);
    let used = right.min_rect().width();
    if used > 0.0 { used + GAP } else { 0.0 }
}

pub fn header(ui: &mut Ui, cx: &mut Cx, title: &str, sub: &str, right: impl FnOnce(&mut Ui, &mut Cx)) {
    let rect = take(ui, ui.available_width(), HEADER_HEIGHT);
    let used = right_side(ui, cx, rect, right);
    titles(ui, cx, rect, title, sub, used);
}

pub fn back_header(ui: &mut Ui, cx: &mut Cx, title: &str, sub: &str) -> bool {
    back_header_with(ui, cx, title, sub, |_, _| {})
}

pub fn back_header_with(ui: &mut Ui, cx: &mut Cx, title: &str, sub: &str, right: impl FnOnce(&mut Ui, &mut Cx)) -> bool {
    let rect = take(ui, ui.available_width(), HEADER_HEIGHT);
    let back = Rect::from_min_size(rect.min, Vec2::splat(HEADER_HEIGHT));
    pressable(ui, cx.theme, back, BUTTON_ROUND);
    icon(ui, back.center(), icon::BACK, 22.0, cx.theme.fg);
    cx.mark("Back", back);
    let used = right_side(ui, cx, rect, right);
    titles(ui, cx, rect.with_min_x(back.right() + 12.0), title, sub, used);
    cx.clicked(back)
}

fn titles(ui: &Ui, cx: &Cx, rect: Rect, title: &str, sub: &str, used: f32) {
    let width = rect.width() - used;
    let at = bold(ui, rect.left_center(), Align2::LEFT_CENTER, title, TITLE, cx.theme.fg, width);
    let left = at.width() + 10.0;
    if width - left > 24.0 {
        text(ui, Pos2::new(rect.left() + left, at.bottom() - 4.0), Align2::LEFT_BOTTOM, sub, 13.0, cx.theme.muted, width - left);
    }
}

/// Small muted text in the layout, as wide as it is, like "8s".
pub fn note(ui: &mut Ui, cx: &mut Cx, label: &str) {
    let galley = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), ui.available_width().min(160.0), FontId::proportional(SMALL));
    let rect = take(ui, galley.size().x, 16.0);
    ui.painter().galley(Align2::LEFT_CENTER.anchor_size(rect.left_center(), galley.size()).min, galley, cx.theme.muted);
}

/// Muted text where a list would be.
pub fn empty(ui: &mut Ui, cx: &mut Cx, label: &str) {
    let rect = take(ui, ui.available_width(), 24.0);
    text(ui, rect.left_center(), Align2::LEFT_CENTER, label, TEXT, cx.theme.muted, rect.width());
}

/// A row with a title, a muted line under it, `right` on its right, and a dot of `dot`'s color on its left, like an add-on's status.
pub fn dot_row(ui: &mut Ui, cx: &mut Cx, dot: Color32, title: &str, sub: &str, right: impl FnOnce(&mut Ui, &mut Cx)) {
    let rect = take(ui, ui.available_width(), ROW_HEIGHT);
    row_in(ui, cx, rect, 32.0, title, sub, right);
    ui.painter().circle_filled(rect.left_center() + Vec2::new(17.0, 0.0), 4.5, dot);
}

pub fn initial_row(ui: &mut Ui, cx: &mut Cx, title: &str, sub: &str, right: impl FnOnce(&mut Ui, &mut Cx)) {
    let rect = take(ui, ui.available_width(), ROW_HEIGHT);
    row_in(ui, cx, rect, 58.0, title, sub, right);
    initial(ui, rect.left_center() + Vec2::new(30.0, 0.0), 18.0, title);
}

pub fn initial(ui: &Ui, center: Pos2, radius: f32, name: &str) {
    const COLORS: [[u8; 3]; 6] = [[0x9d, 0xe9, 0xd8], [0xc4, 0xc2, 0xff], [0xff, 0xcf, 0xa0], [0xff, 0xbd, 0xd9], [0xff, 0xec, 0xa1], [0xa9, 0xdc, 0xff]];
    let [r, g, b] = COLORS[name.bytes().map(usize::from).sum::<usize>() % COLORS.len()];
    ui.painter().circle_filled(center, radius, Color32::from_rgb(r, g, b));
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).into_iter().flat_map(char::to_uppercase).collect();
    bold(ui, center, Align2::CENTER_CENTER, &letter, radius * 0.9, Color32::from_rgb(16, 22, 36), radius * 2.0);
}

pub fn row_in(ui: &mut Ui, cx: &mut Cx, rect: Rect, indent: f32, title: &str, sub: &str, right: impl FnOnce(&mut Ui, &mut Cx)) {
    cx.mark(title, rect);
    well(ui, cx.theme, rect);
    let used = right_side(ui, cx, rect.shrink2(Vec2::new(14.0, 6.0)), right);
    let width = rect.width() - indent - 14.0 - used;
    bold(ui, rect.left_center() + Vec2::new(indent, 1.0), Align2::LEFT_BOTTOM, title, TEXT, cx.theme.fg, width);
    text(ui, rect.left_center() + Vec2::new(indent, 3.0), Align2::LEFT_TOP, sub, SMALL, cx.theme.muted, width);
}

/// A one-line row, highlighted when `on`, with muted text on its right. Returns whether it was
/// pressed.
pub fn line(ui: &mut Ui, cx: &mut Cx, label: &str, right: &str, on: bool) -> bool {
    let rect = take(ui, ui.available_width(), LINE_HEIGHT);
    line_in(ui, cx, rect, label, right, on)
}

/// `items` side by side in two columns, in a row `height` tall.
pub fn halves<T>(ui: &mut Ui, cx: &mut Cx, height: f32, items: &[T], mut card: impl FnMut(&mut Ui, &mut Cx, Rect, &T)) {
    for (item, rect) in items.iter().zip(columns::<2>(ui, height)) {
        card(ui, cx, rect, item);
    }
}

pub fn split<const N: usize>(rect: Rect) -> [Rect; N] {
    let width = (rect.width() - (N - 1) as f32 * GAP) / N as f32;
    std::array::from_fn(|i| Rect::from_min_size(rect.min + Vec2::new(i as f32 * (width + GAP), 0.0), Vec2::new(width, rect.height())))
}

pub fn columns<const N: usize>(ui: &mut Ui, height: f32) -> [Rect; N] {
    split(take(ui, ui.available_width(), height))
}

pub fn line_in(ui: &Ui, cx: &mut Cx, rect: Rect, label: &str, right: &str, on: bool) -> bool {
    choice(ui, cx, rect, label, on, |ui, cx| {
        if right.is_empty() {
            return 0.0;
        }
        text(ui, rect.right_center() - Vec2::new(14.0, 0.0), Align2::RIGHT_CENTER, right, SMALL, cx.theme.muted, 90.0).width() + GAP
    })
}

pub fn graph(ui: &Ui, rect: Rect, values: impl Iterator<Item = f64>, span: usize, color: Color32) {
    let step = rect.width() / span.saturating_sub(1).max(1) as f32;
    let points = values.enumerate().map(|(i, value)| Pos2::new(rect.left() + step * i as f32, rect.bottom() - rect.height() * value as f32)).collect();
    ui.painter().add(Shape::line(points, Stroke::new(2.0_f32, color)));
}

pub fn choice(ui: &Ui, cx: &mut Cx, rect: Rect, label: &str, on: bool, right: impl FnOnce(&Ui, &Cx) -> f32) -> bool {
    let theme = cx.theme;
    if on {
        lit(ui, theme, rect, TILE_ROUND, theme.primary);
    } else {
        well(ui, theme, rect);
    }
    let used = right(ui, cx);
    text(ui, rect.left_center() + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, label, TEXT, theme.fg, rect.width() - 28.0 - used);
    cx.mark(label, rect);
    cx.clicked(rect)
}

const BUTTON_ROUND: f32 = TILE_ROUND;

pub fn button(ui: &mut Ui, cx: &mut Cx, label: &str, width: f32) -> bool {
    let rect = take(ui, width, HEADER_HEIGHT);
    pressable(ui, cx.theme, rect, BUTTON_ROUND);
    text(ui, rect.center(), Align2::CENTER_CENTER, label, 14.0, cx.theme.fg, rect.width() - 12.0);
    cx.mark(label, rect);
    cx.clicked(rect)
}

pub fn tab(ui: &mut Ui, cx: &mut Cx, label: &str, on: bool) -> bool {
    let width = egui::WidgetText::from(label).into_galley(ui, None, f32::INFINITY, FontId::proportional(SMALL)).size().x + 20.0;
    let rect = take(ui, width, HEADER_HEIGHT);
    if on {
        lit(ui, cx.theme, rect, BUTTON_ROUND, cx.theme.primary);
    } else {
        pressable(ui, cx.theme, rect, BUTTON_ROUND);
    }
    text(ui, rect.center(), Align2::CENTER_CENTER, label, SMALL, cx.theme.fg, f32::INFINITY);
    cx.mark(label, rect);
    cx.clicked(rect)
}

pub fn tabs<const N: usize>(ui: &mut Ui, cx: &mut Cx, labels: &[&str; N], current: usize) -> Option<usize> {
    let area = take(ui, ui.available_width(), HEADER_HEIGHT);
    well(ui, cx.theme, area);
    let mut picked = None;
    for (i, (label, rect)) in labels.iter().zip(split::<N>(area)).enumerate() {
        let on = i == current;
        if on {
            lit(ui, cx.theme, rect, TILE_ROUND, cx.theme.primary);
        }
        bold(ui, rect.center(), Align2::CENTER_CENTER, label, TEXT, if on { cx.theme.fg } else { cx.theme.muted }, rect.width() - 20.0);
        cx.mark(label, rect);
        if cx.clicked(rect) && !on {
            picked = Some(i);
        }
    }
    picked
}

pub fn icon_button(ui: &mut Ui, cx: &mut Cx, name: &str, symbol: &str, label: &str, max: f32) -> bool {
    let galley = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), max, FontId::proportional(14.0));
    let indent = if symbol.is_empty() { 16.0 } else { 38.0 };
    let width = if label.is_empty() { HEADER_HEIGHT } else { galley.size().x + indent + 12.0 };
    let rect = take(ui, width, HEADER_HEIGHT);
    pressable(ui, cx.theme, rect, BUTTON_ROUND);
    icon(ui, rect.left_center() + Vec2::new(21.0, 0.0), symbol, 20.0, cx.theme.fg);
    ui.painter().galley(Align2::LEFT_CENTER.anchor_size(rect.left_center() + Vec2::new(indent, 0.0), galley.size()).min, galley, cx.theme.fg);
    cx.mark(name, rect);
    cx.clicked(rect)
}

pub fn switch_in(ui: &mut Ui, cx: &mut Cx, rect: Rect, title: &str, sub: &str, on: bool) -> bool {
    let theme = cx.theme;
    row_in(ui, cx, rect, 14.0, title, sub, |ui, _| {
        let track = take(ui, 58.0, 32.0);
        let (fill, knob) = if on { (theme.primary.gamma_multiply(0.75), track.right() - 16.0) } else { (theme.raised, track.left() + 16.0) };
        ui.painter().rect_filled(track, PILL, fill);
        ui.painter().circle_filled(Pos2::new(knob, track.center().y), 12.0, Color32::WHITE);
    });
    cx.clicked(rect)
}

pub const TRACK_END: f32 = 24.0;

pub fn track_level(rect: Rect, x: f32) -> f64 {
    f64::from(((x - rect.left() - TRACK_END) / (rect.width() - 2.0 * TRACK_END)).clamp(0.0, 1.0))
}

pub fn track(ui: &Ui, cx: &Cx, rect: Rect, y: f32, level: f64) {
    let (left, right) = (rect.left() + TRACK_END, rect.right() - TRACK_END);
    let x = left + (right - left) * level.clamp(0.0, 1.0) as f32;
    let line = |from: f32, to: f32| Rect::from_min_max(Pos2::new(from, y - 5.0), Pos2::new(to, y + 5.0));
    ui.painter().rect_filled(line(left - 10.0, right + 10.0), PILL, Color32::from_black_alpha(110));
    ui.painter().rect_filled(line(left - 10.0, x), PILL, cx.theme.secondary);
    ui.painter().circle_filled(Pos2::new(x, y), 11.0, Color32::WHITE);
}

pub fn action(ui: &Ui, cx: &mut Cx, rect: Rect, label: &str, hint: &str, on: bool, enabled: bool) -> bool {
    let theme = cx.theme;
    if on {
        lit(ui, theme, rect, TILE_ROUND, theme.primary);
    } else if enabled {
        pressable(ui, theme, rect, TILE_ROUND);
    } else {
        well(ui, theme, rect);
    }
    two_lines(ui, theme, rect, label, hint, if enabled { theme.fg } else { theme.muted });
    cx.mark(label, rect);
    enabled && cx.clicked(rect)
}

#[allow(clippy::too_many_arguments)]
pub fn hold_action(ui: &Ui, cx: &mut Cx, rect: Rect, label: &str, hint: &str, color: Color32, length: std::time::Duration, wait: u64) -> bool {
    let theme = cx.theme;
    let held = wait == 0 && cx.held(ui, rect, true).is_some();
    let (progress, fired) = cx.hold(label, held, length);
    ui.painter().rect_filled(rect, TILE_ROUND, color.gamma_multiply(if wait > 0 { 0.10 } else { 0.28 }));
    if progress > 0.0 {
        let filled = rect.with_max_x(rect.left() + rect.width() * progress);
        ui.painter().with_clip_rect(filled).rect_filled(rect, TILE_ROUND, color.gamma_multiply(0.55));
    }
    let ready = format!("Ready in {}", duration::seconds(wait));
    two_lines(ui, theme, rect, if wait > 0 { &ready } else if progress > 0.0 { "Keep holding" } else { label }, hint, if wait > 0 { theme.muted } else { theme.fg });
    cx.mark(label, rect);
    if wait == 0 {
        cx.pressable(rect);
    }
    if fired {
        cx.forget_press();
    }
    fired
}

fn two_lines(ui: &Ui, theme: &Theme, rect: Rect, label: &str, hint: &str, color: Color32) {
    let up = if hint.is_empty() { 0.0 } else { 9.0 };
    bold(ui, rect.center() - Vec2::new(0.0, up), Align2::CENTER_CENTER, label, 17.0, color, rect.width() - 20.0);
    text(ui, rect.center() + Vec2::new(0.0, 13.0), Align2::CENTER_CENTER, hint, SMALL, theme.muted, rect.width() - 20.0);
}

pub fn fader(ui: &mut Ui, cx: &mut Cx, name: &str, value: f32, range: std::ops::RangeInclusive<f32>, step: f32, show: impl Fn(f32) -> String) -> Option<f32> {
    let rect = take(ui, ui.available_width(), FADER_HEIGHT);
    fader_in(ui, cx, rect, name, value, range, step, show)
}

#[allow(clippy::too_many_arguments)]
pub fn fader_in(ui: &Ui, cx: &mut Cx, rect: Rect, name: &str, value: f32, range: std::ops::RangeInclusive<f32>, step: f32, show: impl Fn(f32) -> String) -> Option<f32> {
    let (least, most) = (*range.start(), *range.end());
    let at = |level: f64| ((least + (most - least) * level as f32) / step).round() * step;
    let held = cx.held(ui, rect, false).filter(|_| !cx.scrolling()).map(|pos| track_level(rect, pos.x));
    let picked = match held {
        Some(level) => {
            cx.drag(name, level, 0.0);
            None
        }
        None => cx.dropped(name).filter(|_| !cx.scrolling()).map(at)
    };
    let shown = held.map(at).or(picked).unwrap_or(value);
    well(ui, cx.theme, rect);
    let amount = bold(ui, rect.right_top() + Vec2::new(-14.0, 10.0), Align2::RIGHT_TOP, &show(shown), TEXT, cx.theme.fg, 100.0);
    text(ui, rect.left_top() + Vec2::new(14.0, 10.0), Align2::LEFT_TOP, name, TEXT, cx.theme.fg, amount.left() - GAP - rect.left() - 14.0);
    track(ui, cx, rect, rect.bottom() - 22.0, f64::from((shown - least) / (most - least).max(f32::EPSILON)));
    cx.mark(name, rect);
    cx.pressable(rect);
    cx.slider(rect);
    picked
}

/// A thin bar in `rect`, filled to `level`, 0–1.
pub fn bar(ui: &Ui, cx: &Cx, rect: Rect, level: f64, color: Color32) {
    ui.painter().rect_filled(rect, PILL, cx.theme.line);
    let mut fill = rect;
    fill.set_width(rect.width() * level.clamp(0.0, 1.0) as f32);
    ui.painter().rect_filled(fill, PILL, color);
}

/// Where a `scroll_list` is, kept by its page across frames.
#[derive(Default)]
pub struct Scroll {
    offset: f32,
    grab: Option<(f32, f32)>,
    dragging: bool
}

/// A press that moves this far on a list scrolls it instead of clicking.
const SCROLL_SLOP: f32 = 18.0;

impl Scroll {
    pub fn at(offset: f32) -> Self {
        Self { offset, ..Self::default() }
    }
}

fn drag_scroll(ui: &Ui, cx: &mut Cx, scroll: &mut Scroll, area: Rect, max: f32, along: impl Fn(Pos2) -> f32) {
    match cx.held(ui, area, false).filter(|_| max > 0.0 && !cx.sliding()) {
        Some(pos) => {
            let (from, offset) = *scroll.grab.get_or_insert((along(pos), scroll.offset));
            scroll.dragging |= (along(pos) - from).abs() > SCROLL_SLOP;
            if scroll.dragging {
                scroll.offset = offset + from - along(pos);
                cx.cancel_click();
            }
        }
        None => {
            scroll.grab = None;
            scroll.dragging = false;
        }
    }
    let turned = ui.input(wheel);
    if turned != 0.0 && hovered(ui, area) {
        scroll.offset -= turned;
    }
    // Clamped every frame: the list may have got shorter.
    scroll.offset = scroll.offset.clamp(0.0, max);
}

pub fn scroll_row(ui: &mut Ui, cx: &mut Cx, scroll: &mut Scroll, chips: &[(&str, bool)]) -> Option<usize> {
    let area = take(ui, ui.available_width(), LINE_HEIGHT);
    let widths: Vec<f32> = chips.iter().map(|(label, _)| egui::WidgetText::from(*label).into_galley(ui, None, f32::INFINITY, FontId::proportional(TEXT)).size().x + 30.0).collect();
    let content = widths.iter().map(|width| width + GAP).sum::<f32>() - GAP;
    drag_scroll(ui, cx, scroll, area, (content - area.width()).max(0.0), |pos| pos.x);
    let mut row = ui.new_child(UiBuilder::new().max_rect(area));
    row.set_clip_rect(area.expand(4.0).intersect(ui.clip_rect()));
    let clip = cx.clip.replace(area);
    let mut x = area.left() - scroll.offset;
    let mut picked = None;
    for (i, ((label, on), width)) in chips.iter().zip(&widths).enumerate() {
        if line_in(&row, cx, Rect::from_min_size(Pos2::new(x, area.top()), Vec2::new(*width, area.height())), label, "", *on) {
            picked = Some(i);
        }
        x += width + GAP;
    }
    cx.clip = clip;
    picked
}

pub fn battery_row(ui: &mut Ui, cx: &mut Cx, scroll: &mut Scroll, area: Rect, batteries: &[&Battery]) {
    let content = battery_row_width(batteries.len());
    drag_scroll(ui, cx, scroll, area, (content - area.width()).max(0.0), |pos| pos.x);
    let mut row = ui.new_child(UiBuilder::new().max_rect(area));
    row.set_clip_rect(area.intersect(ui.clip_rect()));
    for (i, battery) in batteries.iter().enumerate() {
        let left = area.left() - scroll.offset + i as f32 * (BATTERY_WIDTH + GAP);
        let rect = Rect::from_min_size(Pos2::new(left, area.top()), Vec2::new(BATTERY_WIDTH, area.height()));
        battery_icon(&row, rect.center_top() + Vec2::new(0.0, 15.0), battery, 28.0, cx.theme.fg);
        let level_bar = Rect::from_center_size(rect.center_bottom() - Vec2::new(0.0, 19.0), Vec2::new(BATTERY_WIDTH, 5.0));
        let level = battery.level.unwrap_or(0.0);
        let amount = battery.level.map_or_else(|| "–".to_owned(), |level| format!("{} %", (level * 100.0).round()));
        bar(&row, cx, level_bar, level, battery_color(cx.theme, level));
        text(&row, rect.center_bottom() - Vec2::new(0.0, 7.0), Align2::CENTER_CENTER, &amount, 11.5, cx.theme.fg, BATTERY_WIDTH);
        cx.mark(&format!("{} battery", battery.name), rect);
    }
}

const BATTERY_WIDTH: f32 = 36.0;

pub fn battery_row_width(count: usize) -> f32 {
    (count as f32 * (BATTERY_WIDTH + GAP) - GAP).max(0.0)
}

/// One row per item, as tall as `height` says, in the rest of the page, dragged up and down to
/// scroll, with a thin bar on the right while it doesn't all fit.
pub fn scroll_list<T>(ui: &mut Ui, cx: &mut Cx, scroll: &mut Scroll, items: &[T], height: impl Fn(&T) -> f32, empty_label: &str, mut each: impl FnMut(&mut Ui, &mut Cx, &T)) {
    if items.is_empty() {
        return empty(ui, cx, empty_label);
    }
    let area = take(ui, ui.available_width(), ui.available_height());
    let content = items.iter().map(|item| height(item) + LIST_GAP).sum::<f32>() - LIST_GAP;
    let max = (content - area.height()).max(0.0);
    drag_scroll(ui, cx, scroll, area, max, |pos| pos.y);

    let bar = if max > 0.0 { 12.0 } else { 0.0 };
    let rows = Rect::from_min_size(area.min - Vec2::new(0.0, scroll.offset), Vec2::new(area.width() - bar, content));
    let mut list = ui.new_child(UiBuilder::new().max_rect(rows).layout(Layout::top_down(Align::Min)));
    list.set_clip_rect(area.expand(2.0).intersect(ui.clip_rect()));
    list.spacing_mut().item_spacing.y = LIST_GAP;
    cx.clip = Some(area);
    for item in items {
        each(&mut list, cx, item);
    }
    cx.clip = None;
    if max > 0.0 {
        let track = Rect::from_min_max(Pos2::new(area.right() - 4.0, area.top()), area.right_bottom());
        let thumb = (area.height() * area.height() / content).max(16.0);
        let top = track.top() + (track.height() - thumb) * scroll.offset / max;
        ui.painter().rect_filled(track, PILL, cx.theme.line);
        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(track.left(), top), Vec2::new(track.width(), thumb)), PILL, cx.theme.muted);
    }
}

/// A section's title in a list: small and muted, at the bottom of `height`, so the room above it
/// sets the section apart.
pub fn section(ui: &mut Ui, cx: &mut Cx, title: &str, height: f32) {
    let rect = take(ui, ui.available_width(), height);
    text(ui, rect.left_bottom() + Vec2::new(4.0, -2.0), Align2::LEFT_BOTTOM, title, SMALL, cx.theme.muted, rect.width() - 8.0);
}

/// A ring filled clockwise from the top to `level`, 0–1, with the percent in it.
pub fn ring(ui: &mut Ui, cx: &mut Cx, level: f64, color: Color32) {
    let rect = take(ui, 34.0, 34.0);
    arc(ui, cx, rect.center(), 14.0, 4.0, level, color);
    text(ui, rect.center(), Align2::CENTER_CENTER, &format!("{}", (level * 100.0).round()), 10.0, cx.theme.fg, rect.width());
}

pub fn toy_rings(ui: &mut Ui, cx: &Cx, toy: &ToyRow, number: Option<f64>) {
    let theme = cx.theme;
    let rect = take(ui, 38.0, 38.0);
    arc(ui, cx, rect.center(), 17.0, 3.0, toy.level, if toy.touched { theme.hot } else { theme.secondary });
    if let Some(battery) = toy.battery {
        arc(ui, cx, rect.center(), 12.0, 2.5, battery, if battery < LOW_BATTERY { theme.hot } else { theme.ok });
    }
    if let Some(number) = number {
        bold(ui, rect.center(), Align2::CENTER_CENTER, &format!("{}", (number * 100.0).round()), 9.5, theme.fg, rect.width());
    }
}

pub const LOW_BATTERY: f64 = 0.25;

pub fn battery_color(theme: &Theme, level: f64) -> Color32 {
    if level < LOW_BATTERY { theme.hot } else { theme.ok }
}

pub fn battery_icon(ui: &Ui, center: Pos2, battery: &Battery, size: f32, color: Color32) {
    if battery.icon.as_ref().is_some_and(|path| pictures::file(ui, center, size, path)) {
        return;
    }
    match battery.kind {
        BatteryKind::Headset => {
            pictures::headset(ui, center, size, color);
        }
        BatteryKind::Toy => toy_icon(ui, center, &battery.name, size, color),
        BatteryKind::Controller => icon(ui, center, icon::CONTROLLER, size * 0.8, color),
        BatteryKind::Tracker => icon(ui, center, icon::TRACKER, size * 0.8, color)
    }
}

pub fn toy_icon(ui: &Ui, center: Pos2, name: &str, size: f32, color: Color32) {
    if !pictures::toy(ui, center, size, color, name) {
        icon(ui, center, icon::TOY, size * 0.8, color);
    }
}

pub fn arc(ui: &Ui, cx: &Cx, center: Pos2, radius: f32, stroke: f32, level: f64, color: Color32) {
    ui.painter().circle_stroke(center, radius, egui::Stroke::new(stroke, cx.theme.line));
    let level = level.clamp(0.0, 1.0) as f32;
    if level > 0.0 {
        let steps = (48.0 * level).ceil().max(2.0) as usize;
        let points = (0..=steps)
            .map(|i| {
                let angle = std::f32::consts::TAU * level * i as f32 / steps as f32 - std::f32::consts::FRAC_PI_2;
                center + Vec2::new(angle.cos(), angle.sin()) * radius
            })
            .collect();
        ui.painter().add(egui::Shape::line(points, egui::Stroke::new(stroke, color)));
    }
}

/// "8s", "2m", "1h": how long ago `at`, in Unix ms.
pub fn ago(at: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let seconds = now.saturating_sub(at) / 1000;
    match seconds {
        0..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m", seconds / 60),
        _ => format!("{}h", seconds / 3600)
    }
}

/// "Sam turned on Ears".
pub fn entry_text(entry: &Entry) -> String {
    format!("{} {}", entry.who, entry.what)
}
