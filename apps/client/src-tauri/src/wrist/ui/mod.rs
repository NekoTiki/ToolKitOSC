//! What the panel shows, in egui: three panes, the current page on top, the bar under it with a
//! button per page and Stop, then the strip. Once everything is stopped, the whole bar is the
//! button that resumes, after a hold. Pages (see `pages`) stack the shared widgets (see `widgets`)
//! with egui's layout; colors and sizes come from `theme`.
mod hud;
mod pages;
mod pictures;
pub mod theme;
mod widgets;

use std::time::{Duration, Instant};

use egui::{Align, Align2, Layout, Pos2, Rect, Stroke, UiBuilder, Vec2};

use super::protocol::{Battery, State, ToApp};
pub use hud::{Hud, HUD_SIZE};
pub use theme::SIZE;
use theme::{Theme, BAR_HEIGHT, GAP, MARGIN, PANE, PANE_ROUND, SPACE, STRIP_HEIGHT, TILE_ROUND};

/// Resume takes a hold, so a stray poke can't undo a Stop.
const RESUME_HOLD: Duration = Duration::from_millis(1500);
const WHEEL_QUIET: Duration = Duration::from_millis(300);

/// What a page gets besides the state: the theme, and where it puts what was pressed.
pub struct Cx<'a> {
    pub theme: &'a Theme,
    pub actions: Vec<ToApp>,
    pub floating: bool,
    pub place: Option<Place>,
    /// Draw again soon: a hold is filling.
    pub again: bool,
    pub clip: Option<Rect>,
    touch: &'a mut Touch
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Wrist,
    Here
}

/// What's held or dragged, across frames.
#[derive(Default)]
struct Touch {
    /// What's being held, since when, and whether it already fired.
    hold: Option<(String, Instant, bool)>,
    /// The level last sent for what's being dragged.
    dragging: Option<(String, f64)>,
    /// Where the press now held began.
    origin: Option<Pos2>,
    /// It scrolled something, so letting go isn't a click.
    scrolled: bool,
    pointer: Option<Pos2>,
    over: Option<Rect>,
    over_clip: Option<Rect>,
    over_shape: Option<Vec<Pos2>>,
    sliders: Vec<Rect>,
    last_sliders: Vec<Rect>,
    last_over: Option<Rect>,
    wheel_at: Option<Instant>,
    buzz: bool,
    /// A press that ended this frame: where it began and where it ended.
    click: Option<(Pos2, Pos2)>,
    /// Where each labelled widget was drawn last frame, for tests to press it by name.
    #[cfg(test)]
    rects: Vec<(String, Rect)>
}

impl Cx<'_> {
    /// Fills a hold on `key` while `down`. Returns how far it is, 0–1, and true the moment it
    /// completes.
    pub fn hold(&mut self, key: &str, down: bool, length: Duration) -> (f32, bool) {
        let hold = &mut self.touch.hold;
        if !down {
            if hold.as_ref().is_some_and(|(held, _, _)| held == key) {
                *hold = None;
            }
            return (0.0, false);
        }
        let (_, start, fired) = match hold {
            Some(hold) if hold.0 == key => hold,
            hold => hold.insert((key.to_owned(), Instant::now(), false))
        };
        let progress = (start.elapsed().as_secs_f32() / length.as_secs_f32()).min(1.0);
        let now = progress >= 1.0 && !*fired;
        *fired |= now;
        self.again |= progress < 1.0;
        (progress, now)
    }

    /// `key` dragged to `level`, 0–1: whether it goes out now. Once it moved `step` since the last
    /// one sent, and always at the ends, so a drag can reach 0 and 100 %.
    pub fn drag(&mut self, key: &str, level: f64, step: f64) -> bool {
        let sent = self.touch.dragging.as_ref().filter(|(dragged, _)| dragged == key).map(|(_, sent)| *sent);
        let moved = sent.map_or(true, |sent| (sent - level).abs() >= step || ((level == 0.0 || level == 1.0) && sent != level));
        if moved {
            self.touch.dragging = Some((key.to_owned(), level));
        }
        moved
    }

    pub fn dropped(&mut self, key: &str) -> Option<f64> {
        if self.touch.dragging.as_ref().is_some_and(|(dragged, _)| dragged == key) {
            return self.touch.dragging.take().map(|(_, level)| level);
        }
        None
    }

    /// Clicked this frame on `rect`: pressed and let go on it, with no scroll in between.
    pub fn clicked(&mut self, rect: Rect) -> bool {
        self.pressable(rect);
        let rect = self.clip.map_or(rect, |clip| clip.intersect(rect));
        self.touch.click.is_some_and(|(from, to)| rect.contains(from) && rect.contains(to))
    }

    pub fn pressable(&mut self, rect: Rect) {
        if self.touch.pointer.is_some_and(|pos| rect.contains(pos) && self.clip.map_or(true, |clip| clip.contains(pos))) {
            self.touch.over = Some(rect);
            self.touch.over_clip = self.clip;
            self.touch.over_shape = None;
        }
    }

    pub fn clicked_shape(&mut self, outline: &[Pos2], inside: impl Fn(Pos2) -> bool) -> bool {
        if self.touch.pointer.is_some_and(&inside) {
            self.touch.over = Some(Rect::from_points(outline));
            self.touch.over_clip = None;
            self.touch.over_shape = Some(outline.to_vec());
        }
        self.touch.click.is_some_and(|(from, to)| inside(from) && inside(to))
    }

    pub fn pointer(&self) -> Option<Pos2> {
        self.touch.pointer
    }

    /// The press held now scrolled something, so letting go isn't a click.
    pub fn cancel_click(&mut self) {
        self.touch.scrolled = true;
    }

    pub fn scrolling(&self) -> bool {
        self.touch.scrolled
    }

    pub fn slider(&mut self, rect: Rect) {
        self.touch.sliders.push(self.clip.map_or(rect, |clip| clip.intersect(rect)));
    }

    pub fn sliding(&self) -> bool {
        self.touch.origin.is_some_and(|origin| self.touch.last_sliders.iter().any(|rect| rect.contains(origin)))
    }

    /// Where the pointer holds down a press that began on `rect`, so a hold or a drag never picks
    /// up a press from somewhere else. With `inside`, only while it's still on `rect`: sliding off
    /// a hold lets go of it, while a drag goes on wherever the pointer goes.
    pub fn held(&self, ui: &egui::Ui, rect: Rect, inside: bool) -> Option<Pos2> {
        if !self.touch.origin.is_some_and(|origin| rect.contains(origin) && self.clip.map_or(true, |clip| clip.contains(origin))) {
            return None;
        }
        ui.input(|i| i.pointer.interact_pos().filter(|pos| i.pointer.primary_down() && (!inside || rect.contains(*pos))))
    }

    /// Forgets the press held now, so nothing that appears under it picks it up.
    pub fn forget_press(&mut self) {
        self.touch.origin = None;
    }

    /// Notes where `label` was drawn, for the tests.
    pub fn mark(&mut self, _label: &str, _rect: Rect) {
        #[cfg(test)]
        self.touch.rects.push((_label.to_owned(), _rect));
    }
}

/// What a render thread draws (see `crate::wrist::render`): the panel or the HUD.
pub trait View {
    /// The layout size in points.
    const SIZE: Vec2;
    fn set_state(&mut self, state: State);
    fn set_batteries(&mut self, _batteries: Vec<Battery>) {}
    fn take_buzz(&mut self) -> bool {
        false
    }
    fn set_floating(&mut self, _floating: bool) {}
    fn take_place(&mut self) -> Option<Place> {
        None
    }
    /// Draws it. Returns what was pressed, and whether to draw again soon.
    fn show(&mut self, ctx: &egui::Context) -> (Vec<ToApp>, bool);
}

impl View for Panel {
    const SIZE: Vec2 = SIZE;

    fn set_state(&mut self, state: State) {
        Panel::set_state(self, state);
    }

    fn set_batteries(&mut self, batteries: Vec<Battery>) {
        self.vr_batteries = batteries;
        self.merge_batteries();
    }

    fn take_buzz(&mut self) -> bool {
        std::mem::take(&mut self.touch.buzz)
    }

    fn set_floating(&mut self, floating: bool) {
        self.floating = floating;
    }

    fn take_place(&mut self) -> Option<Place> {
        self.place.take()
    }

    fn show(&mut self, ctx: &egui::Context) -> (Vec<ToApp>, bool) {
        Panel::show(self, ctx)
    }
}

impl View for Hud {
    const SIZE: Vec2 = HUD_SIZE;

    fn set_state(&mut self, state: State) {
        Hud::set_state(self, state);
    }

    fn show(&mut self, ctx: &egui::Context) -> (Vec<ToApp>, bool) {
        Hud::show(self, ctx)
    }
}

pub fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts());
    ctx.global_style_mut(|style| style.animation_time = 0.0);
    ctx
}

pub struct Panel {
    state: State,
    toy_batteries: Vec<Battery>,
    vr_batteries: Vec<Battery>,
    strip: Vec<Battery>,
    theme: Theme,
    pages: Vec<Box<dyn pages::Page>>,
    page: usize,
    touch: Touch,
    floating: bool,
    place: Option<Place>,
    battery_scroll: widgets::Scroll
}

impl Default for Panel {
    fn default() -> Self {
        Self { state: State::default(), toy_batteries: Vec::new(), vr_batteries: Vec::new(), strip: Vec::new(), theme: Theme::default(), pages: pages::all(), page: 0, touch: Touch::default(), floating: false, place: None, battery_scroll: Default::default() }
    }
}

impl Panel {
    pub fn set_state(&mut self, mut state: State) {
        if state.theme != self.state.theme {
            self.theme = Theme::new(&state.theme);
        }
        self.theme.glass = state.panel.opacity;
        self.toy_batteries = std::mem::take(&mut state.batteries);
        self.state = state;
        self.merge_batteries();
    }

    fn merge_batteries(&mut self) {
        let mut all: Vec<Battery> = self.toy_batteries.iter().chain(&self.vr_batteries).cloned().collect();
        all.sort_by(|a, b| a.level.unwrap_or(f64::MAX).total_cmp(&b.level.unwrap_or(f64::MAX)).then_with(|| a.name.cmp(&b.name)));
        if !all.is_empty() {
            self.strip.clone_from(&all);
        }
        self.state.batteries = all;
    }

