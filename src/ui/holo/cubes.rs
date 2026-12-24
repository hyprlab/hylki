//! The nine cubes under the arrows, which stand for the wall of all
//! messages: solid as the arrows are, and colored by the same mesh, drawn
//! over all nine as one. Each hangs on a spring of its own, so the pointer
//! goes through them as a hand through grass.

use super::arrows::{after, seen, Matrix};
use super::camera::smooth;
use super::scene::toward;

/// From the middle of one cube to the next, with the outermost middles at 1,
/// and half a cube's side.
const APART: f32 = 0.62;
const HALF: f32 = 0.24;
/// How round a cube's edges are, as a part of half its side, and the steps
/// over one.
const ROUND: f32 = 0.34;
const EDGE: usize = 4;
/// How far the board lies back: at rest, under the pointer, and with the
/// wall up, when it stands as that does.
const LYING: f32 = -0.92;
const RAISED: f32 = -0.70;
const STANDING: f32 = -0.16;
/// The springs: how stiff, and how soon they calm down. They swing past.
const STIFF: f32 = 170.0;
const CALM: f32 = 11.0;
/// How far round the pointer the cubes rise.
const NEAR: f32 = 0.62;

/// A cube with round edges: vertices (position, normal) and the order to
/// draw them in.
pub(super) fn solid() -> (Vec<f32>, Vec<u16>) {
    // Across one face, from edge to edge: the steps are even over the round
    // part, where the faces of two directions meet halfway.
    let flat = 1.0 - ROUND;
    let over = |k: usize| ROUND * (std::f32::consts::FRAC_PI_4 * k as f32 / EDGE as f32).tan();
    let steps: Vec<f32> = (0..=EDGE)
        .rev()
        .map(|k| -flat - over(k))
        .chain((0..=EDGE).map(|k| flat + over(k)))
        .collect();
    let n = steps.len();
    let (mut points, mut order) = (Vec::new(), Vec::new());
    for axis in 0..3 {
        for side in [-1.0_f32, 1.0] {
            let first = (points.len() / 6) as u16;
            for v in &steps {
                for u in &steps {
                    let mut on = [0.0; 3];
                    on[axis] = side;
                    on[(axis + 1) % 3] = *u;
                    on[(axis + 2) % 3] = *v;
                    let inner = on.map(|c| c.clamp(-flat, flat));
                    let out: [f32; 3] = std::array::from_fn(|c| on[c] - inner[c]);
                    let len = out.iter().map(|c| c * c).sum::<f32>().sqrt();
                    let normal = out.map(|c| c / len);
                    points.extend((0..3).map(|c| inner[c] + ROUND * normal[c]));
                    points.extend(normal);
                }
            }
            for y in 0..n - 1 {
                for x in 0..n - 1 {
                    let a = first + (y * n + x) as u16;
                    let b = a + n as u16;
                    order.extend([a, a + 1, b, b, a + 1, b + 1]);
                }
            }
        }
    }
    (points, order)
}

#[derive(Clone, Copy, Debug, Default)]
struct Cube {
    /// How far it has come up, about 0 to 1, and how fast it goes.
    up: f32,
    speed: f32,
}

#[derive(Default)]
pub(super) struct Cubes {
    all: [Cube; 9],
    /// Where the pointer was last, in the board's own measure, and how much
    /// of it is there.
    at: (f32, f32),
    level: f32,
    pressed: f32,
    /// How far the board leans toward the pointer.
    lean: (f32, f32),
    open: f32,
    time: f32,
}

/// How one cube is held.
pub(super) struct Held {
    pub(super) turn: Matrix,
    pub(super) matrix: Matrix,
    /// Its middle on the board and half its side, for the colors.
    pub(super) at: [f32; 4],
    pub(super) level: f32,
}

fn middle(i: usize) -> (f32, f32) {
    ((i % 3) as f32 - 1.0, 1.0 - (i / 3) as f32)
}

impl Cubes {
    /// One frame. `at` is the pointer on the button, from -1 to 1 each way
    /// and up; `open` how far the wall is up. With `still` nothing swings.
    pub(super) fn step(&mut self, ms: f32, at: Option<(f32, f32)>, pressed: bool, open: f32, still: bool) -> bool {
        let one = |on: bool| f32::from(u8::from(on));
        let mut changed = toward(&mut self.level, one(at.is_some()), ms / 190.0);
        changed |= toward(&mut self.pressed, one(pressed), ms / 80.0);
        changed |= std::mem::replace(&mut self.open, open) != open;
        if let Some(at) = at {
            changed |= std::mem::replace(&mut self.at, at) != at;
        }
        let secs = (ms / 1000.0).min(0.05);
        self.time = (self.time + secs) % std::f32::consts::TAU;
        let level = smooth(0.0, 1.0, self.level);
        let ease = 1.0 - (-9.0 * secs).exp();
        let to = |now: &mut f32, target: f32| {
            let was = *now;
            *now = if still || (*now - target).abs() < 1e-4 { target } else { *now + (target - *now) * ease };
            *now != was
        };
        changed |= to(&mut self.lean.0, self.at.0 * level);
        changed |= to(&mut self.lean.1, self.at.1 * level);
        for (i, cube) in self.all.iter_mut().enumerate() {
            let (x, y) = middle(i);
            let far = (x * APART - self.at.0 * 0.9).hypot(y * APART - self.at.1 * 0.9);
            // Under the pointer they never quite rest: a wave runs outward.
            let wave = if still { 0.0 } else { 0.09 * (3.0 * self.time - 3.4 * far).sin() };
            let target = level * ((-(far / NEAR).powi(2)).exp() + wave) - 0.35 * self.pressed * (-(far / 0.8).powi(2)).exp();
            if still {
                changed |= std::mem::replace(&mut cube.up, target) != target;
                cube.speed = 0.0;
                continue;
            }
            // In short steps, or a slow frame would throw it off.
            let steps = (secs / 0.004).ceil().max(1.0);
            let dt = secs / steps;
            for _ in 0..steps as usize {
                cube.speed += (STIFF * (target - cube.up) - CALM * cube.speed) * dt;
                cube.up += cube.speed * dt;
            }
            if (cube.up - target).abs() < 0.0005 && cube.speed.abs() < 0.004 {
                (cube.up, cube.speed) = (target, 0.0);
            } else {
                changed = true;
            }
        }
        changed || level > 0.0 && !still
    }

