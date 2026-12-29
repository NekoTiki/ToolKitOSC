use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use egui::{Event, PointerButton, Pos2, Rect, Vec2};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{ElementState, Event as WindowsEvent, MouseButton, MouseScrollDelta, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder};

use super::protocol::{State, ToApp};
use super::ui::{self, View};
use super::{link, FRAME};
use crate::overlay::model::Spot;

const REDRAW_EVERY: Duration = Duration::from_secs(1);
const WHEEL_LINE: f32 = 60.0;
const HUD_GAP: f32 = 16.0;
const BACKDROP: [f32; 3] = [0.25, 0.32, 0.42];

struct Canvas<V> {
    view: V,
    ctx: egui::Context,
    raster: toolkitosc_raster::Raster,
    events: Vec<Event>,
    pixels: Vec<[f32; 4]>,
    size: (usize, usize),
    stale: bool,
    drawn: Instant
}

impl<V: View> Canvas<V> {
    fn new(view: V) -> Self {
        Self { view, ctx: ui::context(), raster: Default::default(), events: Vec::new(), pixels: Vec::new(), size: (0, 0), stale: true, drawn: Instant::now() }
    }

    fn set_state(&mut self, state: State) {
        self.view.set_state(state);
        self.stale = true;
    }

    fn due(&self) -> bool {
        self.stale || !self.events.is_empty() || self.drawn.elapsed() >= REDRAW_EVERY
    }

    fn draw(&mut self, scale: f32, time: f64) -> Vec<ToApp> {
        self.ctx.set_pixels_per_point(scale);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, V::SIZE)), time: Some(time), events: std::mem::take(&mut self.events), ..Default::default() };
        let mut actions = Vec::new();
        let view = &mut self.view;
        let stale = &mut self.stale;
        let output = self.ctx.run_pass(input, |ctx| (actions, *stale) = view.show(ctx));
        self.raster.update_textures(output.textures_delta);
        let primitives = self.ctx.tessellate(output.shapes, scale);
        self.size = ((V::SIZE.x * scale) as usize, (V::SIZE.y * scale) as usize);
        self.pixels.resize(self.size.0 * self.size.1, [0.0; 4]);
        self.raster.draw(&primitives, scale, &mut self.pixels, self.size.0, self.size.1);
        self.drawn = Instant::now();
        actions
    }
}

fn blend(pixel: [f32; 4], opacity: f32) -> u32 {
    let behind = 1.0 - pixel[3].clamp(0.0, 1.0) * opacity;
    (0..3).fold(0, |color, c| (color << 8) | ((pixel[c] * opacity + BACKDROP[c] * behind).clamp(0.0, 1.0) * 255.0).round() as u32)
}

struct Pane {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>
}

impl Pane {
    fn new(events: &EventLoopWindowTarget<()>, title: &str, size: Vec2) -> Result<Self, String> {
        let window = WindowBuilder::new().with_title(title).with_inner_size(LogicalSize::new(size.x, size.y)).with_resizable(false).with_visible(false).build(events);
        let window = Rc::new(window.map_err(|e| e.to_string())?);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface = softbuffer::Surface::new(&context, window.clone()).map_err(|e| e.to_string())?;
        Ok(Self { window, surface })
    }

    fn scale(&self) -> f32 {
        self.window.scale_factor() as f32
    }

    fn paint<'a, V: View + 'a>(&mut self, canvases: impl Iterator<Item = (Vec2, &'a Canvas<V>)>, opacity: f32) -> Result<(), String> {
        let (size, scale) = (self.window.inner_size(), self.scale());
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return Ok(()) };
        self.surface.resize(width, height).map_err(|e| e.to_string())?;
        let mut buffer = self.surface.buffer_mut().map_err(|e| e.to_string())?;
        buffer.fill(blend([0.0; 4], 1.0));
        for (at, canvas) in canvases.filter(|(_, canvas)| canvas.size.0 > 0) {
            let (left, top) = ((at.x * scale) as usize, (at.y * scale) as usize);
            for (to, from) in buffer.chunks_exact_mut(size.width as usize).skip(top).zip(canvas.pixels.chunks_exact(canvas.size.0)) {
                to.iter_mut().skip(left).zip(from).for_each(|(to, from)| *to = blend(*from, opacity));
            }
        }
        buffer.present().map_err(|e| e.to_string())
    }
}

#[derive(Default)]
struct Mouse {
    at: Pos2,
    down: bool
}