    /// Draws the panel. Returns what was pressed, and whether it needs to draw again soon (a hold
    /// is filling).
    pub fn show(&mut self, ctx: &egui::Context) -> (Vec<ToApp>, bool) {
        #[cfg(test)]
        self.touch.rects.clear();
        let Self { state, theme, pages, page, touch, floating, place, battery_scroll, strip: strip_shown, .. } = self;
        if !pages[*page].shown(state) {
            pages[*page].leave();
            *page = 0;
        }
        // Things act when you let go of them, so a poke that slides off cancels; Stop and holds
        // read the pointer themselves.
        touch.click = None;
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } = event {
                    if *pressed {
                        touch.origin = Some(*pos);
                        touch.scrolled = false;
                    } else {
                        touch.click = touch.origin.take().filter(|_| !touch.scrolled).map(|from| (from, *pos));
                    }
                }
            }
        });
        touch.pointer = ctx.input(|i| i.pointer.hover_pos());
        if ctx.input(|i| widgets::wheel(i) != 0.0) {
            touch.wheel_at = Some(Instant::now());
        }
        touch.over = None;
        touch.over_shape = None;
        touch.last_sliders = std::mem::take(&mut touch.sliders);
        let mut cx = Cx { theme, actions: Vec::new(), floating: *floating, place: None, again: false, clip: None, touch };
        ctx.root_ui(|root| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(root, |ui| {
                let below = |above: Rect, height: f32| Rect::from_min_size(above.left_bottom() + Vec2::new(0.0, SPACE), Vec2::new(PANE.x, height));
                let card = Rect::from_min_size(Pos2::ZERO, PANE);
                let bar_card = below(card, BAR_HEIGHT);
                let strip_card = Rect::from_min_size(bar_card.left_bottom(), Vec2::new(PANE.x, STRIP_HEIGHT)).shrink2(Vec2::new(STRIP_INSET, 0.0));
                for rect in [card, bar_card] {
                    widgets::pane(ui, theme, rect, PANE_ROUND);
                }
                if state.paused {
                    resume(ui, &mut cx, bar_card);
                } else if let Some(picked) = bar(ui, &mut cx, bar_card, pages, *page, state) {
                    pages[*page].leave();
                    *page = picked;
                }
                strip(ui, &mut cx, strip_card, !state.batteries.is_empty(), strip_shown, battery_scroll);
                let main = card.shrink(MARGIN);
                let mut ui = ui.new_child(UiBuilder::new().max_rect(main).layout(Layout::top_down(Align::Min)));
                // A little past the page, so the outlines on its edges aren't cut in half.
                ui.set_clip_rect(main.expand(10.0));
                ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                pages[*page].show(&mut ui, state, &mut cx);
                let down = ui.input(|i| i.pointer.primary_down());
                let over = cx.touch.over;
                if let Some(rect) = over {
                    let round = if rect.width() > PANE.x - 2.0 * MARGIN { PANE_ROUND } else { TILE_ROUND.min(rect.height() / 2.0) };
                    let clip = cx.touch.over_clip.map_or(Rect::EVERYTHING, |clip| clip.expand(4.0));
                    let stroke = Stroke::new(2.5_f32, cx.theme.primary);
                    match cx.touch.over_shape.take() {
                        Some(outline) => {
                            ui.painter().add(egui::Shape::closed_line(outline, stroke));
                        }
                        None => {
                            ui.painter().with_clip_rect(clip).rect_stroke(rect.expand(2.0), round + 2.0, stroke, egui::StrokeKind::Middle);
                        }
                    }
                }
                let wheeling = cx.touch.wheel_at.is_some_and(|at| at.elapsed() < WHEEL_QUIET);
                cx.touch.buzz |= over.is_some() && over != cx.touch.last_over && !down && !wheeling;
                cx.touch.last_over = over;
                // Nothing held any more: a hold or a drag ends.
                if !down {
                    cx.touch.hold = None;
                    cx.touch.dragging = None;
                }
            });
        });
        if cx.place.is_some() {
            *place = cx.place;
        }
        (cx.actions, cx.again)
    }
}

/// The bar while viewers can use your controls: a button per page, then Stop on the right, with a
/// clear gap so a poke can't land on both. Stop acts the moment it's poked, not when you let go.
/// Returns the page clicked.
fn bar(ui: &egui::Ui, cx: &mut Cx, card: Rect, pages: &[Box<dyn pages::Page>], current: usize, state: &State) -> Option<usize> {
    let theme = cx.theme;
    let inner = card.shrink(8.0);
    let stop = inner.with_min_x(inner.right() - 100.0);
    let mut picked = None;
    let tab = ((stop.left() - STOP_GAP - inner.left() + TAB_GAP) / pages.iter().filter(|page| page.shown(state)).count() as f32 - TAB_GAP).min(TAB_WIDTH);
    for (at, (i, page)) in pages.iter().enumerate().filter(|(_, page)| page.shown(state)).enumerate() {
        let on = i == current;
        let rect = Rect::from_min_size(inner.min + Vec2::new(at as f32 * (tab + TAB_GAP), 0.0), Vec2::new(tab, inner.height()));
        if on {
            widgets::lit(ui, theme, rect, TILE_ROUND, theme.primary);
        } else if widgets::hovered(ui, rect) {
            ui.painter().rect_filled(rect, TILE_ROUND, theme.raised);
        }
        widgets::icon(ui, rect.center(), page.icon(), 24.0, if on { theme.fg } else { theme.muted });
        let badge = page.badge(state);
        if badge > 0 {
            let at = rect.right_top() + Vec2::new(-13.0, 13.0);
            ui.painter().circle_filled(at, 9.0, theme.hot);
            widgets::bold(ui, at, Align2::CENTER_CENTER, &badge.min(9).to_string(), 12.0, theme.base, 18.0);
        }
        cx.mark(page.name(), rect);
        if cx.clicked(rect) {
            picked = Some(i);
        }
    }

    let fill = theme.stop.gamma_multiply(if widgets::hovered(ui, stop) { 0.6 } else { 0.38 });
    ui.painter().rect_filled(stop, TILE_ROUND, fill);
    ui.painter().rect_filled(Rect::from_center_size(stop.left_center() + Vec2::new(27.0, 0.0), Vec2::splat(14.0)), 3.5_f32, theme.fg);
    widgets::bold(ui, stop.left_center() + Vec2::new(44.0, 0.0), Align2::LEFT_CENTER, "Stop", 16.0, theme.fg, f32::INFINITY);
    cx.mark("STOP", stop);
    cx.pressable(stop);
    if widgets::pressed(ui, stop) {
        cx.actions.push(ToApp::Stop);
        // The poke that stopped isn't a press on what the bar turns into: resuming needs a new one.
        cx.forget_press();
    }
    picked
}

const TAB_WIDTH: f32 = 72.0;
const TAB_GAP: f32 = 6.0;
const STOP_GAP: f32 = 14.0;
const STRIP_INSET: f32 = 28.0;
const STRIP_PADDING: f32 = 20.0;
const STRIP_SLIDE: f32 = 0.25;

fn strip_batteries(batteries: &[Battery]) -> Vec<&Battery> {
    let mut shown: Vec<_> = batteries.iter().collect();
    shown.sort_by_key(|battery| (battery.kind as u8, &battery.name));
    shown
}

fn strip(ui: &mut egui::Ui, cx: &mut Cx, card: Rect, open: bool, batteries: &[Battery], scroll: &mut widgets::Scroll) {
    let out = ui.ctx().animate_bool_with_time_and_easing(egui::Id::unique("strip"), open, STRIP_SLIDE, egui::emath::easing::cubic_out);
    cx.again |= out != if open { 1.0 } else { 0.0 };
    if out == 0.0 {
        return;
    }
    let mut ui = ui.new_child(UiBuilder::new().max_rect(card));
    ui.set_clip_rect(card);
    let card = card.translate(Vec2::new(0.0, (out - 1.0) * card.height()));
    let color = cx.theme.base.lerp_to_gamma(egui::Color32::BLACK, 0.45).gamma_multiply(cx.theme.glass);
    let bottom = PANE_ROUND as u8;
    ui.painter().rect_filled(card, egui::CornerRadius { nw: 0, ne: 0, sw: bottom, se: bottom }, color);
    widgets::battery_row(&mut ui, cx, scroll, card.shrink2(Vec2::new(STRIP_PADDING, 8.0)), &strip_batteries(batteries));
}

