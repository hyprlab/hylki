//! What the rainforest's leaves grow on and between: trunks on roots like
//! walls, vines, a tree that fell, and stones.

use std::f32::consts::TAU;

use super::leaves::{climb, Fine, BARK, FUNGUS, ROCK, STALK};
use super::plants::ball;
use super::shape::{add, rough, Dice, Shape, V3};

/// How long all bark is that has one number for its length, in meters.
const LONG: f32 = 15.0;

/// A trunk on roots that stand out like walls, with climbers on it.
pub(super) fn trunk(seed: u32, r: f32, roots: f32, fine: Fine) -> Shape {
    let k = seed as f32;
    let wide = move |a: f32, z: f32| {
        let wall = (0.5 + 0.5 * (a * roots + k + 0.35 * (a * 2.0).sin()).cos()).powi(5);
        let low = z.max(0.0);
        // Never quite round, and with knots.
        let uneven = rough(a.cos() * 1.6 + k, a.sin() * 1.6 + z * 0.35, seed, 4, 0.55);
        r * (1.0 + 3.1 * wall * (-low / (r * 3.4)).exp() + 0.30 * (-low / 0.7).exp()) * (1.0 - 0.018 * z) * (1.0 + 0.20 * uneven)
    };
    let bend = move |z: f32| 0.10 * (z * 0.33 + k).sin() * (z * 0.25).min(1.0);
    let (around, along) = if fine.0 { (73, 64) } else { (37, 26) };
    let first = Shape::sheet(around, along, |s, t| {
        let a = s * TAU;
        let z = -0.2 + LONG * t.powf(1.7);
        let w = wide(a, z);
        ([w * a.cos() + bend(z), w * a.sin(), z], [0.0, 0.0, 1.0], [BARK, s, 0.5, (z / LONG).clamp(0.0, 1.0)])
    });
    let mut shape = Shape::default();
    shape.put(&first, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let mut dice = Dice::new(seed + 50);
    for n in 0..if fine.0 { 4 } else { 2 } {
        let from = dice.roll() * TAU;
        let thick = dice.between(0.012, 0.028);
        let path: Vec<V3> = (0..=46)
            .map(|i| {
                let z = i as f32 * 0.17;
                let a = from + z * (0.40 - 0.25 * n as f32) + 0.3 * (z * 1.3).sin();
                let w = wide(a, z) + thick * 0.7;
                [w * a.cos() + bend(z), w * a.sin(), z]
            })
            .collect();
        shape.tube(&path, &[thick; 47], 5, |_| [STALK, 0.0, 0.75, 0.0]);
        let (small, large) = if n % 2 == 0 { (0.16, 0.42) } else { (0.08, 0.17) };
        climb(&mut shape, &mut dice, &path[3..], (if fine.0 { 0.62 } else { 0.40 }, small, large), |p| p[1].atan2(p[0]));
    }
    shape
}

/// A vine that hangs from high up to a little over the ground.
pub(super) fn vine(seed: u32, long: f32, leaves: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let bend = dice.between(0.15, 0.45);
    let path: Vec<V3> = (0..=60)
        .map(|i| {
            let t = i as f32 / 60.0;
            [bend * (t * 5.0).sin() * (1.0 - t * 0.3), bend * 0.6 * (t * 3.7 + 1.0).cos(), -long * t]
        })
        .collect();
    shape.tube(&path, &[0.012; 61], 6, |_| [STALK, 0.0, 0.75, 0.0]);
    // Two around each other, as they climb.
    let second: Vec<V3> = path.iter().enumerate().map(|(i, p)| add(*p, [0.022 * (i as f32 * 0.7).cos(), 0.022 * (i as f32 * 0.7).sin(), 0.0])).collect();
    shape.tube(&second[..52], &[0.007; 52], 5, |_| [STALK, 0.0, 0.75, 0.0]);
    let turn = std::cell::Cell::new(0.0_f32);
    for _ in 0..2 {
        climb(&mut shape, &mut dice, &path, (leaves, 0.08, 0.20), |_| {
            turn.set(turn.get() + 2.4);
            turn.get()
        });
    }
    shape
}

/// A bare liana from one tree to another, sagging by `sag`.
pub(super) fn liana(seed: u32, (from, to): (V3, V3), sag: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let line = |i: usize, off: f32| {
        let t = i as f32 / 60.0;
        let a = t * 60.0 + off;
        std::array::from_fn(|c| {
            let low = if c == 2 { -sag * 4.0 * t * (1.0 - t) + 0.05 * (t * 17.0).sin() } else { 0.06 * (t * 11.0 + c as f32).sin() };
            from[c] + (to[c] - from[c]) * t + low + 0.030 * [0.4 * a.cos(), a.cos(), a.sin()][c]
        })
    };
    for (off, r) in [(0.0, 0.030), (2.1, 0.022), (4.2, 0.016)] {
        let path: Vec<V3> = (0..=60).map(|i| line(i, off)).collect();
        shape.tube(&path, &[r; 61], 7, |t| [BARK, off * 0.1, 0.9, t * 0.5]);
    }
    let path: Vec<V3> = (0..=60).map(|i| line(i, 0.0)).collect();
    climb(&mut shape, &mut dice, &path, (0.35, 0.07, 0.16), |p| p[0] * 40.0);
    // What hangs off it: thin roots straight down.
    for _ in 0..9 {
        let top = path[(dice.between(0.12, 0.88) * 60.0) as usize];
        let long = dice.between(0.5, 1.7);
        let root: Vec<V3> = (0..=8).map(|i| add(top, [0.02 * (i as f32 * 1.1).sin(), 0.0, -long * i as f32 / 8.0])).collect();
        shape.tube(&root, &[0.0045; 9], 4, |_| [STALK, 0.0, 0.78, 0.0]);
    }
    shape
}

/// A tree that fell long ago, along x and rising by `slope`, with shelves of fungus on its side.
pub(super) fn log(seed: u32, long: f32, r: f32, slope: f32) -> Shape {
    let k = seed as f32;
    let wide = move |a: f32, x: f32| r * (1.0 - 0.16 * x / long) * (1.0 + 0.30 * rough(a.cos() * 1.5 + x * 0.9, a.sin() * 1.5 + k, seed, 4, 0.55));
    let first = Shape::sheet(41, 60, |s, t| {
        let (a, x) = (s * TAU, long * t);
        // Its end is broken off and hollow.
        let (w, x) = if t < 0.035 { (wide(a, 0.0) * 0.70, 0.35 * (1.0 - t / 0.035)) } else { (wide(a, x), x + 0.10 * (1.0 - t).powi(20) * (a * 5.0).sin()) };
        ([x, w * a.cos(), w * a.sin() + slope * x], [0.0, 0.0, 1.0], [BARK, s, if t < 0.030 { 0.0 } else { 0.6 }, x / LONG])
    });
    let mut shape = Shape::default();
    shape.put(&first, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let mut dice = Dice::new(seed);
    for _ in 0..16 {
        let (x, size) = (dice.between(0.3, long * 0.85), dice.between(0.05, 0.13));
        // On the side toward the eye.
        let a = TOWARD_EYE + dice.about(0.5);
        let at = [x, wide(a, x) * a.cos() * 0.97, wide(a, x) * a.sin() + slope * x];
        shelf(&mut shape, at, size, dice.roll());
    }
    shape
}

/// Toward -y, and a little up.
const TOWARD_EYE: f32 = std::f32::consts::PI - 0.25;

/// Half a disc, thick at its root, toward -y.
fn shelf(shape: &mut Shape, at: V3, size: f32, which: f32) {
    let (first, from) = (shape.len(), shape.order.len());
    const AROUND: usize = 12;
    for under in [0.0_f32, 1.0] {
        for i in 0..=5 {
            let t = i as f32 / 5.0;
            for k in 0..=AROUND {
                let (s, c) = (std::f32::consts::PI * k as f32 / AROUND as f32).sin_cos();
                let r = size * t * (1.0 + 0.07 * (k as f32 * 1.9 + which * 9.0).sin());
                let z = size * (0.10 * (1.0 - t * t) + 0.10 * t * t) - under * size * 0.30 * (1.0 - t * t).sqrt();
                shape.point(add(at, [r * c, -r * s * 0.8, z]), [0.0, 0.0, 1.0 - 2.0 * under], [FUNGUS, under, which, t]);
            }
        }
    }
    let w = AROUND as u32 + 1;
    for half in 0..2_u32 {
        for i in 0..5 {
            for k in 0..AROUND as u32 {
                let a = first as u32 + half * 6 * w + i * w + k;
                if half == 0 {
                    shape.quad(a, a + 1, a + w + 1, a + w);
                } else {
                    shape.quad(a, a + w, a + w + 1, a + 1);
                }
            }
        }
    }
    shape.smooth_from(first, from);
}

pub(super) fn rock(seed: u32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32 * 2.3;
    let swell = |v: V3, _: f32| {
        let coarse = rough(v[0] * 1.3 + k, v[1] * 1.3 + v[2], seed, 5, 0.55);
        // Broken along a few planes.
        let flat = ((v[0] * 2.1 + v[2] * 1.4 + k).sin() * 2.0).round() * 0.035;
        1.0 + 0.55 * coarse + flat
    };
    ball(&mut shape, [0.0, 0.0, 0.05], 0.5, (52, 30), swell, |_| [ROCK, 0.0, 0.5, 0.0]);
    shape
}
