//! Coconut palms as they are close by: a ring on the trunk for every leaf
//! there was, and each strip of each leaf that is left.

use std::f32::consts::{PI, TAU};

use super::super::leaves::{leaf, Leaf, BARK, PALM, PLAIN, STALK};
use super::super::plants::ball;
use super::super::shape::{add, cross, mix, on, times, unit, Curve, Dice, Shape, V3};

/// As kinds.glsl and forest.kinds.glsl have them.
const NUT: f32 = 20.0;
const DRIFT: f32 = 21.0;

/// How finely one is built.
#[derive(Clone, Copy)]
pub(super) struct Fine {
    pub(super) fronds: usize,
    /// Strips on one side of a frond, and the pieces of each.
    pub(super) strips: usize,
    pub(super) pieces: usize,
    /// Round the trunk, and up it for each ring.
    pub(super) sides: usize,
    pub(super) rings: usize,
    /// How much wider than they are the fewer strips have to be.
    pub(super) wide: f32,
}

pub(super) const NEAR: Fine = Fine { fronds: 31, strips: 98, pieces: 7, sides: 30, rings: 5, wide: 1.0 };
pub(super) const FAR: Fine = Fine { fronds: 23, strips: 44, pieces: 3, sides: 8, rings: 1, wide: 1.7 };

/// How long the strips are from a frond's foot to its tip, and how wide each
/// is along itself.
const PLUME: &Curve = &[(0.0, 0.22), (0.08, 0.55), (0.24, 0.96), (0.42, 1.0), (0.66, 0.86), (0.86, 0.56), (0.96, 0.30), (1.0, 0.18)];
const SLIM: &Curve = &[(0.0, 0.34), (0.08, 0.92), (0.30, 1.0), (0.60, 0.74), (0.85, 0.34), (1.0, 0.03)];

/// How a frond stands: how long, how steep, and how old, 0 to 1.
#[derive(Clone, Copy)]
struct Stands {
    long: f32,
    up: f32,
    old: f32,
}

/// One frond, from `at` toward `turn`: a rib that arches under its weight,
/// with strips that hang the more the older it is.
fn frond(shape: &mut Shape, dice: &mut Dice, fine: Fine, at: V3, turn: f32, s: Stands) {
    const STEPS: usize = 24;
    let old = s.old;
    let which = if old > 0.93 { 1.0 } else { 0.96 * dice.roll() };
    let (aside, about) = (dice.about(0.32), dice.about(0.60) + 0.30 * old);
    let droop = 1.10 + 0.50 * old + dice.about(0.20);
    // At each step along the rib: where, ahead, aside and up.
    let mut rib: Vec<[V3; 4]> = Vec::new();
    let mut p = at;
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let (a, yaw) = ((s.up - droop * t.powf(1.45)).max(-1.48), turn + aside * t * t);
        let (sin, cos) = yaw.sin_cos();
        let ahead = [cos * a.cos(), sin * a.cos(), a.sin()];
        let flat = [-sin, cos, 0.0];
        let above = cross(ahead, flat);
        let (rs, rc) = (about * t).sin_cos();
        let side = add(times(flat, rc), times(above, rs));
        rib.push([p, ahead, side, cross(ahead, side)]);
        p = add(p, times(ahead, s.long / STEPS as f32));
    }
    let spine: Vec<V3> = rib.iter().map(|r| r[0]).collect();
    let radii: Vec<f32> = (0..=STEPS).map(|i| 0.044 * (1.0 - i as f32 / STEPS as f32).powf(1.5) + 0.040 * (-(i as f32) * 0.9).exp() + 0.005).collect();
    shape.tube(&spine, &radii, if fine.pieces > 4 { 8 } else { 4 }, |t| [STALK, 0.0, which.max(0.02), 0.2 + 0.8 * t]);
    // Where the wind has bent it for good, some strips hang by a thread.
    let bent = if dice.roll() < 0.35 { dice.between(0.45, 0.85) } else { 9.0 };
    for i in 0..fine.strips {
        // None on the stalk itself.
        let t = 0.17 + 0.83 * (i as f32 + 0.5) / fine.strips as f32;
        let x = t * STEPS as f32;
        let (n, part) = ((x as usize).min(STEPS - 1), x - (x as usize).min(STEPS - 1) as f32);
        let here = |k: usize| add(times(rib[n][k], 1.0 - part), times(rib[n + 1][k], part));
        let (mid, ahead, side, above) = (here(0), unit(here(1)), unit(here(2)), unit(here(3)));
        for e in [-1.0_f32, 1.0] {
            // The wind has taken a few.
            if dice.roll() < 0.03 + 0.07 * old {
                continue;
            }
            let tall = 1.02 * on(PLUME, t) * dice.between(0.82, 1.12) * (1.0 - 0.14 * old);
            let sweep = 0.38 + 0.75 * t + dice.about(0.12);
            // They leave the rib in two planes, by turns: that is what makes
            // it a plume and not a comb.
            let lift = 0.36 - 0.42 * old + if i % 2 == 0 { 0.10 } else { -0.10 } + dice.about(0.10);
            let way = unit(add(add(times(ahead, sweep), times(side, e)), times(above, lift)));
            let hang = 0.36 + 0.62 * old + 0.22 * t + dice.about(0.20) + if (t - bent).abs() < 0.06 { 0.8 } else { 0.0 };
            let half = 0.0195 * fine.wide * dice.between(0.80, 1.18);
            let twist = dice.about(0.9) * e;
            let (first, from) = (shape.len(), shape.order.len());
            let mut at = mid;
            for k in 0..=fine.pieces {
                let u = k as f32 / fine.pieces as f32;
                // Straight out at first, then more and more straight down.
                let now = unit(add(times(way, 1.0 - 0.45 * hang * u), [0.0, 0.0, -1.45 * hang * u * u]));
                let flat = unit(cross(now, unit(add(above, [0.0, 0.0, 0.2]))));
                let (ts, tc) = (twist * u * u).sin_cos();
                let up = cross(flat, now);
                let (across, face) = (add(times(flat, tc), times(up, ts)), add(times(up, tc), times(flat, -ts)));
                let wide = half * on(SLIM, u);
                for v in [-1.0_f32, 0.0, 1.0] {
                    // Folded along its own rib.
                    let q = add(add(at, times(across, v * wide)), times(face, -v.abs() * wide * 0.62));
                    shape.point(q, face, [PALM + 0.9 * u, v, which, t]);
                }
                at = add(at, times(now, tall / fine.pieces as f32));
            }
            for k in 0..fine.pieces as u32 {
                for v in 0..2 {
                    let a = first as u32 + k * 3 + v;
                    shape.quad(a, a + 3, a + 4, a + 1);
                }
            }
            shape.smooth_from(first, from);
        }
    }
}

