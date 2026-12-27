use std::collections::VecDeque;

use super::geometry::{into, Vec3};
use super::openvr::Matrix34;

pub type Angles = [f32; 2];

const LOOK_AFTER: f32 = 0.15;
const AWAY_AFTER: f32 = 0.4;
const FADE_RATE: f32 = 10.0;
const MARGIN_DEG: f32 = 6.0;
const LEAST_MARGIN_DEG: f32 = 2.0;
const AHEAD_DEG: f32 = 3.0;

const START_AFTER: f32 = 5.0;
const RING_LEAST: f32 = 1.6;
const RING_MOST: f32 = 7.0;
const STEADY_FOR: f32 = 1.0;
const STEADY_SAMPLES: usize = 20;
const STEADY_DEG: f32 = 1.2;
const FAR_DEG: f32 = 14.0;
const APART_DEG: f32 = 7.0;
const LEAST_RINGS: usize = 5;

pub struct Gaze {
    origin: Vec3,
    toward: Angles
}

fn angles(from: Vec3, to: Vec3) -> Angles {
    let [x, y, z] = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    [x.atan2(-z).to_degrees(), y.atan2(x.hypot(z)).to_degrees()]
}

impl Gaze {
    pub fn new(head: &Matrix34, origin: Vec3, target: Vec3) -> Self {
        let origin = into(head, origin);
        Self { origin, toward: angles(origin, into(head, target)) }
    }

    pub fn off(&self, at: Vec3) -> Angles {
        let way = angles(self.origin, at);
        [self.toward[0] - way[0], self.toward[1] - way[1]]
    }

    pub fn on(&self, at: Vec3, half_size: Angles, fix: Angles) -> bool {
        let (off, way) = (self.off(at), angles(self.origin, at));
        let from_ahead = (way[0].abs() - half_size[0]).max(way[1].abs() - half_size[1]);
        let inward = (from_ahead - AHEAD_DEG).clamp(LEAST_MARGIN_DEG, MARGIN_DEG);
        (0..2).all(|axis| {
            let off = off[axis] - fix[axis];
            off.abs() < half_size[axis] + if off * way[axis] < 0.0 { inward } else { MARGIN_DEG }
        })
    }
}

pub struct Look {
    looking: bool,
    changing_for: f32,
    level: f32
}

impl Default for Look {
    fn default() -> Self {
        Self { looking: true, changing_for: 0.0, level: 1.0 }
    }
}

impl Look {
    pub fn step(&mut self, on: bool, dt: f32) -> f32 {
        self.changing_for = if on == self.looking { 0.0 } else { self.changing_for + dt };
        if self.changing_for > if on { LOOK_AFTER } else { AWAY_AFTER } {
            self.looking = on;
            self.changing_for = 0.0;
        }
        let target = f32::from(u8::from(self.looking));
        self.level += (target - self.level) * (1.0 - (-dt * FADE_RATE).exp());
        self.level
    }
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Wait,
    Ring(Vec3),
    Done { fix: Option<Angles>, seen: bool }
}

pub struct Calibration {
    rings: Vec<Vec3>,
    at: usize,
    time: f32,
    seen: bool,
    samples: VecDeque<(f32, Angles)>,
    found: Vec<Angles>
}

fn middle(values: impl Iterator<Item = f32>) -> f32 {
    let mut values: Vec<f32> = values.collect();
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or_default()
}

fn spread(values: impl Iterator<Item = f32> + Clone) -> f32 {
    let count = values.clone().count().max(1) as f32;
    let mean = values.clone().sum::<f32>() / count;
    (values.map(|value| (value - mean).powi(2)).sum::<f32>() / count).sqrt()
}

impl Calibration {
    pub fn new(rings: Vec<Vec3>) -> Self {
        Self { rings, at: 0, time: -START_AFTER, seen: false, samples: VecDeque::new(), found: Vec::new() }
    }

    pub fn step(&mut self, gaze: Option<&Gaze>, dt: f32) -> Step {
        self.time += dt;
        self.seen |= gaze.is_some();
        let Some(&ring) = self.rings.get(self.at) else { return self.done() };
        if self.time < 0.0 {
            return Step::Wait;
        }
        self.samples.extend(gaze.map(|gaze| (self.time, gaze.off(ring))));
        while self.samples.front().is_some_and(|(at, _)| *at < self.time - STEADY_FOR) {
            self.samples.pop_front();
        }
        let steady = self.time >= RING_LEAST && self.samples.len() >= STEADY_SAMPLES;
        let settled = steady.then(|| self.settled()).flatten();
        if settled.is_some() || self.time >= RING_MOST {
            self.found.extend(settled);
            self.samples.clear();
            self.time = 0.0;
            self.at = if self.seen { self.at + 1 } else { self.rings.len() };
        }
        self.rings.get(self.at).map_or_else(|| self.done(), |&ring| Step::Ring(ring))
    }

    fn settled(&self) -> Option<Angles> {
        let axis = |axis: usize| self.samples.iter().map(move |(_, off)| off[axis]);
        let off = [middle(axis(0)), middle(axis(1))];
        (spread(axis(0)).max(spread(axis(1))) < STEADY_DEG && off[0].hypot(off[1]) < FAR_DEG).then_some(off)
    }

