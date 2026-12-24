//! What stands on the beach and grows under the water, each kind built once
//! or a few times over and put down in many places.

use std::f32::consts::TAU;

use super::shape::{add, cross, mix, rough, sub, times, unit, Dice, Shape, V3};

/// What a leaf shader makes of the first of a point's four numbers.
const BARK: f32 = 0.0;
const LEAF: f32 = 1.0;
const DRY: f32 = 2.0;
const NUT: f32 = 3.0;

/// Turn `v` up about the y axis, then round to `turn`.
fn aim(v: V3, up: f32, turn: f32) -> V3 {
    let (s, c) = up.sin_cos();
    let v = [v[0] * c - v[2] * s, v[1], v[0] * s + v[2] * c];
    let (s, c) = turn.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

/// How finely a palm is built.
#[derive(Clone, Copy)]
pub(super) struct Fine {
    pub(super) fronds: usize,
    /// Leaflets on one side of a frond, and the pieces of each.
    pub(super) leaflets: usize,
    pub(super) pieces: usize,
    pub(super) sides: usize,
    /// How wide a leaflet is, next to a palm's.
    pub(super) wide: f32,
}

/// A frond along +x from the crown: a rib, and leaflets hanging off it.
#[allow(clippy::too_many_arguments)]
pub(super) fn frond(shape: &mut Shape, dice: &mut Dice, fine: Fine, at: V3, long: f32, droop: f32, (up, turn): (f32, f32), kind: f32) {
    let which = dice.roll();
    let rib = |t: f32| [long * (t - 0.16 * droop * t.powi(3)), 0.0, long * (0.42 * t - droop * t.powf(2.1))];
    let put = |v: V3| add(at, aim(v, up, turn));
    let steps = 9;
    let path: Vec<V3> = (0..=steps).map(|i| put(rib(i as f32 / steps as f32))).collect();
    let radii: Vec<f32> = (0..=steps).map(|i| mix(0.030, 0.006, i as f32 / steps as f32)).collect();
    shape.tube(&path, &radii, 4, |t| [kind, 0.0, which, t]);
    let few = 40.0 / fine.leaflets as f32;
    for i in 0..fine.leaflets {
        let t = 0.09 + 0.91 * (i as f32 + 0.5) / fine.leaflets as f32;
        let along = unit(sub(rib((t + 0.02).min(1.0)), rib(t - 0.02)));
        for side in [-1.0_f32, 1.0] {
            let full = (std::f32::consts::PI * (0.16 + 0.84 * t).powf(0.85)).sin().max(0.0).powf(0.7);
            let tall = long * (0.05 + 0.23 * full) * dice.between(0.84, 1.1);
            let fall = 0.50 + 0.55 * t + dice.about(0.13);
            let way = unit([0.55 + 0.25 * t, side, -fall]);
            let half = 0.021 * long / 3.4 * few.min(3.2) * fine.wide * dice.between(0.85, 1.15);
            let faces = aim(unit(cross(along, way)), up, turn);
            let first = shape.len() as u32;
            for k in 0..=fine.pieces {
                let u = k as f32 / fine.pieces as f32;
                let mid = add(add(rib(t), times(way, tall * u)), [0.0, 0.0, -tall * 0.36 * u * u]);
                let slim = (1.0 - u.powf(1.7)) * (0.45 + 1.5 * (u * 3.0).min(1.0)) * 0.75 + 0.05;
                let by = times(along, half * slim);
                let tint = [kind, 0.25 + 0.75 * u, which, t];
                shape.point(put(sub(mid, by)), faces, tint);
                shape.point(put(add(mid, by)), faces, tint);
            }
            for k in 0..fine.pieces as u32 {
                let a = first + 2 * k;
                shape.quad(a, a + 1, a + 3, a + 2);
            }
        }
    }
}

/// A palm, its foot at nothing, leaning toward +x.
pub(super) fn palm(seed: u32, high: f32, lean: f32, fine: Fine) -> Shape {
    let mut dice = Dice::new(seed);
    let mut shape = Shape::default();
    let rings = 18;
    let path: Vec<V3> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32;
            let off = lean * high * (0.25 * t + 0.75 * t * t) * (1.0 - 0.22 * t);
            [off, 0.10 * (t * 5.0 + seed as f32).sin() * t, high * (t - 0.06 * lean * t * t) - 0.3 * (1.0 - t)]
        })
        .collect();
    let radii: Vec<f32> = (0..=rings).map(|i| 0.125 + 0.15 * (-(i as f32) * 0.9).exp() + 0.010 * (i % 2) as f32).collect();
    shape.tube(&path, &radii, fine.sides, |t| [BARK, 0.0, 0.5, 0.0 * t]);
    let top = path[rings];
    for i in 0..fine.fronds {
        let t = i as f32 / fine.fronds as f32;
        let turn = i as f32 * 2.399_96 + dice.about(0.16);
        // The young ones stand up in the middle, the old hang below.
        let up = (0.95 - 1.55 * t) * 0.72 + dice.about(0.12);
        let droop = dice.between(0.42, 0.62) + 0.28 * t;
        let long = 3.5 * dice.between(0.86, 1.1);
        frond(&mut shape, &mut dice, fine, top, long, droop, (up, turn), if t > 0.90 { DRY } else { LEAF });
    }
    for i in 0..6 {
        let (s, c) = (i as f32 * 1.05).sin_cos();
        ball(&mut shape, add(top, [0.20 * c, 0.20 * s, -0.20]), 0.115, (8, 6), |_, _| 1.0, |_| [NUT, 0.0, 0.5, 0.0]);
    }
    shape
}

