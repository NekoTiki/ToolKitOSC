//! The wrist panel: `toolkitosc --overlay <port> <token>`, a second process the app starts while
//! the VR overlay add-on is on and SteamVR runs (see `crate::overlay::sidecar`). It's the same
//! binary so there's nothing extra to ship, and a separate process so a crash in SteamVR or here
//! never takes the app down.
//!
//! It only draws and reports presses. The panel rides on one controller, fades in when the back of
//! that hand faces your eyes, and takes a poke from the other hand's fingertip or its trigger
//! while it points at the panel. A grip on it takes it off the wrist: it floats where it's let go,
//! and either hand can use it, until it's let go near the wrist or sent back from its Overlay page.
//! Every press goes to the app, which acts on it the way its own window would.
mod gaze;
mod geometry;
mod input;
mod link;
mod openvr;
pub mod protocol;
#[cfg(windows)]
mod texture;
mod ui;
#[cfg(all(debug_assertions, windows))]
pub mod windows;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use egui::{Pos2, Rect};

use crate::overlay::model::{Follow, Hand, HudCard, HudSettings, Spot, PANEL_WIDTH_CM};
use gaze::{Calibration, Gaze, Look, Step};
use geometry::{look_angle, multiply, position, ray_hit, wrist_offset};
use openvr::{Actions, Matrix34, OpenVr, TrackedDevicePose, HMD, INVALID_DEVICE, ROLE_LEFT, ROLE_RIGHT};
use ui::View;

/// Pixels per egui point: the panel is drawn at twice its layout size.
const SCALE: f32 = 2.0;
const TICK: Duration = Duration::from_millis(11);
const BATTERIES_EVERY: Duration = Duration::from_secs(10);
const CHARGE_AGAIN_BELOW: u8 = 5;
/// Redraws at most this often: about 60 a second while something moves. A frame takes 5 to 10 ms
/// to draw on the CPU.
const FRAME: Duration = Duration::from_millis(16);
/// The fade from fully shown to hidden spans this many degrees past `show_within_deg`.
const FADE_DEG: f32 = 15.0;
const FROM_ABOVE_DEG: f32 = 75.0;
/// Fully faded for this long before it's hidden, so a glance away doesn't flicker it.
const HIDE_AFTER: Duration = Duration::from_millis(400);
/// Presses count only once it's been at least half shown (`LET_GO_FADE`) this long.
const SETTLE: Duration = Duration::from_millis(300);
/// A poke ends once the fingertip is back out this far.
const POKE_RELEASE: f32 = 0.015;
const LET_GO_FADE: f32 = 0.5;
/// Closer than this, the tip hovers and pokes; farther, its laser takes over.
const POKE_RANGE: f32 = 0.05;
/// The cursor: a dot this wide, just in front of the panel.
const CURSOR_SMALL: f32 = 0.006;
const CURSOR_BIG: f32 = 0.014;
const RING_INNER: f32 = 0.66;
const GROW_TIME: f32 = 0.15;
const CURSOR_LIFT: f32 = 0.002;
const BEAM_WIDTH: f32 = 0.004;
const SCROLL_SPEED: f32 = 700.0;
const SNAP: f32 = 0.25;
const BRING_HERE: f32 = 0.6;
const NEAREST: f32 = 0.25;
const FARTHEST: f32 = 4.0;
const PUSH_SPEED: f32 = 1.5;
const PUSH_DEADZONE: f32 = 0.3;
/// With `SetOverlayRaw` (when Direct3D 11 isn't there), SteamVR swaps a new image into an overlay
/// asynchronously, and it blanks meanwhile. So the panel is two overlays in one place: a frame goes
/// to the hidden one, which is shown this long after. A texture is copied right away: it goes
/// straight to the one shown.
const SWAP_AFTER: Duration = Duration::from_millis(50);
/// The hidden one stays barely visible, so SteamVR keeps its image loaded.
const BACK_ALPHA: f32 = 0.01;
/// The HUD's width at size 1, per meter away: it keeps its size in your view at any distance.
const HUD_WIDTH: f32 = 0.4;
const NO_EYES_AFTER: Duration = Duration::from_secs(2);
const RING_WIDTH: f32 = 0.05;
/// Lazy follow: within this many degrees of its place in your view, the HUD stays still, so the
/// headset's small shakes don't move it. Past it, it glides back, slowly at first and at full speed
/// once it's `LAZY_RAMP_DEG` further off.
const LAZY_STILL_DEG: f32 = 1.0;
const LAZY_RAMP_DEG: f32 = 5.0;
/// How fast it glides at catch-up speed 1: the share of the way left it covers a second, as a rate.
const CATCH_RATE: f32 = 8.0;

/// Lazy follow's glide rate when the HUD is `off` degrees from its place: 0 while it's close
/// enough, growing smoothly to the full rate.
fn lazy_rate(off: f32, catch_up: f32) -> f32 {
    let pull = ((off - LAZY_STILL_DEG) / LAZY_RAMP_DEG).clamp(0.0, 1.0);
    catch_up.clamp(0.1, 1.0) * CATCH_RATE * pull * pull * (3.0 - 2.0 * pull)
}

