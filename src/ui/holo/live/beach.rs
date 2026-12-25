//! What grows on the beach and lies on it: coconut palms, the thicket behind
//! them, and what creeps out over the sand.

use std::f32::consts::{PI, TAU};

use super::leaves::{leaf, twig, Leaf, BARK, BLADE, CREEPER, GRASS, HEART, LANCE, PALM, PETAL, PLAIN, SHRUB, STALK};
use super::plants::ball;
use super::shape::{add, cross, mix, on, times, unit, Curve, Dice, Shape, V3};

/// What only the beach has, after forest.kinds.glsl's.
const NUT: f32 = 20.0;
const DRIFT: f32 = 21.0;
const THICKET: f32 = 22.0;

/// How finely a palm is built.
#[derive(Clone, Copy)]
pub(super) struct Fine {
    fronds: usize,
    /// Leaflets on one side of a frond, and the pieces of each.
    leaflets: usize,
    pieces: usize,
    sides: usize,
    /// How much wider than they are the fewer leaflets have to be.
    wide: f32,
}

pub(super) const NEAR: Fine = Fine { fronds: 27, leaflets: 62, pieces: 5, sides: 14, wide: 1.0 };
pub(super) const FAR: Fine = Fine { fronds: 19, leaflets: 22, pieces: 2, sides: 6, wide: 2.3 };

/// How long the leaflets are from a frond's foot to its tip.
const PLUME: &Curve = &[(0.0, 0.30), (0.10, 0.62), (0.32, 1.0), (0.60, 0.94), (0.84, 0.62), (0.96, 0.36), (1.0, 0.26)];
const SLIM: &Curve = &[(0.0, 0.45), (0.12, 1.0), (0.45, 0.92), (0.80, 0.50), (1.0, 0.04)];

