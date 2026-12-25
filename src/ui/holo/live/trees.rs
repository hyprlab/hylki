//! The trees and bushes of the meadow, and where they stand.

use std::f32::consts::TAU;

use super::meadow::{land, on_track};
use super::plants::ball;
use super::shape::{add, cross, dot, mix, rough, sub, times, unit, Dice, Shape, V3};
use super::stand::{Crowd, Place};

/// What a point belongs to, for the shader: the first of its four. Then how
/// open it lies, a number of the leaf's own, and how high it is on the tree.
const BARK: f32 = 0.0;
const LEAF: f32 = 1.0;
const NEEDLE: f32 = 2.0;
/// The inside of a clump, which the shader makes of leaves as well.
const CORE: f32 = 3.0;

/// How one kind grows: its height, half its width, where its crown begins,
/// how many clumps of leaves it has, how many sprays of them, and how long
/// one leaf is.
#[derive(Clone, Copy)]
struct Habit {
    high: f32,
    wide: f32,
    from: f32,
    clumps: usize,
    sprays: usize,
    leaf: f32,
    trunk: f32,
}

const OAK: Habit = Habit { high: 13.0, wide: 7.6, from: 0.20, clumps: 40, sprays: 46000, leaf: 0.185, trunk: 0.52 };
const LIME: Habit = Habit { high: 14.5, wide: 4.7, from: 0.16, clumps: 32, sprays: 32000, leaf: 0.180, trunk: 0.36 };
const BUSH: Habit = Habit { high: 2.8, wide: 2.3, from: 0.0, clumps: 12, sprays: 5200, leaf: 0.125, trunk: 0.05 };

impl Habit {
    /// The same for far off: fewer leaves, and larger.
    fn far(self) -> Self {
        Self { sprays: self.sprays / 20, leaf: self.leaf * 3.2, ..self }
    }
}

/// A tree of leaves in clumps, each clump at the end of a limb.
fn broad(seed: u32, h: Habit) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let top = h.high * h.from.max(0.05) * 1.5;
    let lean = [dice.about(0.05) * h.high, dice.about(0.05) * h.high];
    let fork = [lean[0], lean[1], top];
    if h.from > 0.0 {
        let path: Vec<V3> = (0..=5).map(|i| { let t = i as f32 / 5.0; [lean[0] * t * t, lean[1] * t * t, top * t - 0.25] }).collect();
        // Wider at the foot, where the roots go out.
        shape.tube(&path, &[1.75, 1.10, 0.95, 0.88, 0.84, 0.90].map(|r| r * h.trunk), 11, |t| [BARK, 0.55 + 0.2 * t, 0.5, 0.0]);
    }
    let mid = [lean[0], lean[1], h.high * mix(h.from, 1.0, 0.44)];
    let deep = h.high * (1.0 - h.from) * 0.5;
    // How far out a place is in the crown as a whole, 1 at its edge.
    let whole = |p: V3| {
        let d = sub(p, mid);
        ((d[0].powi(2) + d[1].powi(2)) / h.wide.powi(2) + (d[2] / deep).powi(2)).sqrt()
    };
    let clumps: Vec<(V3, f32)> = (0..h.clumps)
        .map(|i| {
            let t = (i as f32 + 0.5) / h.clumps as f32;
            // Like points strewn on a dome, the lowest ones farthest out.
            let up = 1.0 - 1.45 * t;
            let (s, c) = (2.399_963 * i as f32 + dice.about(0.5)).sin_cos();
            // One in four fills it from within.
            let within = if i % 4 == 3 { 0.50 } else { 1.0 };
            let out = (1.0 - (up * up).min(1.0)).sqrt() * dice.between(0.70, 1.12) * within;
            let up = up * if within < 1.0 { 0.55 } else { dice.between(0.84, 1.08) };
            let r = h.wide * dice.between(0.17, 0.40);
            ([mid[0] + out * c * (h.wide - 0.75 * r), mid[1] + out * s * (h.wide - 0.75 * r), mid[2] + up * (deep - 0.6 * r)], r)
        })
        .collect();
    for (n, (at, r)) in clumps.iter().enumerate() {
        // Dark within: one does not see through a clump, but between them.
        ball(&mut shape, *at, r * 0.72, (11, 8), |v, _| 1.0 + 0.5 * rough(v[0] * 1.7 + n as f32, v[1] * 1.7 + v[2], seed, 2, 0.5), |t| [CORE, 0.10 + 0.55 * t * ((whole(*at) - 0.1) / 0.8).clamp(0.0, 1.0), 0.4, at[2] / h.high]);
        if h.from > 0.0 {
            let start = add(times(fork, dice.between(0.70, 1.0)), [0.0; 3]);
            let bend = add(times(add(start, *at), 0.5), [dice.about(0.4), dice.about(0.4), -0.10 * r]);
            let r0 = h.trunk * dice.between(0.22, 0.40);
            if dice.roll() > 0.55 {
                continue;
            }
            shape.tube(&[start, bend, *at], &[r0, r0 * 0.6, r0 * 0.2], 5, |_| [BARK, 0.35, 0.3, 0.3]);
        }
    }
    let cover: f32 = clumps.iter().map(|(_, r)| r * r).sum();
    for _ in 0..h.sprays {
        // The larger a clump, the more leaves it takes to cover it.
        let mut left = dice.roll() * cover;
        let (at, r) = *clumps.iter().find(|(_, r)| { left -= r * r; left <= 0.0 }).unwrap_or(&clumps[0]);
        let z = 1.0 - 1.75 * dice.roll();
        let (s, c) = (TAU * dice.roll()).sin_cos();
        let flat = (1.0 - z * z).max(0.0).sqrt();
        let way = [flat * c, flat * s, z];
        // Uneven clumps, with gaps one sees the sky through.
        let bulge = 1.0 + 0.34 * rough(way[0] * 2.2 + at[0], way[1] * 2.2 + way[2] * 1.7 + at[1], seed + 3, 2, 0.5);
        let p = add(at, times(way, r * bulge * (1.04 - 0.50 * dice.roll().powf(1.4))));
        if clumps.iter().any(|(b, q)| dot(sub(p, *b), sub(p, *b)) < (0.52 * q).powi(2)) || p[2] < 0.05 {
            continue;
        }
        let faces = unit(add(add(times(way, 0.62), times(unit(sub(p, mid)), 0.55)), [0.0, 0.0, 0.18]));
        // Dark within, and dark beneath each clump.
        let open = (0.10 + 0.90 * ((whole(p) - 0.45) / 0.55).clamp(0.0, 1.0)) * (0.30 + 0.70 * ((way[2] + 0.60) / 1.25).clamp(0.0, 1.0));
        spray(&mut shape, &mut dice, p, faces, h.leaf, [LEAF, open.clamp(0.0, 1.0), 0.0, (p[2] / h.high).clamp(0.0, 1.0)]);
    }
    shape
}

