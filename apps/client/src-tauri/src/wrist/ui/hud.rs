//! The HUD at one spot of your view: a few small cards, one per thing it shows there (see
//! `crate::overlay::model::HudSettings`), stacked toward that edge and each as wide as what's on
//! it. Display only: nothing on it is pressed.
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Align2, Color32, FontFamily, FontId, Layout, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, Vec2};

use super::theme::{icon, slot_color, Theme, BOLD, TILE_ROUND};
use super::{widgets, Cx, Touch};
use crate::addons::State as Status;
use crate::overlay::model::{HudCard, Spot};
use crate::wrist::protocol::{Ask, Entry, Location, RemoteFolder, RemoteLast, RemoteSlot, State, ToApp, ToyRow, VoiceAnswer};
use crate::voice_commands::{Outcome, YES_WITHIN};

/// One spot's layout size in points. The cards take what they need of it, from its edge; the rest
/// stays clear, and what doesn't fit is left out.
pub const HUD_SIZE: Vec2 = Vec2::new(340.0, 290.0);
/// Between the cards, and around them so their outlines aren't cut.
const SPACE: f32 = 6.0;
const EDGE: f32 = 1.0;
const TEXT: f32 = 14.0;
const SMALL: f32 = 12.0;
const ROW: f32 = 40.0;
const TOYS_ROW: f32 = 52.0;
const TWO_LINES: f32 = 52.0;
const VOICE_WIDTH: f32 = 270.0;
const GAP: f32 = 10.0;
const DISC: f32 = 28.0;
const RING: f32 = 38.0;
const TEXT_PAD: f32 = 14.0;
const TOY_GAP: f32 = 16.0;
/// The last action stays this long, then fades out over `FADE`.
const LAST_FOR: Duration = Duration::from_secs(6);
const FADE: Duration = Duration::from_secs(1);
const MAX_TOYS: usize = 4;
const EASE_PER_SECOND: f64 = 14.0;
const SETTLED: f64 = 0.002;
const NAME_WIDTH: f32 = 160.0;
const MAX_WARNINGS: usize = 2;
const RADIAL_FOR: Duration = Duration::from_secs(8);
const HOLD: Duration = Duration::from_secs(1);
const MAX_REMOTE_LINES: usize = 2;

#[derive(Default)]
pub struct Hud {
    spot: Spot,
    state: State,
    theme: Theme,
    shown: HashMap<String, f64>,
    last_frame: Option<Instant>
}

impl Hud {
    pub fn new(spot: Spot) -> Self {
        Self { spot, ..Self::default() }
    }

    fn ease_toys(&mut self) -> (Vec<ToyRow>, bool) {
        let now = Instant::now();
        let elapsed = self.last_frame.map_or(1.0 / 60.0, |last| now.duration_since(last).as_secs_f64());
        self.last_frame = Some(now);
        let keep = (-elapsed * EASE_PER_SECOND).exp();
        let mut easing = false;
        let toys = self
            .state
            .toys
            .iter()
            .map(|toy| {
                let shown = self.shown.entry(toy.name.clone()).or_insert(toy.level);
                *shown = toy.level + (*shown - toy.level) * keep;
                if (*shown - toy.level).abs() < SETTLED {
                    *shown = toy.level;
                } else {
                    easing = true;
                }
                ToyRow { level: *shown, ..toy.clone() }
            })
            .collect();
        self.shown.retain(|name, _| self.state.toys.iter().any(|toy| &toy.name == name));
        if !easing {
            self.last_frame = None;
        }
        (toys, easing)
    }

    pub fn set_state(&mut self, state: State) {
        if state.theme != self.state.theme {
            self.theme = Theme::new(&state.theme);
        }
        self.state = state;
    }