/// One leaf of a coconut palm, from `at` toward `turn`: a rib that arches
/// under its weight, and leaflets that hang the more the older it is.
fn frond(shape: &mut Shape, dice: &mut Dice, fine: Fine, at: V3, turn: f32, (long, up, old): (f32, f32, f32)) {
    const STEPS: usize = 18;
    let which = if old > 0.93 { 1.0 } else { 0.96 * dice.roll() };
    let (aside, about) = (dice.about(0.35), dice.about(0.55) + 0.35 * old);
    let droop = 1.05 + 0.45 * old + dice.about(0.18);
    // At each step along the rib: where, ahead, aside and up.
    let mut rib: Vec<[V3; 4]> = Vec::new();
    let mut p = at;
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let (a, yaw) = ((up - droop * t.powf(1.35)).max(-1.45), turn + aside * t * t);
        let (s, c) = yaw.sin_cos();
        let ahead = [c * a.cos(), s * a.cos(), a.sin()];
        let flat = [-s, c, 0.0];
        let above = cross(ahead, flat);
        let (rs, rc) = (about * t).sin_cos();
        let side = add(times(flat, rc), times(above, rs));
        rib.push([p, ahead, side, cross(ahead, side)]);
        p = add(p, times(ahead, long / STEPS as f32));
    }
    let spine: Vec<V3> = rib.iter().map(|r| r[0]).collect();
    let radii: Vec<f32> = (0..=STEPS).map(|i| 0.050 * (1.0 - i as f32 / STEPS as f32).powf(1.6) + 0.006).collect();
    shape.tube(&spine, &radii, if fine.pieces > 3 { 7 } else { 3 }, |t| [STALK, 0.0, which, t]);
    for i in 0..fine.leaflets {
        // None on the stalk itself.
        let t = 0.15 + 0.85 * (i as f32 + 0.5) / fine.leaflets as f32;
        let x = t * STEPS as f32;
        let (n, part) = ((x as usize).min(STEPS - 1), x - (x as usize).min(STEPS - 1) as f32);
        let here = |k: usize| add(times(rib[n][k], 1.0 - part), times(rib[n + 1][k], part));
        let (mid, ahead, side, above) = (here(0), unit(here(1)), unit(here(2)), unit(here(3)));
        for s in [-1.0_f32, 1.0] {
            // The wind has taken a few.
            if dice.roll() < 0.03 + 0.05 * old {
                continue;
            }
            let tall = 0.98 * on(PLUME, t) * dice.between(0.84, 1.10) * (1.0 - 0.15 * old);
            let sweep = 0.42 + 0.62 * t + dice.about(0.09);
            let way = unit(add(add(times(ahead, sweep), times(side, s)), times(above, 0.30 - 0.35 * old)));
            let hang = 0.42 + 0.55 * old + 0.20 * t + dice.about(0.14);
            let half = 0.0235 * fine.wide * dice.between(0.85, 1.15);
            let (first, from) = (shape.len(), shape.order.len());
            let mut at = mid;
            for k in 0..=fine.pieces {
                let u = k as f32 / fine.pieces as f32;
                // Straight out at first, then more and more straight down.
                let now = unit(add(times(way, 1.0 - 0.5 * hang * u), [0.0, 0.0, -1.35 * hang * u * u]));
                let across = unit(cross(now, unit(add(above, [0.0, 0.0, 0.2]))));
                let face = cross(across, now);
                let wide = half * on(SLIM, u);
                for v in [-1.0_f32, 0.0, 1.0] {
                    // Folded along its own rib.
                    let q = add(add(at, times(across, v * wide)), times(face, -v.abs() * wide * 0.55));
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
    let rings = if fine.pieces > 3 { 74 } else { 16 };
    let bend = dice.between(0.3, 1.0);
    let path: Vec<V3> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32;
            // It leans out from the ground and then grows up to the light.
            let off = lean * high * (1.25 * t - 0.42 * t * t) * (0.35 + 0.65 * t.powf(0.6));
            [off, 0.14 * bend * (t * 5.0 + seed as f32).sin() * t, high * (t - 0.05 * lean * t * t) - 0.35 * (1.0 - t)]
        })
        .collect();
    let radii: Vec<f32> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32;
            // Thick at the foot, and a step at every scar of a fallen leaf.
            let scar = if fine.pieces > 3 { 0.007 * [1.0, 0.35, 0.0, -0.3][i % 4] } else { 0.0 };
            0.128 - 0.030 * t + 0.17 * (-t * 13.0).exp() + scar
        })
        .collect();
    shape.tube(&path, &radii, fine.sides, |t| [BARK, 0.0, 0.5, t]);
    let top = path[rings];
    // Old sheaths, like sacking round the foot of the crown.
    for i in 0..if fine.pieces > 3 { 9 } else { 0 } {
        let turn = i as f32 * 2.399_96;
        let l = Leaf { kind: DRIFT, long: dice.between(0.35, 0.60), wide: 0.17, up: 1.35 - 0.10 * i as f32, droop: 0.9, hang: -0.8, ripple: (0.10, 3.0), cells: (6, 4), ..PLAIN };
        leaf(&mut shape, &mut dice, add(top, [0.08 * turn.cos(), 0.08 * turn.sin(), -0.12]), turn, l);
    }
    for i in 0..fine.fronds {
        // The young ones stand up in the middle, the old hang below, and the
        // last of all are dead.
        let old = 1.0 - i as f32 / (fine.fronds - 1) as f32;
        let turn = i as f32 * 2.399_96 + dice.about(0.20);
        let up = 1.42 - 1.75 * old.powf(0.85) + dice.about(0.12);
        let long = mix(2.9, 4.1, (old * 2.2).min(1.0)) * dice.between(0.92, 1.08);
        let from = add(top, [0.07 * turn.cos(), 0.07 * turn.sin(), 0.10 * (1.0 - old) - 0.06]);
        frond(&mut shape, &mut dice, fine, from, turn, (long, up, old));
    }
    for i in 0..if fine.pieces > 3 { 11 } else { 4 } {
        let (s, c) = (i as f32 * 2.1).sin_cos();
        let out = 0.20 + 0.07 * dice.roll();
        let at = add(top, [out * c, out * s, -0.20 - 0.17 * dice.roll()]);
        shape.tube(&[add(top, [0.05 * c, 0.05 * s, 0.0]), at], &[0.014, 0.010], 4, |_| [STALK, 0.0, 0.8, 1.0e-3]);
        let ripe = dice.roll();
        // Three-sided, with a point below.
        let form = |v: V3, _: f32| 1.0 + 0.07 * (3.0 * v[1].atan2(v[0])).cos() + 0.22 * (-v[2]).max(0.0).powi(4);
        ball(&mut shape, at, 0.125, if fine.pieces > 3 { (14, 10) } else { (6, 4) }, form, |_| [NUT, 0.0, ripe, 0.0]);
    }
    shape
}