    /// The button was pressed: a push that runs out from the pointer.
    pub(super) fn ripple(&mut self) {
        for (i, cube) in self.all.iter_mut().enumerate() {
            let (x, y) = middle(i);
            let far = (x * APART - self.at.0).hypot(y * APART - self.at.1);
            cube.speed += 7.0 * (-far * 0.8).exp() * if i % 2 == 0 { 1.0 } else { 0.7 };
        }
    }

    pub(super) fn level(&self) -> f32 {
        smooth(0.0, 1.0, self.level)
    }

    pub(super) fn held(&self, i: usize) -> Held {
        let (x, y) = middle(i);
        // A push may swing it far, but not out of the picture.
        let up = self.all[i].up.clamp(-0.6, 1.2);
        let level = self.level();
        let lying = LYING + (RAISED - LYING) * level;
        let pitch = lying + (STANDING - lying) * self.open;
        let board = after(&turn_x(pitch - 0.16 * self.lean.1), &turn_y(0.20 * self.lean.0));
        // It leans away from the pointer as it comes up.
        let (dx, dy) = (x * APART - self.at.0 * 0.9, y * APART - self.at.1 * 0.9);
        let away = up.clamp(0.0, 1.0) * level;
        let own = after(&turn_x(-0.55 * dy * away), &turn_y(0.55 * dx * away));
        let turn = after(&board, &own);
        let half = HALF * (1.0 + 0.13 * up);
        let apart = APART * (1.0 + 0.05 * self.open + 0.04 * level);
        let place = [x * apart, y * apart, 0.40 * up];
        let mut model = turn;
        for v in &mut model[..12] {
            *v *= half;
        }
        for row in 0..3 {
            model[12 + row] = (0..3).map(|k| board[k * 4 + row] * place[k]).sum();
        }
        Held {
            turn,
            matrix: seen(&model, 1.0 - 0.05 * self.pressed),
            at: [place[0], place[1], 0.0, half],
            level: (0.35 * level + 0.65 * up).clamp(0.0, 1.0),
        }
    }
}

fn turn_x(angle: f32) -> Matrix {
    let (s, c) = angle.sin_cos();
    [1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

fn turn_y(angle: f32) -> Matrix {
    let (s, c) = angle.sin_cos();
    [c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cube_is_whole_and_faces_out() {
        let (points, order) = solid();
        let n = (points.len() / 6) as u16;
        assert!(order.iter().all(|i| *i < n));
        for v in points.chunks(6) {
            let len = (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt();
            assert!((len - 1.0).abs() < 1e-4);
            assert!(v[..3].iter().all(|c| c.abs() < 1.0001));
            assert!(v[0] * v[3] + v[1] * v[4] + v[2] * v[5] > 0.5);
        }
    }

    /// However they are poked, all nine stay inside their picture.
    #[test]
    fn the_cubes_fit_their_picture() {
        let (points, _) = solid();
        for open in [0.0, 1.0] {
            for at in [(0.0, 0.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let mut cubes = Cubes::default();
                for frame in 0..90 {
                    if frame == 40 {
                        cubes.ripple();
                    }
                    cubes.step(16.0, Some(at), frame > 60, open, false);
                    for i in 0..9 {
                        let m = cubes.held(i).matrix;
                        for v in points.chunks(6) {
                            let to = |row: usize| m[row] * v[0] + m[4 + row] * v[1] + m[8 + row] * v[2] + m[12 + row];
                            let w = to(3);
                            assert!(w > 0.0 && (to(0) / w).abs() < 1.0 && (to(1) / w).abs() < 1.0, "{at:?} cube {i}");
                        }
                    }
                }
            }
        }
    }

    /// The one under the pointer comes up the most, swings past where it
    /// ends up, and all are down and still again once it has gone.
    #[test]
    fn they_answer_the_pointer_and_come_to_rest() {
        let mut cubes = Cubes::default();
        let mut most = 0.0_f32;
        for _ in 0..60 {
            cubes.step(16.0, Some((0.0, 0.0)), false, 0.0, false);
            most = most.max(cubes.all[4].up);
        }
        assert!(most > 1.05);
        assert!((0..9).all(|i| i == 4 || cubes.all[i].up < cubes.all[4].up));
        let mut frames = 0;
        while cubes.step(16.0, None, false, 0.0, false) {
            frames += 1;
            assert!(frames < 400);
        }
        assert!(cubes.all.iter().all(|c| c.up == 0.0));
    }
}