    /// Draws the HUD. Returns nothing pressed, and whether to draw again soon (the last action is
    /// fading).
    pub fn show(&mut self, ctx: &egui::Context) -> (Vec<ToApp>, bool) {
        let cards = self.state.hud.cards_at(self.spot);
        let (toys, easing) = if cards.contains(&HudCard::Toys) { self.ease_toys() } else { (Vec::new(), false) };
        let mut touch = Touch::default();
        let mut cx = Cx { theme: &self.theme, actions: Vec::new(), floating: false, place: None, again: easing, clip: None, touch: &mut touch };
        let (state, spot) = (&self.state, self.spot);

        let mut rows: Vec<(f32, f32, Row)> = Vec::new();
        for card in cards {
            match card {
                HudCard::Status => rows.push((ROW, 1.0, Row::Status)),
                HudCard::Location => rows.extend(state.location.as_ref().map(|location| (ROW, 1.0, Row::Location(location)))),
                HudCard::LastAction => {
                    let Some(entry) = state.activity.first() else { continue };
                    let age = Duration::from_millis(now_ms().saturating_sub(entry.at));
                    if age < LAST_FOR + FADE {
                        let fading = age.saturating_sub(LAST_FOR);
                        cx.again = true;
                        let left = 1.0 - age.as_secs_f32() / LAST_FOR.as_secs_f32();
                        rows.push((ROW, 1.0 - fading.as_secs_f32() / FADE.as_secs_f32(), Row::Last(entry, left.max(0.0))));
                    }
                }
                HudCard::RadialHelper => {
                    let Some(last) = state.remote.last.as_ref() else { continue };
                    let age = Duration::from_millis(now_ms().saturating_sub(last.at));
                    let found = state.remote.folders.iter().find_map(|folder| folder.slots.iter().find(|slot| slot.key == last.key).map(|slot| (folder, slot)));
                    if let (true, Some((folder, slot))) = (age < RADIAL_FOR, found) {
                        rows.push((ROW, 1.0, Row::Radial(folder, slot, last)));
                    }
                }
                HudCard::Remotes => {
                    let away = state.remote.folders.iter().filter(|folder| folder.who.is_some() && !folder.online);
                    rows.extend(away.take(MAX_REMOTE_LINES).map(|folder| (ROW, 1.0, Row::RemoteAway(folder))));
                }
                HudCard::ControlledBy => rows.extend(state.asking.iter().take(MAX_REMOTE_LINES).map(|ask| (ROW, 1.0, Row::Asking(&ask.name, ask.wants().to_owned(), true)))
                    .chain(state.toy_asks.iter().take(MAX_REMOTE_LINES).map(|ask| (ROW, 1.0, Row::Asking(&ask.name, ask.wants(), false))))
                    .chain(state.sync_asks.iter().take(MAX_REMOTE_LINES).map(|ask| (ROW, 1.0, Row::Asking(&ask.name, ask.wants.clone(), false))))),
                HudCard::Leash => rows.extend(state.leash.is_some().then_some((ROW, 1.0, Row::Leash))),
                HudCard::Toys => rows.extend((!toys.is_empty()).then_some((TOYS_ROW, 1.0, Row::Toys(&toys)))),
                HudCard::VoiceCommands => {
                    let answer = state.voice.answer.as_ref();
                    if let Some(question) = answer.filter(|answer| answer.waits_for_yes(now_ms())) {
                        cx.again = true;
                        let age = Duration::from_millis(now_ms().saturating_sub(question.at));
                        rows.push((TWO_LINES, 1.0, Row::Voice(question, 1.0 - age.as_secs_f32() / YES_WITHIN.as_secs_f32())));
                    } else if state.voice.listening {
                        rows.push((ROW, 1.0, Row::Listening));
                    } else if let Some(answer) = answer.filter(|answer| answer.outcome != Outcome::Asking) {
                        let age = Duration::from_millis(now_ms().saturating_sub(answer.at));
                        if age < LAST_FOR + FADE {
                            cx.again = true;
                            let height = if answer.detail.is_empty() && answer.outcome != Outcome::Refused { ROW } else { TWO_LINES };
                            rows.push((height, 1.0 - age.saturating_sub(LAST_FOR).as_secs_f32() / FADE.as_secs_f32(), Row::Voice(answer, 0.0)));
                        }
                    }
                }
                HudCard::Warnings => {
                    let warnings = state.addons.iter().filter(|addon| matches!(addon.state, Status::Warn | Status::Error));
                    rows.extend(warnings.take(MAX_WARNINGS).map(|addon| (ROW, 1.0, Row::Warning(&addon.name, &addon.status, addon.state == Status::Error))));
                }
            }
        }
        let total = |rows: &[(f32, f32, Row)]| rows.iter().map(|(height, _, _)| height + SPACE).sum::<f32>() - SPACE;
        while total(&rows) > HUD_SIZE.y - 2.0 * EDGE {
            rows.remove(if spot.is_top() { rows.len() - 1 } else { 0 });
        }

        ctx.root_ui(|root| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(root, |ui| {
                let mut top = if spot.is_top() { EDGE } else { HUD_SIZE.y - EDGE - total(&rows) };
                for (height, alpha, row) in &rows {
                    card(ui, &mut cx, top, *height, spot.side(), *alpha, row.pads(*height, state), |ui, cx| row.show(ui, cx, state));
                    top += height + SPACE;
                }
            });
        });
        (cx.actions, cx.again)
    }
}