impl Mouse {
    fn event(&mut self, event: &WindowEvent, scale: f32) -> Option<Event> {
        match event {
            WindowEvent::CursorMoved { position: PhysicalPosition { x, y, .. }, .. } => {
                self.at = Pos2::new(*x as f32, *y as f32) / scale;
                Some(Event::PointerMoved(self.at))
            }
            WindowEvent::CursorLeft { .. } if !self.down => Some(Event::PointerGone),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.down = *state == ElementState::Pressed;
                Some(Event::PointerButton { pos: self.at, button: PointerButton::Primary, pressed: self.down, modifiers: Default::default() })
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines * WHEEL_LINE,
                    MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / scale,
                    _ => return None
                };
                Some(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, y), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() })
            }
            _ => None
        }
    }
}

fn hud_at(i: usize) -> Vec2 {
    Vec2::splat(HUD_GAP) + (ui::HUD_SIZE + Vec2::splat(HUD_GAP)) * Vec2::new((i % 3) as f32, (i / 3) as f32)
}

pub fn main(port: u16, token: String) -> Result<(), String> {
    let events = EventLoop::new();
    let mut panel_pane = Pane::new(&events, "ToolKitOSC wrist panel (dev)", ui::SIZE)?;
    let mut hud_pane = Pane::new(&events, "ToolKitOSC HUD (dev)", hud_at(5) + ui::HUD_SIZE + Vec2::splat(HUD_GAP))?;
    let mut panel = Canvas::new(ui::Panel::default());
    let mut huds = Spot::ALL.map(|spot| Canvas::new(ui::Hud::new(spot)));
    let mut opacity = 1.0;
    let mut mouse = Mouse::default();
    let started = Instant::now();
    let link = link::connect(port, token)?;
    tracing::info!("Panel: in windows");

    events.run(move |event, _, flow| {
        match event {
            WindowsEvent::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *flow = ControlFlow::Exit;
                return;
            }
            WindowsEvent::WindowEvent { window_id, event, .. } if window_id == panel_pane.window.id() => panel.events.extend(mouse.event(&event, panel_pane.scale())),
            WindowsEvent::RedrawRequested(id) if id == panel_pane.window.id() => panel.stale = true,
            WindowsEvent::RedrawRequested(_) => huds[0].stale = true,
            WindowsEvent::MainEventsCleared => {
                loop {
                    match link.states.try_recv() {
                        Ok(state) => {
                            panel_pane.window.set_visible(state.panel.enabled);
                            hud_pane.window.set_visible(state.hud.enabled);
                            opacity = state.hud.opacity.clamp(0.3, 1.0);
                            huds.iter_mut().for_each(|hud| hud.set_state(state.clone()));
                            panel.set_state(state);
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            *flow = ControlFlow::ExitWithCode(1);
                            return;
                        }
                    }
                }
                let time = started.elapsed().as_secs_f64();
                let mut painted = Ok(());
                if panel.due() && panel_pane.window.is_visible() {
                    for action in panel.draw(panel_pane.scale(), time) {
                        let _ = link.actions.send(action);
                    }
                    if let Some(place) = panel.view.take_place() {
                        panel.view.set_floating(place == ui::Place::Here);
                        panel.stale = true;
                    }
                    painted = panel_pane.paint(std::iter::once((Vec2::ZERO, &panel)), 1.0);
                }
                if huds.iter().any(Canvas::due) && hud_pane.window.is_visible() {
                    for hud in huds.iter_mut().filter(|hud| hud.due()) {
                        hud.draw(hud_pane.scale(), time);
                    }
                    painted = painted.and(hud_pane.paint(huds.iter().enumerate().map(|(i, hud)| (hud_at(i), hud)), opacity));
                }
                if let Err(err) = painted {
                    tracing::warn!("Panel: couldn't paint a window: {err}");
                }
            }
            _ => {}
        }
        *flow = ControlFlow::WaitUntil(Instant::now() + FRAME);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_go_over_the_backdrop() {
        let backdrop = blend([0.0; 4], 1.0);
        assert_eq!(backdrop, 0x40526b);
        assert_eq!(blend([1.0, 0.0, 0.0, 1.0], 1.0), 0xff0000);
        assert_eq!(blend([1.0; 4], 0.0), backdrop);
    }

    #[test]
    fn a_drag_off_the_window_goes_on_until_its_let_go() {
        let device_id = unsafe { tao::event::DeviceId::dummy() };
        #[allow(deprecated)]
        let button = |state| WindowEvent::MouseInput { device_id, state, button: MouseButton::Left, modifiers: Default::default() };
        let left = WindowEvent::CursorLeft { device_id };
        let mut mouse = Mouse::default();
        mouse.event(&button(ElementState::Pressed), 1.0);
        assert_eq!(mouse.event(&left, 1.0), None);
        mouse.event(&button(ElementState::Released), 1.0);
        assert_eq!(mouse.event(&left, 1.0), Some(Event::PointerGone));
    }
}
