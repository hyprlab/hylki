//! The crabs on the sand. They go sideways, a few steps at a time, and turn
//! back before anything that stands in their way.

use std::f32::consts::PI;

use super::octopus::Ground;
use super::reef::bed;
use super::shape::{add, cross, mix, on, step, sub, times, unit, Curve, Dice, Shape, V3};
use super::swimmers::{BODY, EYE, LIMB};

/// Its arms with the claws.
const CLAW: f32 = 4.0;

/// How high its body is above its feet.
const HIGH: f32 = 0.105;

/// Where they are about, and how large they are over their legs.
const HOMES: [([f32; 2], f32); 5] = [([1.0, 8.9], 0.64), ([0.0, 9.8], 0.56), ([-0.6, 9.0], 0.50), ([1.5, 10.8], 0.62), ([-0.2, 11.8], 0.60)];

#[derive(Clone)]
struct Crab {
    dice: Dice,
    home: [f32; 2],
    size: f32,
    at: [f32; 2],
    turn: f32,
    /// How fast it goes to its left, and would like to.
    pace: f32,
    wish: f32,
    left: f32,
    /// How many steps it has made.
    steps: f32,
    own: f32,
}

#[derive(Clone)]
pub(super) struct Crabs(Vec<Crab>);

impl Crabs {
    pub(super) fn new() -> Self {
        Self(
            HOMES
                .iter()
                .enumerate()
                .map(|(n, (home, size))| {
                    let mut dice = Dice::new(1200 + n as u32);
                    let turn = -PI * 0.5 + dice.about(0.7);
                    Crab { home: *home, size: *size, at: *home, turn, pace: 0.0, wish: 0.0, left: dice.between(0.0, 5.0), steps: 0.0, own: dice.roll() * 0.98, dice }
                })
                .collect(),
        )
    }

    pub(super) fn go_on(&mut self, ground: &Ground, secs: f32) {
        let secs = secs.min(0.2);
        for crab in &mut self.0 {
            crab.left -= secs;
            if crab.left <= 0.0 {
                let rests = crab.wish != 0.0;
                crab.left = if rests { crab.dice.between(2.0, 8.0) } else { crab.dice.between(0.7, 3.2) };
                crab.wish = if rests { 0.0 } else { crab.dice.between(0.16, 0.42) * if crab.dice.roll() > 0.5 { 1.0 } else { -1.0 } };
            }
            let side = |turn: f32| [-turn.sin(), turn.cos()];
            let s = side(crab.turn);
            let off = [crab.home[0] - crab.at[0], crab.home[1] - crab.at[1]];
            // Not too far from home.
            if off[0].hypot(off[1]) > 0.8 && (off[0] * s[0] + off[1] * s[1]) * crab.wish < 0.0 {
                crab.wish = -crab.wish;
            }
            let ahead = crab.wish.signum() * (0.5 * crab.size + 0.05);
            let there = [crab.at[0] + s[0] * ahead, crab.at[1] + s[1] * ahead];
            if crab.wish != 0.0 && ground.at(there) > bed(there[0], there[1]) + 0.10 {
                crab.wish = 0.0;
                crab.left = 0.4;
                crab.turn += crab.dice.about(0.4);
            }
            crab.pace += (crab.wish - crab.pace) * (secs * 7.0).min(1.0);
            crab.turn += 0.10 * crab.pace * secs * (crab.steps * 0.7).sin();
            crab.at = [crab.at[0] + s[0] * crab.pace * secs, crab.at[1] + s[1] * crab.pace * secs];
            crab.steps += crab.pace * secs / (0.21 * crab.size);
        }
    }

    /// Where each is, as guests.rs has it for all: its steps as its beat, and
    /// how fast it goes where a fish has its bend.
    pub(super) fn places(&self, mut put: impl FnMut(V3, f32, f32, f32, f32)) {
        for crab in &self.0 {
            let [x, y] = crab.at;
            let quick = (crab.pace / 0.2).clamp(-1.0, 1.0);
            put([x, y, bed(x, y) + HIGH * crab.size], crab.turn, crab.size, crab.steps.rem_euclid(64.0), crab.own + (quick * 100.0).round());
        }
    }
}

/// A limb through some places, as thick there as `thick` says. Its tint has
/// the part, how far out on it a point is, which limb it is, and its side.
fn limb(shape: &mut Shape, part: f32, path: &[V3], thick: &Curve, which: f32, side: f32, grain: usize) {
    let rows = 10 * grain;
    let last = (path.len() - 1) as f32;
    let at = |t: f32| {
        let u = (t * last).min(last - 1e-3);
        let i = u as usize;
        // Joints, not a hose: only a little round where it bends.
        let v = u - i as f32;
        std::array::from_fn(|c| mix(path[i][c], path[i + 1][c], v))
    };
    let path: Vec<V3> = (0..=rows).map(|i| at(i as f32 / rows as f32)).collect();
    let radii: Vec<f32> = (0..=rows).map(|i| on(thick, i as f32 / rows as f32)).collect();
    shape.tube(&path, &radii, 7 * grain, |t| [part, t, which, side]);
}