/// The thicket behind the beach: leaves on a heap of round crowns, each
/// crown another height, with dark between them.
pub(super) fn thicket(seed: u32, leaves: usize, (wide, high): (f32, f32), size: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let crowns: Vec<(V3, f32)> = (0..9)
        .map(|i| {
            let a = i as f32 * 2.399_96;
            let off = wide * 0.62 * (i as f32 / 9.0).sqrt();
            let tall = high * dice.between(0.45, 1.0) * (1.0 - 0.35 * off / wide);
            ([off * a.cos(), off * a.sin(), tall * 0.62], tall * dice.between(0.34, 0.46))
        })
        .collect();
    for (at, r) in &crowns {
        shape.tube(&[[at[0] * 0.3, at[1] * 0.3, -0.1], [at[0] * 0.7, at[1] * 0.7, at[2] * 0.6], *at], &[0.05 * high, 0.03 * high, 0.012 * high], 4, |t| [STALK, 0.0, 0.8, 0.2 * t]);
        let _ = r;
    }
    let mut set = 0;
    while set < leaves {
        let (at, r) = crowns[(dice.roll() * 9.0) as usize % 9];
        let v = unit([dice.about(1.0), dice.about(1.0), dice.about(1.0) + 0.25]);
        let deep = 1.0 - 0.45 * dice.roll().powi(2);
        let p = add(at, [v[0] * r * 1.15 * deep, v[1] * r * 1.15 * deep, v[2] * r * 0.92 * deep]);
        // None that another crown swallows.
        let hidden = crowns.iter().any(|(o, s)| o != &at && (0..3).map(|c| (p[c] - o[c]).powi(2)).sum::<f32>().sqrt() < s * 0.72);
        if hidden || p[2] < 0.05 {
            set += usize::from(dice.roll() < 0.2);
            continue;
        }
        set += 1;
        // Out and down, its face to the light.
        let ahead = unit(add([v[0], v[1], v[2] * 0.35 - 0.30], [dice.about(0.6), dice.about(0.6), dice.about(0.4)]));
        let side = unit(cross(ahead, unit(add(v, [0.0, 0.0, 0.6]))));
        let face = cross(side, ahead);
        let (long, half) = (size * dice.between(0.7, 1.35), size * dice.between(0.16, 0.26));
        let (which, out) = (0.96 * dice.roll(), 0.9 * ((deep - 0.55) / 0.45));
        let (first, from) = (shape.len(), shape.order.len());
        for (t, w) in [(0.0_f32, 0.15_f32), (0.45, 1.0), (1.0, 0.05)] {
            for s in [-1.0_f32, 0.0, 1.0] {
                let q = add(add(p, times(ahead, long * t)), add(times(side, s * half * w), times(face, half * (0.35 * s.abs() * w - 0.9 * t * t))));
                shape.point(q, face, [THICKET + out, s, which, t]);
            }
        }
        for k in 0..2 {
            for s in 0..2 {
                let a = first as u32 + k * 3 + s;
                shape.quad(a, a + 3, a + 4, a + 1);
            }
        }
        shape.smooth_from(first, from);
    }
    shape
}

