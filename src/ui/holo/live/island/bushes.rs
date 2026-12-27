//! What grows behind the beach: shrubs that the wind off the sea keeps low
//! and round, the trees over them, and what creeps out onto the sand.
//!
//! Each is built as it grows. Its leaves stand in tufts at the ends of the
//! twigs, the young ones upright in the middle and the old ones round them,
//! and the tufts make the mounds one sees from afar.

use std::f32::consts::TAU;

use super::super::leaves::{leaf, Leaf, BARK, BLADE, CREEPER, GRASS, PLAIN, STALK};
use super::super::shape::{add, cross, mix, rough, step, sub, times, unit, Dice, Shape, V3};

/// As forest.kinds.glsl has it.
const THICKET: f32 = 22.0;

/// The golden angle: no leaf stands right over another.
const NEXT: f32 = 2.399_96;

#[derive(Clone, Copy)]
pub(super) struct Growth {
    /// How far it reaches, and how high.
    pub(super) wide: f32,
    pub(super) high: f32,
    /// How high its leaves begin: 0 for a shrub.
    pub(super) clear: f32,
    /// Mounds, tufts on all of them, and leaves in each.
    pub(super) mounds: usize,
    pub(super) tufts: usize,
    pub(super) leaves: usize,
    /// How long a leaf is, and how broad for that.
    pub(super) long: f32,
    pub(super) broad: f32,
    /// Bent along its length, for what stands near enough to see it.
    pub(super) bent: bool,
}

/// One leaf from `at` along `ahead`, its upper side to `up`.
fn blade(shape: &mut Shape, (at, ahead, up): (V3, V3, V3), (long, half): (f32, f32), round: V3, tint: impl Fn(f32, f32) -> [f32; 4], bent: bool) {
    let side = unit(cross(ahead, up));
    let face = cross(side, ahead);
    // It faces half as itself and half as the mound does it is part of, or
    // the whole of it would glitter.
    let n = unit(add(times(face, 0.55), times(round, 0.45)));
    let to = |t: f32, s: f32, sag: f32| add(add(at, times(ahead, long * t)), add(times(side, half * s), times(face, long * sag)));
    let base = shape.point(at, n, tint(0.0, 0.0));
    let left = shape.point(to(0.56, -1.0, 0.05), unit(add(n, times(side, -0.35))), tint(0.56, -1.0));
    let right = shape.point(to(0.56, 1.0, 0.05), unit(add(n, times(side, 0.35))), tint(0.56, 1.0));
    let tip = shape.point(to(1.0, 0.0, -0.16), n, tint(1.0, 0.0));
    if bent {
        let mid = shape.point(to(0.60, 0.0, -0.02), n, tint(0.60, 0.0));
        shape.face(base, right, mid);
        shape.face(base, mid, left);
        shape.face(mid, right, tip);
        shape.face(mid, tip, left);
    } else {
        shape.face(base, right, tip);
        shape.face(base, tip, left);
    }
}

/// A shrub, or a tree if there is something clear below its leaves.
pub(super) fn grown(seed: u32, g: &Growth) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let tree = g.clear > 0.0;
    // Where the mounds are: the highest in the middle, and none like another.
    let mounds: Vec<(V3, f32)> = (0..g.mounds)
        .map(|i| {
            let part = (i as f32 + 0.3) / g.mounds as f32;
            let (a, off) = (i as f32 * NEXT + dice.about(0.5), g.wide * part.sqrt() * dice.between(0.55, 0.80));
            let r = g.wide * mix(0.46, 0.25, part) * dice.between(0.75, 1.2);
            let top = mix(g.high, g.high * 0.42 + g.clear * 0.55, part.powf(1.4)) * dice.between(0.82, 1.08);
            ([off * a.cos(), off * a.sin(), (top - 0.8 * r).max(if tree { g.clear } else { 0.10 * r })], r)
        })
        .collect();
    // Its wood, most of which the leaves hide.
    let foot: V3 = [0.0, 0.0, -0.15];
    for (at, r) in &mounds {
        let bend = [at[0] * 0.30 + dice.about(0.12), at[1] * 0.30 + dice.about(0.12), at[2] * 0.55];
        let thick = if tree { 0.020 * g.high } else { 0.012 * g.wide + 0.010 };
        shape.tube(&[foot, bend, *at], &[thick, thick * 0.62, thick * 0.25], if g.bent { 6 } else { 4 }, |t| [if tree { BARK } else { STALK }, 0.0, 0.8, 0.3 * t]);
        for _ in 0..if g.bent { 5 } else { 2 } {
            let way = unit([dice.about(1.0), dice.about(1.0), 0.2 + dice.about(0.5)]);
            shape.tube(&[*at, add(*at, times(way, r * 0.9))], &[thick * 0.25, thick * 0.08], 3, |t| [STALK, 0.0, 0.7, t]);
        }
    }
    let lows = if tree { g.clear * 0.8 } else { 0.0 };
    let mut set = 0;
    let mut tries = 0;
    while set < g.tufts && tries < 30 * g.tufts {
        tries += 1;
        let (at, r) = mounds[((dice.roll() * dice.roll().max(0.35)) * mounds.len() as f32 * 1.7) as usize % mounds.len()];
        let way = unit([dice.about(1.0), dice.about(1.0), dice.about(1.0) + 0.22]);
        // Twigs do not all get as far: that makes hollows between them.
        let lie = 1.0 + 0.30 * rough(way[0] * 2.3 + at[0], way[1] * 2.3 + way[2] * 1.9 + at[1], seed, 3, 0.6);
        let shoot = if dice.roll() < 0.07 { dice.between(0.08, 0.26) } else { 0.0 };
        let sunk = 0.42 * dice.roll().powi(3);
        let p = add(at, times([way[0], way[1], way[2] * 0.84], r * (lie - sunk) + shoot));
        let hidden = mounds.iter().any(|(o, s)| *o != at && { let d = sub(p, *o); (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < s * 0.74 });
        if hidden || p[2] < lows + 0.04 {
            continue;
        }
        set += 1;
        // The deeper in and the lower down, the less light is left.
        let up = step(lows - 0.1, lows + 0.75 * (g.high - lows), p[2]);
        let light = (0.30 + 0.70 * up) * (1.0 - 1.5 * sunk) * (0.70 + 0.30 * step(0.80, 1.12, lie));
        let axis = unit(add(times(way, 0.75), [dice.about(0.35), dice.about(0.35), 0.55 + dice.about(0.2)]));
        let one = unit(cross(axis, [0.31, 0.95, 0.05]));
        let two = cross(axis, one);
        // All of a tuft are of an age, and nearly of a color.
        let (tone, turn, size) = (0.90 * dice.roll(), dice.roll() * TAU, dice.between(0.72, 1.18));
        for i in 0..g.leaves {
            let old = (i as f32 + 0.5) / g.leaves as f32;
            let a = turn + i as f32 * NEXT + dice.about(0.2);
            let round = add(times(one, a.cos()), times(two, a.sin()));
            let tilt = mix(1.15, -0.25, old) + dice.about(0.22);
            let ahead = unit(add(add(times(round, tilt.cos()), times(axis, tilt.sin())), [0.0, 0.0, -0.18 * old]));
            let from = add(p, times(axis, -0.75 * g.long * old * size));
            let long = g.long * size * mix(0.62, 1.12, old) * dice.between(0.85, 1.15);
            let shown = (light * mix(1.0, 0.62, old)).clamp(0.0, 0.99);
            let which = (tone + 0.006 * dice.roll()).min(0.96);
            let tint = |t: f32, s: f32| [THICKET + 0.9 * shown * mix(0.75, 1.0, t), s, which, t];
            blade(&mut shape, (from, ahead, unit(add(axis, times(round, -0.3)))), (long, long * g.broad), way, tint, g.bent);
        }
    }
    shape
}

