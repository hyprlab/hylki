//! The slabs beside the cubes, solid as those are and colored by the same
//! mesh. Three bars and a block next to them stand for the list of messages
//! with the open one, a block with ever narrower bars behind it for the stack.
//! Each hangs on a spring of its own.

use std::cell::{Cell, RefCell};

use super::arrows::{after, on_face, seen, turn_x, turn_y};
use super::camera::smooth;
use super::cubes::{self, Held};
use super::scene::toward;
use super::sway::Swing;

/// One bar or block: its middle and half its size, two units being the whole.
pub(super) struct Part {
    at: (f32, f32),
    half: [f32; 3],
    /// How far it comes toward one on the board as that lies, and as it stands
    /// for what is up.
    rests: f32,
    stands: f32,
    /// How hard a click pushes it.
    push: f32,
}

type Parts = [Part; 4];

/// The bars from the top down, then the block, which comes forward.
pub(super) static LIST: Parts = [
    Part { at: (-0.52, 0.58), half: [0.34, 0.215, 0.18], rests: 0.0, stands: -0.056, push: 6.0 },
    Part { at: (-0.52, 0.0), half: [0.34, 0.215, 0.18], rests: 0.0, stands: -0.056, push: 4.5 },
    Part { at: (-0.52, -0.58), half: [0.34, 0.215, 0.18], rests: 0.0, stands: -0.056, push: 3.2 },
    Part { at: (0.40, 0.0), half: [0.46, 0.795, 0.20], rests: 0.0, stands: 0.14, push: 5.2 },
];

/// From the front sheet back. Those behind look out over it, as steps while
/// the board lies, and stand farther off once it is up.
pub(super) static STACK: Parts = [
    Part { at: (0.0, -0.42), half: [0.80, 0.37, 0.18], rests: -0.04, stands: 0.14, push: 6.0 },
    Part { at: (0.0, 0.11), half: [0.67, 0.10, 0.16], rests: 0.03, stands: -0.02, push: 4.8 },
    Part { at: (0.0, 0.38), half: [0.54, 0.10, 0.16], rests: 0.10, stands: -0.12, push: 3.9 },
    Part { at: (0.0, 0.65), half: [0.41, 0.10, 0.16], rests: 0.17, stands: -0.22, push: 3.2 },
];
/// How round their edges are.
const ROUND: f32 = 0.085;
/// How far the board lies back: at rest, under the pointer, and with what it
/// stands for up, when it stands as that does.
const LYING: f32 = -0.92;
const RAISED: f32 = -0.66;
const STANDING: f32 = -0.16;
/// How far up and down the pointer reaches, and how far one comes up.
const NEAR: f32 = 0.42;
const LIFT: f32 = 0.30;

/// All of `parts`: vertices (position, normal) and the order to draw them in.
pub(super) fn solids(parts: &Parts) -> [(Vec<f32>, Vec<u16>); 4] {
    parts.each_ref().map(|Part { half, .. }| {
        let (mut points, order) = cubes::solid();
        // A cube with other sides, but edges as round all the way along.
        let flat = 1.0 - cubes::ROUND;
        for v in points.chunks_mut(6) {
            for c in 0..3 {
                let inner = (v[c] - cubes::ROUND * v[3 + c]) / flat;
                v[c] = inner * (half[c] - ROUND) + ROUND * v[3 + c];
            }
        }
        (points, order)
    })
}

pub(super) struct Set {
    parts: &'static Parts,
    /// How far each has come up, about 0 to 1.
    up: [Swing; 4],
    /// Where the pointer was last on the button, and on the board.
    at: (f32, f32),
    on: (f32, f32),
    level: f32,
    pressed: f32,
    lean: (f32, f32),
    open: f32,
    time: f32,
}

impl Set {
    pub(super) fn new(parts: &'static Parts) -> Self {
        Self {
            parts,
            up: Default::default(),
            at: (0.0, 0.0),
            on: (0.0, 0.0),
            level: 0.0,
            pressed: 0.0,
            lean: (0.0, 0.0),
            open: 0.0,
            time: 0.0,
        }
    }

