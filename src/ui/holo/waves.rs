//! The three waves under the switch, which leave the reader alone with the
//! scene: solid as the arrows are and colored by the same mesh. Each hangs on
//! a spring of its own, as the cubes do: the one under the pointer comes up,
//! tips after it, and has a slow swell run through it.

use std::cell::{Cell, RefCell};
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use gtk::prelude::*;

use super::arrows::{after, on_face, seen, turn_x, turn_y, Matrix};
use super::camera::smooth;
use super::scene::toward;
use super::sway::Swing;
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
/// How far the three lie back, at rest and under the pointer.
const LYING: f32 = -0.90;
const RAISED: f32 = -0.56;
/// How far across the waves the pointer reaches, and how far one comes up.
const NEAR: f32 = 0.40;
const LIFT: f32 = 0.30;
/// How high the swell runs in the one under the pointer, how much of that the
/// others have, and what a click adds.
const SWELL: f32 = 0.045;
const STIR: f32 = 0.22;
const RIPPLE: f32 = 0.10;
/// How much later the swell comes to the next wave.
const LATER: f32 = 1.1;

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

#[derive(Default)]
pub(super) struct Trio {
    /// How far each has come up, about 0 to 1, and how far it tips to a side.
    up: [Swing; 3],
    tip: [Swing; 3],
    /// Where the pointer was last on the button, and in the waves' own measure.
    at: (f32, f32),
    on: (f32, f32),
    /// How much of the pointer, and of a push, is there.
    level: f32,
    pressed: f32,
    /// How far all lean toward the pointer.
    lean: (f32, f32),
    /// What is left of the last click in each, and how far the swell has run.
    ripple: [f32; 3],
    phase: f32,
}

/// How one wave is held.
pub(super) struct Held {
    pub(super) turn: Matrix,
    pub(super) matrix: Matrix,
    /// Its middle, for the colors.
    pub(super) at: [f32; 4],
    /// How high the swell in it is, and how far that has run.
    pub(super) swell: (f32, f32),
    pub(super) level: f32,
}

fn row(i: usize) -> f32 {
    APART * (1.0 - i as f32)
}

impl Trio {
    /// One frame. `at` is the pointer on the button, from -1 to 1 each way
    /// and up. With `still` nothing swings.
    pub(super) fn step(&mut self, ms: f32, at: Option<(f32, f32)>, pressed: bool, still: bool) -> bool {
        let one = |on: bool| f32::from(u8::from(on));
        let mut changed = toward(&mut self.level, one(at.is_some()), ms / 190.0);
        changed |= toward(&mut self.pressed, one(pressed), ms / 80.0);
        if let Some(at) = at {
            changed |= std::mem::replace(&mut self.at, at) != at;
            self.on = on_face(&turn_x(RAISED), at);
        }
        let secs = (ms / 1000.0).min(0.05);
        let level = self.level();
        let ease = if still { 1.0 } else { 1.0 - (-9.0 * secs).exp() };
        for (now, to) in [(&mut self.lean.0, self.at.0 * level), (&mut self.lean.1, self.at.1 * level)] {
            let was = *now;
            *now = if (to - *now).abs() < 1e-4 { to } else { *now + (to - *now) * ease };
            changed |= *now != was;
        }
        for i in 0..3 {
            let near = (-((row(i) - self.on.1) / NEAR).powi(2)).exp();
            changed |= self.up[i].step(level * near * (1.0 - 1.3 * self.pressed), secs, still);
            changed |= self.tip[i].step(level * near * self.on.0.clamp(-1.0, 1.0), secs, still);
            let left = &mut self.ripple[i];
            *left = if still || *left < 0.004 { 0.0 } else { *left * (-3.0 * secs).exp() };
        }
        let most = self.ripple.iter().copied().fold(0.0, f32::max);
        if still {
            return changed;
        }
        self.phase = (self.phase + secs * (3.0 + 6.0 * most)) % TAU;
        changed || level > 0.0 || most > 0.0
    }

    /// The button was pressed: a push that runs out from the pointer.
    pub(super) fn ripple(&mut self) {
        for i in 0..3 {
            let far = (row(i) - self.on.1).abs();
            self.up[i].speed += 5.0 * (-far * 1.4).exp();
            self.ripple[i] = (-far * 0.8).exp();
        }
    }