/// The bar once everything is stopped: all of it is the button that resumes, filling up while
/// it's held.
fn resume(ui: &egui::Ui, cx: &mut Cx, card: Rect) {
    let theme = cx.theme;
    let held = cx.held(ui, card, true).is_some();
    let (progress, done) = cx.hold("resume", held, RESUME_HOLD);
    if done {
        cx.actions.push(ToApp::Resume);
    }
    ui.painter().rect_filled(card, PANE_ROUND, theme.stop.gamma_multiply(0.16));
    let mut fill = card;
    fill.set_width(card.width() * progress);
    ui.painter().with_clip_rect(fill).rect_filled(card, PANE_ROUND, theme.ok.gamma_multiply(0.45));
    widgets::text(ui, card.center() - Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, "Stopped · hold to resume", 17.0, theme.fg, card.width() - 24.0);
    widgets::text(ui, card.center() + Vec2::new(0.0, 13.0), Align2::CENTER_CENTER, "Viewers can't use your controls", 12.5, theme.muted, card.width() - 24.0);
    cx.mark("Resume", card);
    cx.pressable(card);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wrist::protocol::{ShockMode, Tile, TileKind};

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), events, ..Default::default() }
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    fn frame(ctx: &egui::Context, panel: &mut Panel, events: Vec<egui::Event>) -> Vec<ToApp> {
        let mut actions = Vec::new();
        ctx.run_pass(input(events), |ctx| actions = panel.show(ctx).0).textures_delta.clear();
        actions
    }

    /// Where `label` was drawn, after a frame to lay the page out.
    fn find(ctx: &egui::Context, panel: &mut Panel, label: &str) -> Rect {
        frame(ctx, panel, Vec::new());
        panel.touch.rects.iter().find(|(name, _)| name == label).unwrap_or_else(|| panic!("no {label}")).1
    }

    /// Moves to `pos` and presses down: what that press sent.
    fn press_down(ctx: &egui::Context, panel: &mut Panel, pos: Pos2) -> Vec<ToApp> {
        frame(ctx, panel, vec![egui::Event::PointerMoved(pos)]);
        frame(ctx, panel, vec![button(pos, true)])
    }

    /// A poke on `label`: what it sent.
    fn press(ctx: &egui::Context, panel: &mut Panel, label: &str) -> Vec<ToApp> {
        let pos = find(ctx, panel, label).center();
        let mut actions = press_down(ctx, panel, pos);
        actions.extend(frame(ctx, panel, vec![button(pos, false)]));
        actions
    }

    fn on_page(name: &str) -> Panel {
        let mut panel = Panel::default();
        panel.page = panel.pages.iter().position(|page| page.name() == name).unwrap();
        panel
    }

    #[test]
    fn requests_are_answered_on_the_users_page() {
        use crate::wrist::protocol::{Answer, Ask};
        for (label, answer) in [("Let in", Answer::Always), ("Once", Answer::Once), ("No", Answer::No)] {
            let ctx = context();
            let mut panel = on_page("Users");
            panel.state.asking = vec![Ask { peer_id: "s1".into(), discord_id: "1".into(), name: "Kim".into(), avatar: String::new(), app: false }];
            assert_eq!(press(&ctx, &mut panel, label), vec![ToApp::Answer { peer_id: "s1".into(), answer }]);
        }
    }

    #[test]
    fn a_turn_on_a_toy_is_given_on_the_users_page() {
        for (label, yes) in [("Let them", true), ("Not now", false)] {
            let ctx = context();
            let mut panel = on_page("Users");
            panel.state.toy_asks = vec![crate::wrist::protocol::ToyAsk { id: 7, name: "Kim".into(), avatar: String::new(), control: "Lush".into() }];
            assert_eq!(press(&ctx, &mut panel, label), vec![ToApp::AnswerToy { id: 7, yes }]);
        }
    }

    #[test]
    fn sync_requests_are_answered_on_the_users_page() {
        for (label, yes) in [("Link them", true), ("No", false)] {
            let ctx = context();
            let mut panel = on_page("Users");
            panel.state.sync_asks = vec![crate::wrist::protocol::SyncAsk { id: "link:3".into(), name: "Kim".into(), wants: "wants to drive your Lush".into(), yes: "Link them".into(), no: "No".into() }];
            assert_eq!(press(&ctx, &mut panel, label), vec![ToApp::AnswerSync { id: "link:3".into(), yes }]);
        }
    }

    fn tile(id: &str, kind: TileKind, locked: bool) -> Tile {
        Tile { group_id: "g".into(), control_id: id.into(), name: id.into(), kind, locked, blocked: Vec::new(), range: None }
    }

    fn control(id: &str, level: Option<f64>) -> ToApp {
        ToApp::Control { group_id: "g".into(), control_id: id.into(), level, pick: None, time: None }
    }

    fn radial() -> Panel {
        use crate::wrist::protocol::{RemoteChoice, RemoteFolder, RemoteSlot};
        let names = [Some("Ears"), Some("Fluffy tail wag speed and strength"), None, Some("Left wing"), Some("Jacket with the hood"), Some("Glow"), None, Some("Boots")];
        let slot = |kind: &str, i: usize| RemoteSlot { key: format!("P1/{kind}/{}", i + 1), kind: kind.into(), index: i as u32 + 1, control: names[i].map(str::to_owned), value: names[i].map(|_| if i % 2 == 0 { 1.0 } else { 0.42 }), hold: false };
        let slots = ["Toggle", "Slider"].iter().flat_map(|kind| (0..8).map(move |i| slot(kind, i))).chain((0..4).map(|i| slot("Option", i))).collect();
        let choices = vec![RemoteChoice { group_id: "g".into(), control_id: "ears".into(), name: "Ears".into(), kinds: vec!["Toggle".into()] }];
        let mut panel = on_page("Remote");
        let person = |id: &str, name: &str, connected: bool| crate::wrist::protocol::RemotePerson { id: id.into(), name: name.into(), status: if connected { "Connected" } else { "Off" }.into(), connected, ..Default::default() };
        panel.state.remote.people = vec![person("alice", "Alice", true), person("kim", "Kim", true), person("sam", "Sam", false)];
        panel.state.remote.people[0].controls = grouped().state.pinned;
        panel.state.remote.folders = vec![RemoteFolder { person: 1, remote: Some("alice".into()), who: Some("Alice".into()), status: "Connected".into(), online: true, slots, choices }];
        panel
    }

    #[test]
    fn a_slice_or_its_row_opens_the_slot() {
        let ctx = context();
        for label in ["P1/Toggle/3", "row P1/Toggle/3"] {
            let mut panel = radial();
            press(&ctx, &mut panel, "Alice");
            press(&ctx, &mut panel, "Bindings");
            assert!(press(&ctx, &mut panel, label).is_empty());
            assert_eq!(press(&ctx, &mut panel, "Ears"), vec![ToApp::RemoteBind { slot: "P1/Toggle/3".into(), group_id: "g".into(), control_id: "ears".into() }]);
        }
    }

    fn drawn(ctx: &egui::Context, panel: &mut Panel, label: &str) -> bool {
        frame(ctx, panel, Vec::new());
        panel.touch.rects.iter().any(|(name, _)| name == label)
    }

    #[test]
    fn someone_elses_controls_send_with_their_id() {
        let ctx = context();
        let mut panel = radial();
        press(&ctx, &mut panel, "Sam");
        assert!(drawn(&ctx, &mut panel, "Sam") && drawn(&ctx, &mut panel, "Kim"), "not connected: still the list");
        press(&ctx, &mut panel, "Alice");
        assert_eq!(tiles_shown(&ctx, &mut panel), ["Ears", "Tail"], "their first group");
        assert!(!drawn(&ctx, &mut panel, "★ Favorites"));
        press(&ctx, &mut panel, "Fun");
        let theirs = |action| vec![ToApp::Remote { id: "alice".into(), action: Box::new(action) }];
        assert_eq!(press(&ctx, &mut panel, "Shocker"), theirs(ToApp::Control { group_id: "b".into(), control_id: "Shocker".into(), level: None, pick: None, time: None }));
        assert_eq!(press(&ctx, &mut panel, "STOP"), vec![ToApp::Stop], "Stop stays your own");
        press(&ctx, &mut panel, "Back");
        press(&ctx, &mut panel, "Kim");
        assert!(!drawn(&ctx, &mut panel, "Bindings"), "no slot of their own");
        panel.state.remote.people.remove(1);
        assert!(drawn(&ctx, &mut panel, "Alice"), "removed: back to the list");
    }

    #[test]
    fn the_radial_moves_the_page_only_on_bindings() {
        use crate::wrist::protocol::{RemoteFolder, RemoteLast};
        let ctx = context();
        let mut panel = radial();
        let mut slots = panel.state.remote.folders[0].slots.clone();
        slots.iter_mut().for_each(|slot| slot.key = slot.key.replace("P1", "P2"));
        panel.state.remote.folders.push(RemoteFolder { person: 2, remote: Some("kim".into()), who: Some("Kim".into()), slots, ..panel.state.remote.folders[0].clone() });
        let touch = |panel: &mut Panel, key: &str, at: u64| panel.state.remote.last = Some(RemoteLast { key: key.into(), value: 1.0, at });
        touch(&mut panel, "P2/Slider/1", 1);
        assert!(drawn(&ctx, &mut panel, "Sam"), "still the list");
        press(&ctx, &mut panel, "Alice");
        touch(&mut panel, "P2/Slider/2", 2);
        assert_eq!(tiles_shown(&ctx, &mut panel), ["Ears", "Tail"]);
        press(&ctx, &mut panel, "Bindings");
        assert!(drawn(&ctx, &mut panel, "P1/Toggle/1"), "an older touch doesn't count");
        touch(&mut panel, "P2/Slider/3", 3);
        assert!(drawn(&ctx, &mut panel, "P2/Slider/3"));
        press(&ctx, &mut panel, "P2/Slider/3");
        touch(&mut panel, "P1/Toggle/1", 4);
        assert!(drawn(&ctx, &mut panel, "Not bound"), "picking a control isn't interrupted");
        press(&ctx, &mut panel, "Back");
        press(&ctx, &mut panel, "Back");
        press(&ctx, &mut panel, "Back");
        assert!(drawn(&ctx, &mut panel, "Sam"));
    }

    #[test]
    fn what_their_profile_locks_cant_be_picked() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let locked = |kind| Tile { blocked: vec![1], range: Some([0.0, 0.6]), ..tile("it", kind, false) };
        let sent = |level, pick| vec![ToApp::Control { group_id: "g".into(), control_id: "it".into(), level, pick, time: None }];
        panel.state.pinned.tiles = vec![locked(TileKind::Step { option: "A".into(), at: 0, count: 3 })];
        assert_eq!(press(&ctx, &mut panel, "it after"), sent(None, Some(2)));
        panel.state.pinned.tiles = vec![locked(TileKind::Level { value: 0.0 })];
        let right = find(&ctx, &mut panel, "it").right_center() - Vec2::new(3.0, 0.0);
        assert_eq!(press_down(&ctx, &mut panel, right), sent(Some(0.6), None));
        frame(&ctx, &mut panel, vec![button(right, false)]);
        panel.state.pinned.tiles = vec![locked(TileKind::Menu { options: vec!["A".into(), "B".into()], current: None })];
        press(&ctx, &mut panel, "it");
        assert!(press(&ctx, &mut panel, "B").is_empty());
        assert_eq!(press(&ctx, &mut panel, "A"), sent(None, Some(0)));
    }

    #[test]
    fn a_viewer_shows_every_place_they_are_on() {
        use crate::server::viewer::Source;
        let ctx = context();
        let mut panel = on_page("Users");
        let viewer = |sources| crate::wrist::protocol::Viewer { name: "Sam".into(), groups: vec![], signed_in: true, sources, last: None };
        panel.state.viewers = vec![viewer(vec![Source::Web, Source::App])];
        assert!(drawn(&ctx, &mut panel, "Website") && find(&ctx, &mut panel, "Website").right() <= find(&ctx, &mut panel, "App").left());
        panel.state.viewers = vec![viewer(vec![Source::App])];
        assert!(!drawn(&ctx, &mut panel, "Website"));
    }

    #[test]
    fn no_tab_reaches_stop() {
        let ctx = context();
        let mut panel = Panel::default();
        panel.state.avatars = Some(Default::default());
        let stop = find(&ctx, &mut panel, "STOP");
        let names: Vec<&str> = panel.pages.iter().map(|page| page.name()).collect();
        for name in names {
            assert!(find(&ctx, &mut panel, name).right() + 10.0 < stop.left(), "{name}");
        }
    }

    fn wardrobe() -> Panel {
        use crate::wrist::protocol::{AvatarFolder, AvatarRow, Avatars};
        let folder = |id: &str, parent: Option<&str>| AvatarFolder { id: id.into(), name: id.into(), parent: parent.map(Into::into) };
        let row = |id: &str, folders: &[&str]| AvatarRow { id: id.into(), name: id.into(), folders: folders.iter().map(|id| id.to_string()).collect(), ..Default::default() };
        let mut panel = on_page("Avatars");
        panel.state.avatars = Some(Avatars {
            folders: vec![folder("Fluffy", None), folder("Winter", Some("Fluffy")), folder("Green", None)],
            avatars: vec![row("Kitsu", &["Fluffy", "Green"]), row("Snowy", &["Winter"])],
            worn: Some("Snowy".into()),
            ..Default::default()
        });
        panel
    }

    #[test]
    fn avatar_folders_open_and_go_back() {
        let ctx = context();
        let mut panel = wardrobe();
        assert!(drawn(&ctx, &mut panel, "Fluffy") && !drawn(&ctx, &mut panel, "Winter") && !drawn(&ctx, &mut panel, "Kitsu"));
        press(&ctx, &mut panel, "Fluffy");
        assert!(find(&ctx, &mut panel, "Winter").top() < find(&ctx, &mut panel, "Kitsu").top(), "subfolders first");
        press(&ctx, &mut panel, "Winter");
        assert!(drawn(&ctx, &mut panel, "Snowy") && !drawn(&ctx, &mut panel, "Kitsu"));
        press(&ctx, &mut panel, "Back");
        assert!(drawn(&ctx, &mut panel, "Kitsu"));
        panel.state.avatars.as_mut().unwrap().folders.remove(0);
        assert!(drawn(&ctx, &mut panel, "Green") && !drawn(&ctx, &mut panel, "Kitsu"), "deleted: back to the folders");
    }

    #[test]
    fn an_avatar_changes_after_a_hold() {
        let ctx = context();
        let mut panel = wardrobe();
        press(&ctx, &mut panel, "Fluffy");
        let hold = |panel: &mut Panel, name: &str| {
            let pos = find(&ctx, panel, name).center();
            let sent = hold_for(&ctx, panel, pos, pages::FIRE_HOLD.as_millis() as u64 + 100);
            frame(&ctx, panel, vec![button(pos, false)]);
            sent
        };
        assert!(press(&ctx, &mut panel, "Kitsu").is_empty() && press(&ctx, &mut panel, "Kitsu").is_empty(), "presses do nothing");
        assert_eq!(hold(&mut panel, "Kitsu"), vec![ToApp::Wear { avatar_id: "Kitsu".into() }], "once per hold");
        panel.state.avatars.as_mut().unwrap().changing = Some("Kitsu".into());
        assert!(hold(&mut panel, "Kitsu").is_empty(), "already changing");
        panel.state.avatars.as_mut().unwrap().changing = None;
        press(&ctx, &mut panel, "Winter");
        assert!(hold(&mut panel, "Snowy").is_empty(), "already worn");
        press(&ctx, &mut panel, "Back");
        let from = find(&ctx, &mut panel, "Kitsu").center();
        press_down(&ctx, &mut panel, from);
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(from + Vec2::new(0.0, 200.0))]);
        std::thread::sleep(pages::FIRE_HOLD);
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty(), "slid off");
    }

    #[test]
    fn the_avatars_tab_is_only_there_while_the_add_on_is_on() {
        let ctx = context();
        let mut panel = wardrobe();
        assert!(drawn(&ctx, &mut panel, "Avatars"));
        panel.state.avatars = None;
        assert!(!drawn(&ctx, &mut panel, "Avatars"));
        assert_eq!(panel.page, 0);
    }

    #[test]
    fn stop_fires_on_the_first_poke() {
        let ctx = context();
        let mut panel = Panel::default();
        assert_eq!(press(&ctx, &mut panel, "STOP"), vec![ToApp::Stop]);
    }

    #[test]
    fn launch_starts_intiface_from_its_row() {
        let ctx = context();
        let mut panel = on_page("Devices");
        let intiface = |launch| crate::wrist::protocol::AddonRow { name: "Intiface".into(), state: crate::addons::State::Warn, status: "Intiface Central isn't running".into(), level: None, launch };
        panel.state.addons = vec![intiface(false)];
        frame(&ctx, &mut panel, Vec::new());
        assert!(!panel.touch.rects.iter().any(|(name, _)| name == "Launch"));
        panel.state.addons = vec![intiface(true)];
        assert_eq!(press(&ctx, &mut panel, "Launch"), vec![ToApp::LaunchIntiface]);
    }

    fn settings(panel: &Panel, edit: impl FnOnce(&mut State)) -> Vec<ToApp> {
        let mut state = panel.state.clone();
        edit(&mut state);
        vec![ToApp::Settings { panel: state.panel, hud: state.hud, notify: state.notify }]
    }

    fn scroll_to(ctx: &egui::Context, panel: &mut Panel, label: &str) {
        let bottom = PANE.y - MARGIN;
        while find(ctx, panel, label).bottom() > bottom {
            let from = Pos2::new(PANE.x - MARGIN - 4.0, bottom - 30.0);
            assert!(press_down(ctx, panel, from).is_empty());
            for step in 1..=4 {
                assert!(frame(ctx, panel, vec![egui::Event::PointerMoved(from - Vec2::new(0.0, 50.0 * step as f32))]).is_empty());
            }
            assert!(frame(ctx, panel, vec![button(from - Vec2::new(0.0, 200.0), false)]).is_empty(), "scrolling presses nothing");
        }
    }

    #[test]
    fn the_overlay_page_shows_and_hides_the_hud() {
        let ctx = context();
        let mut panel = on_page("Overlay");
        assert!(press(&ctx, &mut panel, "HUD").is_empty());
        assert_eq!(press(&ctx, &mut panel, "Show the HUD"), settings(&panel, |s| s.hud.enabled = true));
        press(&ctx, &mut panel, "Cards");
        assert_eq!(press(&ctx, &mut panel, "Show the HUD"), settings(&panel, |s| s.hud.enabled = true));
        panel.state.hud.enabled = true;
        assert!(!drawn(&ctx, &mut panel, "Show the HUD"), "the cards instead");
        press(&ctx, &mut panel, "HUD");
        assert_eq!(press(&ctx, &mut panel, "Show the HUD"), settings(&panel, |s| s.hud.enabled = false));
    }

    fn grouped() -> Panel {
        let mut panel = on_page("Controls");
        let in_group = |id: &str, group: &str| Tile { group_id: group.into(), ..tile(id, TileKind::Toggle { on: false }, false) };
        panel.state.pinned.tiles = vec![in_group("Ears", "a"), in_group("Tail", "a"), in_group("Shocker", "b")];
        panel.state.pinned.groups = vec![crate::wrist::protocol::Group { id: "a".into(), name: "Outfit".into() }, crate::wrist::protocol::Group { id: "b".into(), name: "Fun".into() }];
        panel
    }

    fn tiles_shown(ctx: &egui::Context, panel: &mut Panel) -> Vec<String> {
        frame(ctx, panel, Vec::new());
        panel.touch.rects.iter().map(|(name, _)| name.clone()).filter(|name| ["Ears", "Tail", "Shocker"].contains(&name.as_str())).collect()
    }

    #[test]
    fn controls_open_on_favorites_and_switch_groups() {
        let ctx = context();
        let mut panel = grouped();
        assert_eq!(tiles_shown(&ctx, &mut panel), ["Ears", "Tail"], "no favorites: the first group");
        panel.state.pinned.favorites = vec!["Shocker".into(), "Ears".into()];
        assert_eq!(tiles_shown(&ctx, &mut panel), ["Shocker", "Ears"]);
        press(&ctx, &mut panel, "Fun");
        assert_eq!(tiles_shown(&ctx, &mut panel), ["Shocker"]);
    }

    #[test]
    fn the_star_adds_and_removes_favorites_without_pressing_the_control() {
        let ctx = context();
        let mut panel = grouped();
        panel.state.pinned.favorites = vec!["Shocker".into()];
        press(&ctx, &mut panel, "Outfit");
        press(&ctx, &mut panel, "Favorites mode");
        assert_eq!(press(&ctx, &mut panel, "Ears"), vec![ToApp::Favorite { control_id: "Ears".into(), on: true }]);
        panel.state.pinned.favorites.push("Ears".into());
        assert_eq!(press(&ctx, &mut panel, "Ears"), vec![ToApp::Favorite { control_id: "Ears".into(), on: false }]);
        press(&ctx, &mut panel, "Favorites mode");
        assert_eq!(press(&ctx, &mut panel, "Ears"), vec![ToApp::Control { group_id: "a".into(), control_id: "Ears".into(), level: None, pick: None, time: None }]);
    }

    fn long_list() -> Panel {
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = (1..=60).map(|i| tile(&format!("c{i}"), TileKind::Press, false)).collect();
        panel
    }

    #[test]
    fn the_stick_scrolls_the_list_under_the_pointer() {
        let ctx = context();
        let mut panel = long_list();
        let before = find(&ctx, &mut panel, "c1");
        let wheel = |dy: f32| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() };
        assert!(frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(before.center()), wheel(-100.0)]).is_empty());
        assert_eq!(find(&ctx, &mut panel, "c1").top(), before.top() - 100.0);
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(Pos2::new(PANE.x / 2.0, PANE.y + 30.0)), wheel(100.0)]);
        assert_eq!(find(&ctx, &mut panel, "c1").top(), before.top() - 100.0, "only while pointing at it");
    }

    #[test]
    fn a_slider_dragged_up_and_down_doesnt_scroll_the_list() {
        let ctx = context();
        let mut panel = long_list();
        panel.state.pinned.tiles[0].kind = TileKind::Level { value: 0.5 };
        let below = find(&ctx, &mut panel, "c30");
        let slider = find(&ctx, &mut panel, "c1").center();
        press_down(&ctx, &mut panel, slider);
        for step in 1..=4 {
            frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(slider - Vec2::new(0.0, 40.0 * step as f32))]);
        }
        frame(&ctx, &mut panel, vec![button(slider - Vec2::new(0.0, 160.0), false)]);
        assert_eq!(find(&ctx, &mut panel, "c30"), below);
    }

    #[test]
    fn every_setting_is_on_the_overlay_page() {
        let ctx = context();
        let mut panel = on_page("Overlay");
        panel.state.hud.enabled = true;
        panel.state.panel.movable = true;
        for (tab, last) in [("Wrist", "Reset on wrist"), ("HUD", "How fast it catches up"), ("Cards", "Voice commands"), ("Toasts", "Headset charge")] {
            press(&ctx, &mut panel, tab);
            assert!(find(&ctx, &mut panel, last).bottom() <= PANE.y - MARGIN, "{tab} fits without scrolling");
        }
        assert_eq!(press(&ctx, &mut panel, "Off"), settings(&panel, |s| s.notify.to = crate::overlay::model::Target::Off));
        assert_eq!(press(&ctx, &mut panel, "Test"), vec![ToApp::TestToast]);
    }

    #[test]
    fn a_hud_card_is_placed_ordered_and_hidden_from_the_overlay_page() {
        use crate::overlay::model::{HudCard, Spot};
        let ctx = context();
        let mut panel = on_page("Overlay");
        panel.state.hud.enabled = true;
        press(&ctx, &mut panel, "Cards");
        assert!(press(&ctx, &mut panel, "Last action").is_empty());
        assert_eq!(press(&ctx, &mut panel, "Top center"), settings(&panel, |s| s.hud.put(HudCard::LastAction, Spot::TopCenter)));
        assert!(press(&ctx, &mut panel, "Bottom left").is_empty());
        assert_eq!(press(&ctx, &mut panel, "Move up"), settings(&panel, |s| s.hud.swap(HudCard::LastAction, HudCard::Status)));
        assert_eq!(press(&ctx, &mut panel, "Move down"), settings(&panel, |s| s.hud.swap(HudCard::LastAction, HudCard::RadialHelper)));
        assert_eq!(press(&ctx, &mut panel, "Hide"), settings(&panel, |s| s.hud.last_action = false));
        panel.state.hud.last_action = false;
        assert!(press(&ctx, &mut panel, "Move up").is_empty());
        assert_eq!(press(&ctx, &mut panel, "Show"), settings(&panel, |s| s.hud.last_action = true));
        assert!(press(&ctx, &mut panel, "Back").is_empty());
        find(&ctx, &mut panel, "Last action");
    }

    #[test]
    fn controller_batteries_are_off_until_switched_on() {
        let ctx = context();
        let mut panel = on_page("Overlay");
        let switch = "Batteries";
        assert_eq!(press(&ctx, &mut panel, switch), settings(&panel, |s| s.panel.vr_batteries = true));
        panel.state.panel.vr_batteries = true;
        assert_eq!(press(&ctx, &mut panel, switch), settings(&panel, |s| s.panel.vr_batteries = false));
    }

    #[test]
    fn the_panel_size_goes_out_once_its_let_go() {
        let ctx = context();
        let mut panel = on_page("Overlay");
        let fader = find(&ctx, &mut panel, "Size");
        assert!(press_down(&ctx, &mut panel, fader.center()).is_empty());
        let end = fader.right_center() - Vec2::new(2.0, 0.0);
        assert!(frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(end)]).is_empty(), "nothing while it's dragged");
        assert_eq!(frame(&ctx, &mut panel, vec![button(end, false)]), settings(&panel, |s| s.panel.dock_width_cm = 45.0));
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty());

        let fader = find(&ctx, &mut panel, "Opacity");
        press_down(&ctx, &mut panel, fader.center());
        let start = fader.left_center() + Vec2::new(2.0, 0.0);
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(start)]);
        assert_eq!(frame(&ctx, &mut panel, vec![button(start, false)]), settings(&panel, |s| s.panel.opacity = 0.3));
    }

    #[test]
    fn the_headset_charge_point_is_dragged_up_from_off() {
        let ctx = context();
        let mut panel = on_page("Overlay");
        press(&ctx, &mut panel, "Toasts");
        let fader = find(&ctx, &mut panel, "Headset charge");
        let drag = |panel: &mut Panel, from: Pos2, to: Pos2| {
            press_down(&ctx, panel, from);
            frame(&ctx, panel, vec![egui::Event::PointerMoved(to)]);
            frame(&ctx, panel, vec![button(to, false)])
        };
        let (off, full) = (fader.left_center() + Vec2::new(2.0, 0.0), fader.right_center() - Vec2::new(2.0, 0.0));
        assert_eq!(drag(&mut panel, off, full), settings(&panel, |s| s.notify.headset_charge = Some(100)));
        panel.state.notify.headset_charge = Some(100);
        assert_eq!(drag(&mut panel, full, off), settings(&panel, |s| s.notify.headset_charge = None));
    }

    #[test]
    fn the_profile_is_picked_from_controls() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.home.profiles = vec![crate::wrist::protocol::Profile { id: "s".into(), name: "Stream".into() }];
        assert!(press(&ctx, &mut panel, "Profile").is_empty());
        assert_eq!(press(&ctx, &mut panel, "Stream"), vec![ToApp::Profile { id: Some("s".into()) }]);
        panel.state.home.profile = Some("s".into());
        press(&ctx, &mut panel, "Profile");
        assert_eq!(press(&ctx, &mut panel, "No profile"), vec![ToApp::Profile { id: None }]);
    }

    #[test]
    fn a_pinned_toggle_sends_on_press_and_a_locked_one_doesnt() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("ears", TileKind::Toggle { on: false }, false), tile("tail", TileKind::Toggle { on: false }, true)];
        assert_eq!(press(&ctx, &mut panel, "ears"), vec![control("ears", None)]);
        assert!(press(&ctx, &mut panel, "tail").is_empty());
    }

    #[test]
    fn a_stop_poke_held_on_doesnt_resume_but_a_new_hold_does() {
        let ctx = context();
        let mut panel = Panel::default();
        let stop = find(&ctx, &mut panel, "STOP").center();
        assert_eq!(press_down(&ctx, &mut panel, stop), vec![ToApp::Stop]);
        // The app says it stopped while the finger is still in: the bar is Resume now.
        panel.state.paused = true;
        std::thread::sleep(RESUME_HOLD + Duration::from_millis(50));
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty());
        frame(&ctx, &mut panel, vec![button(stop, false)]);
        let resume = find(&ctx, &mut panel, "Resume").center();
        assert!(press_down(&ctx, &mut panel, resume).is_empty());
        std::thread::sleep(RESUME_HOLD + Duration::from_millis(50));
        assert_eq!(frame(&ctx, &mut panel, Vec::new()), vec![ToApp::Resume]);
    }

    #[test]
    fn the_bar_works_again_after_resuming() {
        let ctx = context();
        let mut panel = Panel::default();
        panel.state.paused = true;
        find(&ctx, &mut panel, "Resume");
        panel.state.paused = false;
        press(&ctx, &mut panel, "Users");
        assert_eq!(panel.pages[panel.page].name(), "Users");
    }

    #[test]
    fn controls_scroll_past_nine() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = (1..=11).map(|i| tile(&format!("c{i}"), TileKind::Press, false)).collect();
        assert!(find(&ctx, &mut panel, "c11").bottom() > PANE.y - MARGIN, "below the fold");
        scroll_to(&ctx, &mut panel, "c11");
        assert_eq!(press(&ctx, &mut panel, "c11"), vec![control("c11", None)]);
    }

    #[test]
    fn scrolling_across_a_hold_never_fires_it() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = (1..=11).map(|i| tile(&format!("c{i}"), TileKind::Hold { mode: ShockMode::Shock, wait: 0 }, false)).collect();
        let from = find(&ctx, &mut panel, "c4").center();
        assert!(press_down(&ctx, &mut panel, from).is_empty());
        assert!(frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(from - Vec2::new(0.0, 40.0))]).is_empty());
        std::thread::sleep(pages::FIRE_HOLD + Duration::from_millis(100));
        assert!(frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(from - Vec2::new(0.0, 41.0))]).is_empty());
        assert!(frame(&ctx, &mut panel, vec![button(from - Vec2::new(0.0, 41.0), false)]).is_empty());
    }

    #[test]
    fn a_tile_acts_when_let_go_and_not_if_the_poke_slides_off() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("ears", TileKind::Toggle { on: false }, false)];
        let pos = find(&ctx, &mut panel, "ears").center();
        assert!(press_down(&ctx, &mut panel, pos).is_empty(), "nothing on the way in");
        assert_eq!(frame(&ctx, &mut panel, vec![button(pos, false)]), vec![control("ears", None)]);
        // Slides off the panel: tracking lets go at 0, 0.
        press_down(&ctx, &mut panel, pos);
        assert!(frame(&ctx, &mut panel, vec![button(Pos2::ZERO, false), egui::Event::PointerGone]).is_empty());
    }

    #[test]
    fn dragging_a_long_list_scrolls_it() {
        let ctx = context();
        let mut panel = on_page("Devices");
        let row = |i: usize| crate::wrist::protocol::AddonRow { name: format!("a{i}"), state: crate::addons::State::Ok, status: String::new(), level: None, launch: false };
        panel.state.addons = (0..10).map(row).collect();
        let last = find(&ctx, &mut panel, "a9");
        assert!(last.top() > PANE.y, "the last row starts out of sight");
        // Two drags up, each staying on the list.
        let start = Pos2::new(PANE.x / 2.0, PANE.y - 30.0);
        for _ in 0..2 {
            press_down(&ctx, &mut panel, start);
            for step in 1..=10 {
                frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(start - Vec2::new(0.0, step as f32 * 16.0))]);
            }
            frame(&ctx, &mut panel, vec![button(start - Vec2::new(0.0, 160.0), false)]);
        }
        let last = find(&ctx, &mut panel, "a9");
        assert!(last.bottom() <= PANE.y, "scrolled to the end: {last:?}");
    }

    #[test]
    fn a_press_from_elsewhere_doesnt_move_a_level_or_fire_a_hold() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("lush", TileKind::Level { value: 0.2 }, false), tile("shocker", TileKind::Hold { mode: ShockMode::Shock, wait: 0 }, false)];
        let lush = find(&ctx, &mut panel, "lush");
        let shocker = find(&ctx, &mut panel, "shocker");
        // Pressed in the gap under the tiles, then slid onto each.
        let outside = Pos2::new(lush.center().x, PANE.y - 4.0);
        press_down(&ctx, &mut panel, outside);
        assert!(frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(lush.center())]).is_empty());
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(shocker.center())]);
        std::thread::sleep(pages::FIRE_HOLD + Duration::from_millis(50));
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty());
    }

    #[test]
    fn a_level_follows_a_drag_that_leaves_its_tile() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("lush", TileKind::Level { value: 0.2 }, false)];
        let lush = find(&ctx, &mut panel, "lush");
        press_down(&ctx, &mut panel, lush.center());
        let below = Pos2::new(lush.left() + 2.0, lush.bottom() + 40.0);
        assert_eq!(frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(below)]), vec![control("lush", Some(0.0))]);
    }

    #[test]
    fn a_menu_tile_opens_its_list_and_sends_the_pick() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let options = vec!["Off".to_owned(), "Wave".to_owned(), "Pulse".to_owned()];
        panel.state.pinned.tiles = vec![tile("lush pattern", TileKind::Menu { options, current: Some(0) }, false)];
        assert!(press(&ctx, &mut panel, "lush pattern").is_empty(), "opening sends nothing");
        let pick = ToApp::Control { group_id: "g".into(), control_id: "lush pattern".into(), level: None, pick: Some(2), time: None };
        assert_eq!(press(&ctx, &mut panel, "Pulse"), vec![pick]);
        press(&ctx, &mut panel, "Back");
        find(&ctx, &mut panel, "lush pattern");
    }

    #[test]
    fn the_bar_switches_pages() {
        let ctx = context();
        let mut panel = Panel::default();
        press(&ctx, &mut panel, "Users");
        assert_eq!(panel.pages[panel.page].name(), "Users");
    }

    #[test]
    fn a_shock_fires_only_after_its_hold() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("shocker", TileKind::Hold { mode: ShockMode::Shock, wait: 0 }, false)];
        let pos = find(&ctx, &mut panel, "shocker").center();
        assert!(press_down(&ctx, &mut panel, pos).is_empty());
        std::thread::sleep(pages::FIRE_HOLD + Duration::from_millis(50));
        assert_eq!(frame(&ctx, &mut panel, Vec::new()), vec![control("shocker", None)]);
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty(), "fires once per hold");
    }

    #[test]
    fn a_dragged_level_reaches_the_end() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("lush", TileKind::Level { value: 0.2 }, false)];
        let rect = find(&ctx, &mut panel, "lush");
        assert_eq!(press_down(&ctx, &mut panel, rect.right_center() - Vec2::new(2.0, 0.0)), vec![control("lush", Some(1.0))]);
    }

    /// A missing glyph shows as an empty box in the headset.
    #[test]
    fn the_icons_are_in_the_fonts() {
        let ctx = context();
        ctx.run_pass(Default::default(), |_| {}).textures_delta.clear();
        let icons = egui::FontId::new(20.0, egui::FontFamily::Name(theme::ICONS.into()));
        for c in theme::icon::ALL.iter().flat_map(|icon| icon.chars()) {
            assert!(ctx.fonts_mut(|f| f.has_glyph(&icons, c)), "{c:?}");
        }
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Name(theme::BOLD.into())] {
            for c in "…·›%éя".chars() {
                assert!(ctx.fonts_mut(|f| f.has_glyph(&egui::FontId::new(20.0, family.clone()), c)), "{c}");
            }
        }
    }

    #[test]
    fn nothing_is_drawn_outside_the_page() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = (1..=9).map(|i| tile(&format!("c{i}"), TileKind::Press, false)).collect();
        panel.state.home.profiles = vec![crate::wrist::protocol::Profile { id: "s".into(), name: "A profile with a very long name".into() }];
        frame(&ctx, &mut panel, Vec::new());
        let page = Rect::from_min_size(Pos2::ZERO, PANE).shrink(MARGIN - 0.1);
        for (name, rect) in panel.touch.rects.iter().filter(|(_, rect)| rect.top() < PANE.y) {
            assert!(page.contains_rect(*rect), "{name}: {rect:?}");
        }
    }

    #[test]
    fn batteries_come_from_both_sides_lowest_first() {
        use crate::wrist::protocol::BatteryKind;
        let battery = |name: &str, kind, level| Battery { name: name.into(), kind, level: Some(level), charging: false, icon: None };
        let mut panel = Panel::default();
        panel.set_batteries(vec![battery("Waist", BatteryKind::Tracker, 0.5), battery("Left foot", BatteryKind::Tracker, 0.1)]);
        panel.set_state(State { batteries: vec![battery("Lush", BatteryKind::Toy, 0.3)], ..Default::default() });
        let names = |panel: &Panel| panel.state.batteries.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&panel), ["Left foot", "Lush", "Waist"]);
        panel.set_state(State::default());
        assert_eq!(names(&panel), ["Left foot", "Waist"]);
        panel.set_batteries(Vec::new());
        assert!(names(&panel).is_empty());
    }

    fn battery(name: &str, kind: crate::wrist::protocol::BatteryKind, level: f64) -> Battery {
        Battery { name: name.into(), kind, level: Some(level), charging: false, icon: None }
    }

    #[test]
    fn the_strip_shows_every_device_in_a_set_order() {
        use crate::wrist::protocol::BatteryKind::*;
        let all = [battery("Lush", Toy, 0.3), battery("Waist", Tracker, 0.5), battery("Right", Controller, 0.1), battery("Left", Controller, 0.9), battery("Headset", Headset, 0.6), Battery { level: None, ..battery("Foot", Tracker, 0.0) }];
        let names: Vec<_> = strip_batteries(&all).iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Headset", "Left", "Right", "Foot", "Waist", "Lush"]);
    }

    #[test]
    fn a_tracker_that_reports_no_battery_yet_is_on_the_strip() {
        let ctx = context();
        let mut panel = on_page("Devices");
        panel.set_batteries(vec![Battery { level: None, ..battery("Waist", crate::wrist::protocol::BatteryKind::Tracker, 0.0) }]);
        let waiting = find(&ctx, &mut panel, "Waist battery");
        panel.set_batteries(vec![battery("Waist", crate::wrist::protocol::BatteryKind::Tracker, 0.99)]);
        assert_eq!(find(&ctx, &mut panel, "Waist battery").left(), waiting.left(), "it stays in its place");
    }

    #[test]
    fn many_batteries_scroll_sideways() {
        let ctx = context();
        let mut panel = on_page("Devices");
        panel.set_batteries((0..14).map(|i| battery(&format!("t{i:02}"), crate::wrist::protocol::BatteryKind::Tracker, 0.5)).collect());
        let start = STRIP_INSET + STRIP_PADDING;
        let edge = PANE.x - start;
        let first = find(&ctx, &mut panel, "t00 battery");
        assert_eq!(first.left(), start);
        assert!(find(&ctx, &mut panel, "t13 battery").left() > edge, "starts out of sight");
        let start = Pos2::new(edge - 10.0, first.center().y);
        press_down(&ctx, &mut panel, start);
        for step in 1..=10 {
            frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(start - Vec2::new(step as f32 * 20.0, 0.0))]);
        }
        assert!(frame(&ctx, &mut panel, vec![button(start - Vec2::new(200.0, 0.0), false)]).is_empty());
        assert!((find(&ctx, &mut panel, "t13 battery").right() - edge).abs() < 0.1, "scrolled to the end");
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, 400.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() };
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(start), wheel]);
        assert_eq!(find(&ctx, &mut panel, "t00 battery").left(), first.left(), "the stick goes back");
    }

    #[test]
    fn the_strip_slides_out_with_the_first_device_and_back_with_the_last() {
        let ctx = context();
        let mut panel = on_page("Devices");
        let step = |panel: &mut Panel| {
            let mut again = false;
            ctx.run_pass(input(Vec::new()), |ctx| again = panel.show(ctx).1).textures_delta.clear();
            (panel.touch.rects.iter().find(|(name, _)| name == "Lush battery").map(|(_, rect)| rect.top()), again)
        };
        let settle = |panel: &mut Panel| (0..30).map(|_| step(panel)).last().unwrap();
        assert_eq!(step(&mut panel), (None, false), "no device");
        panel.set_batteries(vec![battery("Lush", crate::wrist::protocol::BatteryKind::Toy, 0.5)]);
        let (coming, again) = step(&mut panel);
        assert!(again);
        let (out, again) = settle(&mut panel);
        assert!(!again && coming.unwrap() < out.unwrap());
        panel.set_batteries(Vec::new());
        let (_, again) = step(&mut panel);
        assert!(again);
        let (leaving, _) = step(&mut panel);
        assert!(leaving.unwrap() < out.unwrap(), "still there on its way up");
        assert_eq!(settle(&mut panel), (None, false));
    }

    #[test]
    fn devices_list_the_headset_first_and_each_toy_once() {
        use crate::wrist::protocol::{BatteryKind, ToyRow};
        let battery = |name: &str, kind, level| Battery { name: name.into(), kind, level: Some(level), charging: false, icon: None };
        let ctx = context();
        let mut panel = on_page("Devices");
        panel.set_batteries(vec![Battery { level: None, ..battery("Waist", BatteryKind::Tracker, 0.0) }, battery("Left controller", BatteryKind::Controller, 0.2), battery("Headset", BatteryKind::Headset, 0.9)]);
        let toy = ToyRow { name: "Lovense Lush".into(), level: 0.0, touched: false, battery: Some(0.5) };
        panel.set_state(State { batteries: vec![battery(&toy.name, BatteryKind::Toy, 0.5)], toys: vec![toy], ..Default::default() });
        frame(&ctx, &mut panel, Vec::new());
        let known = ["Headset", "Left controller", "Waist", "Lovense Lush"];
        let listed: Vec<_> = panel.touch.rects.iter().map(|(name, _)| name.as_str()).filter(|name| known.contains(name)).collect();
        assert_eq!(listed, known);
    }

    #[test]
    fn rows_hidden_under_the_strip_arent_pressed() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.home.profiles = (0..20).map(|i| crate::wrist::protocol::Profile { id: format!("p{i}"), name: format!("Profile {i}") }).collect();
        press(&ctx, &mut panel, "Profile");
        let strip = Pos2::new(PANE.x / 2.0, SIZE.y - STRIP_HEIGHT / 2.0);
        press_down(&ctx, &mut panel, strip);
        assert!(frame(&ctx, &mut panel, vec![button(strip, false)]).is_empty());
    }

    #[test]
    fn low_opacity_thins_the_glass_and_the_colors() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let mut state = State::default();
        state.panel.opacity = 0.3;
        state.pinned.tiles = vec![tile("Ears", TileKind::Toggle { on: true }, false)];
        panel.set_state(state);
        let mut raster = toolkitosc_raster::Raster::default();
        let output = ctx.run_pass(input(Vec::new()), |ctx| {
            panel.show(ctx);
        });
        raster.update_textures(output.textures_delta);
        let primitives = ctx.tessellate(output.shapes, 1.0);
        let (width, height) = (SIZE.x as usize, SIZE.y as usize);
        let mut pixels = vec![[0.0f32; 4]; width * height];
        raster.draw(&primitives, 1.0, &mut pixels, width, height);
        let alpha = |pos: Pos2| pixels[pos.y as usize * width + pos.x as usize][3];
        let of = |name: &str| panel.touch.rects.iter().find(|(label, _)| label == name).unwrap().1;
        let glass = alpha(Pos2::new(PANE.x / 2.0, PANE.y - 8.0));
        let lit = alpha(of("Ears").left_top() + Vec2::new(8.0, 30.0));
        assert!(glass < 0.5);
        assert!(lit > glass && lit < 0.8, "{lit}");
        assert!(alpha(of("STOP").center_top() + Vec2::new(0.0, 6.0)) < 0.8);
    }

    #[test]
    fn scrolling_with_the_stick_doesnt_buzz() {
        let ctx = context();
        let mut panel = long_list();
        let size = find(&ctx, &mut panel, "c1");
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(size.center())]);
        panel.take_buzz();
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, -20.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() };
        for _ in 0..10 {
            frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(size.center()), wheel.clone()]);
            assert!(!panel.take_buzz(), "rows sliding under the pointer");
        }
        std::thread::sleep(WHEEL_QUIET);
        frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(Pos2::new(PANE.x / 2.0, PANE.y + BAR_HEIGHT / 2.0 + SPACE))]);
        assert!(panel.take_buzz(), "moving to the bar afterwards does");
    }

    #[test]
    fn it_buzzes_once_on_each_thing_you_can_press() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("Ears", TileKind::Toggle { on: true }, false), tile("Locked", TileKind::Press, true), tile("Zap", TileKind::Hold { mode: ShockMode::Shock, wait: 0 }, false)];
        let at = |panel: &mut Panel, name: &str| find(&ctx, panel, name).center();
        let buzzes = |panel: &mut Panel, pos: Pos2| {
            frame(&ctx, panel, vec![egui::Event::PointerMoved(pos)]);
            panel.take_buzz()
        };
        let (ears, locked, zap, stop) = (at(&mut panel, "Ears"), at(&mut panel, "Locked"), at(&mut panel, "Zap"), at(&mut panel, "STOP"));
        assert!(buzzes(&mut panel, ears));
        assert!(!buzzes(&mut panel, ears + Vec2::new(5.0, 5.0)), "still on it");
        assert!(!buzzes(&mut panel, locked));
        assert!(buzzes(&mut panel, zap));
        assert!(buzzes(&mut panel, stop));
        assert!(!buzzes(&mut panel, Pos2::new(PANE.x / 2.0, PANE.y - 4.0)));
        assert!(buzzes(&mut panel, ears), "back on it");
        panel.take_buzz();
        press_down(&ctx, &mut panel, ears);
        assert!(!buzzes(&mut panel, zap), "not while something is held");
    }

    #[test]
    fn step_arrows_wrap_around() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let pick = |pick: usize| vec![ToApp::Control { group_id: "g".into(), control_id: "hair".into(), level: None, pick: Some(pick), time: None }];
        panel.state.pinned.tiles = vec![tile("hair", TileKind::Step { option: "Short".into(), at: 0, count: 3 }, false)];
        assert_eq!(press(&ctx, &mut panel, "hair before"), pick(2));
        assert_eq!(press(&ctx, &mut panel, "hair after"), pick(1));
        panel.state.pinned.tiles = vec![tile("hair", TileKind::Step { option: "Long".into(), at: 2, count: 3 }, false)];
        assert_eq!(press(&ctx, &mut panel, "hair after"), pick(0));
        panel.state.pinned.tiles[0].locked = true;
        assert!(press(&ctx, &mut panel, "hair").is_empty());
    }

    #[test]
    fn a_timed_voice_effect_waits_until_its_ready() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let voice = |on: bool, timed: bool, left: u64| vec![tile("gag", TileKind::Voice { effect: "Muffled".into(), on, timed, left }, false)];
        for (tiles, presses) in [(voice(false, false, 0), true), (voice(true, false, 0), true), (voice(false, true, 0), true), (voice(true, true, 12), false), (voice(false, true, 5), false)] {
            panel.state.pinned.tiles = tiles;
            assert_eq!(press(&ctx, &mut panel, "gag"), if presses { vec![control("gag", None)] } else { Vec::new() });
        }
    }

    #[test]
    fn a_long_list_opens_on_the_current_option() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let options: Vec<String> = (0..60).map(|i| format!("Outfit {i}")).collect();
        panel.state.pinned.tiles = vec![tile("outfit", TileKind::Menu { options, current: Some(40) }, false)];
        press(&ctx, &mut panel, "outfit");
        let row = find(&ctx, &mut panel, "Outfit 40");
        assert!(Rect::from_min_size(Pos2::ZERO, PANE).contains_rect(row), "{row:?}");
        assert_eq!(press(&ctx, &mut panel, "Outfit 41").len(), 1);
        find(&ctx, &mut panel, "Back");
    }

    #[test]
    fn a_shock_needs_a_new_press_after_its_cooldown() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("shocker", TileKind::Hold { mode: ShockMode::Shock, wait: 0 }, false)];
        let pos = find(&ctx, &mut panel, "shocker").center();
        press_down(&ctx, &mut panel, pos);
        std::thread::sleep(pages::FIRE_HOLD);
        assert_eq!(frame(&ctx, &mut panel, Vec::new()), vec![control("shocker", None)]);
        for wait in [2, 0, 0] {
            panel.state.pinned.tiles[0].kind = TileKind::Hold { mode: ShockMode::Shock, wait };
            assert!(frame(&ctx, &mut panel, Vec::new()).is_empty());
            std::thread::sleep(pages::FIRE_HOLD);
        }
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty(), "still the same press");
    }

    #[test]
    fn a_chosen_shock_sends_its_power_and_time() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let shock = |wait: u64| TileKind::Shock { mode: ShockMode::Shock, power: [5.0, 30.0], time: [300.0, 2000.0], wait };
        panel.state.pinned.tiles = vec![tile("zap", shock(0), false)];
        assert!(press(&ctx, &mut panel, "zap").is_empty(), "opening sends nothing");
        let hold = |panel: &mut Panel| {
            let pos = find(&ctx, panel, "Hold to shock").center();
            assert!(press_down(&ctx, panel, pos).is_empty());
            std::thread::sleep(pages::FIRE_HOLD);
            let fired = frame(&ctx, panel, Vec::new());
            assert!(frame(&ctx, panel, vec![button(pos, false)]).is_empty());
            fired
        };
        let sent = |power: f64, time: f64| vec![ToApp::Control { group_id: "g".into(), control_id: "zap".into(), level: Some(power), pick: None, time: Some(time) }];
        assert_eq!(hold(&mut panel), sent(5.0, 300.0), "the gentlest first");
        for name in ["Power", "Time"] {
            let end = find(&ctx, &mut panel, name).right_center() - Vec2::new(2.0, 0.0);
            press_down(&ctx, &mut panel, end);
            frame(&ctx, &mut panel, vec![button(end, false)]);
        }
        assert_eq!(hold(&mut panel), sent(30.0, 2000.0));
        panel.state.pinned.tiles[0].kind = shock(3);
        assert!(hold(&mut panel).is_empty(), "cooling down");
    }

    #[test]
    fn a_picked_voice_effect_turns_on_and_off() {
        let ctx = context();
        let mut panel = on_page("Controls");
        let voice = |on: bool, left: u64| TileKind::VoicePick { effects: vec!["Muffled".into(), "Radio".into()], pick: 0, level: 0.5, on, seconds: 30, left };
        panel.state.pinned.tiles = vec![tile("voice", voice(false, 0), false)];
        assert!(press(&ctx, &mut panel, "voice").is_empty());
        assert!(press(&ctx, &mut panel, "Radio").is_empty(), "only picked");
        let sent = |pick: Option<usize>, time: Option<f64>| vec![ToApp::Control { group_id: "g".into(), control_id: "voice".into(), level: pick.map(|_| 0.5), pick, time }];
        assert_eq!(press(&ctx, &mut panel, "Turn on"), sent(Some(1), None));
        assert_eq!(press(&ctx, &mut panel, "30s"), sent(Some(1), Some(30_000.0)));
        panel.state.pinned.tiles[0].kind = voice(false, 8);
        assert!(press(&ctx, &mut panel, "30s").is_empty(), "cooling down");
        panel.state.pinned.tiles[0].kind = voice(true, 0);
        press(&ctx, &mut panel, "Muffled");
        assert_eq!(press(&ctx, &mut panel, "Turn off"), sent(None, None));
        panel.state.pinned.tiles[0].kind = voice(true, 12);
        assert!(press(&ctx, &mut panel, "Turn off").is_empty(), "a timed one ends by itself");
        panel.state.pinned.tiles[0].kind = voice(false, 0);
        assert_eq!(press(&ctx, &mut panel, "Turn on"), sent(Some(1), None), "picking while it's on changes nothing");
    }

    fn pattern(mine: bool) -> TileKind {
        use crate::wrist::protocol::Pattern;
        let named = |name: &str, shape: Vec<u8>| Pattern { name: name.into(), shape };
        TileKind::Pattern { patterns: vec![named("Off", vec![]), named("Pulse", vec![0, 100, 0])], current: (!mine).then_some(0), status: "Off".into(), mine, longest: 30_000 }
    }

    fn recorder(ctx: &egui::Context) -> (Panel, Rect) {
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("toy", pattern(false), false)];
        assert!(press(ctx, &mut panel, "toy").is_empty());
        assert!(press(ctx, &mut panel, "Record your own").is_empty());
        let pad = find(ctx, &mut panel, "Record here");
        (panel, pad)
    }

    fn hold_for(ctx: &egui::Context, panel: &mut Panel, pos: Pos2, ms: u64) -> Vec<ToApp> {
        let mut sent = press_down(ctx, panel, pos);
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(ms) {
            std::thread::sleep(Duration::from_millis(20));
            sent.extend(frame(ctx, panel, Vec::new()));
        }
        sent
    }

    fn live(level: Option<f64>) -> ToApp {
        ToApp::Live { group_id: "g".into(), control_id: "toy".into(), level }
    }

    #[test]
    fn a_pattern_is_picked_from_its_list() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("toy", pattern(false), false)];
        assert!(press(&ctx, &mut panel, "toy").is_empty());
        let pick = |pick| vec![ToApp::Control { group_id: "g".into(), control_id: "toy".into(), level: None, pick: Some(pick), time: None }];
        assert_eq!(press(&ctx, &mut panel, "Pulse"), pick(1));
        assert_eq!(press(&ctx, &mut panel, "Off"), pick(0));
    }

    #[test]
    fn a_recording_moves_the_toy_then_loops_once_let_go() {
        let ctx = context();
        let (mut panel, pad) = recorder(&ctx);
        let top = pad.center_top() + Vec2::new(0.0, 5.0);
        let sent = hold_for(&ctx, &mut panel, top, 1100);
        assert!(sent.len() > 10 && sent.iter().all(|action| *action == live(Some(1.0))), "{sent:?}");
        let sent = frame(&ctx, &mut panel, vec![button(top, false)]);
        let [ToApp::Record { samples, .. }] = &sent[..] else { panic!("{sent:?}") };
        assert!(samples.len() >= 20 && samples.iter().all(|sample| *sample == 100.0), "{samples:?}");
        panel.state.pinned.tiles[0].kind = pattern(true);
        assert_eq!(press(&ctx, &mut panel, "Turn off"), vec![ToApp::Control { group_id: "g".into(), control_id: "toy".into(), level: None, pick: Some(0), time: None }]);
    }

    #[test]
    fn a_short_recording_is_thrown_away() {
        let ctx = context();
        let (mut panel, pad) = recorder(&ctx);
        hold_for(&ctx, &mut panel, pad.center(), 100);
        assert_eq!(frame(&ctx, &mut panel, vec![button(pad.center(), false)]), vec![live(None)]);
        assert!(press(&ctx, &mut panel, "Play it").is_empty());
    }

    #[test]
    fn a_recording_cut_off_stops_the_toy_and_only_plays_when_asked() {
        let ctx = context();
        let (mut panel, pad) = recorder(&ctx);
        hold_for(&ctx, &mut panel, pad.center(), 1100);
        assert_eq!(frame(&ctx, &mut panel, vec![button(Pos2::ZERO, false), egui::Event::PointerGone]), vec![live(None)], "the hand left");
        assert!(matches!(press(&ctx, &mut panel, "Play it")[..], [ToApp::Record { .. }]));

        hold_for(&ctx, &mut panel, pad.center(), 100);
        std::thread::sleep(Duration::from_millis(350));
        assert_eq!(frame(&ctx, &mut panel, Vec::new()), vec![live(None)], "nothing was drawn for a while");
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty(), "the same press doesn't start another");
        frame(&ctx, &mut panel, vec![button(pad.center(), false)]);

        hold_for(&ctx, &mut panel, pad.center(), 100);
        panel.state.paused = true;
        assert_eq!(frame(&ctx, &mut panel, Vec::new()), vec![live(None)], "stopped");
    }

    fn shaky_press(ctx: &egui::Context, panel: &mut Panel, label: &str) -> Vec<ToApp> {
        let pos = find(ctx, panel, label).center();
        let mut sent = press_down(ctx, panel, pos);
        for i in 0..20 {
            let shake = Vec2::new(0.0, if i % 2 == 0 { 3.0 } else { -3.0 });
            sent.extend(frame(ctx, panel, vec![egui::Event::PointerMoved(pos + shake)]));
        }
        sent.extend(frame(ctx, panel, vec![button(pos, false)]));
        sent
    }

    #[test]
    fn a_shaky_hand_still_picks_from_a_list() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("toy", pattern(false), false), tile("outfit", TileKind::Menu { options: (0..40).map(|i| format!("Option {i}")).collect(), current: None }, false)];
        press(&ctx, &mut panel, "toy");
        assert_eq!(shaky_press(&ctx, &mut panel, "Pulse").len(), 1);
        shaky_press(&ctx, &mut panel, "Record your own");
        find(&ctx, &mut panel, "Record here");
        press(&ctx, &mut panel, "Back");
        press(&ctx, &mut panel, "Back");
        press(&ctx, &mut panel, "outfit");
        assert_eq!(shaky_press(&ctx, &mut panel, "Option 3").len(), 1, "a list that scrolls");
    }

    fn vest() -> TileKind {
        use crate::bhaptics::model::Position;
        use crate::wrist::protocol::Part;
        let part = |position, name: &str| Part { position, name: name.into(), columns: 4, cells: (0..20).map(|motor| vec![motor]).collect() };
        TileKind::Body { parts: vec![part(Position::VestFront, "Front"), part(Position::VestBack, "Back")], effects: vec!["Heartbeat".into(), "Rain".into()], longest: 2000 }
    }

    fn touches(sent: &[ToApp]) -> Vec<(crate::bhaptics::model::Position, Vec<usize>, bool)> {
        sent.iter().map(|action| match action { ToApp::Touch { position, motors, hold, .. } => (*position, motors.clone(), hold.is_some()), other => panic!("{other:?}") }).collect()
    }

    #[test]
    fn a_vest_is_tapped_and_drawn_on() {
        use crate::bhaptics::model::Position;
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("vest", vest(), false)];
        assert!(press(&ctx, &mut panel, "vest").is_empty());
        assert_eq!(touches(&press(&ctx, &mut panel, "Motor 5")), [(Position::VestFront, vec![5], false)]);
        press(&ctx, &mut panel, "Back");
        panel.state.pinned.tiles = vec![tile("vest", vest(), false)];
        press(&ctx, &mut panel, "vest");
        let from = find(&ctx, &mut panel, "Motor 0").center();
        let to = find(&ctx, &mut panel, "Motor 7").center();
        let sent = touches(&hold_for(&ctx, &mut panel, from, 450));
        assert!((2..=4).contains(&sent.len()) && sent.iter().all(|sent| *sent == (Position::VestFront, vec![0], true)), "{sent:?}");
        std::thread::sleep(Duration::from_millis(110));
        assert_eq!(touches(&frame(&ctx, &mut panel, vec![egui::Event::PointerMoved(to)])), [(Position::VestFront, vec![7], true)]);
        assert_eq!(touches(&frame(&ctx, &mut panel, vec![button(to, false)])), [(Position::VestFront, vec![], true)]);
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty());
        assert_eq!(press(&ctx, &mut panel, "Rain"), vec![ToApp::Control { group_id: "g".into(), control_id: "vest".into(), level: None, pick: Some(1), time: None }]);
    }

    #[test]
    fn drawing_on_a_vest_stops_when_its_cut_off() {
        let ctx = context();
        let mut panel = on_page("Controls");
        panel.state.pinned.tiles = vec![tile("vest", vest(), false)];
        press(&ctx, &mut panel, "vest");
        let pos = find(&ctx, &mut panel, "Motor 0").center();
        let ended = |sent: Vec<ToApp>| matches!(&sent[..], [ToApp::Touch { motors, hold: Some(_), .. }] if motors.is_empty());

        press_down(&ctx, &mut panel, pos);
        assert!(frame(&ctx, &mut panel, vec![button(Pos2::ZERO, false), egui::Event::PointerGone]).is_empty(), "a tap that left the panel");

        hold_for(&ctx, &mut panel, pos, 300);
        std::thread::sleep(Duration::from_millis(350));
        assert!(ended(frame(&ctx, &mut panel, Vec::new())), "nothing was drawn for a while");
        assert!(hold_for(&ctx, &mut panel, pos, 0).is_empty());
        frame(&ctx, &mut panel, vec![button(pos, false)]);

        hold_for(&ctx, &mut panel, pos, 300);
        panel.state.paused = true;
        assert!(ended(frame(&ctx, &mut panel, Vec::new())), "stopped");
        panel.state.paused = false;
        assert!(frame(&ctx, &mut panel, Vec::new()).is_empty(), "resuming needs a new press");
        frame(&ctx, &mut panel, vec![button(pos, false)]);

        let sent = hold_for(&ctx, &mut panel, pos, 2300);
        assert!(matches!(sent.last(), Some(ToApp::Touch { motors, .. }) if motors.is_empty()), "past the longest hold");
    }

    #[test]
    fn muscles_are_picked_then_played_after_a_hold() {
        use crate::owo::model::Muscle;
        let ctx = context();
        let mut panel = on_page("Controls");
        let suit = |wait| TileKind::Muscles { muscles: vec![Muscle::PectoralR, Muscle::ArmL, Muscle::DorsalL], sensations: vec!["Tap".into(), "Punch".into()], power: 0.4, wait };
        panel.state.pinned.tiles = vec![tile("owo", suit(0), false)];
        assert!(press(&ctx, &mut panel, "owo").is_empty());
        let hold = |panel: &mut Panel| {
            let pos = find(&ctx, panel, "Hold to play").center();
            press_down(&ctx, panel, pos);
            std::thread::sleep(pages::FIRE_HOLD);
            let sent = frame(&ctx, panel, Vec::new());
            frame(&ctx, panel, vec![button(pos, false)]);
            sent
        };
        assert!(hold(&mut panel).is_empty(), "no muscle picked");
        for label in ["Right chest", "Left arm", "Punch", "Left arm", "Back", "Upper left"] {
            let at = if label == "Back" { panel.touch.rects.iter().filter(|(name, _)| name == "Back").last().unwrap().1.center() } else { find(&ctx, &mut panel, label).center() };
            assert!(press_down(&ctx, &mut panel, at).is_empty());
            assert!(frame(&ctx, &mut panel, vec![button(at, false)]).is_empty(), "{label} only picks");
        }
        assert_eq!(hold(&mut panel), vec![ToApp::Sensation { group_id: "g".into(), control_id: "owo".into(), sensation: 1, muscles: vec![Muscle::PectoralR, Muscle::DorsalL] }]);
        panel.state.pinned.tiles[0].kind = suit(2);
        assert!(hold(&mut panel).is_empty(), "cooling down");
        panel.state.pinned.tiles[0].kind = suit(0);
        panel.state.paused = true;
        assert!(hold(&mut panel).is_empty(), "stopped");
    }

    #[test]
    fn the_overlay_page_brings_the_panel_here_and_back() {
        let ctx = context();
        let mut panel = on_page("Overlay");
        frame(&ctx, &mut panel, Vec::new());
        assert!(!panel.touch.rects.iter().any(|(name, _)| name == "Bring it here"));
        panel.state.panel.movable = true;
        assert_eq!(press(&ctx, &mut panel, "Bring it here"), vec![]);
        assert_eq!(panel.take_place(), Some(Place::Here));
        assert_eq!(panel.take_place(), None);
        press(&ctx, &mut panel, "Reset on wrist");
        assert_eq!(panel.take_place(), Some(Place::Wrist));
        panel.set_floating(true);
        press(&ctx, &mut panel, "Back to wrist");
        assert_eq!(panel.take_place(), Some(Place::Wrist));
    }
}