/// A lump with its middle at `at` and three half axes.
fn lump(shape: &mut Shape, at: V3, axes: [V3; 3], grain: usize, tint: [f32; 4]) {
    shape.loft(
        (8 * grain, 12 * grain),
        |t, a| {
            let ((s, c), (sin, cos)) = ((t * PI).sin_cos(), a.sin_cos());
            add(at, add(times(axes[0], c), add(times(axes[1], s * cos), times(axes[2], s * sin))))
        },
        |_, _| tint,
    );
}

/// A crab that looks toward +x, 1 wide from foot to foot.
pub(super) fn crab(grain: usize) -> Shape {
    let mut shape = Shape::default();
    // Its shell: broad in front, narrow behind, with teeth along the edge.
    shape.loft(
        (20 * grain, 40 * grain),
        |t, a| {
            let ((s, c), (sin, cos)) = ((t * PI).sin_cos(), a.sin_cos());
            let r = s.max(0.0).powf(0.80);
            let (x, y) = (cos * r, sin * r);
            let wide = 0.215 * (1.0 + 0.16 * x) * (1.0 - 0.10 * (x.max(0.0)).powi(3));
            let teeth = 1.0 + 0.045 * step(0.75, 1.0, r) * (0.5 + 0.5 * x) * (a * 14.0).cos();
            [0.150 * x * teeth, wide * y * teeth, if c > 0.0 { 0.075 * c.powf(0.85) } else { -0.050 * (-c).powf(0.8) }]
        },
        |t, a| [BODY, a.cos() * (t * PI).sin(), a.sin() * (t * PI).sin(), (t * PI).cos()],
    );
    for side in [1.0_f32, -1.0] {
        for leg in 0..4 {
            let k = leg as f32;
            let (root, spread) = (0.075 - 0.058 * k, 0.17 - 0.135 * k);
            let long = [0.93, 1.0, 0.98, 0.86][leg];
            limb(
                &mut shape,
                LIMB,
                &[[root, side * 0.165, -0.012], [root + 0.35 * spread, side * (0.165 + 0.165 * long), 0.085], [root + 0.75 * spread, side * (0.165 + 0.275 * long), 0.005], [root + spread, side * (0.165 + 0.335 * long), -HIGH]],
                &[(0.0, 0.022), (0.16, 0.031), (0.33, 0.021), (0.45, 0.022), (0.66, 0.016), (0.80, 0.012), (1.0, 0.0025)],
                k,
                side,
                grain,
            );
        }
        // One of its claws is the larger.
        let big = if side > 0.0 { 1.42 } else { 1.12 };
        limb(&mut shape, CLAW, &[[0.095, side * 0.140, -0.012], [0.165, side * 0.245, 0.020], [0.265, side * 0.235, 0.018]], &[(0.0, 0.026), (0.3, 0.036), (0.5, 0.027), (0.8, 0.034), (1.0, 0.030)], 0.0, side, grain);
        let hand = [0.300, side * 0.195, 0.018];
        let way = unit([0.62, -0.72 * side, 0.02]);
        let out = unit(cross([0.0, 0.0, 1.0], way));
        lump(&mut shape, hand, [times(way, 0.072 * big), times(out, 0.042 * big), [0.0, 0.0, 0.036 * big]], grain, [CLAW, 1.0, 0.0, side]);
        for (finger, off) in [(1.0_f32, 0.020), (-1.0, -0.020)] {
            let root = add(hand, add(times(way, 0.048 * big), times(out, off * big)));
            let tip = add(root, times(way, 0.105 * big));
            let mid = add(add(root, times(way, 0.055 * big)), times(out, 0.022 * finger * big));
            limb(&mut shape, CLAW, &[root, mid, sub(tip, times(out, off * 0.7 * big))], &[(0.0, 0.021), (0.5, 0.016), (1.0, 0.003)], 2.0 + finger, side, grain);
        }
        shape.tube(&[[0.128, side * 0.052, 0.022], [0.150, side * 0.060, 0.052], [0.158, side * 0.064, 0.074]], &[0.010, 0.008, 0.009], 6 * grain, |_| [BODY, 1.0, 0.3 * side, 0.4]);
        lump(&mut shape, [0.161, side * 0.065, 0.086], [[0.0, 0.0, 0.017], [0.014, 0.0, 0.0], [0.0, 0.014, 0.0]], grain, [EYE, 0.0, 0.0, 0.0]);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crab_keeps_to_the_sand() {
        let ground = Ground::new(bed, std::iter::empty());
        let mut crabs = Crabs::new();
        let mut went = vec![0.0_f32; HOMES.len()];
        for _ in 0..60 * 120 {
            crabs.go_on(&ground, 1.0 / 60.0);
            for (crab, went) in crabs.0.iter().zip(&mut went) {
                let off = [crab.at[0] - crab.home[0], crab.at[1] - crab.home[1]];
                *went = went.max(off[0].hypot(off[1]));
                assert!(off[0].hypot(off[1]) < 1.6 && bed(crab.at[0], crab.at[1]) < -8.0, "{:?}", crab.at);
            }
        }
        assert!(went.iter().all(|w| *w > 0.2), "{went:?}");
    }

    #[test]
    fn it_stands_on_its_feet() {
        let shape = crab(1);
        assert!(shape.points.iter().all(|v| v.is_finite()) && shape.order.iter().all(|i| (*i as usize) < shape.len()));
        let low = shape.points.as_chunks::<{ super::super::shape::POINT }>().0.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        assert!((low + HIGH).abs() < 0.01, "{low}");
    }
}