    /// One frame. `at` is the pointer on the button, from -1 to 1 each way
    /// and up; `open` how far what it stands for is up. With `still` nothing
    /// swings.
    pub(super) fn step(&mut self, ms: f32, at: Option<(f32, f32)>, pressed: bool, open: f32, still: bool) -> bool {
        let one = |on: bool| f32::from(u8::from(on));
        let mut changed = toward(&mut self.level, one(at.is_some()), ms / 190.0);
        changed |= toward(&mut self.pressed, one(pressed), ms / 80.0);
        // At its own pace where that changes at once, as from one view to
        // another.
        changed |= toward(&mut self.open, open, if still { 1.0 } else { ms / 260.0 });
        if let Some(at) = at {
            changed |= std::mem::replace(&mut self.at, at) != at;
            self.on = on_face(&turn_x(self.pitch(1.0)), at);
        }
        let secs = (ms / 1000.0).min(0.05);
        self.time = (self.time + secs) % std::f32::consts::TAU;
        let level = self.level();
        let ease = if still { 1.0 } else { 1.0 - (-9.0 * secs).exp() };
        for (now, to) in [(&mut self.lean.0, self.at.0 * level), (&mut self.lean.1, self.at.1 * level)] {
            let was = *now;
            *now = if (to - *now).abs() < 1e-4 { to } else { *now + (to - *now) * ease };
            changed |= *now != was;
        }
        for (i, Part { at: middle, half, .. }) in self.parts.iter().enumerate() {
            // From its nearest place, since they are long and tall.
            let far = |on: f32, mid: f32, half: f32| ((on - mid).abs() - half).max(0.0);
            let off = far(self.on.0, middle.0, half[0]).hypot(far(self.on.1, middle.1, half[1]));
            // The bars go up and down one after the other like a list that
            // is scrolled.
            let wave = if still { 0.0 } else { 0.10 * (3.0 * self.time + 1.1 * i as f32).sin() };
            let near = (-(off / NEAR).powi(2)).exp();
            changed |= self.up[i].step(level * (near + wave) - 0.35 * self.pressed * near, secs, still);
        }
        changed || level > 0.0 && !still
    }

    /// The button was pressed: a push that runs through all four.
    pub(super) fn ripple(&mut self) {
        for (up, part) in self.up.iter_mut().zip(self.parts) {
            up.speed += part.push;
        }
    }

    pub(super) fn level(&self) -> f32 {
        smooth(0.0, 1.0, self.level)
    }

    fn pitch(&self, level: f32) -> f32 {
        let lying = LYING + (RAISED - LYING) * level;
        lying + (STANDING - lying) * self.open
    }

    /// How the part `i` is held.
    pub(super) fn held(&self, i: usize) -> Held {
        let Part { at: (x, y), rests, stands, .. } = self.parts[i];
        let up = self.up[i].at.clamp(-0.6, 1.2);
        let level = self.level();
        let board = after(&turn_x(self.pitch(level) - 0.12 * self.lean.1), &turn_y(0.18 * self.lean.0));
        let tip = up.clamp(0.0, 1.0) * level;
        let own = after(&turn_x(-0.22 * (self.on.1 - y).clamp(-0.6, 0.6) * -tip), &turn_y(-0.24 * (self.on.0 - x).clamp(-0.6, 0.6) * -tip));
        let turn = after(&board, &own);
        let forward = rests + (stands - rests) * self.open;
        let place = [x, y, LIFT * up + forward];
        let mut model = turn;
        for v in &mut model[..12] {
            *v *= 1.0 + 0.05 * up;
        }
        for row in 0..3 {
            model[12 + row] = (0..3).map(|k| board[k * 4 + row] * place[k]).sum();
        }
        Held {
            turn,
            matrix: seen(&model, 1.0 - 0.05 * self.pressed),
            at: [x, y, 0.0, 1.0],
            level: (0.35 * level + 0.65 * up).clamp(0.0, 1.0),
        }
    }
}