/// Three leaves off one twig, folded along their middle.
fn spray(shape: &mut Shape, dice: &mut Dice, at: V3, faces: V3, long: f32, mut tint: [f32; 4]) {
    let first = unit(add(add(faces, [dice.about(1.0), dice.about(1.0), dice.about(0.7) - 0.25]), [0.0; 3]));
    let side = unit(cross(first, [dice.about(1.0), dice.about(1.0), 1.0]));
    tint[2] = dice.roll();
    for k in [-1.0_f32, 0.0, 1.0] {
        let way = unit(add(times(first, 1.0 - 0.3 * k.abs()), times(side, 0.95 * k)));
        let l = long * dice.between(0.75, 1.2);
        let across = times(unit(cross(way, add(faces, [dice.about(0.6), dice.about(0.6), dice.about(0.6)]))), l * 0.27);
        let mid = add(at, times(way, l * 0.45));
        let n = unit(add(faces, times(unit(cross(way, across)), 0.35)));
        let a = shape.point(at, n, tint);
        let b = shape.point(add(mid, across), n, tint);
        let c = shape.point(add(at, times(way, l)), n, tint);
        let d = shape.point(sub(mid, across), n, tint);
        shape.quad(a, b, c, d);
    }
}

/// A spruce as it is seen from far: tiers of branches that hang.
fn spruce(seed: u32, tiers: usize, points: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let high = 15.0;
    shape.tube(&[[0.0, 0.0, -0.3], [0.0, 0.0, 2.5]], &[0.24, 0.20], 5, |_| [BARK, 0.4, 0.5, 0.0]);
    for k in 0..tiers {
        let t = k as f32 / tiers as f32;
        let (low, r) = (high * (0.08 + 0.86 * t), 3.1 * (1.0 - t).powf(0.85) + 0.25);
        let tip = shape.point([0.0, 0.0, low + high * 0.20 * (1.0 - 0.45 * t)], [0.0, 0.0, 1.0], [NEEDLE, 0.45, 0.5, t]);
        let turn = dice.roll() * TAU;
        let ring: Vec<u32> = (0..points * 2)
            .map(|i| {
                let (s, c) = (turn + TAU * i as f32 / (points * 2) as f32).sin_cos();
                let out = if i % 2 == 0 { dice.between(0.85, 1.12) } else { dice.between(0.45, 0.62) };
                let z = low - if i % 2 == 0 { 0.34 * r * 0.5 } else { 0.0 } + dice.about(0.15);
                shape.point([r * out * c, r * out * s, z], unit([c, s, 0.55]), [NEEDLE, if i % 2 == 0 { 1.0 } else { 0.35 }, dice.roll(), t])
            })
            .collect();
        for i in 0..ring.len() {
            shape.face(ring[i], ring[(i + 1) % ring.len()], tip);
        }
    }
    shape
}