/// A ball at `at`, pushed out at each place by `swell`.
pub(super) fn ball(shape: &mut Shape, at: V3, r: f32, (around, up): (usize, usize), swell: impl Fn(V3, f32) -> f32, tint: impl Fn(f32) -> [f32; 4]) {
    let (first, from) = (shape.len(), shape.order.len());
    for j in 0..=up {
        let t = j as f32 / up as f32;
        let (ring, z) = (std::f32::consts::PI * t).sin_cos();
        for i in 0..around {
            let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
            let out = [ring * c, ring * s, -z];
            shape.point(add(at, times(out, r * swell(out, t))), out, tint(t));
        }
    }
    let n = around as u32;
    for j in 0..up as u32 {
        for i in 0..n {
            let (a, b) = (first as u32 + j * n + i, first as u32 + j * n + (i + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    shape.smooth_from(first, from);
}

/// A bush: leaves on a ball, every one its own.
pub(super) fn bush(seed: u32, leaves: usize) -> Shape {
    let mut dice = Dice::new(seed);
    let mut shape = Shape::default();
    let large = (900.0 / leaves as f32).sqrt();
    for _ in 0..leaves {
        let v = unit([dice.about(1.0), dice.about(1.0), dice.about(1.0) + 0.15]);
        let r = dice.between(0.60, 1.0);
        let at = [v[0] * r, v[1] * r, v[2] * r * 0.74 + 0.42];
        let side = unit(cross(v, [dice.about(1.0), dice.about(1.0), dice.about(1.0) + 0.01]));
        let up = unit(add(cross(side, v), [0.0, 0.0, 0.5]));
        let (tall, wide) = (dice.between(0.13, 0.26) * large, dice.between(0.020, 0.038) * large);
        // Dark within, light without.
        let tint = [LEAF, (r - 0.60) * 2.5, dice.roll(), 0.0];
        let faces = unit(add(v, times(up, 0.3)));
        let mid = add(at, times(up, tall * 0.5));
        let a = shape.point(at, faces, tint);
        let b = shape.point(add(mid, times(side, wide)), faces, tint);
        let c = shape.point(add(at, add(times(up, tall), times(v, 0.05))), faces, tint);
        let d = shape.point(sub(mid, times(side, wide)), faces, tint);
        shape.quad(a, b, c, d);
    }
    shape
}

/// One arm of a staghorn, and those that branch off it.
fn arm(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, (long, r): (f32, f32), left: u32) {
    let (mut path, mut way) = (vec![at], way);
    for _ in 0..3 {
        way = unit(add(way, [dice.about(0.20), dice.about(0.20), dice.about(0.20) + 0.12]));
        path.push(add(path[path.len() - 1], times(way, long / 3.0)));
    }
    // The tips are the young part, and the palest.
    let (from, to) = (0.55 / (1 + left) as f32, if left == 0 { 1.0 } else { 0.45 });
    shape.tube(&path, &[r, r * 0.9, r * 0.78, r * 0.66], 5, |t| [0.55 + 0.45 * t, 0.0, 0.0, mix(from, to, t) * 0.6]);
    if left > 0 {
        for _ in 0..2 + usize::from(dice.roll() > 0.45) {
            let turn = unit(add(way, [dice.about(0.85), dice.about(0.85), dice.about(0.5)]));
            let from = path[if dice.roll() > 0.5 { 3 } else { 2 }];
            arm(shape, dice, from, turn, (long * 0.72, r * 0.72), left - 1);
        }
    }
}

fn staghorn(seed: u32, arms: usize, spread: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..arms {
        let (s, c) = (TAU * (i as f32 + dice.roll()) / arms as f32).sin_cos();
        let way = unit([c * spread, s * spread, 1.0]);
        arm(&mut shape, &mut dice, [0.08 * c, 0.08 * s, -0.04], way, (0.27, 0.030), 2);
    }
    shape
}

/// A coral like a brain, or a rock.
fn boulder(seed: u32, flat: f32, uneven: f32, furrows: f32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32 * 3.7;
    let swell = |v: V3, _: f32| {
        let coarse = rough(v[0] * 1.8 + k, v[1] * 1.8 + v[2] * 1.3, seed, 4, 0.55);
        let lines = (22.0 * rough(v[0] * 1.6 + v[2] + k, v[1] * 1.6 - v[2] * 0.7, seed + 9, 3, 0.5)).sin();
        1.0 + uneven * coarse * 2.0 + furrows * lines
    };
    ball(&mut shape, [0.0; 3], 0.5, (34, 20), swell, |t| [0.35 + 0.65 * t, 0.0, 0.0, 0.35 * t]);
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        p[2] = p[2] * flat + 0.14;
    }
    shape
}

/// A plate on a stalk.
fn table(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    shape.tube(&[[0.0, 0.0, -0.1], [0.0, 0.0, 0.12], [0.0, 0.0, 0.27]], &[0.10, 0.07, 0.12], 7, |_| [0.4, 0.0, 0.0, 0.0]);
    let (rings, sides) = (5, 26);
    let edge: Vec<f32> = (0..sides).map(|i| 1.0 + 0.10 * (i as f32 * 1.7 + seed as f32).sin() + dice.about(0.06)).collect();
    let (first, from) = (shape.len(), shape.order.len());
    for r in 0..rings {
        for (k, edge) in edge.iter().enumerate() {
            let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
            let t = r as f32 / (rings - 1) as f32;
            let d = 0.62 * (0.06 + 0.94 * t) * edge;
            shape.point([d * c, d * s, 0.27 + 0.13 * t * t + dice.about(0.012)], [0.0, 0.0, 1.0], [0.75 + 0.25 * t, 0.0, 0.0, 0.75 * t * t]);
        }
    }
    let n = sides as u32;
    for r in 0..rings as u32 - 1 {
        for k in 0..n {
            let (a, b) = (first as u32 + r * n + k, first as u32 + r * n + (k + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    shape.smooth_from(first, from);
    shape
}

/// Fingers that sway in the water.
fn fingers(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..24 {
        let (s, c) = (TAU * dice.roll()).sin_cos();
        let r = 0.22 * dice.roll().sqrt();
        let mut path = vec![[r * c, r * s, -0.02]];
        for _ in 0..4 {
            path.push(add(path[path.len() - 1], [c * 0.02 + dice.about(0.03), s * 0.02 + dice.about(0.03), 0.105]));
        }
        shape.tube(&path, &[0.020, 0.018, 0.016, 0.013, 0.010], 5, |t| [0.4 + 0.6 * t, 0.0, 0.0, 0.8 * t]);
    }
    shape
}

/// A kind of coral: its shape, how much it gives way to the water, and
/// which of the shader's colors it comes in.
pub(super) struct Kind {
    pub(super) shape: Shape,
    pub(super) soft: f32,
    pub(super) hues: &'static [u8],
}

pub(super) const ROCK: u8 = 5;

/// The kinds of the reef. The last ones are the rock it grows on.
pub(super) fn corals() -> Vec<Kind> {
    let kind = |shape, soft, hues| Kind { shape, soft, hues };
    vec![
        kind(staghorn(3, 9, 0.9), 0.0, &[0, 2, 4]),
        kind(staghorn(8, 10, 1.1), 0.0, &[1, 2, 3]),
        kind(staghorn(14, 8, 0.8), 0.0, &[0, 1, 4]),
        kind(boulder(4, 0.72, 0.16, 0.030), 0.0, &[2, 4, 1]),
        kind(boulder(5, 0.62, 0.20, 0.036), 0.0, &[0, 2, 3]),
        kind(table(6), 0.0, &[2, 1, 3]),
        kind(table(7), 0.0, &[0, 2, 1]),
        kind(fingers(9), 1.0, &[1, 4, 3]),
        kind(boulder(21, 0.55, 0.42, 0.0), 0.0, &[ROCK]),
        kind(boulder(22, 0.60, 0.46, 0.0), 0.0, &[ROCK]),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    const FINE: Fine = Fine { fronds: 20, leaflets: 20, pieces: 3, sides: 8, wide: 1.0 };

    fn sound(shape: &Shape) {
        assert!(!shape.order.is_empty() && shape.order.len() % 3 == 0);
        assert!(shape.order.iter().all(|i| (*i as usize) < shape.len()));
        for p in shape.points.chunks_exact(POINT) {
            assert!(p.iter().all(|v| v.is_finite()));
            let long = p[3..6].iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((long - 1.0).abs() < 0.05, "{long}");
        }
    }

    #[test]
    fn everything_that_grows_is_whole() {
        for shape in [palm(1, 9.0, 0.3, FINE), bush(2, 60)] {
            sound(&shape);
        }
        for kind in corals() {
            sound(&kind.shape);
            assert!(!kind.hues.is_empty() && kind.hues.iter().all(|h| *h <= ROCK));
        }
    }

    #[test]
    fn the_same_palm_grows_from_the_same_seed() {
        assert_eq!(palm(5, 9.0, 0.3, FINE).points, palm(5, 9.0, 0.3, FINE).points);
    }
}