/// A coconut palm, its foot at nothing, leaning toward +x.
pub(super) fn palm(seed: u32, high: f32, lean: f32, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let close = fine.pieces > 4;
    // The scars lie closer the higher up.
    let scars = if close { (high * 9.0) as usize } else { 7 };
    let many = scars * fine.rings;
    let bend = dice.between(0.4, 1.1);
    let path: Vec<V3> = (0..=many)
        .map(|i| {
            let t = i as f32 / many as f32;
            // It leans out from the ground and then grows up to the light.
            let off = lean * high * (1.25 * t - 0.42 * t * t) * (0.35 + 0.65 * t.powf(0.6));
            [off, 0.16 * bend * (t * 5.0 + seed as f32).sin() * t, high * (t - 0.05 * lean * t * t) - 0.35 * (1.0 - t)]
        })
        .collect();
    // How far below its ring a place is.
    let below = |i: usize| (i % fine.rings) as f32 / fine.rings as f32;
    let radii: Vec<f32> = (0..=many)
        .map(|i| {
            let t = i as f32 / many as f32;
            let scar = if close { 0.0075 * (1.0 - below(i)).powi(2) + 0.004 * dice.about(1.0) } else { 0.0 };
            // Thick at the foot, where roots push out, and slim above.
            0.118 - 0.026 * t + 0.15 * (-t * 15.0).exp() + 0.012 * (t * 9.0 + bend * 3.0).sin() * (1.0 - t) + scar
        })
        .collect();
    shape.tube(&path, &radii, fine.sides, |t| [BARK, if close { below((t * many as f32).round() as usize) } else { 0.6 }, 0.5, t]);
    let top = path[many];
    // Old sheaths, like sacking round the foot of the crown.
    for i in 0..if close { 14 } else { 0 } {
        let turn = i as f32 * 2.399_96;
        let l = Leaf { kind: DRIFT, long: dice.between(0.32, 0.62), wide: 0.17, up: 1.35 - 0.08 * i as f32, droop: 0.9, hang: -0.8, ripple: (0.12, 3.0), cells: (9, 6), ..PLAIN };
        leaf(&mut shape, &mut dice, add(top, [0.08 * turn.cos(), 0.08 * turn.sin(), -0.14]), turn, l);
    }
    for i in 0..fine.fronds {
        // The young ones stand up in the middle, the old hang below, and the
        // last of all are dead.
        let old = 1.0 - i as f32 / (fine.fronds - 1) as f32;
        let turn = i as f32 * 2.399_96 + dice.about(0.24);
        let up = 1.44 - 1.80 * old.powf(0.85) + dice.about(0.14);
        let long = mix(2.7, 4.3, (old * 2.2).min(1.0)) * dice.between(0.90, 1.08);
        let from = add(top, [0.07 * turn.cos(), 0.07 * turn.sin(), 0.12 * (1.0 - old) - 0.06]);
        frond(&mut shape, &mut dice, fine, from, turn, Stands { long, up, old });
    }
    if close {
        spear(&mut shape, top);
        for turn in [0.7, 3.4] {
            broom(&mut shape, &mut dice, add(top, [0.0, 0.0, -0.05]), turn);
        }
    }
    for i in 0..if close { 15 } else { 5 } {
        let (s, c) = (i as f32 * 2.1).sin_cos();
        let out = 0.19 + 0.10 * dice.roll();
        let at = add(top, [out * c, out * s, -0.20 - 0.24 * dice.roll()]);
        shape.tube(&[add(top, [0.05 * c, 0.05 * s, 0.0]), add(top, [0.8 * out * c, 0.8 * out * s, -0.06]), add(at, [0.0, 0.0, 0.10])], &[0.016, 0.012, 0.010], 5, |_| [STALK, 0.0, 0.8, 0.1]);
        let ripe = dice.roll();
        // Three-sided, with a point below.
        let form = |v: V3, _: f32| 1.0 + 0.07 * (3.0 * v[1].atan2(v[0])).cos() + 0.24 * (-v[2]).max(0.0).powi(4);
        ball(&mut shape, at, dice.between(0.10, 0.135), if close { (22, 16) } else { (7, 5) }, form, |_| [NUT, 0.0, ripe, 0.0]);
    }
    shape
}