enum Row<'a> {
    /// Sharing or Stopped, and the viewers.
    Status,
    Last(&'a Entry, f32),
    Location(&'a Location),
    Leash,
    Toys(&'a [ToyRow]),
    /// An add-on's name and status, and whether it's an error.
    Warning(&'a str, &'a str, bool),
    Radial(&'a RemoteFolder, &'a RemoteSlot, &'a RemoteLast),
    RemoteAway(&'a RemoteFolder),
    Asking(&'a str, String, bool),
    Listening,
    Voice(&'a VoiceAnswer, f32)
}

impl Row<'_> {
    fn pads(&self, height: f32, state: &State) -> [f32; 2] {
        let around = |shape: f32| (height - shape) / 2.0;
        match self {
            Row::Status if status_note(state).is_none() => [around(DISC); 2],
            Row::Toys(_) => [around(RING), TEXT_PAD],
            Row::RemoteAway(_) | Row::Warning(..) => [TEXT_PAD; 2],
            _ => [around(DISC), TEXT_PAD]
        }
    }

    fn show(&self, ui: &mut Ui, cx: &mut Cx, state: &State) {
        let theme = cx.theme;
        match self {
            Row::Status => {
                let home = &state.home;
                let (text, color) = if state.paused { ("Stopped", theme.stop) } else { ("Sharing", theme.ok) };
                let count = (state.hud.viewers && !state.paused).then(|| home.watching.to_string());
                pill(ui, theme, text, color, count.as_deref());
                if let Some(note) = status_note(state) {
                    label(ui, &note, SMALL, theme.muted, false, 150.0);
                }
            }
            Row::Last(entry, left) => {
                let disc = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
                widgets::initial(ui, disc.center(), DISC / 2.0, &entry.who);
                who_did(ui, theme, &entry.who, &entry.what, 220.0);
                label(ui, &widgets::ago(entry.at), SMALL, theme.muted, false, 50.0);
                time_left(ui, theme, *left);
            }
            Row::Location(location) => {
                let pin = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
                ui.painter().circle_filled(pin.center(), 14.0, theme.secondary.gamma_multiply(0.18));
                widgets::icon(ui, pin.center(), icon::PIN, 15.0, theme.secondary);
                label(ui, &time_here(location.minutes), TEXT, theme.fg, true, 90.0);
                count(ui, theme, icon::USERS, location.people);
                if let Some(friends) = location.friends {
                    count(ui, theme, icon::FRIEND, friends);
                }
            }
            Row::Leash => {
                let Some(pull) = &state.leash else { return };
                let held = arrow(ui, theme, pull.right as f32, pull.forward as f32);
                if held {
                    who_did(ui, theme, &pull.who, "holds the leash", 200.0);
                } else {
                    who_did(ui, theme, &pull.who, "pulls", 160.0);
                    let rect = ui.allocate_exact_size(Vec2::new(56.0, 6.0), Sense::hover()).0;
                    widgets::bar(ui, cx, rect, pull.stretch, theme.secondary);
                }
            }
            Row::Toys(toys) => {
                let mut room = HUD_SIZE.x - 2.0 * EDGE - self.pads(TOYS_ROW, state).iter().sum::<f32>();
                for (at, toy) in toys.iter().take(MAX_TOYS).enumerate() {
                    room -= toy_width(ui, toy) + if at > 0 { TOY_GAP } else { 0.0 };
                    if room < 0.0 {
                        break;
                    }
                    if at > 0 {
                        ui.add_space(TOY_GAP - GAP);
                    }
                    toy_ring(ui, cx, toy);
                }
            }
            Row::Radial(folder, slot, last) => {
                let disc = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
                let siblings: Vec<&RemoteSlot> = folder.slots.iter().filter(|other| other.kind == slot.kind).collect();
                let at = siblings.iter().position(|other| other.key == slot.key).unwrap_or(0);
                mini_wheel(ui, theme, disc, siblings.len(), at, slot_color(slot.index));
                label(ui, &format!("P{}", folder.person), TEXT, slot_color(folder.person.into()), true, 30.0);
                label(ui, &format!("{} {}", slot.kind, slot.index), TEXT, slot_color(slot.index), true, 90.0);
                match &slot.control {
                    Some(control) => label(ui, control, TEXT, theme.fg, false, 130.0),
                    None => label(ui, "not bound", TEXT, theme.hot, false, 90.0)
                }
                let pressed = slot.kind == "Button" && last.value > 0.5;
                if pressed && slot.hold {
                    let held = Duration::from_millis(now_ms().saturating_sub(last.at)).as_secs_f64() / HOLD.as_secs_f64();
                    cx.again |= held < 1.0;
                    let rect = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover()).0;
                    widgets::arc(ui, cx, rect.center(), 9.0, 3.0, held.min(1.0), if held >= 1.0 { theme.ok } else { theme.secondary });
                } else {
                    let value = super::pages::shown_value(slot);
                    if !value.is_empty() {
                        label(ui, &value, SMALL, theme.primary, true, 60.0);
                    }
                }
            }
            Row::RemoteAway(folder) => {
                let rect = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover()).0;
                ui.painter().circle_filled(rect.center(), 4.5, theme.hot);
                label(ui, &format!("P{} {}", folder.person, folder.who.as_deref().unwrap_or("")), TEXT, theme.fg, true, 130.0);
                label(ui, &folder.status, SMALL, theme.muted, false, 150.0);
            }
            Row::Asking(name, wants, hint) => {
                let disc = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
                widgets::initial(ui, disc.center(), DISC / 2.0, name);
                who_did(ui, theme, name, wants, if *hint { 160.0 } else { 270.0 });
                if *hint {
                    label(ui, "Answer on your wrist", SMALL, theme.muted, false, 120.0);
                }
            }
            Row::Listening => {
                let disc = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
                ui.painter().circle_filled(disc.center(), 14.0, theme.primary.gamma_multiply(0.25));
                for (at, half) in [(-6.0, 3.0), (-2.0, 6.5), (2.0, 4.5), (6.0, 2.5)] {
                    let middle = disc.center() + Vec2::new(at, 0.0);
                    ui.painter().line_segment([middle - Vec2::new(0.0, half), middle + Vec2::new(0.0, half)], Stroke::new(2.2_f32, theme.primary));
                }
                label(ui, "Listening…", TEXT, theme.fg, true, 120.0);
            }
            Row::Voice(answer, left) => {
                let refused = answer.text.strip_prefix("Not done: ").unwrap_or(&answer.text);
                let refused = crate::overlay::capitalize(refused);
                let (title, detail, color) = match answer.outcome {
                    Outcome::Done => (answer.text.as_str(), answer.detail.as_str(), theme.ok),
                    Outcome::Refused => ("Not done", refused.as_str(), theme.hot),
                    Outcome::Asking => (answer.text.as_str(), answer.detail.as_str(), theme.primary),
                    Outcome::NotUnderstood => (answer.text.as_str(), answer.detail.as_str(), theme.muted)
                };
                let disc = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
                let center = disc.center();
                ui.painter().circle_filled(center, 14.0, color.gamma_multiply(0.25));
                if answer.outcome == Outcome::Done {
                    let stroke = Stroke::new(2.6_f32, color);
                    let corner = center + Vec2::new(-1.5, 4.5);
                    ui.painter().line_segment([center + Vec2::new(-6.0, 0.0), corner], stroke);
                    ui.painter().line_segment([corner, center + Vec2::new(6.0, -4.5)], stroke);
                } else {
                    let mark = if answer.outcome == Outcome::Refused { "!" } else { "?" };
                    widgets::bold(ui, center, Align2::CENTER_CENTER, mark, 17.0, color, 28.0);
                }
                if detail.is_empty() {
                    label(ui, title, TEXT, theme.fg, true, VOICE_WIDTH);
                } else {
                    let width = widgets::bold_width(ui, title, TEXT).max(widgets::bold_width(ui, detail, SMALL)).min(VOICE_WIDTH);
                    let lines = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover()).0;
                    widgets::bold(ui, lines.left_center(), Align2::LEFT_BOTTOM, title, TEXT, theme.fg, width);
                    widgets::text(ui, lines.left_center() + Vec2::new(0.0, 1.0), Align2::LEFT_TOP, detail, SMALL, theme.muted, width);
                }
                if *left > 0.0 {
                    time_left(ui, theme, *left);
                }
            }
            Row::Warning(name, status, error) => {
                let rect = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover()).0;
                let color = if *error { theme.stop } else { theme.hot };
                ui.painter().circle_filled(rect.center(), 7.0, color.gamma_multiply(0.25));
                ui.painter().circle_filled(rect.center(), 4.5, color);
                label(ui, name, TEXT, theme.fg, true, 110.0);
                label(ui, status, SMALL, theme.muted, false, 150.0);
            }
        }
    }
}

/// A card `height` tall at `top`, as wide as what `add` puts in it, against the HUD's left or
/// right edge or in the middle (`side` -1, 1 or 0), and faded to `alpha`.
fn card(ui: &mut Ui, cx: &mut Cx, top: f32, height: f32, side: f32, alpha: f32, [lead, trail]: [f32; 2], add: impl Fn(&mut Ui, &mut Cx)) {
    let room = Rect::from_min_size(Pos2::new(EDGE, top), Vec2::new(HUD_SIZE.x - 2.0 * EDGE, height));
    let line = |ui: &mut Ui, rect: Rect, builder: UiBuilder| {
        let mut child = ui.new_child(builder.max_rect(rect).layout(Layout::left_to_right(Align::Center)));
        child.spacing_mut().item_spacing = Vec2::splat(GAP);
        child.multiply_opacity(alpha);
        child.add_space(lead);
        child
    };
    // Laid out once unseen to know its width, then for real where that puts it.
    let mut sizing = line(ui, room, UiBuilder::new().invisible());
    add(&mut sizing, cx);
    let width = sizing.min_rect().width() + trail;
    let left = EDGE + (HUD_SIZE.x - 2.0 * EDGE - width) * (side + 1.0) / 2.0;
    let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height));
    let mut inner = line(ui, rect, UiBuilder::new());
    widgets::pane(&inner, cx.theme, rect, TILE_ROUND);
    add(&mut inner, cx);
}