/// A screw pine: a few arms on stilts, each with a head of long straps.
pub(super) fn screw(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..9 {
        let a = i as f32 * 2.399_96;
        let foot = [0.42 * a.cos() * dice.between(0.7, 1.1), 0.42 * a.sin() * dice.between(0.7, 1.1), -0.15];
        shape.tube(&[foot, [0.10 * a.cos(), 0.10 * a.sin(), 0.62]], &[0.022, 0.030], 6, |t| [BARK, 0.0, 0.5, t * 0.2]);
    }
    shape.tube(&[[0.0, 0.0, 0.40], [0.05, 0.0, 0.9], [0.02, 0.04, 1.35]], &[0.075, 0.070, 0.062], 9, |t| [BARK, 0.0, 0.5, 0.2 + 0.3 * t]);
    for arm in 0..4 {
        let a = arm as f32 * 1.75 + 0.4;
        let high = dice.between(0.45, 1.05);
        let head = [0.62 * a.cos(), 0.62 * a.sin(), 1.30 + high];
        shape.tube(&[[0.02, 0.04, 1.28], [0.45 * a.cos(), 0.45 * a.sin(), 1.32 + 0.4 * high], head], &[0.055, 0.048, 0.045], 8, |t| [BARK, 0.0, 0.5, 0.4 + 0.3 * t]);
        for i in 0..38 {
            let young = i as f32 / 38.0;
            let l = Leaf {
                kind: GRASS,
                long: dice.between(0.85, 1.35) * (1.0 - 0.35 * young),
                wide: 0.062,
                edge: BLADE,
                up: -0.25 + 1.65 * young + dice.about(0.12),
                droop: 1.65 - 0.7 * young + dice.about(0.35),
                hang: -0.9,
                sway: 0.45,
                cells: (10, 2),
                ..PLAIN
            };
            leaf(&mut shape, &mut dice, add(head, [0.0, 0.0, 0.10 * young]), i as f32 * 2.399_96, l);
        }
    }
    shape
}

/// Five petals round a point, open toward the sky.
fn bloom(shape: &mut Shape, dice: &mut Dice, at: V3, size: f32) {
    let turn = dice.roll() * TAU;
    for i in 0..5 {
        let l = Leaf { kind: PETAL, long: size, wide: size * 0.86, up: 0.65, droop: 0.75, hang: 0.15, sway: 0.1, cells: (4, 2), ..PLAIN };
        leaf(shape, dice, at, turn + i as f32 * TAU / 5.0, l);
    }
}

/// A shrub with round, thick leaves, or one in flower.
pub(super) fn shrub(seed: u32, flowers: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let l = if flowers == 0 {
        Leaf { kind: SHRUB, long: 0.17, wide: 0.155, up: 0.45, droop: 0.7, hang: -0.12, ripple: (0.03, 2.0), cells: (6, 4), ..PLAIN }
    } else {
        Leaf { kind: SHRUB, long: 0.13, wide: 0.075, edge: LANCE, up: 0.25, droop: 0.9, cells: (5, 2), ..PLAIN }
    };
    let mut tips = Vec::new();
    for i in 0..15 {
        let a = i as f32 * 2.399_96;
        let out = 0.25 + 1.05 * (i as f32 / 15.0);
        let grows = (dice.between(0.75, 1.30), 0.016);
        let path = twig(&mut shape, &mut dice, [0.05 * a.cos(), 0.05 * a.sin(), -0.05], unit([a.cos() * out, a.sin() * out, 1.0]), grows, (12, l));
        tips.push(path[7]);
        for k in [2, 4, 5] {
            let turn = a + dice.about(1.5);
            let grows = (dice.between(0.30, 0.65), 0.008);
            let side = twig(&mut shape, &mut dice, path[k], unit([turn.cos(), turn.sin(), 0.55]), grows, (8, l));
            tips.push(side[7]);
        }
    }
    for i in 0..flowers {
        let at = add(tips[(i * 7) % tips.len()], [dice.about(0.05), dice.about(0.05), 0.03]);
        bloom(&mut shape, &mut dice, at, flower_size(i));
    }
    shape
}

