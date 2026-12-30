use std::collections::HashMap;
use crate::duration;
use std::time::Duration;

use egui::{Align, Align2, Color32, Layout, Rect, Sense, Stroke, Ui, UiBuilder, Vec2};

use super::body::Body;
use super::recorder::Recorder;
use super::Page;
use crate::wrist::protocol::{Pinned, Pattern, ShockMode, State, Tile, TileKind, ToApp};
use crate::wrist::ui::theme::{icon, Theme, GAP, LINE_HEIGHT, LIST_GAP, ROW_HEIGHT, SMALL, TEXT, TILE_ROUND};
use crate::wrist::ui::widgets::{self, Scroll};
use crate::wrist::ui::Cx;

/// Shocks and the OWO Skin fire after this long a hold.
pub const FIRE_HOLD: Duration = Duration::from_millis(600);
/// A dragged level goes out once it's moved this much.
const LEVEL_STEP: f64 = 0.02;
const COLUMNS: usize = 3;
const ROWS: usize = 3;
const HINT_HEIGHT: f32 = 16.0;
/// Up to this many options are taller: they all fit on the page.
const FEW_OPTIONS: usize = 10;

#[derive(Clone, Copy)]
struct Choice {
    power: f64,
    time: f64,
    pick: usize
}

#[derive(Clone, PartialEq)]
enum View {
    Favorites,
    Group(String)
}

impl View {
    fn tiles<'a>(&self, pinned: &'a Pinned) -> Vec<&'a Tile> {
        if pinned.groups.is_empty() {
            return pinned.tiles.iter().collect();
        }
        match self {
            View::Favorites => pinned.favorites.iter().filter_map(|id| pinned.tiles.iter().find(|tile| &tile.control_id == id)).collect(),
            View::Group(id) => pinned.tiles.iter().filter(|tile| &tile.group_id == id).collect()
        }
    }

    fn name<'a>(&self, pinned: &'a Pinned) -> &'a str {
        match self {
            View::Favorites => "★ Favorites",
            View::Group(id) => pinned.groups.iter().find(|group| &group.id == id).map_or("", |group| group.name.as_str())
        }
    }
}

#[derive(Default)]
pub struct Controls {
    grid: Grid,
    starring: bool,
    picking_profile: bool,
    profile_scroll: Scroll
}

#[derive(Clone, Copy, PartialEq)]
enum Favorites {
    None,
    Shown,
    Starring
}

#[derive(Default)]
pub struct Grid {
    view: Option<View>,
    grid_scroll: Scroll,
    group_row: Scroll,
    /// The control whose own page is open, instead of the tiles.
    menu: Option<String>,
    menu_scroll: Scroll,
    choices: HashMap<String, Choice>,
    recorder: Recorder,
    body: Body,
    recording: bool
}

impl Page for Controls {
    fn icon(&self) -> &'static str {
        icon::CONTROLS
    }

    fn name(&self) -> &'static str {
        "Controls"
    }

    fn leave(&mut self) {
        self.grid.close();
        self.picking_profile = false;
        self.starring = false;
    }

    fn show(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        if self.picking_profile {
            return self.profiles(ui, state, cx);
        }
        let pinned = &state.pinned;
        if self.grid.open_control(ui, cx, pinned, state.paused) {
            return;
        }
        let home = &state.home;
        widgets::header(ui, cx, "Controls", pinned.avatar.as_deref().unwrap_or("No avatar"), |ui, cx| {
            if !home.profiles.is_empty() {
                let profile = home.profile.as_ref().and_then(|id| home.profiles.iter().find(|p| &p.id == id)).map_or("No profile", |p| p.name.as_str());
                if widgets::icon_button(ui, cx, "Profile", icon::PROFILE, profile, 96.0) {
                    self.picking_profile = true;
                    self.profile_scroll = Scroll::default();
                }
            }
            if !pinned.tiles.is_empty() && widgets::icon_button(ui, cx, "Favorites mode", "", if self.starring { "Done" } else { "★" }, 60.0) {
                self.starring = !self.starring;
            }
        });
        if pinned.tiles.is_empty() {
            return widgets::empty(ui, cx, "This avatar has no controls yet");
        }
        self.grid.tiles(ui, cx, pinned, if self.starring { Favorites::Starring } else { Favorites::Shown });
    }
}