fn time_left(ui: &Ui, theme: &Theme, left: f32) {
    let room = ui.max_rect();
    let track = Rect::from_min_max(Pos2::new(room.left() + 16.0, room.bottom() - 2.0), Pos2::new(room.right() - 16.0, room.bottom()));
    ui.painter().rect_filled(track, 0.0_f32, theme.line);
    ui.painter().rect_filled(track.with_max_x(track.left() + track.width() * left), 1.0_f32, theme.secondary);
}

fn mini_wheel(ui: &Ui, theme: &Theme, rect: Rect, count: usize, at: usize, lit: Color32) {
    use std::f32::consts::TAU;
    let center = rect.center();
    let radius = rect.width() / 2.0;
    ui.painter().circle_filled(center, radius, if count > 1 { theme.well } else { lit });
    if count > 1 {
        let step = TAU / count as f32;
        let start = -TAU / 4.0 + step * at as f32 - step / 2.0;
        let mut points = vec![center];
        points.extend((0..=8u8).map(|n| center + Vec2::angled(start + step * f32::from(n) / 8.0) * radius));
        ui.painter().add(egui::Shape::convex_polygon(points, lit, Stroke::NONE));
    }
    ui.painter().circle_filled(center, radius * 0.3, theme.raised);
}

fn status_note(state: &State) -> Option<String> {
    let signed_in = state.home.signed_in;
    if state.paused {
        Some("Resume on your wrist".into())
    } else {
        (state.hud.viewers && signed_in > 0).then(|| format!("{signed_in} signed in"))
    }
}