/// The youngest leaf, not open yet.
fn spear(shape: &mut Shape, top: V3) {
    let path: Vec<V3> = (0..=8).map(|i| add(top, [0.02 * i as f32 * 0.4, 0.0, 0.23 * i as f32])).collect();
    let radii: Vec<f32> = (0..=8).map(|i| 0.032 * (1.0 - i as f32 / 8.6)).collect();
    shape.tube(&path, &radii, 8, |t| [STALK, 0.0, 0.42, 0.3 + 0.5 * t]);
}

/// What flowers and nuts hung from: a stalk that ends in many threads, dry
/// long since.
fn broom(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32) {
    let (s, c) = turn.sin_cos();
    let knee = add(at, [0.42 * c, 0.42 * s, 0.10]);
    shape.tube(&[at, add(at, [0.22 * c, 0.22 * s, 0.12]), knee], &[0.022, 0.018, 0.012], 6, |_| [STALK, 0.0, 0.99, 0.2]);
    for i in 0..22 {
        let from = add(at, times([knee[0] - at[0], knee[1] - at[1], knee[2] - at[2]], 0.45 + 0.55 * i as f32 / 22.0));
        let a = turn + dice.about(1.1);
        let long = dice.between(0.28, 0.55);
        let path: Vec<V3> = (0..=5).map(|k| k as f32 / 5.0).map(|t| add(from, [long * t * (1.0 - 0.45 * t) * a.cos(), long * t * (1.0 - 0.45 * t) * a.sin(), long * (0.15 * (PI * t).sin() - 0.75 * t * t)])).collect();
        shape.tube(&path, &[0.0045, 0.0040, 0.0036, 0.0032, 0.0028, 0.0020], 4, |_| [STALK, 0.0, 0.99, 0.2]);
    }
}

/// A frond on the sand, flat however that lies.
pub(super) fn fallen(seed: u32, (x, y): (f32, f32), turn: f32, long: f32, bed: impl Fn(f32, f32) -> f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    frond(&mut shape, &mut dice, Fine { strips: 80, ..NEAR }, [x, y, 0.0], turn, Stands { long, up: 0.05, old: 1.0 });
    for p in shape.points.as_chunks_mut::<{ super::super::shape::POINT }>().0 {
        let off = ((p[2] + 1.4) / 1.6).clamp(0.0, 1.0);
        p[2] = bed(p[0], p[1]) + 0.010 + 0.085 * off * (0.6 + 0.4 * (p[0] * 9.0 + p[1] * TAU).sin());
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::super::shape::POINT;
    use super::*;

    #[test]
    fn every_palm_is_whole_and_hangs_free() {
        for shape in [palm(1, 7.6, 0.44, NEAR), palm(2, 9.0, 0.3, FAR)] {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()));
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{p:?}");
                assert!(p[6] < 1.0 || p[2] > 1.2, "{p:?}");
                assert!((0.0..=1.0).contains(&p[8]) && (0.0..=1.0).contains(&p[9]), "{p:?}");
            }
        }
    }

    #[test]
    fn a_fallen_frond_lies_on_the_sand() {
        let shape = fallen(3, (2.0, 5.0), 0.4, 3.0, |x, _| 0.1 * x);
        assert!(shape.points.as_chunks::<POINT>().0.iter().all(|p| (0.0..0.12).contains(&(p[2] - 0.1 * p[0]))));
    }
}