fn flower_size(i: usize) -> f32 {
    0.052 + 0.006 * (i % 4) as f32
}

/// What lies and creeps on the sand, all of it in one, in its place: `bed`
/// says how high the sand is, `shore` where it ends.
pub(super) fn litter(bed: impl Fn(f32, f32) -> f32, shore: impl Fn(f32) -> f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(91), Shape::default());
    // Beach morning glory: runners from the thicket out over the sand, in
    // mats with bare places between them.
    for i in 0..150 {
        let mat = i / 10;
        let mid = 14.2 + 2.9 * mat as f32 + 0.9 * (mat as f32 * 2.7).sin();
        let y = mid + dice.about(1.1);
        let mut p = [shore(y) - 6.7 - 1.7 * dice.roll() + 0.8 * (mat as f32 * 1.9).sin() - 0.06 * (y - 15.0), y];
        // Most go to the water, each as it finds its way.
        let (aim, mut a) = (dice.about(1.3), dice.about(1.6));
        let mut path = Vec::new();
        for _ in 0..how_far(&mut dice) {
            path.push([p[0], p[1], bed(p[0], p[1]) + 0.022]);
            a += dice.about(0.55) + 0.10 * (aim - a);
            p = [p[0] + 0.11 * a.cos(), p[1] + 0.11 * a.sin()];
        }
        shape.tube(&path, &vec![0.007; path.len()], 4, |_| [STALK, 0.0, 0.75, 0.0]);
        for (k, at) in path.iter().enumerate().skip(1) {
            for _ in 0..3 {
                if dice.roll() < 0.12 + 0.35 * k as f32 / path.len() as f32 {
                    continue;
                }
                let size = dice.between(0.085, 0.150) * (1.0 - 0.35 * k as f32 / path.len() as f32);
                let up = dice.between(0.05, 0.95);
                let l = Leaf { kind: CREEPER, long: size, wide: size * 1.05, edge: HEART, up, droop: 0.65, hang: -0.35, lobes: 0.20, sway: 0.4, cells: (4, 4), ..PLAIN };
                let (turn, off) = (dice.roll() * TAU, [dice.about(0.05), dice.about(0.05), dice.between(0.02, 0.085)]);
                leaf(&mut shape, &mut dice, add(*at, off), turn, l);
            }
            if dice.roll() < 0.045 {
                bloom(&mut shape, &mut dice, add(*at, [beside(k), 0.0, 0.115]), 0.050);
            }
        }
    }
    // Tufts of grass where the sand begins to hold them.
    for i in 0..120 {
        let y = 14.0 + 60.0 * (i as f32 / 120.0).powf(1.3) + dice.about(0.5);
        let x = shore(y) - 6.3 - 4.5 * dice.roll() - 1.2 * dice.roll();
        let tall = dice.between(0.35, 0.95);
        for _ in 0..22 {
            let turn = dice.roll() * TAU;
            let l = Leaf { kind: GRASS, long: tall * dice.between(0.6, 1.1), wide: 0.012, edge: BLADE, up: dice.between(0.9, 1.45), droop: dice.between(0.7, 1.7), hang: -0.5, sway: 0.5, cells: (5, 1), ..PLAIN };
            leaf(&mut shape, &mut dice, [x + 0.06 * turn.cos(), y + 0.06 * turn.sin(), bed(x, y) - 0.02], turn, l);
        }
    }
    // Wood the sea has bleached.
    for (x, y, turn, long, r) in [(-6.6, 18.4, 1.05, 2.3, 0.080), (-15.2, 38.0, 0.4, 3.4, 0.13)] {
        let x = x + shore(y) - (1.2 - 0.40 * y + 3.4 * (y * 0.052 + 0.2_f32).sin());
        let (s, c): (f32, f32) = f32::sin_cos(turn);
        let path: Vec<V3> = (0..=14)
            .map(|i| {
                let t = i as f32 / 14.0;
                let (u, w) = (long * (t - 0.5), 0.10 * long * (t * 4.0 + x).sin());
                let (px, py) = (x + u * c - w * s, y + u * s + w * c);
                [px, py, bed(px, py) + r * 0.45 + 0.05 * long * (t * 2.6 + y).sin().max(0.0)]
            })
            .collect();
        let radii: Vec<f32> = (0..=14).map(|i| r * (1.0 - 0.055 * i as f32) * (1.0 + 0.10 * (i as f32 * 2.1).sin())).collect();
        shape.tube(&path, &radii, 11, |t| [DRIFT, 0.0, 0.3, t]);
        for k in [4, 8, 11] {
            let way = unit([dice.about(1.0), dice.about(1.0), 0.8]);
            shape.tube(&[path[k], add(path[k], times(way, long * 0.10)), add(path[k], times(add(way, [0.2, 0.1, 0.0]), long * 0.17))], &[r * 0.42, r * 0.28, r * 0.12], 6, |t| [DRIFT, 0.0, 0.6, t]);
        }
    }
    // Nuts under the palm in their husks, half sunk in.
    for (x, y, turn) in [(-7.4, 17.7, 0.4_f32), (-7.75, 17.95, 1.9), (-8.1, 20.4, 2.6)] {
        let r = dice.between(0.095, 0.115);
        let (s, c) = turn.sin_cos();
        // Longer than wide, with three blunt edges and a dent at the stalk.
        let husk = |v: V3, _: f32| {
            let (u, w) = (v[0] * c + v[1] * s, v[1] * c - v[0] * s);
            1.0 + 0.42 * u * u + 0.07 * (3.0 * w.atan2(v[2])).cos() - 0.25 * u.max(0.0).powi(12)
        };
        ball(&mut shape, [x, y, bed(x, y) + r * 0.42], r, (20, 14), husk, |_| [NUT, 0.0, 0.95, 0.0]);
    }
    // A leaf that came down.
    let (x, y) = (-8.2, 21.6);
    let first = shape.len();
    frond(&mut shape, &mut dice, Fine { leaflets: 40, ..NEAR }, [x, y, 0.0], -0.75, (2.9, 0.05, 1.0));
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
        // Flat on the sand, however that lies.
        p[2] = bed(p[0], p[1]) + 0.012 + 0.065 * ((p[2] + 1.4) / 1.6).clamp(0.0, 1.0);
        p[9] = 0.0;
    }
    shape
}