/// One line of text, as wide as it is (at most `max`), in the row's layout.
fn label(ui: &mut Ui, text: &str, size: f32, color: Color32, bold: bool, max: f32) {
    let family = if bold { FontFamily::Name(BOLD.into()) } else { FontFamily::Proportional };
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), max, FontId::new(size, family));
    let rect = ui.allocate_exact_size(galley.size(), Sense::hover()).0;
    ui.painter().galley(rect.min, galley, color);
}

fn time_here(minutes: u64) -> String {
    match minutes {
        0..60 => format!("{minutes} min"),
        _ => format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

fn count(ui: &mut Ui, theme: &Theme, symbol: &str, count: usize) {
    let rect = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover()).0;
    widgets::icon(ui, rect.center(), symbol, 14.0, theme.muted);
    ui.add_space(4.0 - GAP);
    label(ui, &count.to_string(), TEXT, theme.fg, true, 40.0);
}

fn who_did(ui: &mut Ui, theme: &Theme, who: &str, what: &str, max: f32) {
    let mut job = LayoutJob::default();
    job.append(who, 0.0, TextFormat::simple(FontId::new(TEXT, FontFamily::Name(BOLD.into())), theme.fg));
    job.append(what, 4.0, TextFormat::simple(FontId::proportional(TEXT), theme.fg));
    job.wrap.max_width = max;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let rect = ui.allocate_exact_size(galley.size(), Sense::hover()).0;
    ui.painter().galley(rect.min, galley, theme.fg);
}

/// "Sharing" or "Stopped": a dot and the word on a tinted pill, with the
/// viewer count in it.
fn pill(ui: &mut Ui, theme: &Theme, text: &str, color: Color32, count: Option<&str>) {
    let width = widgets::bold_width(ui, text, 13.0) + count.map_or(0.0, |count| 7.0 + widgets::bold_width(ui, count, 15.0));
    let rect = ui.allocate_exact_size(Vec2::new(width + 37.0, DISC), Sense::hover()).0;
    ui.painter().rect_filled(rect, 14.0_f32, color.gamma_multiply(0.18));
    let dot = rect.left_center() + Vec2::new(14.0, 0.0);
    ui.painter().circle_filled(dot, 7.0, color.gamma_multiply(0.3));
    ui.painter().circle_filled(dot, 4.0, color);
    let word = widgets::bold(ui, rect.left_center() + Vec2::new(25.0, 0.0), Align2::LEFT_CENTER, text, 13.0, theme.fg, f32::INFINITY);
    if let Some(count) = count {
        widgets::bold(ui, Pos2::new(word.right() + 7.0, rect.center().y), Align2::LEFT_CENTER, count, 15.0, theme.fg, f32::INFINITY);
    }
}

/// An arrow toward where the leash walks you, up is forward, on a tinted disc. A dot while it only
/// holds you: returns true then.
fn arrow(ui: &mut Ui, theme: &Theme, right: f32, forward: f32) -> bool {
    let rect = ui.allocate_exact_size(Vec2::splat(DISC), Sense::hover()).0;
    let center = rect.center();
    ui.painter().circle_filled(center, 14.0, theme.secondary.gamma_multiply(0.18));
    let length = (right * right + forward * forward).sqrt();
    if length < 0.05 {
        ui.painter().circle_filled(center, 4.0, theme.secondary);
        return true;
    }
    // Screen y points down.
    let dir = Vec2::new(right, -forward) / length;
    let (tip, tail) = (center + dir * 7.0, center - dir * 7.0);
    let stroke = Stroke::new(2.6_f32, theme.secondary);
    ui.painter().line_segment([tail, tip], stroke);
    let side = Vec2::new(-dir.y, dir.x);
    ui.painter().line_segment([tip, tip - dir * 5.0 + side * 5.0], stroke);
    ui.painter().line_segment([tip, tip - dir * 5.0 - side * 5.0], stroke);
    false
}

fn toy_note(toy: &ToyRow) -> &'static str {
    let low = toy.battery.is_some_and(|level| level < widgets::LOW_BATTERY);
    match (toy.touched, low, toy.level > 0.0) {
        (true, _, _) => "Touch",
        (false, true, _) => "Low battery",
        (false, false, true) => "Running",
        (false, false, false) => "Idle"
    }
}