/// Runs the panel until SteamVR quits or the app goes away.
pub fn main(port: u16, token: String) -> Result<(), String> {
    let vr = OpenVr::init()?;
    let link = link::connect(port, token)?;
    let actions = vr.actions(&input::write_manifest(vr.eye_tracked_headset().as_deref())?)?;
    let panels = [
        vr.create_overlay("io.github.nekotiki.toolkitosc.wrist", "ToolKitOSC")?,
        vr.create_overlay("io.github.nekotiki.toolkitosc.wrist.back", "ToolKitOSC")?
    ];
    let front = AtomicUsize::new(0);
    let mut huds = Vec::new();
    for spot in Spot::ALL {
        let key = format!("io.github.nekotiki.toolkitosc.hud.{}", spot.name().to_lowercase().replace(' ', "-"));
        huds.push([vr.create_overlay(&key, "ToolKitOSC HUD")?, vr.create_overlay(&format!("{key}.back"), "ToolKitOSC HUD")?]);
    }
    let hud_fronts: [AtomicUsize; 6] = Default::default();
    let cursor = Cursor {
        dot: vr.create_overlay("io.github.nekotiki.toolkitosc.wrist.cursor", "ToolKitOSC cursor")?,
        ring: vr.create_overlay("io.github.nekotiki.toolkitosc.wrist.cursor.ring", "ToolKitOSC cursor")?,
        beam: vr.create_overlay("io.github.nekotiki.toolkitosc.wrist.beam", "ToolKitOSC laser")?
    };
    for (overlay, width, order) in [(cursor.dot, CURSOR_SMALL * RING_INNER / 0.94, 4), (cursor.ring, CURSOR_SMALL, 3), (cursor.beam, 1.0, 2)] {
        vr.set_width(overlay, width);
        vr.set_sort_order(overlay, order);
    }
    vr.set_raw(cursor.dot, &mut circle(64, 0.0, 1.0), 64, 64)?;
    vr.set_raw(cursor.ring, &mut circle(64, RING_INNER, 0.3), 64, 64)?;
    vr.set_raw(cursor.beam, &mut beam(64, 64), 64, 64)?;
    let ring = vr.create_overlay("io.github.nekotiki.toolkitosc.hud.ring", "ToolKitOSC eye calibration")?;
    vr.set_sort_order(ring, 5);
    vr.set_raw(ring, &mut target_ring(128), 128, 128)?;
    tracing::info!("Panel: on the wrist");
    let (to_render, render_rx) = std::sync::mpsc::channel();
    let pressed = link.actions.clone();
    let buzz = AtomicBool::new(false);
    let place = Mutex::new(None);
    // Drawing runs beside tracking, so the cursor keeps up however long a frame takes. Each
    // of the HUD's spots draws on its own, so none waits for another.
    let result = std::thread::scope(|scope| {
        scope.spawn(|| render(ui::Panel::default(), &vr, panels, &front, render_rx, pressed, &buzz, &place));
        let mut panel = Pair::new(panels, &front);
        let mut views: Vec<HudView> = Vec::new();
        for ((spot, &overlays), front) in Spot::ALL.into_iter().zip(&huds).zip(&hud_fronts) {
            let (to_hud, hud_rx) = std::sync::mpsc::channel();
            let pressed = link.actions.clone();
            let (vr, buzz, place) = (&vr, &buzz, &place);
            scope.spawn(move || render(ui::Hud::new(spot), vr, overlays, front, hud_rx, pressed, buzz, place));
            views.push(HudView::new(spot, overlays, front, to_hud));
        }
        run(&vr, &link, &actions, &mut panel, cursor, ring, to_render, &mut views, &buzz, &place)
    });
    [cursor.dot, cursor.ring, cursor.beam, ring].into_iter().for_each(|overlay| vr.destroy_overlay(overlay));
    panels.iter().chain(huds.iter().flatten()).for_each(|&overlay| vr.destroy_overlay(overlay));
    result
}

#[derive(Clone, Copy)]
struct Cursor {
    dot: u64,
    ring: u64,
    beam: u64
}

fn circle(size: usize, inner: f32, inside: f32) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let center = size as f32 / 2.0;
    let px = 1.0 / center;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 + 0.5 - center).powi(2) + (y as f32 + 0.5 - center).powi(2)).sqrt() / center;
            let border = ((d - inner) / px).clamp(0.0, 1.0);
            let cover = ((0.94 - d) / px).clamp(0.0, 1.0) * (inside + (1.0 - inside) * border);
            rgba[(y * size + x) * 4..][..4].copy_from_slice(&[255, 255, 255, (cover * 255.0) as u8]);
        }
    }
    rgba
}

fn target_ring(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let center = size as f32 / 2.0;
    for (i, pixel) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % size) as f32 + 0.5 - center, (i / size) as f32 + 0.5 - center);
        let d = x.hypot(y);
        let ring = (center * 0.94 - d).min(d - center * 0.76);
        let cover = ring.max(center * 0.16 - d).clamp(0.0, 1.0);
        pixel.copy_from_slice(&[34, 211, 238, (cover * 255.0) as u8]);
    }
    rgba
}

fn beam(width: usize, height: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let along = 1.0 - (y as f32 + 0.5) / height as f32;
        let ends = (along / 0.03).min(1.0) * (0.8 - 0.65 * along);
        for x in 0..width {
            let across = 1.0 - ((x as f32 + 0.5) / width as f32 * 2.0 - 1.0).abs();
            rgba[(y * width + x) * 4..][..4].copy_from_slice(&[255, 255, 255, (across * across * ends * 255.0) as u8]);
        }
    }
    rgba
}

struct Grab {
    left: bool,
    hold: Matrix34
}

#[derive(PartialEq)]
enum Pointer {
    None,
    /// Panel-space x and y in meters, and whether it's pressing.
    At([f32; 2], bool)
}

/// Two overlays in one place (see `SWAP_AFTER`): the one shown, and the one the next frame goes to
/// when frames go raw.
struct Pair<'a> {
    overlays: [u64; 2],
    front: &'a AtomicUsize,
    visible: bool,
    /// The alpha last set, and on which of the two.
    alpha: f32,
    alpha_front: usize
}

impl<'a> Pair<'a> {
    fn new(overlays: [u64; 2], front: &'a AtomicUsize) -> Self {
        Self { overlays, front, visible: false, alpha: -1.0, alpha_front: usize::MAX }
    }

