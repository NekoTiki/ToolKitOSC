use std::time::{Duration, Instant};

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::server::limits::{PATTERN_MIN_MS, PATTERN_SAMPLE_MS};
use crate::wrist::protocol::{Tile, ToApp};
use crate::wrist::ui::theme::{GAP, SMALL, TEXT, TILE_ROUND};
use crate::wrist::ui::widgets;
use crate::wrist::ui::Cx;

pub const LONGEST_GAP: Duration = Duration::from_millis(300);
const FIRST_SPAN_MS: f64 = 10_000.0;
const ACTION_HEIGHT: f32 = 64.0;
const EDGE: f32 = 26.0;

struct Recording {
    started: Instant,
    seen: Instant,
    samples: Vec<f64>
}

#[derive(Default)]
pub struct Recorder {
    control: String,
    take: Vec<f64>,
    recording: Option<Recording>,
    note: &'static str
}

fn seconds(samples: usize) -> f64 {
    samples as f64 * PATTERN_SAMPLE_MS / 1000.0
}

fn level_at(pad: Rect, y: f32) -> f64 {
    f64::from(((pad.bottom() - EDGE - y) / (pad.height() - 2.0 * EDGE)).clamp(0.0, 1.0))
}

impl Recorder {
    pub fn open(&mut self, control: &str) {
        if self.control != control {
            self.control = control.to_owned();
            self.take.clear();
        }
        self.recording = None;
        self.note = "";
    }

    fn finish(&mut self, cx: &mut Cx, tile: &Tile, play: bool) {
        let Some(Recording { samples, .. }) = self.recording.take() else {
            return;
        };
        let long_enough = samples.len() as f64 * PATTERN_SAMPLE_MS >= PATTERN_MIN_MS;
        if long_enough {
            self.take = samples;
        }
        if long_enough && play {
            cx.actions.push(self.play(tile));
            return;
        }
        self.note = if long_enough { "Stopped, press Play it to loop it" } else { "Too short, hold for at least 1 s" };
        cx.actions.push(ToApp::Live { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: None });
    }

    fn play(&self, tile: &Tile) -> ToApp {
        ToApp::Record { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), samples: self.take.clone() }
    }

    fn follow(&mut self, ui: &Ui, cx: &mut Cx, tile: &Tile, pad: Rect, longest: u64, paused: bool) {
        if self.recording.as_ref().is_some_and(|recording| recording.seen.elapsed() > LONGEST_GAP) {
            self.finish(cx, tile, false);
            return cx.forget_press();
        }
        let Some(level) = cx.held(ui, pad, false).filter(|_| !paused).map(|pos| level_at(pad, pos.y)) else {
            let on_panel = ui.input(|i| i.pointer.hover_pos().is_some());
            return self.finish(cx, tile, on_panel && !paused);
        };
        self.note = "";
        let now = Instant::now();
        let recording = self.recording.get_or_insert_with(|| Recording { started: now, seen: now, samples: Vec::new() });
        recording.seen = now;
        let due = (now.duration_since(recording.started).as_secs_f64() * 1000.0 / PATTERN_SAMPLE_MS) as usize + 1;
        let longest = (longest as f64 / PATTERN_SAMPLE_MS) as usize;
        if recording.samples.len() < due {
            recording.samples.resize(due.min(longest), (level * 100.0).round());
            cx.actions.push(ToApp::Live { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: Some(level) });
        }
        cx.again = true;
        if due >= longest {
            self.finish(cx, tile, true);
            cx.forget_press();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: &mut Cx, tile: &Tile, mine: bool, longest: u64, paused: bool) -> bool {
        let sub = match &self.recording {
            Some(recording) => format!("Recording · {:.1} s of {:.0} s", seconds(recording.samples.len()), longest as f64 / 1000.0),
            None if paused => "Everything is stopped".to_owned(),
            None if !self.note.is_empty() => self.note.to_owned(),
            None if mine => "Your recording is playing".to_owned(),
            None => "Your own pattern".to_owned()
        };
        let back = widgets::back_header(ui, cx, &tile.name, &sub);
        let pad = ui.allocate_exact_size(Vec2::new(ui.available_width(), ui.available_height() - ACTION_HEIGHT - GAP), Sense::hover()).0;
        self.follow(ui, cx, tile, pad, longest, paused);
        self.draw(ui, cx, pad);
        cx.mark("Record here", pad);
        if !paused {
            cx.pressable(pad);
        }

        let button = ui.available_rect_before_wrap();
        if mine && self.recording.is_none() {
            if widgets::action(ui, cx, button, "Turn off", "It repeats until then", true, true) {
                cx.actions.push(ToApp::Control { group_id: tile.group_id.clone(), control_id: tile.control_id.clone(), level: None, pick: Some(0), time: None });
            }
        } else {
            let ready = !self.take.is_empty() && self.recording.is_none() && !paused;
            let hint = if self.take.is_empty() { "Record one first".to_owned() } else { format!("{:.1} s, then it repeats", seconds(self.take.len())) };
            if widgets::action(ui, cx, button, "Play it", &hint, false, ready) {
                self.note = "";
                cx.actions.push(self.play(tile));
            }
        }
        back
    }

    fn draw(&self, ui: &Ui, cx: &Cx, pad: Rect) {
        let theme = cx.theme;
        let graph = pad.shrink(EDGE);
        if self.recording.is_some() {
            widgets::lit(ui, theme, pad, TILE_ROUND, theme.stop);
        } else {
            widgets::well(ui, theme, pad);
        }
        let samples = self.recording.as_ref().map_or(&self.take, |recording| &recording.samples);
        let Some(last) = samples.last() else {
            widgets::bold(ui, pad.center() - Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, "Hold here and move up and down", 17.0, theme.fg, pad.width() - 28.0);
            widgets::text(ui, pad.center() + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "The toy follows you. Let go and it repeats.", SMALL, theme.muted, pad.width() - 28.0);
            return;
        };
        for share in [0.0, 0.5, 1.0] {
            ui.painter().hline(graph.x_range(), graph.bottom() - graph.height() * share, Stroke::new(1.0_f32, theme.line));
        }
        let span = if self.recording.is_some() { samples.len().max((FIRST_SPAN_MS / PATTERN_SAMPLE_MS) as usize) } else { samples.len() };
        widgets::graph(ui, graph, samples.iter().map(|sample| sample / 100.0), span, theme.secondary);
        if self.recording.is_some() {
            let x = graph.left() + graph.width() * (samples.len() - 1) as f32 / (span - 1).max(1) as f32;
            ui.painter().circle_filled(Pos2::new(x, graph.bottom() - graph.height() * (*last / 100.0) as f32), 10.0, Color32::WHITE);
            widgets::bold(ui, pad.right_top() + Vec2::new(-14.0, 6.0), Align2::RIGHT_TOP, &format!("{last:.0} %"), TEXT, theme.fg, 60.0);
        }
    }
}
