//! The three waves under the switch, which leave the reader alone with the
//! scene: solid as the arrows are and colored by the same mesh. Under the
//! pointer a slow swell runs through them, from one to the next.

use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use gtk::prelude::*;

use super::arrows::{after, seen, Matrix};
use super::sway::{Rest, Stance, Sway};
use super::{HoloStage, State};

/// From the middle of one wave to the next, two units being the whole.
const APART: f32 = 0.56;
/// Half its length without the round ends, how high it goes up and down, and
/// how many times it does.
const LONG: f32 = 0.74;
const HIGH: f32 = 0.105;
const TIMES: f32 = 1.5;
/// Half its width and half its thickness, and how round its edge is.
const WIDE: f32 = 0.19;
const THICK: f32 = 0.17;
const BEVEL: f32 = 0.085;
/// The steps along it, round an end, over the edge and in to the middle.
const ALONG: usize = 48;
const ENDS: usize = 12;
const EDGE: usize = 6;
const RINGS: usize = 3;
/// How much of what sways an arrow's body goes into the swell, and how much
/// later it comes to the next wave.
const SWELL: f32 = 2.4;
const LATER: f32 = 1.1;

pub(super) const LYING: Rest = Rest { turned: false, lying: -0.90, raised: -0.56 };

/// Along the middle of a wave: the place at `x`, and the way across it.
fn middle(x: f32) -> ((f32, f32), (f32, f32)) {
    let k = TIMES * PI / LONG;
    let slope = HIGH * k * (k * x).cos();
    let len = slope.hypot(1.0);
    ((x, HIGH * (k * x).sin()), (-slope / len, 1.0 / len))
}

/// One wave: vertices (position, normal) and the order to draw them in.
pub(super) fn solid() -> (Vec<f32>, Vec<u16>) {
    // Its outline: the point inside each belongs to, and the way out.
    let mut rim: Vec<((f32, f32), (f32, f32))> = Vec::new();
    for side in [1.0_f32, -1.0] {
        for i in 0..=ALONG {
            let x = side * LONG * (2.0 * i as f32 / ALONG as f32 - 1.0);
            let (at, across) = middle(x);
            rim.push((at, (across.0 * side, across.1 * side)));
        }
        // Round the end, on to the other side.
        let (at, across) = middle(side * LONG);
        for i in 1..ENDS {
            let (s, c) = (-PI * i as f32 / ENDS as f32).sin_cos();
            let out = (across.0 * side, across.1 * side);
            rim.push((at, (out.0 * c - out.1 * s, out.0 * s + out.1 * c)));
        }
    }
    // Rings over the edge from the face, then down the side: how far from
    // the middle, how high, and how far the normal leans out.
    let mut rings: Vec<(f32, f32, f32)> = (0..=RINGS).map(|i| ((WIDE - BEVEL) * i as f32 / RINGS as f32, THICK, 0.0)).collect();
    rings.extend((1..=EDGE).map(|i| {
        let lean = PI / 2.0 * i as f32 / EDGE as f32;
        (WIDE - BEVEL * (1.0 - lean.sin()), THICK - BEVEL * (1.0 - lean.cos()), lean)
    }));
    rings.push((WIDE, -THICK, PI / 2.0));
    let n = rim.len();
    let (mut points, mut order) = (Vec::new(), Vec::new());
    for (far, z, lean) in &rings {
        let (s, c) = lean.sin_cos();
        for (at, out) in &rim {
            points.extend([at.0 + out.0 * far, at.1 + out.1 * far, *z, out.0 * s, out.1 * s, c]);
        }
    }
    for ring in 1..rings.len() {
        for i in 0..n {
            let at = |ring: usize, i: usize| (ring * n + i % n) as u16;
            let (a, b, c, d) = (at(ring - 1, i), at(ring - 1, i + 1), at(ring, i), at(ring, i + 1));
            order.extend([a, b, c, c, b, d]);
        }
    }
    (points, order)
}

/// How one wave is held.
pub(super) struct Held {
    pub(super) matrix: Matrix,
    /// Its middle, for the colors.
    pub(super) at: [f32; 4],
    pub(super) poke: [f32; 4],
    /// How high the swell in it is, and how far that has run.
    pub(super) swell: (f32, f32),
}