impl Grid {
    pub fn close(&mut self) {
        self.menu = None;
        self.recording = false;
    }

    pub fn open_control(&mut self, ui: &mut Ui, cx: &mut Cx, pinned: &Pinned, paused: bool) -> bool {
        // Gone since, or locked: back to the tiles.
        let open = self.menu.as_ref().and_then(|id| pinned.tiles.iter().find(|tile| &tile.control_id == id && !tile.locked));
        let Some(tile) = open else {
            self.close();
            return false;
        };
        match &tile.kind {
            TileKind::Shock { .. } => self.shock(ui, cx, tile),
            TileKind::VoicePick { .. } => self.voice(ui, cx, tile),
            TileKind::Body { .. } => {
                if self.body.draw_on(ui, cx, tile, paused) {
                    self.menu = None;
                }
            }
            TileKind::Muscles { .. } => {
                if self.body.pick_muscles(ui, cx, tile, paused) {
                    self.menu = None;
                }
            }
            TileKind::Pattern { mine, longest, .. } if self.recording && *longest > 0 => {
                self.recording = !self.recorder.show(ui, cx, tile, *mine, *longest, paused);
            }
            TileKind::Pattern { .. } => self.patterns(ui, cx, tile),
            _ => self.menu(ui, cx, tile)
        }
        true
    }

    pub fn theirs(&mut self, ui: &mut Ui, cx: &mut Cx, controls: &Pinned) {
        self.tiles(ui, cx, controls, Favorites::None);
    }

    fn tiles(&mut self, ui: &mut Ui, cx: &mut Cx, pinned: &Pinned, favorites: Favorites) {
        let view = self.view(pinned);
        let shown = view.tiles(pinned);
        let starring = favorites == Favorites::Starring;
        let below = if starring { HINT_HEIGHT + GAP } else { 0.0 } + if pinned.groups.is_empty() { 0.0 } else { LINE_HEIGHT + GAP };
        let grid = ui.allocate_exact_size(Vec2::new(ui.available_width(), ui.available_height() - below), Sense::hover()).0;
        let mut grid_ui = ui.new_child(UiBuilder::new().max_rect(grid).layout(Layout::top_down(Align::Min)));
        let height = (grid.height() - LIST_GAP * (ROWS - 1) as f32) / ROWS as f32;
        let rows: Vec<&[&Tile]> = shown.chunks(COLUMNS).collect();
        let mut opened = None;
        let empty = if view == View::Favorites { "No favorites yet: press ★, then the controls you want here" } else { "Nothing in this group" };
        widgets::scroll_list(&mut grid_ui, cx, &mut self.grid_scroll, &rows, |_| height, empty, |ui, cx, row| {
            let rect = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover()).0;
            let width = (rect.width() - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
            for (i, tile) in row.iter().enumerate() {
                let rect = Rect::from_min_size(rect.min + Vec2::new(i as f32 * (width + GAP), 0.0), Vec2::new(width, height));
                let before = cx.actions.len();
                let open = show_tile(ui, cx, rect, tile);
                if starring {
                    cx.actions.truncate(before);
                    let favorite = pinned.favorites.contains(&tile.control_id);
                    if favorite {
                        ui.painter().rect_stroke(rect.shrink(1.25), TILE_ROUND, Stroke::new(2.5_f32, cx.theme.hot), egui::StrokeKind::Middle);
                        widgets::text(ui, rect.right_bottom() - Vec2::new(14.0, 10.0), Align2::RIGHT_BOTTOM, "★", 20.0, cx.theme.hot, 30.0);
                    } else {
                        ui.painter().rect_filled(rect, TILE_ROUND, Color32::from_black_alpha(120));
                    }
                    if cx.clicked(rect) {
                        cx.actions.push(ToApp::Favorite { control_id: tile.control_id.clone(), on: !favorite });
                    }
                } else if open {
                    opened = Some(*tile);
                }
            }
        });
        if let Some(tile) = opened {
            self.menu = Some(tile.control_id.clone());
            self.menu_scroll = menu_start(tile);
            self.body.open(&tile.control_id);
        }
        if starring {
            let rect = ui.allocate_exact_size(Vec2::new(ui.available_width(), HINT_HEIGHT), Sense::hover()).0;
            widgets::text(ui, rect.left_center(), Align2::LEFT_CENTER, "Press a control to add it to Favorites or take it out", SMALL, cx.theme.muted, rect.width());
        }
        if !pinned.groups.is_empty() {
            let views: Vec<View> = (favorites != Favorites::None).then_some(View::Favorites).into_iter().chain(pinned.groups.iter().map(|group| View::Group(group.id.clone()))).collect();
            let chips: Vec<(&str, bool)> = views.iter().map(|each| (each.name(pinned), *each == view)).collect();
            if let Some(picked) = widgets::scroll_row(ui, cx, &mut self.group_row, &chips) {
                self.view = Some(views[picked].clone());
                self.grid_scroll = Scroll::default();
            }
        }
    }