fn names_width(ui: &Ui, toy: &ToyRow) -> f32 {
    widgets::bold_width(ui, &toy.name, 12.5).min(NAME_WIDTH).max(widgets::bold_width(ui, toy_note(toy), 11.0))
}

fn toy_width(ui: &Ui, toy: &ToyRow) -> f32 {
    RING + GAP + names_width(ui, toy)
}

fn toy_ring(ui: &mut Ui, cx: &mut Cx, toy: &ToyRow) {
    let theme = cx.theme;
    widgets::toy_rings(ui, cx, toy, Some(toy.level));
    let note = toy_note(toy);
    let color = if matches!(note, "Touch" | "Low battery") { theme.hot } else { theme.muted };
    let names = ui.allocate_exact_size(Vec2::new(names_width(ui, toy), 32.0), Sense::hover()).0;
    widgets::bold(ui, names.left_center() + Vec2::new(0.0, 1.0), Align2::LEFT_BOTTOM, &toy.name, 12.5, theme.fg, NAME_WIDTH);
    widgets::text(ui, names.left_center() + Vec2::new(0.0, 1.0), Align2::LEFT_TOP, note, 11.0, color, NAME_WIDTH);
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wrist::protocol::Pull;

    /// The shapes a frame draws, outside the HUD's corner cards.
    fn draw(hud: &mut Hud) -> Vec<Rect> {
        let ctx = super::super::context();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, HUD_SIZE)), ..Default::default() };
        let mut output = ctx.run_pass(input, |ctx| {
            hud.show(ctx);
        });
        output.textures_delta.clear();
        output.shapes.iter().map(|shape| shape.shape.visual_bounding_rect()).filter(|rect| rect.is_positive()).collect()
    }

    #[test]
    fn it_only_draws_what_is_on_and_hugs_its_corner() {
        let mut hud = Hud::default();
        hud.state.hud = crate::overlay::model::HudSettings { status: false, viewers: false, last_action: false, warnings: false, ..Default::default() };
        assert!(draw(&mut hud).is_empty());

        hud.state.hud.status = true;
        let drawn = draw(&mut hud);
        let bounds = drawn.iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
        // Bottom left by default: a small pill there, the rest clear.
        assert!(bounds.left() < 2.0 && bounds.bottom() > HUD_SIZE.y - 2.0, "{bounds:?}");
        assert!(bounds.width() < HUD_SIZE.x / 2.0 && bounds.height() <= ROW + 1.0, "{bounds:?}");

        hud.spot = Spot::TopRight;
        assert!(draw(&mut hud).is_empty());
        hud.state.hud.put(HudCard::Status, Spot::TopRight);
        hud.state.hud.put(HudCard::Leash, Spot::TopRight);
        hud.state.hud.leash = true;
        hud.state.leash = Some(Pull { who: "Sam".into(), stretch: 0.5, right: 0.0, forward: 1.0 });
        let bounds = draw(&mut hud).iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
        assert!(bounds.right() > HUD_SIZE.x - 2.0 && bounds.top() < 2.0, "{bounds:?}");
        assert!(bounds.height() > ROW * 2.0, "{bounds:?}");

        hud.state.leash = None;
        let bounds = draw(&mut hud).iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
        assert!(bounds.top() < 2.0 && bounds.height() <= ROW + 1.0, "{bounds:?}");

        hud.spot = Spot::BottomCenter;
        hud.state.hud.put(HudCard::Status, Spot::BottomCenter);
        let bounds = draw(&mut hud).iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
        assert!((bounds.center().x - HUD_SIZE.x / 2.0).abs() < 1.0 && bounds.bottom() > HUD_SIZE.y - 2.0, "{bounds:?}");
    }

    #[test]
    fn what_does_not_fit_is_left_out_whole() {
        for spot in [Spot::TopLeft, Spot::BottomLeft] {
            let mut hud = Hud::new(spot);
            HudCard::ALL.into_iter().for_each(|card| {
                *hud.state.hud.on(card) = true;
                hud.state.hud.put(card, spot);
            });
            let ask = Ask { peer_id: "1".into(), discord_id: "1".into(), name: "Kim".into(), avatar: String::new(), app: true };
            hud.state.asking = vec![ask.clone(), ask];
            hud.state.location = Some(Location { minutes: 75, people: 8, friends: None });
            hud.state.leash = Some(Pull { who: "Sam".into(), stretch: 0.5, right: 0.0, forward: 1.0 });
            hud.state.activity = vec![Entry { at: now_ms(), who: "Sam".into(), what: "turned on Ears".into() }];
            hud.state.toys = vec![ToyRow { name: "Lush".into(), level: 0.5, touched: false, battery: None }];
            let bounds = draw(&mut hud).iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
            assert!(bounds.top() >= 0.0 && bounds.bottom() <= HUD_SIZE.y && bounds.height() > ROW * 5.0, "{bounds:?}");
        }
    }

    #[test]
    fn the_radial_helper_only_redraws_while_a_hold_fills() {
        use crate::wrist::protocol::Remote;
        let again = |kind: &str, value: f64, hold: bool, age: u64| {
            let mut hud = Hud::default();
            hud.state.hud = crate::overlay::model::HudSettings { last_action: false, ..Default::default() };
            let slot = RemoteSlot { key: "P1/x/3".into(), kind: kind.into(), index: 3, control: Some("Lush".into()), value: None, hold };
            let folder = RemoteFolder { person: 1, remote: None, who: None, status: String::new(), online: true, slots: vec![slot], choices: vec![] };
            hud.state.remote = Remote { people: vec![], folders: vec![folder], last: Some(RemoteLast { key: "P1/x/3".into(), value, at: now_ms() - age }) };
            let mut again = true;
            super::super::context().run_pass(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, HUD_SIZE)), ..Default::default() }, |ctx| again = hud.show(ctx).1).textures_delta.clear();
            again
        };
        assert!(!again("Toggle", 1.0, false, 100));
        assert!(again("Button", 1.0, true, 100));
        assert!(!again("Button", 1.0, true, 1_500));
        assert!(!again("Button", 0.0, true, 100));
    }

    #[test]
    fn the_radial_helper_shows_the_slot_just_touched() {
        use crate::wrist::protocol::Remote;
        let mut hud = Hud::default();
        hud.state.hud = crate::overlay::model::HudSettings { status: false, viewers: false, last_action: false, warnings: false, controlled_by: false, ..Default::default() };
        let slot = RemoteSlot { key: "P1/Toggle/1".into(), kind: "Toggle".into(), index: 1, control: Some("Ears".into()), value: Some(1.0), hold: false };
        let folder = RemoteFolder { person: 1, remote: None, who: Some("Sam".into()), status: "Connected".into(), online: true, slots: vec![slot], choices: vec![] };
        hud.state.remote = Remote { people: vec![], folders: vec![folder], last: Some(RemoteLast { key: "P1/Toggle/1".into(), value: 1.0, at: now_ms() }) };
        assert!(!draw(&mut hud).is_empty());
        hud.state.remote.last.as_mut().unwrap().at = now_ms() - 9_000;
        assert!(draw(&mut hud).is_empty());
        hud.state.asking = vec![Ask { peer_id: "app:1".into(), discord_id: "1".into(), name: "Kim".into(), avatar: String::new(), app: true }];
        assert!(draw(&mut hud).is_empty());
        hud.state.hud.controlled_by = true;
        assert!(!draw(&mut hud).is_empty());
        hud.state.asking.clear();
        assert!(draw(&mut hud).is_empty());
        hud.state.toy_asks = vec![crate::wrist::protocol::ToyAsk { id: 1, name: "Kim".into(), avatar: String::new(), control: "Lush".into() }];
        assert!(!draw(&mut hud).is_empty());
        hud.state.toy_asks.clear();
        hud.state.sync_asks = vec![sync_ask("Kim")];
        assert!(!draw(&mut hud).is_empty());
    }

    fn sync_ask(name: &str) -> crate::wrist::protocol::SyncAsk {
        crate::wrist::protocol::SyncAsk { id: "link:1".into(), name: name.into(), wants: format!("wants to link your {name} both ways"), yes: "Link them".into(), no: "No".into() }
    }

    #[test]
    fn the_location_shows_only_when_on_and_in_an_instance() {
        let mut hud = Hud::default();
        hud.state.hud = crate::overlay::model::HudSettings { status: false, viewers: false, last_action: false, warnings: false, ..Default::default() };
        hud.state.location = Some(Location { minutes: 75, people: 8, friends: Some(3) });
        assert!(draw(&mut hud).is_empty());
        hud.state.hud.location = true;
        assert!(!draw(&mut hud).is_empty());
        hud.state.location = None;
        assert!(draw(&mut hud).is_empty());
        assert_eq!((time_here(0), time_here(59), time_here(75)), ("0 min".to_string(), "59 min".to_string(), "1 h 15".to_string()));
    }

    #[test]
    fn a_toy_ring_glides_to_a_new_power() {
        let mut hud = Hud::default();
        hud.state.toys = vec![ToyRow { name: "Lush".into(), level: 0.0, touched: false, battery: None }];
        assert_eq!(hud.ease_toys(), (hud.state.toys.clone(), false));
        hud.state.toys[0].level = 1.0;
        let (toys, easing) = hud.ease_toys();
        assert!(easing && toys[0].level > 0.0 && toys[0].level < 1.0, "{toys:?}");
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(hud.ease_toys().0[0].level, 1.0);
    }

    #[test]
    fn your_voice_shows_while_it_listens_answers_and_waits_for_yes() {
        let shows = |listening: bool, outcome: Option<Outcome>, age: u64| {
            let mut hud = Hud::default();
            hud.state.hud = crate::overlay::model::HudSettings { status: false, viewers: false, warnings: false, ..Default::default() };
            hud.state.voice.listening = listening;
            hud.state.voice.answer = outcome.map(|outcome| VoiceAnswer { at: now_ms() - age, outcome, text: "Not done: undressing is off in Group public instances".into(), detail: "Pants, Shirt, Boots +2".into() });
            let bounds = draw(&mut hud).iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
            assert!(!bounds.is_positive() || bounds.right() <= HUD_SIZE.x, "{bounds:?}");
            bounds.is_positive().then(|| bounds.height().round())
        };
        let (one, two) = (shows(true, None, 0), shows(false, Some(Outcome::Done), 100));
        assert!(one.is_some() && two > one);
        assert_eq!(shows(false, None, 0), None);
        assert_eq!(shows(true, Some(Outcome::Done), 100), one);
        assert_eq!(shows(true, Some(Outcome::Asking), 7_000), two);
        assert_eq!(shows(false, Some(Outcome::Asking), 8_100), None);
        assert_eq!(shows(false, Some(Outcome::Refused), 7_100), None);
    }

    #[test]
    fn the_last_action_goes_away_after_a_while() {
        let mut hud = Hud::default();
        hud.state.hud = crate::overlay::model::HudSettings { status: false, viewers: false, warnings: false, ..Default::default() };
        hud.state.activity = vec![Entry { at: now_ms(), who: "Sam".into(), what: "turned on Ears".into() }];
        assert!(!draw(&mut hud).is_empty());
        hud.state.activity[0].at = now_ms() - (LAST_FOR + FADE).as_millis() as u64 - 10;
        assert!(draw(&mut hud).is_empty());
    }

    #[test]
    fn a_round_thing_is_as_far_from_the_side_as_from_the_top() {
        let mut hud = Hud::default();
        hud.state.hud = crate::overlay::model::HudSettings { last_action: false, warnings: false, ..Default::default() };
        hud.state.home.watching = 3;
        let drawn = draw(&mut hud);
        let (card, pill) = (drawn[0], drawn.iter().find(|rect| (rect.height() - DISC).abs() < 0.1).unwrap());
        let gaps = [pill.left() - card.left(), card.right() - pill.right(), pill.top() - card.top(), card.bottom() - pill.bottom()];
        assert!(gaps.iter().all(|gap| (gap - gaps[0]).abs() < 0.6), "{gaps:?}");
    }

    #[test]
    fn long_names_and_many_toys_stay_on_the_hud() {
        let name = "Somebody with a very long name indeed";
        for card in [HudCard::ControlledBy, HudCard::LastAction, HudCard::Leash, HudCard::Toys] {
            let mut hud = Hud::new(Spot::TopLeft);
            HudCard::ALL.into_iter().for_each(|other| *hud.state.hud.on(other) = other == card);
            hud.state.hud.put(card, Spot::TopLeft);
            hud.state.asking = vec![Ask { peer_id: "1".into(), discord_id: "1".into(), name: name.into(), avatar: String::new(), app: true }];
            hud.state.toy_asks = vec![crate::wrist::protocol::ToyAsk { id: 1, name: name.into(), avatar: String::new(), control: name.into() }];
            hud.state.sync_asks = vec![sync_ask(name)];
            hud.state.activity = vec![Entry { at: now_ms(), who: name.into(), what: "turned on Ears".into() }];
            hud.state.leash = Some(Pull { who: name.into(), stretch: 0.5, right: 0.0, forward: 1.0 });
            hud.state.toys = (1..=4).map(|i| ToyRow { name: format!("Lovense Gemini {i}"), level: 0.5, touched: false, battery: None }).collect();
            let bounds = draw(&mut hud).iter().fold(Rect::NOTHING, |all, rect| all.union(*rect));
            assert!(bounds.width() > 100.0 && bounds.right() <= HUD_SIZE.x, "{card:?} {bounds:?}");
        }
    }
}