/// A crown for the shadows: its middle, and half its width and height.
pub(super) type Crown = (V3, f32, f32);

/// Where they all stand, and what of the light they take.
pub(super) fn wood() -> (Crowd, Vec<Crown>) {
    let mut dice = Dice::new(19);
    let mut crowd = Crowd::default();
    let mut crowns = Vec::new();
    let mut set = |shape: Shape, h: Option<Habit>, run: Vec<(f32, f32, f32, f32)>| {
        let run: Vec<Place> = run
            .into_iter()
            .map(|(x, y, size, hue)| {
                let foot = [x, y, land(x, y) - 0.05];
                if let Some(h) = h {
                    let mid = h.high * mix(h.from, 1.0, 0.5);
                    crowns.push(([x, y, foot[2] + size * mid], size * h.wide * 0.94, size * h.high * (1.0 - h.from) * 0.48));
                }
                [[foot[0], foot[1], foot[2], (x * 12.9898 + y * 78.233).sin() * 40.0 % TAU], [size, (x * 3.7 + y * 1.3).rem_euclid(TAU), hue, 0.0]]
            })
            .collect();
        crowd.add(shape, run);
    };
    // One oak alone on the slope to the right, and others about.
    set(broad(3, OAK), Some(OAK), vec![(39.0, 82.0, 1.0, 0.35), (-79.0, 150.0, 0.95, 0.6)]);
    set(broad(4, OAK), Some(OAK), vec![(-96.0, 163.0, 1.05, 0.45), (92.0, 137.0, 1.0, 0.3), (-36.0, 196.0, 0.9, 0.7)]);
    set(broad(5, LIME), Some(LIME), vec![(-88.0, 157.0, 0.85, 0.2), (-104.0, 170.0, 0.95, 0.8), (99.0, 143.0, 0.9, 0.5), (-28.0, 200.0, 1.0, 0.4)]);
    // Bushes in the hollow, by the track and under the trees.
    let mut some = |count: usize, (x0, x1): (f32, f32), (y0, y1): (f32, f32), sizes: (f32, f32)| -> Vec<(f32, f32, f32, f32)> {
        (0..count)
            .map(|_| (dice.between(x0, x1), dice.between(y0, y1), dice.between(sizes.0, sizes.1), dice.roll()))
            .filter(|(x, y, ..)| on_track(*x, *y) < 0.02 && rough(x * 0.045, y * 0.045, 61, 2, 0.5) > -0.05)
            .collect()
    };
    let mut bushes = vec![(35.0, 84.5, 0.8, 0.4), (43.5, 80.0, 0.6, 0.7), (-83.0, 153.0, 1.0, 0.5), (-74.0, 147.0, 0.8, 0.2), (95.0, 139.0, 1.0, 0.3)];
    bushes.extend(some(26, (-70.0, 60.0), (96.0, 200.0), (0.55, 1.25)));
    set(broad(6, BUSH), Some(BUSH), bushes);
    // Woods in the valley and on the back of the hills.
    let row = |list: Vec<(f32, f32, f32, f32)>| list;
    set(broad(7, OAK.far()), Some(OAK), row(some(46, (-110.0, 70.0), (212.0, 262.0), (0.55, 1.0))));
    set(broad(8, LIME.far()), Some(LIME), row(some(46, (-120.0, 80.0), (205.0, 275.0), (0.55, 1.0))));
    set(broad(9, OAK.far()), None, row(some(330, (-330.0, 330.0), (330.0, 560.0), (0.55, 1.1))));
    set(broad(10, LIME.far()), None, row(some(330, (-330.0, 330.0), (320.0, 560.0), (0.55, 1.1))));
    set(spruce(11, 9, 9), None, row(some(420, (-420.0, 420.0), (300.0, 620.0), (0.7, 1.5))));
    (crowd, crowns)
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn every_tree_is_whole() {
        for (n, shape) in [broad(1, OAK), broad(2, LIME.far()), broad(3, BUSH), spruce(4, 9, 9)].iter().enumerate() {
            assert!(shape.len() > 100 && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()) && p[7..].iter().all(|v| (0.0..=1.0).contains(v)), "{n}: {p:?}");
            }
        }
    }

    #[test]
    fn they_stand_on_the_ground_and_clear_of_the_eye() {
        let (crowd, crowns) = wood();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        assert!(crowd.places.runs.iter().all(|(_, count)| *count > 1));
        for [at, _] in &crowd.places.all {
            assert!((at[2] + 0.05 - land(at[0], at[1])).abs() < 1e-3 && at[0].hypot(at[1]) > 60.0);
        }
        assert!(crowns.len() > 60);
    }
}