fn how_far(dice: &mut Dice) -> usize {
    9 + (dice.roll() * 15.0) as usize
}

fn beside(k: usize) -> f32 {
    0.03 * (k as f32 * PI * 0.7).sin()
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn everything_on_the_beach_is_whole() {
        let flat = litter(|x, y| 0.01 * (x + y), |_| 0.0);
        for (n, shape) in [palm(1, 9.0, 0.3, NEAR), palm(2, 9.0, 0.3, FAR), thicket(3, 200, (1.4, 2.0), 0.3), screw(4), shrub(5, 0), shrub(6, 12), flat].iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                assert!((0.0..23.0).contains(&p[6]) && (0.0..=1.0).contains(&p[8]) && (0.0..=1.0).contains(&p[9]), "{n}: {p:?}");
            }
        }
    }

    #[test]
    fn the_same_palm_grows_from_the_same_seed() {
        assert_eq!(palm(5, 9.0, 0.3, FAR).points, palm(5, 9.0, 0.3, FAR).points);
    }

    /// Its crown is above its foot, and no leaf goes into the ground.
    #[test]
    fn a_palm_hangs_free() {
        for p in palm(1, 7.6, 0.44, NEAR).points.as_chunks::<POINT>().0 {
            assert!(p[6] < 1.0 || p[2] > 1.5, "{p:?}");
        }
    }
}