    fn done(&self) -> Step {
        let mean = [0, 1].map(|axis| self.found.iter().map(|off| off[axis]).sum::<f32>() / self.found.len().max(1) as f32);
        let agree = self.found.iter().all(|off| (off[0] - mean[0]).hypot(off[1] - mean[1]) < APART_DEG);
        Step::Done { fix: (self.found.len() >= LEAST_RINGS && agree).then_some(mean), seen: self.seen }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: Matrix34 = Matrix34 { m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]] };
    const TICK: f32 = 0.011;

    fn at(yaw: f32, pitch: f32) -> Vec3 {
        let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
        [2.0 * yaw.sin() * pitch.cos(), 2.0 * pitch.sin(), -2.0 * yaw.cos() * pitch.cos()]
    }

    fn toward(yaw: f32, pitch: f32) -> Gaze {
        Gaze::new(&HEAD, [0.0; 3], at(yaw, pitch))
    }

    #[test]
    fn a_spot_is_looked_at_once_the_gaze_is_corrected() {
        let spot = at(23.0, 16.0);
        assert!(toward(23.0, 16.0).on(spot, [7.0, 6.0], [0.0; 2]));
        assert!(toward(33.0, 16.0).on(spot, [7.0, 6.0], [0.0; 2]));
        assert!(!toward(37.0, 16.0).on(spot, [7.0, 6.0], [0.0; 2]));
        assert!(toward(37.0, 12.0).on(spot, [7.0, 6.0], [6.0, -4.0]));
        let turned = Matrix34 { m: [[0.0, 0.0, 1.0, 1.0], [0.0, 1.0, 0.0, 2.0], [-1.0, 0.0, 0.0, 3.0]] };
        let ahead = Gaze::new(&turned, [1.0, 2.0, 3.0], [-4.0, 2.0, 3.0]);
        assert!(ahead.off(at(0.0, 0.0)).iter().all(|off| off.abs() < 0.01));
    }

    #[test]
    fn looking_straight_ahead_never_brightens_a_big_card() {
        for (pitch, half) in [(16.2, [6.8, 5.8]), (14.3, [11.3, 9.7]), (12.0, [11.3, 9.7])] {
            let card = at(0.0, pitch);
            assert!(!toward(0.0, 0.0).on(card, half, [0.0; 2]), "{pitch}");
            assert!(toward(0.0, pitch - half[1] - 1.5).on(card, half, [0.0; 2]), "{pitch}");
            assert!(toward(0.0, pitch + half[1] + 5.5).on(card, half, [0.0; 2]), "{pitch}");
        }
    }

    #[test]
    fn a_glance_does_nothing_and_a_look_fades_in() {
        let mut look = Look::default();
        let mut run = |on: bool, seconds: f32| (0..(seconds / TICK) as usize).fold(0.0, |_, _| look.step(on, TICK));
        assert_eq!(run(true, 0.5), 1.0);
        assert_eq!(run(false, 0.3), 1.0);
        assert!(run(false, 1.5) < 0.01);
        assert!(run(true, 0.1) < 0.01);
        assert!(run(false, 0.1) < 0.01);
        assert!(run(true, 1.0) > 0.99);
    }

    fn calibrate(mut gaze: impl FnMut(usize, Vec3, f32) -> Option<Gaze>) -> (Step, f32) {
        let rings: Vec<Vec3> = [(0.0, 0.0), (-23.0, 16.0), (0.0, 16.0), (23.0, 16.0), (-23.0, -20.0), (0.0, -20.0), (23.0, -20.0), (0.0, 0.0)].iter().map(|&(yaw, pitch)| at(yaw, pitch)).collect();
        let mut calibration = Calibration::new(rings);
        let (mut time, mut ring) = (0.0, [0.0; 3]);
        loop {
            time += TICK;
            let gaze = gaze(calibration.at, ring, time);
            match calibration.step(gaze.as_ref(), TICK) {
                Step::Wait => {}
                Step::Ring(at) => ring = at,
                done => return (done, time)
            }
            assert!(time < 70.0, "it ends");
        }
    }

    fn look_at(ring: Vec3, off: Angles) -> Option<Gaze> {
        let [yaw, pitch] = angles([0.0; 3], ring);
        Some(toward(yaw + off[0], pitch + off[1]))
    }

    #[test]
    fn the_rings_find_a_steady_offset() {
        let (done, time) = calibrate(|_, ring, _| look_at(ring, [6.0, -3.0]));
        let Step::Done { fix: Some(fix), seen: true } = done else { panic!("{done:?}") };
        assert!((fix[0] - 6.0).abs() < 0.05 && (fix[1] + 3.0).abs() < 0.05, "{fix:?}");
        assert!(time < 20.0, "{time}");
    }

    #[test]
    fn a_ring_not_looked_at_is_skipped_and_too_few_fail() {
        let missing = |from: usize| calibrate(move |at, ring, _| if at < from { look_at(ring, [30.0, 0.0]) } else { look_at(ring, [5.0, 0.0]) }).0;
        assert!(matches!(missing(2), Step::Done { fix: Some(fix), .. } if (fix[0] - 5.0).abs() < 0.05));
        assert_eq!(missing(4), Step::Done { fix: None, seen: true });
    }

    #[test]
    fn wandering_eyes_or_none_at_all_give_no_correction() {
        assert_eq!(calibrate(|_, ring, time| look_at(ring, [8.0 * (time * 9.0).sin(), 0.0])).0, Step::Done { fix: None, seen: true });
        assert_eq!(calibrate(|at, ring, _| look_at(ring, [if at % 2 == 0 { 9.0 } else { -9.0 }, 0.0])).0, Step::Done { fix: None, seen: true });
        let (done, time) = calibrate(|_, _, _| None);
        assert_eq!(done, Step::Done { fix: None, seen: false });
        assert!(time < 13.0, "it gives up early: {time}");
    }
}