    /// A `TileKind::Menu`'s list, on the whole page: picking one sends it and keeps the list open,
    /// so you can try several.
    fn menu(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile) {
        let TileKind::Menu { options, current } = &tile.kind else {
            return;
        };
        let back = widgets::back_header(ui, cx, &tile.name, current.and_then(|at| options.get(at)).map_or("", String::as_str));
        let items: Vec<(usize, &String)> = options.iter().enumerate().collect();
        let rows: Vec<&[(usize, &String)]> = items.chunks(2).collect();
        let height = option_height(options.len());
        let mut picked = None;
        widgets::scroll_list(ui, cx, &mut self.menu_scroll, &rows, |_| height, "Nothing to pick", |ui, cx, row| {
            widgets::halves(ui, cx, height, row, |ui, cx, rect, (i, name)| {
                let locked = tile.blocked.contains(i);
                if unless(cx, locked, |cx| widgets::line_in(ui, cx, rect, name, if locked { "Locked" } else { "" }, *current == Some(*i))) {
                    picked = Some(*i);
                }
            });
        });
        if let Some(pick) = picked {
            cx.actions.push(ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: None, pick: Some(pick), time: None });
        }
        if back {
            self.menu = None;
        }
    }

    fn patterns(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile) {
        let TileKind::Pattern { patterns, current, status, mine, longest } = &tile.kind else {
            return;
        };
        let back = widgets::back_header(ui, cx, &tile.name, status);
        let mut items: Vec<Option<(usize, &Pattern)>> = patterns.iter().enumerate().map(Some).collect();
        if *longest > 0 {
            items.insert(1, None);
        }
        let rows: Vec<&[Option<(usize, &Pattern)>]> = items.chunks(2).collect();
        let (mut picked, mut record) = (None, false);
        widgets::scroll_list(ui, cx, &mut self.menu_scroll, &rows, |_| ROW_HEIGHT, "", |ui, cx, row| {
            widgets::halves(ui, cx, ROW_HEIGHT, row, |ui, cx, rect, item| match item {
                Some((i, pattern)) => {
                    let on = *current == Some(*i);
                    let locked = tile.blocked.contains(i);
                    let pressed = unless(cx, locked, |cx| widgets::choice(ui, cx, rect, &pattern.name, on, |ui, cx| {
                        if locked {
                            return widgets::text(ui, rect.right_center() - Vec2::new(14.0, 0.0), Align2::RIGHT_CENTER, "Locked", SMALL, cx.theme.muted, 90.0).width() + GAP;
                        }
                        if pattern.shape.is_empty() {
                            return 0.0;
                        }
                        let graph = Rect::from_center_size(rect.right_center() - Vec2::new(56.0, 0.0), Vec2::new(84.0, 24.0));
                        widgets::graph(ui, graph, pattern.shape.iter().map(|level| f64::from(*level) / 100.0), pattern.shape.len(), if on { cx.theme.fg } else { cx.theme.secondary });
                        96.0
                    }));
                    if pressed {
                        picked = Some(*i);
                    }
                }
                None => {
                    record = widgets::choice(ui, cx, rect, "Record your own", *mine, |ui, cx| {
                        widgets::icon(ui, rect.right_center() - Vec2::new(22.0, 0.0), icon::NEXT, 18.0, cx.theme.fg);
                        30.0
                    });
                }
            });
        });
        if let Some(pick) = picked {
            cx.actions.push(ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: None, pick: Some(pick), time: None });
        }
        if record {
            self.recorder.open(&tile.control_id);
            self.recording = true;
        }
        if back {
            self.menu = None;
        }
    }

    fn shock(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile) {
        let TileKind::Shock { mode, power, time, wait } = &tile.kind else {
            return;
        };
        let seconds = |ms: f64| duration::text(ms.round() as u64);
        let back = widgets::back_header(ui, cx, &tile.name, match mode { ShockMode::Shock => "Shock", ShockMode::Vibrate => "Vibration", ShockMode::Beep => "Beep" });
        let choice = self.choices.entry(tile.control_id.clone()).or_insert(Choice { power: power[0], time: time[0], pick: 0 });
        choice.power = choice.power.clamp(power[0], power[1]);
        choice.time = choice.time.clamp(time[0], time[1]);
        let range = |range: &[f64; 2]| range[0] as f32..=range[1] as f32;
        let beep = *mode == ShockMode::Beep;
        if beep {
            choice.power = power[0];
        } else if let Some(picked) = widgets::fader(ui, cx, "Power", choice.power as f32, range(power), 1.0, |value| format!("{value:.0} %")) {
            choice.power = f64::from(picked);
        }
        if let Some(picked) = widgets::fader(ui, cx, "Time", choice.time as f32, range(time), 100.0, |value| seconds(f64::from(value))) {
            choice.time = f64::from(picked);
        }
        let rect = ui.available_rect_before_wrap();
        let label = match mode {
            ShockMode::Shock => "Hold to shock",
            ShockMode::Vibrate => "Hold to vibrate",
            ShockMode::Beep => "Hold to beep"
        };
        let color = shock_color(cx.theme, *mode);
        let hint = if beep { seconds(choice.time) } else { format!("{:.0} % for {}", choice.power, seconds(choice.time)) };
        if widgets::hold_action(ui, cx, rect, label, &hint, color, FIRE_HOLD, *wait) {
            cx.actions.push(ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: Some(choice.power), pick: None, time: Some(choice.time) });
        }
        if back {
            self.menu = None;
        }
    }

    fn voice(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile) {
        let TileKind::VoicePick { effects, pick, level, on, seconds, left } = &tile.kind else {
            return;
        };
        let timed = *on && *left > 0;
        let status = match (on, timed) {
            (true, true) => format!("{} left", duration::seconds(*left)),
            (true, false) => "On".to_owned(),
            (false, _) => "Off".to_owned()
        };
        let back = widgets::back_header(ui, cx, &tile.name, &status);
        let choice = self.choices.entry(tile.control_id.clone()).or_insert(Choice { power: *level, time: 0.0, pick: *pick });
        choice.pick = choice.pick.min(effects.len() - 1);
        let range = tile.range.unwrap_or([0.0, 1.0]);
        choice.power = choice.power.clamp(range[0], range[1]);
        let (shown, strength) = if *on { (*pick, *level) } else { (choice.pick, choice.power) };
        cx.clip = on.then_some(Rect::NOTHING);
        let items: Vec<(usize, &String)> = effects.iter().enumerate().collect();
        for row in items.chunks(2) {
            widgets::halves(ui, cx, ROW_HEIGHT, row, |ui, cx, rect, (i, name)| {
                if widgets::line_in(ui, cx, rect, name, "", shown == *i) {
                    choice.pick = *i;
                }
            });
        }
        if let Some(picked) = widgets::fader(ui, cx, "Strength", strength as f32, range[0] as f32..=range[1] as f32, 0.05, |share| format!("{:.0} %", share * 100.0)) {
            choice.power = f64::from(picked);
        }
        cx.clip = None;

        let rect = ui.available_rect_before_wrap();
        let rect = rect.with_max_y(rect.bottom().min(rect.top() + 96.0));
        let split = rect.left() + (rect.width() - GAP) * 0.6;
        let send = |pick: Option<usize>, time: Option<f64>| ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: pick.map(|_| choice.power), pick, time };
        let (label, hint) = if *on { ("Turn off", if timed { "It ends by itself" } else { "It stays on until then" }) } else { ("Turn on", "Until you turn it off") };
        if widgets::action(ui, cx, rect.with_max_x(split), label, hint, *on, !timed) {
            cx.actions.push(send((!on).then_some(choice.pick), None));
        }
        let ready = !on && *left == 0;
        let hint = if !on && *left > 0 { format!("Ready in {}", duration::seconds(*left)) } else { "Then it stops".to_owned() };
        if widgets::action(ui, cx, rect.with_min_x(split + GAP), &duration::seconds(*seconds), &hint, timed, ready) {
            cx.actions.push(send(Some(choice.pick), Some(*seconds as f64 * 1000.0)));
        }
        if back {
            self.menu = None;
        }
    }

    fn view(&self, pinned: &Pinned) -> View {
        let first = || pinned.groups.first().map(|group| View::Group(group.id.clone()));
        let auto = || if pinned.favorites.is_empty() { first().unwrap_or(View::Favorites) } else { View::Favorites };
        match &self.view {
            Some(View::Group(id)) if !pinned.groups.iter().any(|group| &group.id == id) => auto(),
            Some(view) => view.clone(),
            None => auto()
        }
    }

}