pub(super) struct Slabs {
    pub(super) button: gtk::Button,
    /// Where the pointer is on the button.
    pub(super) at: Cell<Option<(f32, f32)>>,
    pub(super) drawn: RefCell<Set>,
}

impl Slabs {
    pub(super) fn new(button: gtk::Button, parts: &'static Parts) -> Self {
        Self { button, at: Cell::default(), drawn: RefCell::new(Set::new(parts)) }
    }

    /// As it was before anyone pointed at it.
    pub(super) fn strike(&self) {
        let parts = self.drawn.borrow().parts;
        *self.drawn.borrow_mut() = Set::new(parts);
        self.at.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slab_is_whole_and_the_four_do_not_touch() {
        for parts in [&LIST, &STACK] {
            for ((points, order), Part { half, .. }) in solids(parts).into_iter().zip(parts) {
                let n = (points.len() / 6) as u16;
                assert!(order.iter().all(|i| *i < n));
                for v in points.chunks(6) {
                    assert!((v[3].hypot(v[4]).hypot(v[5]) - 1.0).abs() < 1e-4);
                    assert!((0..3).all(|c| v[c].abs() < half[c] + 1e-4));
                }
            }
            for (i, a) in parts.iter().enumerate() {
                for b in &parts[i + 1..] {
                    let apart = |a: f32, b: f32, c: usize, ha: &[f32; 3], hb: &[f32; 3]| (a - b).abs() > ha[c] + hb[c] + 0.05;
                    assert!(apart(a.at.0, b.at.0, 0, &a.half, &b.half) || apart(a.at.1, b.at.1, 1, &a.half, &b.half));
                }
            }
        }
    }

    /// However they are poked, all four stay inside their picture.
    #[test]
    fn the_slabs_fit_their_picture() {
        for (parts, open) in [(&LIST, 0.0), (&LIST, 1.0), (&STACK, 0.0), (&STACK, 1.0)] {
            let solids = solids(parts);
            for at in [None, Some((0.0, 0.0)), Some((-1.0, 1.0)), Some((1.0, -1.0)), Some((1.0, 1.0))] {
                let mut set = Set::new(parts);
                for frame in 0..90 {
                    if frame == 40 {
                        set.ripple();
                    }
                    set.step(16.0, at, frame > 60, open, false);
                    for i in 0..4 {
                        let m = set.held(i).matrix;
                        for v in solids[i].0.chunks(6) {
                            let to = |row: usize| m[row] * v[0] + m[4 + row] * v[1] + m[8 + row] * v[2] + m[12 + row];
                            let w = to(3);
                            assert!(w > 0.0 && (to(0) / w).abs() < 1.0 && (to(1) / w).abs() < 1.0, "{at:?} open {open} frame {frame}, part {i}");
                        }
                    }
                }
            }
        }
    }

    /// The one under the pointer comes up, and all are down and still again
    /// once that has gone.
    #[test]
    fn the_one_under_the_pointer_comes_up() {
        for (parts, at, i) in [(&LIST, (-0.45, 0.42), 0), (&LIST, (-0.5, -0.45), 2), (&LIST, (0.45, 0.0), 3), (&STACK, (0.0, -0.35), 0)] {
            let mut set = Set::new(parts);
            for _ in 0..90 {
                set.step(16.0, Some(at), false, 0.0, false);
            }
            assert!(set.up[i].at > 0.8, "{at:?}: {}", set.up[i].at);
            assert!((0..4).all(|other| set.up[other].at <= set.up[i].at + 0.12));
            let mut frames = 0;
            while set.step(16.0, None, false, 0.0, false) {
                frames += 1;
                assert!(frames < 400);
            }
            assert!(set.up.iter().all(|s| s.at == 0.0));
        }
    }
}