    pub(super) fn level(&self) -> f32 {
        smooth(0.0, 1.0, self.level)
    }

    pub(super) fn pressed(&self) -> f32 {
        self.pressed
    }

    pub(super) fn held(&self, i: usize) -> Held {
        let level = self.level();
        // A push may swing it far, but not out of the picture.
        let up = self.up[i].at.clamp(-0.5, 1.3);
        let tip = self.tip[i].at.clamp(-1.2, 1.2);
        let pitch = LYING + (RAISED - LYING) * level - 0.08 * self.lean.1;
        let board = after(&turn_x(pitch), &turn_y(0.10 * self.lean.0));
        // It turns its face to the reader as it comes up.
        let turn = after(&board, &after(&turn_x(0.30 * up), &turn_y(0.34 * tip)));
        let phase = (self.phase + LATER * (2.0 - i as f32)) % TAU;
        let high = SWELL * level * (STIR + (1.0 - STIR) * up.clamp(0.0, 1.0)) + RIPPLE * self.ripple[i];
        let place = [0.0, row(i), LIFT * up + 0.5 * high * phase.sin()];
        let mut model = turn;
        for v in &mut model[..12] {
            *v *= 1.0 + 0.07 * up;
        }
        for r in 0..3 {
            model[12 + r] = (0..3).map(|k| board[k * 4 + r] * place[k]).sum();
        }
        Held {
            turn,
            matrix: seen(&model, 1.0 - 0.04 * self.pressed),
            at: [0.0, place[1], 0.0, 1.0],
            swell: (high, phase),
            level: (0.30 * level + 0.70 * up).clamp(0.0, 1.0),
        }
    }
}

pub(super) struct Waves {
    pub(super) button: gtk::Button,
    /// Where the pointer is on the button.
    at: Cell<Option<(f32, f32)>>,
    pub(super) drawn: RefCell<Trio>,
}

impl Waves {
    pub(super) fn new(button: gtk::Button) -> Self {
        Self { button, at: Cell::default(), drawn: RefCell::default() }
    }
}

impl HoloStage {
    pub(super) fn wire_waves(&self) {
        let button = &self.0.waves.button;
        self.follow(button, |this, at| this.0.waves.at.set(at));
        let weak = Rc::downgrade(&self.0);
        button.connect_clicked(move |_| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else { return };
            inner.waves.drawn.borrow_mut().ripple();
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
        let moved = waves.drawn.borrow_mut().step(ms, waves.at.get().filter(|_| over), pressed, still);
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
            let mut trio = Trio::default();
            for frame in 0..90 {
                if frame == 40 {
                    trio.ripple();
                }
                trio.step(16.0, at, frame > 60, false);
                for h in (0..3).map(|i| trio.held(i)) {
                    for v in points.chunks(6) {
                        // As in arrow.vert.
                        let z = v[2] + h.swell.0 * (4.0 * v[0] - h.swell.1).sin();
                        let to = |row: usize| h.matrix[row] * v[0] + h.matrix[4 + row] * v[1] + h.matrix[8 + row] * z + h.matrix[12 + row];
                        let w = to(3);
                        assert!(w > 0.0 && (to(0) / w).abs() < 1.0 && (to(1) / w).abs() < 1.0, "{at:?} frame {frame}");
                    }
                }
            }
        }
    }

    /// Each answers for itself: the one pointed at comes up and the others
    /// hardly do, and all are down and still again once the pointer has gone.
    #[test]
    fn the_one_under_the_pointer_comes_up() {
        for (i, y) in [(0, 0.40), (1, 0.0), (2, -0.42)] {
            let mut trio = Trio::default();
            for _ in 0..90 {
                trio.step(16.0, Some((0.0, y)), false, false);
            }
            for other in 0..3 {
                let up = trio.up[other].at;
                assert!(if other == i { up > 0.85 } else { up < 0.35 }, "{y}: wave {other} at {up}");
            }
            let mut frames = 0;
            while trio.step(16.0, None, false, false) {
                frames += 1;
                assert!(frames < 400);
            }
            assert!(trio.up.iter().chain(&trio.tip).all(|s| s.at == 0.0));
        }
    }
}