pub(super) fn held(stance: &Stance, i: usize) -> Held {
    let y = APART * (1.0 - i as f32);
    let [px, py, height, wave] = stance.poke;
    let phase = (stance.phase + LATER * (2.0 - i as f32)) % TAU;
    let high = SWELL * wave;
    // Each goes up and down as a whole too.
    let lift = 0.8 * high * phase.sin();
    let mut place = [0.0; 16];
    for k in [0, 5, 10, 15] {
        place[k] = 1.0;
    }
    (place[13], place[14]) = (y, lift);
    Held {
        matrix: seen(&after(&stance.turn, &place), stance.size),
        at: [0.0, y, 0.0, 1.0],
        poke: [px, py - y, 0.8 * height, 0.0],
        swell: (high, phase),
    }
}

pub(super) struct Waves {
    pub(super) button: gtk::Button,
    sway: RefCell<Sway>,
}

impl Waves {
    pub(super) fn new(button: gtk::Button) -> Self {
        Self { button, sway: RefCell::default() }
    }

    pub(super) fn stance(&self) -> Stance {
        self.sway.borrow().stance(&LYING)
    }
}

impl HoloStage {
    pub(super) fn wire_waves(&self) {
        let button = &self.0.waves.button;
        self.follow(button, |this, at| this.0.waves.sway.borrow_mut().point(at));
        let weak = Rc::downgrade(&self.0);
        button.connect_clicked(move |_| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else { return };
            inner.waves.sway.borrow_mut().ripple();
            let this = HoloStage(inner);
            this.relax_by_hand();
            this.wake();
        });
    }

    /// The waves' part of a frame of the clock.
    pub(super) fn tick_waves(&self, ms: f32) -> bool {
        let waves = &self.0.waves;
        let on = self.0.state.get() == State::On;
        let flags = waves.button.state_flags();
        let over = on && waves.button.can_target() && flags.contains(gtk::StateFlags::PRELIGHT);
        let pressed = flags.contains(gtk::StateFlags::ACTIVE);
        let still = self.still_life();
        let moved = waves.sway.borrow_mut().step(ms, &LYING, over, pressed, still);
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_is_whole_and_does_not_fold() {
        let (points, order) = solid();
        let n = (points.len() / 6) as u16;
        assert!(order.iter().all(|i| *i < n) && order.len() % 3 == 0);
        for v in points.chunks(6) {
            assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.0).abs() < 1e-4);
        }
        // Its inner bends are wider than it is.
        let k = TIMES * PI / LONG;
        assert!(1.0 / (HIGH * k * k) > WIDE);
        // Nor do two of them touch.
        assert!(APART > 2.0 * WIDE + 0.1);
    }

    /// However they are poked, all three stay inside their picture.
    #[test]
    fn the_waves_fit_their_picture() {
        let (points, _) = solid();
        for at in [None, Some((0.0, 0.0)), Some((-1.0, 1.0)), Some((1.0, -1.0)), Some((1.0, 1.0))] {
            let mut sway = Sway::default();
            sway.point(at);
            for frame in 0..90 {
                if frame == 40 {
                    sway.ripple();
                }
                sway.step(16.0, &LYING, true, frame > 60, false);
                let stance = sway.stance(&LYING);
                for h in (0..3).map(|i| held(&stance, i)) {
                    for v in points.chunks(6) {
                        // As in arrow.vert.
                        let r = ((v[0] - h.poke[0]).powi(2) + (v[1] - h.poke[1]).powi(2) + 0.04).sqrt();
                        let z = v[2] + h.poke[2] * (-r * r * 3.2).exp() + h.swell.0 * (4.0 * v[0] - h.swell.1).sin();
                        let to = |row: usize| h.matrix[row] * v[0] + h.matrix[4 + row] * v[1] + h.matrix[8 + row] * z + h.matrix[12 + row];
                        let w = to(3);
                        assert!(w > 0.0 && (to(0) / w).abs() < 1.0 && (to(1) / w).abs() < 1.0, "{at:?} frame {frame}");
                    }
                }
            }
        }
    }
}