impl Controls {
    fn profiles(&mut self, ui: &mut Ui, state: &State, cx: &mut Cx) {
        let home = &state.home;
        let back = widgets::back_header(ui, cx, "Profile", "");
        let choices: Vec<(Option<&String>, &str)> = std::iter::once((None, "No profile")).chain(home.profiles.iter().map(|p| (Some(&p.id), p.name.as_str()))).collect();
        let mut picked = None;
        widgets::scroll_list(ui, cx, &mut self.profile_scroll, &choices, |_| LINE_HEIGHT, "", |ui, cx, (id, name)| {
            if widgets::line(ui, cx, name, "", *id == home.profile.as_ref()) {
                picked = Some(id.cloned());
            }
        });
        self.picking_profile = !back && picked.is_none();
        if let Some(id) = picked {
            cx.actions.push(ToApp::Profile { id });
        }
    }
}

fn unless<T>(cx: &mut Cx, locked: bool, draw: impl FnOnce(&mut Cx) -> T) -> T {
    let clip = cx.clip;
    if locked {
        cx.clip = Some(Rect::NOTHING);
    }
    let drawn = draw(cx);
    cx.clip = clip;
    drawn
}

fn step_to(tile: &Tile, at: usize, count: usize, by: usize) -> usize {
    (1..count).map(|n| (at + n * by) % count).find(|to| !tile.blocked.contains(to)).unwrap_or(at)
}