/// A vine that runs out over the sand from under the shrubs, along +x, and
/// roots where it goes.
pub(super) fn runners(seed: u32, strands: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..strands {
        let (mut at, mut way) = ([dice.about(0.4), dice.about(1.1), 0.02], dice.about(0.75));
        let long = dice.between(0.9, 3.1);
        let mut path = vec![at];
        while path.len() < (long / 0.07) as usize {
            way += dice.about(0.20);
            at = [at[0] + 0.07 * way.cos(), at[1] + 0.07 * way.sin(), 0.020 + 0.012 * (path.len() as f32 * 0.9).sin()];
            path.push(at);
            let gone = path.len() as f32 * 0.07 / long;
            for s in [-1.0, 1.0] {
                if dice.roll() < 0.25 + 0.45 * gone {
                    continue;
                }
                let size = dice.between(0.045, 0.082);
                let l = Leaf { kind: CREEPER, long: size, wide: size * 0.92, up: dice.between(0.2, 0.9), droop: 0.5, hang: 0.0, lobes: 0.10, ripple: (0.05, 2.0), sway: 0.3, cells: (3, 2), ..PLAIN };
                let turn = way + s * dice.between(0.7, 1.5);
                leaf(&mut shape, &mut dice, add(at, [0.0, 0.0, 0.02 + 0.03 * (1.0 - gone)]), turn, l);
            }
        }
        shape.tube(&path, &vec![0.0045; path.len()], 3, |t| [STALK, 0.0, 0.6, t]);
    }
    shape
}

/// Beach grass: green tufts with last year's straw between them.
pub(super) fn grass(seed: u32, blades: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..blades {
        let (a, off) = (dice.roll() * TAU, 0.30 * dice.roll());
        let l = Leaf {
            kind: GRASS,
            long: dice.between(0.30, 0.95),
            wide: dice.between(0.012, 0.020),
            edge: BLADE,
            up: dice.between(0.75, 1.45),
            droop: dice.between(0.6, 1.8),
            hang: -0.5,
            sway: 0.5,
            cells: (5, 1),
            ..PLAIN
        };
        let turn = a + dice.about(1.0);
        leaf(&mut shape, &mut dice, [off * a.cos(), off * a.sin(), -0.03], turn, l);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::super::shape::POINT;
    use super::*;

    #[test]
    fn a_shrub_stays_on_its_ground_and_a_tree_stands_clear_of_it() {
        for clear in [0.0, 2.4] {
            let g = Growth { wide: 1.6, high: 1.4 + 2.0 * clear, clear, mounds: 9, tufts: 120, leaves: 9, long: 0.1, broad: 0.25, bent: false };
            let shape = grown(5, &g);
            assert!(shape.points.iter().all(|f| f.is_finite()));
            let leaves: Vec<&[f32; POINT]> = shape.points.as_chunks::<POINT>().0.iter().filter(|p| p[6] >= THICKET).collect();
            assert_eq!(leaves.len(), 120 * 9 * 4);
            let low = leaves.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
            assert!(low > 0.7 * clear - 0.2, "{low}");
            assert!(leaves.iter().all(|p| p[0].hypot(p[1]) < 2.6 && p[2] < g.high * 1.5), "too far");
        }
    }
}