    fn each(&self, f: impl Fn(u64)) {
        self.overlays.iter().for_each(|&overlay| f(overlay));
    }

    fn set_visible(&mut self, vr: &OpenVr, visible: bool) {
        if self.visible != visible {
            self.each(|overlay| vr.set_visible(overlay, visible));
            self.visible = visible;
        }
    }

    /// The one shown at `alpha` and on top; the other one barely there.
    fn set_alpha(&mut self, vr: &OpenVr, alpha: f32) {
        let shown = self.front.load(Ordering::Relaxed);
        if (self.alpha - alpha).abs() > 0.01 || shown != self.alpha_front {
            self.alpha = alpha;
            self.alpha_front = shown;
            vr.set_alpha(self.overlays[shown], alpha);
            vr.set_sort_order(self.overlays[shown], 1);
            vr.set_alpha(self.overlays[1 - shown], alpha.min(BACK_ALPHA));
            vr.set_sort_order(self.overlays[1 - shown], 0);
        }
    }
}

struct HudView<'a> {
    spot: Spot,
    pair: Pair<'a>,
    to_render: std::sync::mpsc::Sender<ToRender>,
    width: f32,
    /// Lazy: where it is in the world now.
    placed: Option<Matrix34>,
    /// Glued: what it was attached to the headset with.
    glued: Option<Matrix34>,
    look: Look
}

impl<'a> HudView<'a> {
    fn new(spot: Spot, overlays: [u64; 2], front: &'a AtomicUsize, to_render: std::sync::mpsc::Sender<ToRender>) -> Self {
        Self { spot, pair: Pair::new(overlays, front), to_render, width: 0.0, placed: None, glued: None, look: Look::default() }
    }
}

struct HudLayout {
    width: f32,
    distance: f32,
    inset: f32,
    half_size: [f32; 2]
}

impl HudLayout {
    fn new(settings: &HudSettings) -> Self {
        let size = settings.size.clamp(0.5, 2.0);
        let distance = settings.distance.clamp(0.5, 3.0);
        let half = |ratio: f32| (HUD_WIDTH * size / 2.0 * ratio).atan().to_degrees();
        Self { width: HUD_WIDTH * distance * size, distance, inset: settings.inset_deg.clamp(0.0, 25.0), half_size: [half(1.0), half(ui::HUD_SIZE.y / ui::HUD_SIZE.x)] }
    }

    fn offset(&self, spot: Spot) -> Matrix34 {
        geometry::hud_offset(spot, self.inset, self.distance, self.half_size[0], self.half_size[1])
    }

    fn rings(&self) -> Vec<geometry::Vec3> {
        let ahead = [0.0, 0.0, -self.distance];
        std::iter::once(ahead).chain(Spot::ALL.map(|spot| position(&self.offset(spot)))).chain([ahead]).collect()
    }
}

enum Eyes {
    Unused,
    On(Option<Gaze>)
}

fn passed_charge(watch: &mut Option<(u8, bool)>, point: Option<u8>, level: Option<f64>) -> Option<u8> {
    let Some(point) = point else {
        *watch = None;
        return None;
    };
    let level = level.map(|level| (level * 100.0).round() as u8).filter(|&level| level > 0)?;
    let waiting = match *watch {
        Some((known, waiting)) if known == point => waiting || level.saturating_add(CHARGE_AGAIN_BELOW) <= point,
        _ => level < point
    };
    let passed = waiting && level >= point;
    *watch = Some((point, waiting && !passed));
    passed.then_some(level)
}

fn needs_you(state: &protocol::State, now: u64) -> Vec<Spot> {
    let hud = &state.hud;
    let asks = state.voice.answer.as_ref().is_some_and(|answer| answer.waits_for_yes(now));
    let failing = state.addons.iter().any(|addon| matches!(addon.state, crate::addons::State::Warn | crate::addons::State::Error));
    let cards = [(HudCard::VoiceCommands, asks), (HudCard::ControlledBy, !state.asking.is_empty() || !state.toy_asks.is_empty() || !state.sync_asks.is_empty()), (HudCard::Warnings, failing)];
    cards.into_iter().filter(|(card, wanted)| *wanted && hud.is_on(*card)).map(|(card, _)| hud.spot_of(card)).collect()
}