fn option_height(count: usize) -> f32 {
    if count > FEW_OPTIONS { LINE_HEIGHT } else { ROW_HEIGHT }
}

/// A long list opens with the option it's on in view, a row below the top.
fn menu_start(tile: &Tile) -> Scroll {
    match &tile.kind {
        TileKind::Menu { options, current: Some(current) } => Scroll::at((*current / 2).saturating_sub(1) as f32 * (option_height(options.len()) + LIST_GAP)),
        TileKind::Pattern { current: Some(current), .. } => Scroll::at(current.div_ceil(2).saturating_sub(1) as f32 * (ROW_HEIGHT + LIST_GAP)),
        _ => Scroll::default()
    }
}

fn shock_color(theme: &Theme, mode: ShockMode) -> Color32 {
    match mode {
        ShockMode::Shock => theme.stop,
        ShockMode::Vibrate => theme.secondary,
        ShockMode::Beep => theme.hot
    }
}

/// Draws a tile and acts on it. Returns true when its own page should open.
fn show_tile(ui: &Ui, cx: &mut Cx, rect: Rect, tile: &Tile) -> bool {
    let theme = cx.theme;
    let key = format!("{}/{}", tile.group_id, tile.control_id);
    let waiting = matches!(tile.kind, TileKind::Voice { timed: true, left: 1.., .. } | TileKind::Hold { wait: 1.., .. });
    let usable = !tile.locked && tile.kind != TileKind::AppOnly;
    let hold = usable && matches!(tile.kind, TileKind::Hold { .. } | TileKind::Shock { .. } | TileKind::Muscles { .. });
    let on = usable && match &tile.kind {
        TileKind::Toggle { on } => *on,
        TileKind::Level { value } => *value > 0.0,
        TileKind::Voice { on, .. } | TileKind::VoicePick { on, .. } => *on,
        TileKind::Pattern { current, .. } => *current != Some(0),
        _ => false
    };
    let shade = match &tile.kind {
        TileKind::Hold { mode, .. } | TileKind::Shock { mode, .. } => shock_color(theme, *mode),
        _ => theme.stop
    };
    if on {
        widgets::lit(ui, theme, rect, TILE_ROUND, theme.primary);
    } else if hold {
        ui.painter().rect_filled(rect, TILE_ROUND, shade.gamma_multiply(0.24));
    } else {
        widgets::well(ui, theme, rect);
        if usable && !waiting && widgets::hovered(ui, rect) {
            ui.painter().rect_filled(rect, TILE_ROUND, theme.raised.gamma_multiply(0.6));
        }
    }
    cx.mark(&tile.name, rect);
    if usable && !waiting {
        cx.pressable(rect);
    }
    if usable && matches!(tile.kind, TileKind::Level { .. }) {
        cx.slider(rect);
    }
    let detail = |label: &str| widgets::text(ui, rect.left_bottom() + Vec2::new(14.0, -12.0), Align2::LEFT_BOTTOM, label, SMALL, if on { theme.fg } else { theme.muted }, rect.width() - 28.0);
    let corner = rect.right_top() + Vec2::new(-20.0, 21.0);
    // A hold lets go when the pointer slides off; a level keeps following it.
    let down = |inside: bool| if usable && !waiting && !cx.scrolling() { cx.held(ui, rect, inside) } else { None };
    let press = |level: Option<f64>| ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level, pick: None, time: None };
    let mut open = false;
    match &tile.kind {
        _ if tile.locked => {
            detail("Locked");
            widgets::icon(ui, corner, icon::LOCK, 16.0, theme.muted);
        }
        TileKind::AppOnly => {
            detail("In the app");
        }
        TileKind::Menu { options, current } => {
            detail(current.and_then(|at| options.get(at)).map_or("Press for the list", String::as_str));
            widgets::icon(ui, corner, icon::NEXT, 18.0, theme.fg);
            open = cx.clicked(rect);
        }
        TileKind::Body { parts, .. } => {
            detail(&parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>().join(", "));
            widgets::icon(ui, corner, icon::NEXT, 18.0, theme.fg);
            open = cx.clicked(rect);
        }
        TileKind::Muscles { power, wait, .. } => {
            detail(&if *wait > 0 { format!("Ready in {}", duration::seconds(*wait)) } else { format!("Up to {:.0} %", power * 100.0) });
            widgets::icon(ui, corner, icon::NEXT, 18.0, theme.fg);
            open = cx.clicked(rect);
        }
        TileKind::Pattern { status, .. } => {
            detail(status);
            widgets::icon(ui, corner, icon::NEXT, 18.0, theme.fg);
            open = cx.clicked(rect);
        }
        TileKind::Step { option, at, count } => {
            widgets::text(ui, corner + Vec2::new(6.0, 0.0), Align2::RIGHT_CENTER, &format!("{} / {count}", at + 1), SMALL, theme.muted, 50.0);
            widgets::text(ui, rect.left_top() + Vec2::new(14.0, 40.0), Align2::LEFT_CENTER, option, 13.5, theme.fg, rect.width() - 28.0);
            let count = (*count).max(1);
            let sides = [(rect.with_max_x(rect.center().x), icon::BACK, step_to(tile, *at, count, count - 1), "before"), (rect.with_min_x(rect.center().x), icon::NEXT, step_to(tile, *at, count, 1), "after")];
            let arrows = Rect::from_min_max(rect.left_bottom() + Vec2::new(8.0, -42.0), rect.right_bottom() - Vec2::splat(8.0));
            for (half, symbol, to, side) in sides {
                let arrow = arrows.intersect(half.shrink2(Vec2::new(3.0, 0.0)));
                ui.painter().rect_filled(arrow, 13.0_f32, theme.raised.gamma_multiply(if widgets::hovered(ui, half) { 1.8 } else { 1.0 }));
                widgets::icon(ui, arrow.center(), symbol, 20.0, theme.fg);
                cx.mark(&format!("{} {side}", tile.name), half);
                if cx.clicked(half) {
                    cx.actions.push(ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: None, pick: Some(to), time: None });
                }
            }
        }
        TileKind::Voice { effect, on, timed, left } => {
            detail(&match (timed, on, left) {
                (false, true, _) => format!("{effect} · On"),
                (false, false, _) => format!("{effect} · Off"),
                (true, true, _) => format!("{effect} · {} left", duration::seconds(*left)),
                (true, false, 1..) => format!("Ready in {}", duration::seconds(*left)),
                (true, false, 0) => format!("{effect} · Press to start")
            });
            if !timed {
                ui.painter().circle_filled(corner, 5.0, if *on { theme.primary } else { theme.line.gamma_multiply(2.0) });
            }
            if !waiting && cx.clicked(rect) {
                cx.actions.push(press(None));
            }
        }
        TileKind::VoicePick { effects, pick, on, left, .. } => {
            let effect = effects.get(*pick).map_or("", String::as_str);
            detail(&match (on, left) {
                (true, 0) => format!("{effect} · On"),
                (true, _) => format!("{effect} · {} left", duration::seconds(*left)),
                _ => "Pick an effect".to_owned()
            });
            widgets::icon(ui, corner, icon::NEXT, 18.0, theme.fg);
            open = cx.clicked(rect);
        }
        TileKind::Shock { mode, power, time, wait } => {
            detail(&if *wait > 0 { format!("Ready in {}", duration::seconds(*wait)) } else if *mode == ShockMode::Beep { format!("Beep up to {}", duration::text(time[1] as u64)) } else { format!("Up to {:.0} % · {}", power[1], duration::text(time[1] as u64)) });
            widgets::icon(ui, corner, icon::NEXT, 18.0, theme.fg);
            open = cx.clicked(rect);
        }
        TileKind::Toggle { .. } | TileKind::Press => {
            detail(match &tile.kind {
                TileKind::Toggle { .. } if on => "On",
                TileKind::Toggle { .. } => "Off",
                _ => "Press to apply"
            });
            if matches!(tile.kind, TileKind::Toggle { .. }) {
                ui.painter().circle_filled(corner, 5.0, if on { theme.primary } else { theme.line.gamma_multiply(2.0) });
            }
            if cx.clicked(rect) {
                cx.actions.push(press(None));
            }
        }
        TileKind::Level { value } => {
            // The whole tile is the slider, dragged along; the level shows right away, before the
            // app echoes it.
            let level = match down(false) {
                Some(pos) => {
                    let [min, max] = tile.range.unwrap_or([0.0, 1.0]);
                    let level = widgets::track_level(rect, pos.x).clamp(min, max);
                    if cx.drag(&key, level, LEVEL_STEP) {
                        cx.actions.push(press(Some(level)));
                    }
                    level
                }
                None => *value
            };
            widgets::track(ui, cx, rect, rect.bottom() - 24.0, level);
            widgets::bold(ui, rect.right_top() + Vec2::new(-14.0, 12.0), Align2::RIGHT_TOP, &format!("{} %", (level * 100.0).round()), TEXT, theme.fg, 60.0);
        }
        TileKind::Hold { mode, wait } => {
            let held = down(true).is_some();
            let (progress, fire) = cx.hold(&key, held, FIRE_HOLD);
            if fire {
                cx.actions.push(press(None));
                cx.forget_press();
            }
            if progress > 0.0 {
                let filled = rect.with_max_x(rect.left() + rect.width() * progress);
                ui.painter().with_clip_rect(filled).rect_filled(rect, TILE_ROUND, shade.gamma_multiply(0.55));
            }
            if *wait > 0 {
                detail(&format!("Ready in {}", duration::seconds(*wait)));
            } else {
                detail(if progress > 0.0 { "Keep holding" } else if *mode == ShockMode::Beep { "Hold to beep" } else { "Hold to fire" });
            }
            widgets::icon(ui, corner, icon::SHOCK, 17.0, shade.lerp_to_gamma(Color32::WHITE, 0.35));
        }
    }
    // Last, over a level's fill.
    let color = if usable { theme.fg } else { theme.muted };
    widgets::bold(ui, rect.left_top() + Vec2::new(14.0, 12.0), Align2::LEFT_TOP, &tile.name, TEXT, color, rect.width() - if matches!(tile.kind, TileKind::Level { .. }) && !tile.locked { 76.0 } else { 48.0 });
    open
}