#[allow(clippy::too_many_arguments)]
fn update_huds(vr: &OpenVr, huds: &mut [HudView], settings: &HudSettings, hmd: Option<&TrackedDevicePose>, panel_shown: bool, eyes: &Eyes, bright: &[Spot], dt: f32) {
    let hmd = hmd.filter(|_| settings.enabled && !(settings.hide_with_panel && panel_shown) && !vr.dashboard_open());
    for hud in huds.iter_mut() {
        let shown = hmd.is_some() && settings.uses(hud.spot);
        if hud.pair.visible != shown {
            hud.pair.set_visible(vr, shown);
            let _ = hud.to_render.send(ToRender::Visible(shown));
        }
        if !shown {
            // It shows up in its place next time, not where it was left.
            hud.placed = None;
        }
    }
    let Some(hmd) = hmd else { return };
    let layout = HudLayout::new(settings);
    let HudLayout { width, distance, half_size, .. } = layout;
    let offset = |spot: Spot| layout.offset(spot);
    let head = &hmd.device_to_absolute;
    let eye = position(head);
    let target = |spot: Spot| position(&multiply(head, &offset(spot)));
    let off = |hud: &HudView| {
        hud.placed.as_ref().map_or(0.0, |placed| {
            let at = position(placed);
            // Leaning in or back counts too: as much as turning by the same share of its distance.
            geometry::angle_between(eye, at, target(hud.spot)).max(((geometry::distance(eye, at) - distance).abs() / distance).min(1.0).asin().to_degrees())
        })
    };
    let rate = lazy_rate(huds.iter().map(off).fold(0.0, f32::max), settings.catch_up);
    for hud in huds.iter_mut().filter(|hud| hud.pair.visible) {
        if hud.width != width {
            hud.pair.each(|overlay| vr.set_width(overlay, width));
            hud.width = width;
        }
        match settings.follow {
            Follow::Glued => {
                let offset = offset(hud.spot);
                if hud.glued.as_ref() != Some(&offset) {
                    hud.pair.each(|overlay| vr.attach(overlay, HMD, &offset));
                    hud.glued = Some(offset);
                }
                hud.placed = None;
            }
            Follow::Lazy => {
                hud.glued = None;
                if rate > 0.0 || hud.placed.is_none() {
                    let target = target(hud.spot);
                    let at = hud.placed.as_ref().map_or(target, position);
                    let share = if hud.placed.is_some() { 1.0 - (-rate * dt).exp() } else { 1.0 };
                    let placed = geometry::facing(geometry::lerp(at, target, share), eye, geometry::column(head, 1));
                    hud.pair.each(|overlay| vr.place(overlay, &placed));
                    hud.placed = Some(placed);
                }
            }
        }
        let looked_at = match eyes {
            Eyes::Unused => true,
            Eyes::On(gaze) => {
                let at = hud.placed.as_ref().map_or_else(|| position(&offset(hud.spot)), |placed| geometry::into(head, position(placed)));
                bright.contains(&hud.spot) || gaze.as_ref().is_some_and(|gaze| gaze.on(at, half_size, settings.gaze_fix.unwrap_or_default()))
            }
        };
        let opacity = settings.opacity.clamp(0.3, 1.0);
        let away = settings.away_opacity.clamp(0.05, opacity);
        hud.pair.set_alpha(vr, away + (opacity - away) * hud.look.step(looked_at, dt));
    }
}

#[derive(Default)]
struct FrameTimes {
    count: u32,
    total: Duration,
    longest: Duration
}

impl FrameTimes {
    fn add(&mut self, took: Duration) {
        self.count += 1;
        self.total += took;
        self.longest = self.longest.max(took);
    }

    fn report(&mut self) {
        let times = std::mem::take(self);
        if times.count > 0 {
            let ms = |time: Duration| time.as_secs_f32() * 1000.0;
            tracing::info!("Panel: {} frames drawn, {:.1} ms on average, {:.1} ms at most", times.count, ms(times.total / times.count), ms(times.longest));
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| now.as_millis() as u64)
}

fn let_go() -> Vec<egui::Event> {
    vec![egui::Event::PointerButton { pos: Pos2::ZERO, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }, egui::Event::PointerGone]
}

enum ToRender {
    State(Box<protocol::State>),
    Batteries(Vec<protocol::Battery>),
    Events(Vec<egui::Event>),
    Floating(bool),
    /// Shown or hidden: nothing is drawn while it's hidden.
    Visible(bool)
}

/// Draws the panel or the HUD while it's shown: whenever it gets new state or input, or a hold is
/// filling, and once a second for "8 s ago". What comes in while it's hidden is drawn when it shows
/// again. Stops when tracking does.
#[allow(clippy::too_many_arguments)]
fn render<V: View>(mut panel: V, vr: &OpenVr, panels: [u64; 2], front: &AtomicUsize, rx: std::sync::mpsc::Receiver<ToRender>, pressed: std::sync::mpsc::Sender<protocol::ToApp>, buzz: &AtomicBool, place: &Mutex<Option<ui::Place>>) {
    use std::sync::mpsc::RecvTimeoutError;

    let Ok(first) = rx.recv() else { return };
    let mut first = Some(first);
    let ctx = ui::context();
    // Text is laid out for the pixels it's drawn at.
    ctx.set_pixels_per_point(SCALE);
    let mut raster = toolkitosc_raster::Raster::default();
    let size = V::SIZE * SCALE;
    let (width, height) = (size.x as usize, size.y as usize);
    let mut pixels = vec![[0.0f32; 4]; width * height];
    let mut bytes = Vec::with_capacity(width * height * 4);
    let mut sent: Vec<u8> = Vec::new();
    #[cfg(windows)]
    let textures = match texture::Textures::new(width as u32, height as u32) {
        Ok(textures) => Some(textures),
        Err(err) => {
            tracing::warn!("Panel: {err}, sending frames raw");
            None
        }
    };
    let started = Instant::now();
    let mut events: Vec<egui::Event> = Vec::new();
    let mut again = false;
    let mut retry = false;
    let mut visible = false;
    let mut last_frame = Instant::now() - FRAME;
    let mut times = FrameTimes::default();

    loop {
        let wait = if !visible {
            // Nothing to draw until something comes in.
            None
        } else if again || retry {
            Some(FRAME)
        } else {
            Some(Duration::from_secs(1))
        };
        let mut apply = |message: ToRender| match message {
            ToRender::State(state) => panel.set_state(*state),
            ToRender::Batteries(batteries) => panel.set_batteries(batteries),
            ToRender::Floating(floating) => panel.set_floating(floating),
            ToRender::Events(more) => events.extend(more),
            ToRender::Visible(shown) => {
                visible = shown;
                if !shown {
                    events = let_go();
                }
            }
        };
        match first.take().map(Ok).unwrap_or_else(|| wait.map_or_else(|| rx.recv().map_err(|_| RecvTimeoutError::Disconnected), |wait| rx.recv_timeout(wait))) {
            Ok(message) => apply(message),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return
        }
        // At most one frame every `FRAME`: what comes in meanwhile goes into the next one.
        std::thread::sleep(FRAME.saturating_sub(last_frame.elapsed()));
        while let Ok(message) = rx.try_recv() {
            apply(message);
        }
        if !visible {
            times.report();
            continue;
        }
        let frame_started = Instant::now();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, V::SIZE)),
            time: Some(started.elapsed().as_secs_f64()),
            events: std::mem::take(&mut events),
            ..Default::default()
        };
        let mut actions = Vec::new();
        let output = ctx.run_pass(input, |ctx| (actions, again) = panel.show(ctx));
        for action in actions {
            let _ = pressed.send(action);
        }
        if panel.take_buzz() {
            buzz.store(true, Ordering::Relaxed);
        }
        if let Some(wanted) = panel.take_place() {
            if let Ok(mut place) = place.lock() {
                *place = Some(wanted);
            }
        }
        raster.update_textures(output.textures_delta);
        let primitives = ctx.tessellate(output.shapes, SCALE);
        raster.draw(&primitives, SCALE, &mut pixels, width, height);
        toolkitosc_raster::to_rgba8(&pixels, &mut bytes);
        times.add(frame_started.elapsed());
        // Every upload can flicker in SteamVR, so only a frame that looks different goes out.
        if bytes != sent {
            let shown = front.load(Ordering::Relaxed);
            let back = 1 - shown;
            #[cfg(windows)]
            let uploaded = match &textures {
                Some(textures) => textures.upload(shown, &bytes, |texture| vr.set_texture(panels[shown], texture)).map(|()| false),
                None => vr.set_raw(panels[back], &mut bytes, width as u32, height as u32).map(|()| true)
            };
            #[cfg(not(windows))]
            let uploaded = vr.set_raw(panels[back], &mut bytes, width as u32, height as u32).map(|()| true);
            match uploaded {
                Ok(swap) => {
                    if swap {
                        std::thread::sleep(SWAP_AFTER);
                        front.store(back, Ordering::Relaxed);
                    }
                    std::mem::swap(&mut bytes, &mut sent);
                    retry = false;
                }
                // SteamVR refuses an upload while it's still taking the last one: the panel keeps
                // what it shows, and the same frame goes again next time.
                Err(err) => {
                    // Once per run of failures, so it's in the panel's log without flooding it.
                    if !retry {
                        tracing::warn!("Panel: {err}, trying again");
                    }
                    retry = true;
                }
            }
        }
        last_frame = Instant::now();
    }
}

/// Tracks the hands every tick: shows and hides the panel, moves the cursor, and turns pokes and
/// trigger pulls into presses for `render`.
#[allow(clippy::too_many_arguments)]
fn run(vr: &OpenVr, link: &link::Link, actions: &Actions, panel: &mut Pair, cursor: Cursor, ring: u64, to_render: std::sync::mpsc::Sender<ToRender>, huds: &mut [HudView], buzz: &AtomicBool, place: &Mutex<Option<ui::Place>>) -> Result<(), String> {
    let mut settings = crate::overlay::model::PanelSettings::default();
    let mut hud_settings = HudSettings::default();
    let mut latest = protocol::State::default();
    let mut calibrations: Option<u32> = None;
    let mut calibration: Option<Calibration> = None;
    let mut eyes_seen: Option<Instant> = None;
    let mut hud_tick = Instant::now();
    let mut attached: Option<(u32, Matrix34)> = None;
    let mut width_set = 0.0f32;
    let mut faded_since: Option<Instant> = None;
    let mut shown_since: Option<Instant> = None;
    let mut pointer = Pointer::None;
    // The fingertip's side of the panel last tick, for a poke going in.
    let mut tip_in_front = true;
    let mut poking = false;
    let mut looked_away = false;
    let mut events: Vec<egui::Event> = Vec::new();
    let mut cursor_shown = false;
    let mut beam_shown = false;
    let mut grow = 0.0f32;
    let mut cursor_size = 0.0f32;
    let mut floating: Option<Matrix34> = None;
    let mut placed: Option<Matrix34> = None;
    let mut grab: Option<Grab> = None;
    let mut grips_were = [false; 2];
    let mut aiming = settings.hand != Hand::Left;
    let mut last_tick = Instant::now();
    let mut told_floating = false;
    let mut restored = false;
    let mut on_wrist: Option<Matrix34> = None;
    let mut hand_was = settings.hand;
    let mut saved: (Option<Matrix34>, Option<Matrix34>) = (None, None);

    // What the render threads were last told.
    let mut told_visible = false;
    let mut batteries = Vec::new();
    let mut batteries_shown = false;
    let mut batteries_read: Option<Instant> = None;
    let mut charge_watch = None;

    loop {
        std::thread::sleep(TICK);
        if panel.visible != told_visible {
            told_visible = panel.visible;
            let _ = to_render.send(ToRender::Visible(told_visible));
        }
        if vr.quit_requested() {
            tracing::info!("Panel: SteamVR is quitting");
            return Ok(());
        }
        loop {
            match link.states.try_recv() {
                Ok(state) => {
                    settings = state.panel.clone();
                    if !restored {
                        restored = true;
                        floating = settings.floating_at.map(|m| Matrix34 { m });
                        on_wrist = settings.wrist_at.map(|m| Matrix34 { m });
                        hand_was = settings.hand;
                        saved = (floating, on_wrist);
                    }
                    hud_settings = state.hud.clone();
                    for hud in huds.iter().filter(|hud| hud_settings.uses(hud.spot)) {
                        let _ = hud.to_render.send(ToRender::State(Box::new(state.clone())));
                    }
                    if calibrations.replace(state.calibrations).is_some_and(|before| before != state.calibrations) {
                        calibration = Some(Calibration::new(HudLayout::new(&hud_settings).rings()));
                    }
                    latest = state.clone();
                    let _ = to_render.send(ToRender::State(Box::new(state)));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(())
            }
        }
        if batteries_shown != settings.vr_batteries || !batteries_read.is_some_and(|at| at.elapsed() < BATTERIES_EVERY) {
            batteries_shown = settings.vr_batteries;
            batteries_read = Some(Instant::now());
            let point = latest.notify.charge_point();
            let read = if batteries_shown || point.is_some() { vr.batteries() } else { Vec::new() };
            let headset = read.iter().find(|battery| battery.kind == protocol::BatteryKind::Headset).and_then(|battery| battery.level);
            if let Some(level) = passed_charge(&mut charge_watch, point, headset) {
                let _ = link.actions.send(protocol::ToApp::HeadsetCharged { level });
            }
            let now = if batteries_shown { read } else { Vec::new() };
            if now != batteries {
                batteries.clone_from(&now);
                let _ = to_render.send(ToRender::Batteries(now));
            }
        }
        let poses = vr.poses();
        let pose = |index: u32| poses.get(index as usize).filter(|pose| index != INVALID_DEVICE && pose.valid);
        let hud_dt = std::mem::replace(&mut hud_tick, Instant::now()).elapsed().as_secs_f32();
        let uses_eyes = (hud_settings.enabled && hud_settings.gaze) || calibration.is_some();
        if settings.enabled || uses_eyes {
            vr.update_actions(actions);
        }
        let gaze = pose(HMD).filter(|_| uses_eyes).and_then(|hmd| vr.gaze(actions, &hmd.device_to_absolute));
        if gaze.is_some() {
            eyes_seen = Some(Instant::now());
        }
        if let Some(running) = &mut calibration {
            match running.step(gaze.as_ref(), hud_dt.min(0.1)) {
                Step::Wait => {}
                Step::Ring(at) => {
                    vr.set_width(ring, RING_WIDTH * -at[2].min(-0.5));
                    vr.attach(ring, HMD, &geometry::facing(at, [0.0; 3], [0.0, 1.0, 0.0]));
                    vr.set_visible(ring, true);
                }
                Step::Done { fix, seen } => {
                    tracing::info!("Panel: eyes calibrated: {fix:?}, eye tracking {seen}");
                    vr.set_visible(ring, false);
                    calibration = None;
                    let _ = link.actions.send(protocol::ToApp::Calibrated { fix, seen });
                }
            }
        }
        let working = eyes_seen.is_some_and(|at| at.elapsed() < NO_EYES_AFTER);
        let eyes = if hud_settings.gaze && working { Eyes::On(gaze) } else { Eyes::Unused };
        let bright = needs_you(&latest, now_ms());
        update_huds(vr, huds, &hud_settings, pose(HMD).filter(|_| calibration.is_none()), panel.visible, &eyes, &bright, hud_dt.min(0.1));
        if !settings.enabled {
            panel.set_visible(vr, false);
            continue;
        }
        let width_m = settings.dock_width_cm.clamp(*PANEL_WIDTH_CM.start(), *PANEL_WIDTH_CM.end()) / 100.0;
        let height_m = width_m * ui::SIZE.y / ui::SIZE.x;

        let left = settings.hand == Hand::Left;
        let role = if left { ROLE_LEFT } else { ROLE_RIGHT };
        let device = vr.controller(role);
        let hand_pose = pose(device).map(|hand| hand.device_to_absolute);
        if settings.hand != hand_was {
            hand_was = settings.hand;
            on_wrist = None;
        }
        let Some(hmd) = pose(HMD) else {
            panel.set_visible(vr, false);
            continue;
        };
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().min(0.1);
        last_tick = now;

        match place.lock().ok().and_then(|mut place| place.take()) {
            Some(ui::Place::Wrist) => {
                floating = None;
                on_wrist = None;
                grab = None;
            }
            Some(ui::Place::Here) => {
                floating = Some(geometry::in_front(&hmd.device_to_absolute, BRING_HERE));
                grab = None;
            }
            None => {}
        }
        if !settings.movable {
            grab = None;
        }
        let grips = [vr.grab(actions, true), vr.grab(actions, false)];
        let grip = |hand_left: bool| grips[usize::from(!hand_left)];
        if let Some(held) = &mut grab {
            match vr.pointer(actions, held.left).filter(|_| grip(held.left)) {
                Some(hand) => {
                    let push = vr.push(actions, held.left);
                    if push.abs() > PUSH_DEADZONE {
                        held.hold = geometry::pushed(&held.hold, push * PUSH_SPEED * dt, NEAREST, FARTHEST);
                    }
                    floating = Some(multiply(&hand, &held.hold));
                }
                None => {
                    grab = None;
                    if let (Some(hand), Some(at)) = (hand_pose, floating) {
                        if geometry::distance(position(&multiply(&hand, &wrist_offset(left))), position(&at)) < SNAP {
                            on_wrist = Some(multiply(&geometry::inverse(&hand), &at));
                            floating = None;
                        }
                    }
                }
            }
        }
        if grab.is_none() && (floating, on_wrist) != saved {
            saved = (floating, on_wrist);
            let _ = link.actions.send(protocol::ToApp::Placed { at: floating.map(|at| at.m), wrist_at: on_wrist.map(|at| at.m) });
        }
        let spot = on_wrist.unwrap_or_else(|| wrist_offset(left));
        let wrist = hand_pose.map(|hand| multiply(&hand, &spot));
        let Some(panel_world) = floating.or(wrist) else {
            panel.set_visible(vr, false);
            continue;
        };

        let inside = |p: [f32; 2]| p[0].abs() <= width_m / 2.0 && p[1].abs() <= height_m / 2.0;
        let touches = |from: &Matrix34| {
            let tip = geometry::into(&panel_world, position(from));
            (tip[2] < POKE_RANGE && tip[2] > -0.03 && inside([tip[0], tip[1]]))
                || ray_hit(&panel_world, position(from), geometry::direction(from, [0.0, 0.0, -1.0])).is_some_and(|(hit, _)| inside(hit))
        };
        if grab.is_none() && panel.visible && settings.movable {
            let hands: &[bool] = if floating.is_some() { &[true, false] } else { &[!left] };
            for &hand_left in hands {
                if grip(hand_left) && !grips_were[usize::from(!hand_left)] {
                    if let Some(from) = vr.pointer(actions, hand_left).filter(|from| touches(from)) {
                        grab = Some(Grab { left: hand_left, hold: multiply(&geometry::inverse(&from), &panel_world) });
                        floating = Some(panel_world);
                        break;
                    }
                }
            }
        }
        grips_were = grips;

        match floating {
            Some(at) => {
                if placed != Some(at) {
                    panel.each(|overlay| vr.place(overlay, &at));
                    placed = Some(at);
                }
                attached = None;
            }
            None => {
                placed = None;
                if attached != Some((device, spot)) {
                    panel.each(|overlay| vr.attach(overlay, device, &spot));
                    attached = Some((device, spot));
                }
            }
        }
        if told_floating != floating.is_some() {
            told_floating = floating.is_some();
            let _ = to_render.send(ToRender::Floating(told_floating));
        }
        if width_set != width_m {
            panel.each(|overlay| vr.set_width(overlay, width_m));
            width_set = width_m;
        }

        // Look to show, while it's on the wrist.
        let fade = if floating.is_some() {
            1.0
        } else {
            let eyes = position(&hmd.device_to_absolute);
            let angle = look_angle(&panel_world, eyes);
            let show = geometry::show_within(&panel_world, eyes, settings.show_within_deg.clamp(10.0, 80.0), FROM_ABOVE_DEG);
            (1.0 - (angle - show) / FADE_DEG).clamp(0.0, 1.0)
        };
        if fade > 0.0 {
            faded_since = None;
            panel.set_visible(vr, true);
        } else if panel.visible && now.duration_since(*faded_since.get_or_insert(now)) >= HIDE_AFTER {
            panel.set_visible(vr, false);
        }
        panel.set_alpha(vr, fade);
        if fade >= LET_GO_FADE {
            shown_since.get_or_insert(now);
        } else {
            shown_since = None;
        }
        let settled = shown_since.is_some_and(|since| now.duration_since(since) >= SETTLE);

        // A poke with a tip up close, its laser from farther away: the other hand's on the wrist,
        // either hand's while it floats.
        let was_down = matches!(pointer, Pointer::At(_, true));
        let switch_to = if floating.is_none() {
            !left
        } else if !was_down && !vr.pointer(actions, aiming).is_some_and(|from| touches(&from)) && vr.pointer(actions, !aiming).is_some_and(|from| touches(&from)) {
            !aiming
        } else {
            aiming
        };
        if switch_to != aiming {
            aiming = switch_to;
            tip_in_front = true;
            poking = false;
        }
        if buzz.swap(false, Ordering::Relaxed) {
            vr.buzz(actions, aiming);
        }
        let other = vr.pointer(actions, aiming);
        let click = vr.click(actions, aiming);
        looked_away = click && (looked_away || (was_down && !poking && fade < LET_GO_FADE));
        let mut beam_at = None;
        let next = match other {
            Some(other) if panel.visible && grab.is_none() => {
                let tip = geometry::into(&panel_world, position(&other));
                let near = tip[2] < POKE_RANGE && tip[2] > -0.03 && inside([tip[0], tip[1]]);
                if near {
                    if tip_in_front && tip[2] <= 0.0 && settled {
                        poking = true;
                    }
                    if poking && tip[2] > POKE_RELEASE {
                        poking = false;
                    }
                    tip_in_front = tip[2] > 0.0;
                    Pointer::At([tip[0], tip[1]], poking)
                } else {
                    tip_in_front = tip[2] > 0.0 || !inside([tip[0], tip[1]]);
                    poking = false;
                    let along = geometry::direction(&other, [0.0, 0.0, -1.0]);
                    match ray_hit(&panel_world, position(&other), along) {
                        Some((hit, far)) if inside(hit) && !(looked_away && was_down) => {
                            beam_at = Some(geometry::beam(position(&other), along, far, position(&hmd.device_to_absolute), BEAM_WIDTH));
                            Pointer::At(hit, click && !looked_away && (settled || was_down))
                        }
                        _ => Pointer::None
                    }
                }
            }
            _ => {
                poking = false;
                tip_in_front = true;
                Pointer::None
            }
        };
        let eye = position(&hmd.device_to_absolute);
        let aim = match &grab {
            Some(held) => vr.pointer(actions, held.left).and_then(|from| {
                let along = geometry::direction(&from, [0.0, 0.0, -1.0]);
                ray_hit(&panel_world, position(&from), along).map(|(hit, far)| (hit, Some((held.left, geometry::beam(position(&from), along, far, eye, BEAM_WIDTH)))))
            }),
            None => match next {
                Pointer::At(hit, _) => Some((hit, beam_at.map(|world| (aiming, world)))),
                Pointer::None => None
            }
        };
        let grabbing = grab.is_some();
        // The cursor follows every move without redrawing the panel.
        match aim {
            Some(([x, y], _)) => {
                let put = |overlay: u64, lift: f32| match floating {
                    Some(at) => vr.place(overlay, &geometry::offset(&at, x, y, lift)),
                    None => vr.attach(overlay, device, &geometry::offset(&spot, x, y, lift))
                };
                put(cursor.dot, CURSOR_LIFT);
                put(cursor.ring, CURSOR_LIFT * 0.5);
                let step = dt / GROW_TIME;
                grow = (grow + if grabbing { step } else { -step }).clamp(0.0, 1.0);
                let eased = grow * grow * (3.0 - 2.0 * grow);
                let size = CURSOR_SMALL + (CURSOR_BIG - CURSOR_SMALL) * eased;
                if !cursor_shown || size != cursor_size {
                    cursor_size = size;
                    vr.set_width(cursor.ring, size);
                    vr.set_width(cursor.dot, size * RING_INNER / 0.94);
                    vr.set_alpha(cursor.dot, 1.0 - eased);
                }
                if !cursor_shown {
                    vr.set_visible(cursor.dot, true);
                    vr.set_visible(cursor.ring, true);
                    cursor_shown = true;
                }
            }
            None if cursor_shown => {
                vr.set_visible(cursor.dot, false);
                vr.set_visible(cursor.ring, false);
                cursor_shown = false;
                grow = 0.0;
            }
            None => {}
        }
        match aim.and_then(|(_, beam)| beam) {
            Some((hand_left, world)) => {
                let aimer = vr.controller(if hand_left { ROLE_LEFT } else { ROLE_RIGHT });
                match pose(aimer) {
                    Some(hand) => vr.attach(cursor.beam, aimer, &multiply(&geometry::inverse(&hand.device_to_absolute), &world)),
                    None => vr.place(cursor.beam, &world)
                }
                if !beam_shown {
                    vr.set_visible(cursor.beam, true);
                    beam_shown = true;
                }
            }
            None if beam_shown => {
                vr.set_visible(cursor.beam, false);
                beam_shown = false;
            }
            None => {}
        }
        if let Pointer::At(at, false) = next {
            let stick = [vr.push(actions, true), vr.push(actions, false)].into_iter().fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a });
            if stick.abs() > PUSH_DEADZONE {
                let speed = (stick.abs() - PUSH_DEADZONE) / (1.0 - PUSH_DEADZONE) * stick.signum();
                let pos = Pos2::new((at[0] / width_m + 0.5) * ui::SIZE.x, (0.5 - at[1] / height_m) * ui::SIZE.y);
                events.push(egui::Event::PointerMoved(pos));
                events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::Vec2::new(0.0, speed * SCROLL_SPEED * dt), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() });
            }
        }
        if next != pointer {
            let to_points = |p: [f32; 2]| Pos2::new((p[0] / width_m + 0.5) * ui::SIZE.x, (0.5 - p[1] / height_m) * ui::SIZE.y);
            match next {
                Pointer::At(p, down) => {
                    let pos = to_points(p);
                    events.push(egui::Event::PointerMoved(pos));
                    if down != was_down {
                        events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() });
                    }
                }
                Pointer::None => {
                    if was_down {
                        events.extend(let_go());
                    } else {
                        events.push(egui::Event::PointerGone);
                    }
                }
            }
            pointer = next;
        }
        if !events.is_empty() {
            let _ = to_render.send(ToRender::Events(std::mem::take(&mut events)));
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_charging_headset_says_so_once_per_charge() {
        let mut watch = None;
        let mut at = |point: u8, level: f64| passed_charge(&mut watch, Some(point), Some(level));
        assert_eq!(at(80, 0.9), None, "already past it");
        assert_eq!(at(80, 0.75), None);
        assert_eq!(at(80, 0.0), None, "no reading yet");
        assert_eq!(at(80, 0.81), Some(81));
        assert_eq!([at(80, 0.79), at(80, 0.8)], [None, None], "wobbling around it");
        assert_eq!([at(80, 0.75), at(80, 0.8)], [None, Some(80)], "the next charge");
        assert_eq!([at(100, 0.8), at(70, 0.8)], [None, None], "moving the point");
        assert_eq!([at(100, 0.99), at(100, 0.997)], [None, Some(100)]);
        assert_eq!(passed_charge(&mut watch, None, Some(1.0)), None);
        assert_eq!(watch, None);
    }

    #[test]
    fn a_question_or_a_warning_stays_bright_where_its_card_is() {
        use crate::voice_commands::Outcome;
        let mut state = protocol::State::default();
        state.hud.put(HudCard::VoiceCommands, Spot::BottomCenter);
        state.hud.put(HudCard::Warnings, Spot::TopRight);
        assert!(needs_you(&state, 1_000).is_empty());
        state.voice.answer = Some(protocol::VoiceAnswer { at: 1_000, outcome: Outcome::Asking, text: String::new(), detail: String::new() });
        assert_eq!(needs_you(&state, 1_500), [Spot::BottomCenter]);
        assert!(needs_you(&state, 60_000).is_empty());
        state.addons = vec![protocol::AddonRow { name: "OpenShock".into(), state: crate::addons::State::Error, status: String::new(), level: None, launch: false }];
        assert_eq!(needs_you(&state, 60_000), [Spot::TopRight]);
        state.hud.warnings = false;
        assert!(needs_you(&state, 60_000).is_empty());
    }

    #[test]
    fn lazy_follow_ignores_shakes_and_speeds_up_smoothly() {
        assert_eq!(lazy_rate(0.5, 0.5), 0.0);
        assert_eq!(lazy_rate(LAZY_STILL_DEG, 0.5), 0.0);
        let rates: Vec<f32> = [1.5, 2.0, 3.0, 4.5].iter().map(|&off| lazy_rate(off, 0.5)).collect();
        assert!(rates.windows(2).all(|pair| pair[0] > 0.0 && pair[0] < pair[1]), "{rates:?}");
        assert_eq!(lazy_rate(30.0, 0.5), 0.5 * CATCH_RATE);
        assert_eq!(lazy_rate(30.0, 1.0), CATCH_RATE);
    }
}
