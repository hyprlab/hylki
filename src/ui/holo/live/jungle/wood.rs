//! What the leaves grow on and between, close by: bark that is split and
//! knotted, roots that hold the ground, stones, a tree that fell, and the
//! small things that live on all of it.

use std::f32::consts::{PI, TAU};

use super::super::plants::ball;
use super::super::shape::{add, cross, mix, on, ridged, rough, step, sub, times, unit, Curve, Dice, Shape, V3};
use super::leaf::{eased, leaf, named, Cut, Leaf, BARK, CREEPER, EAR, FUNGUS, GRASS, HEART, LITTER, MOSS, OVAL, PEBBLE, PLAIN, ROCK, STALK};

/// Two ways across `ahead`.
fn across(ahead: V3) -> (V3, V3) {
    let side = unit(cross(ahead, if ahead[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    (side, cross(ahead, side))
}

/// How bark stands out at `round` it and `along` it, both in meters, 0 to 1:
/// plates with furrows between that part and meet again.
fn furrowed(round: f32, along: f32, seed: u32) -> f32 {
    let bend = 0.035 * rough(round * 5.0, along * 1.6, seed + 5, 3, 0.5);
    let split = ridged((round + bend) * 9.0, along * 1.7, seed, 4);
    let fine = ridged((round + bend) * 27.0, along * 6.5, seed + 9, 3);
    (0.72 * split + 0.28 * fine).clamp(0.0, 1.0)
}

/// A trunk on roots that stand out like walls. `bumps` is how far its bark
/// stands out.
pub(super) fn trunk(seed: u32, (r, roots, long): (f32, f32, f32), bumps: f32, (around, along): (usize, usize)) -> Shape {
    let k = seed as f32;
    let wide = move |a: f32, z: f32| {
        let low = z.max(0.0);
        // Each wall winds a little on its way down.
        let turn = a + 0.10 * (z * 1.4 + k).sin() * (-low * 0.6).exp();
        let wall = (0.5 + 0.5 * (turn * roots + k + 0.35 * (turn * 2.0).sin()).cos()).powi(6);
        let uneven = rough(a.cos() * 1.6 + k, a.sin() * 1.6 + z * 0.35, seed, 4, 0.55);
        r * (1.0 + 3.4 * wall * (-low / (r * 3.2)).exp() + 0.34 * (-low / 0.6).exp()) * (1.0 - 0.016 * z) * (1.0 + 0.17 * uneven)
    };
    let bend = move |z: f32| 0.10 * (z * 0.33 + k).sin() * (z * 0.25).min(1.0);
    let mut shape = Shape::sheet(around + 1, along + 1, |s, t| {
        let a = s * TAU;
        let z = -0.25 + long * t.powf(1.6);
        let w = wide(a, z);
        // Round the edge the pattern closes: two of it are blended there.
        let at = |a: f32| furrowed(a * r * 1.25, z, seed);
        let close = step(0.90, 1.0, s);
        let high = mix(at(a), at(a - TAU), close);
        let w = w + bumps * (high - 0.45);
        ([w * a.cos() + bend(z), w * a.sin(), z], [0.0, 0.0, 1.0], [named(BARK, 0.5), 0.22 + 0.78 * step(0.10, 0.62, high), s, (z / 15.0).clamp(0.0, 1.0)])
    });
    shape.smooth_from(0, 0);
    closed(&mut shape, around, along);
    shape
}

/// Where a sheet meets itself is one line, not two.
fn closed(shape: &mut Shape, around: usize, along: usize) {
    let row = around + 1;
    for i in 0..=along {
        let (a, b) = ((i * row) * 10 + 3, (i * row + around) * 10 + 3);
        let n = unit(std::array::from_fn(|c| shape.points[a + c] + shape.points[b + c]));
        shape.points[a..a + 3].copy_from_slice(&n);
        shape.points[b..b + 3].copy_from_slice(&n);
    }
}

/// A giant whose roots like walls run down over the ground `land`, which is 0
/// at its foot: they wind, part into toes, and go under where they end.
pub(in super::super) fn giant(seed: u32, (r, roots, long): (f32, f32, f32), (around, along): (usize, usize), land: impl Fn(f32, f32) -> f32) -> Shape {
    let k = seed as f32;
    let wide = |a: f32, z: f32| {
        let low = z.max(0.0);
        let turn = a * roots + k + 0.5 * (a * 2.0 + k).sin();
        let wall = (0.5 + 0.5 * turn.cos()).powi(7);
        // No two of them reach equally far or stand equally high.
        let far = 1.0 + 0.32 * rough(a.cos() * 1.3 + k, a.sin() * 1.3, seed + 1, 2, 0.5);
        let toes = 0.62 + 0.38 * (turn * 5.0 + 1.2).cos();
        let crest = 1.0 + 0.16 * rough(z * 2.2, a.cos() * 0.8 + k, seed + 2, 3, 0.55);
        let uneven = rough(a.cos() * 1.6 + k, a.sin() * 1.6 + z * 0.35, seed, 4, 0.55);
        let out = 2.3 * wall * far * crest * (-low / (r * 3.4 * far)).exp() + 1.9 * wall * toes * (-low / (r * 0.42)).exp() + 0.34 * (-low / 0.6).exp();
        r * (1.0 + out) * (1.0 - 0.016 * z) * (1.0 + 0.17 * uneven)
    };
    let bend = |z: f32| 0.10 * (z * 0.33 + k).sin() * (z * 0.25).min(1.0);
    let mut shape = Shape::sheet(around + 1, along + 1, |s, t| {
        let a = s * TAU;
        let z = long * t.powf(1.9);
        let at = |a: f32| furrowed(a * r * 1.25, z, seed);
        let high = mix(at(a), at(a - TAU), step(0.90, 1.0, s));
        let foot = wide(a, 0.0);
        let w = wide(a, z) + 0.060 * (high - 0.45);
        // Farther out it winds more; noise on a ring closes by itself.
        let wind = |w: f32, z: f32| a + (0.20 * rough(w * 0.9 + a.cos(), z * 0.7 + a.sin(), seed + 6, 2, 0.5) + 0.07 * rough(w * 3.1 + a.cos(), z * 2.3 + a.sin(), seed + 7, 3, 0.55)) * step(r * 1.2, r * 2.6, w);
        let (on, from) = (wind(w, z), wind(foot, 0.0));
        // It stands on the ground all round, and a little within it.
        let sinks = (land(foot * from.cos(), foot * from.sin()) - 0.20) * (-z / (r * 1.1)).exp();
        ([w * on.cos() + bend(z), w * on.sin(), z + sinks], [0.0, 0.0, 1.0], [named(BARK, 0.5), 0.22 + 0.78 * step(0.10, 0.62, high), s, (z / 15.0).clamp(0.0, 1.0)])
    });
    shape.smooth_from(0, 0);
    closed(&mut shape, around, along);
    shape
}

/// A woody limb along `path`, with bark on it.
pub(super) fn limb(shape: &mut Shape, path: &[V3], thick: impl Fn(f32) -> f32, sides: usize, seed: u32, which: f32) {
    let (first, from) = (shape.len(), shape.order.len());
    let last = path.len() - 1;
    // Carried along, so that it does not twist where it turns.
    let mut side = across(unit(sub(path[1], path[0]))).0;
    let mut gone = 0.0;
    for (i, at) in path.iter().enumerate() {
        let ahead = unit(sub(path[(i + 1).min(last)], path[i.saturating_sub(1)]));
        side = unit(cross(cross(ahead, side), ahead));
        let other = cross(ahead, side);
        let t = i as f32 / last as f32;
        let r = thick(t);
        if i > 0 {
            let d = sub(*at, path[i - 1]);
            gone += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        }
        for k in 0..sides {
            let a = TAU * k as f32 / sides as f32;
            let (s, c) = a.sin_cos();
            // Noise on a ring closes by itself.
            let knots = rough(c * 1.2 + gone * 2.1, s * 1.2 + seed as f32, seed, 3, 0.6);
            let split = ridged(c * 2.4 + 0.15 * gone, s * 2.4 + gone * 1.1, seed + 3, 3);
            let out = add(times(side, c), times(other, s));
            shape.point(add(*at, times(out, r * (0.86 + 0.24 * knots + 0.26 * split))), out, [named(BARK, which), 0.35 + 0.65 * split, k as f32 / sides as f32, (gone / 15.0).min(1.0)]);
        }
    }
    let n = sides as u32;
    for i in 0..last as u32 {
        for k in 0..n {
            let (a, b) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    let tip = shape.point(path[last], unit(sub(path[last], path[last - 1])), [named(BARK, which), 0.8, 0.0, 1.0]);
    let ring = (first + last * sides) as u32;
    for k in 0..n {
        shape.face(ring + k, ring + (k + 1) % n, tip);
    }
    shape.smooth_from(first, from);
}

/// Roots that run out over the ground `land` from trees at `feet`: each is
/// where, how thick it is and how many there are.
pub(super) fn roots(seed: u32, feet: &[(f32, f32, f32, usize)], land: impl Fn(f32, f32) -> f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for (n, (x, y, r, many)) in feet.iter().enumerate() {
        for i in 0..*many {
            let (thick, long) = (r * dice.between(0.13, 0.30), r * dice.between(4.0, 8.5));
            let mut way = TAU * (i as f32 + dice.roll()) / *many as f32;
            let mut at = [x + r * 1.1 * way.cos(), y + r * 1.1 * way.sin()];
            let steps = 40;
            let mut path = Vec::new();
            let phase = dice.roll() * TAU;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                way += dice.about(0.26) + 0.10 * (t * 13.0 + phase).sin();
                at = [at[0] + long / steps as f32 * way.cos(), at[1] + long / steps as f32 * way.sin()];
                // It dives under the ground now and then, and at its end.
                let dive = thick * (0.75 * (t * 9.0 + phase).sin() + 0.35 - 2.6 * t.powi(5)) + r * 0.55 * (-t * 7.0).exp();
                path.push([at[0], at[1], land(at[0], at[1]) + dive]);
            }
            limb(&mut shape, &path, |t| thick * (1.0 - 0.72 * t), 14, seed + (n * 17 + i) as u32, 0.55);
        }
    }
    shape
}

/// The tree that fell, along x and rising by `slope`: broken off and hollow at
/// its near end.
pub(super) fn log(seed: u32, long: f32, r: f32, slope: f32) -> Shape {
    let k = seed as f32;
    let wide = move |a: f32, x: f32| r * (1.0 - 0.16 * x / long) * (1.0 + 0.26 * rough(a.cos() * 1.5 + x * 0.9, a.sin() * 1.5 + k, seed, 4, 0.55));
    let mut shape = Shape::default();
    let (around, along) = (220, 330);
    let bark = |s: f32, x: f32| {
        let at = |s: f32| furrowed(s * TAU * r * 1.1, x, seed);
        mix(at(s), at(s - 1.0), step(0.90, 1.0, s))
    };
    // How far the broken end reaches out, in splinters.
    let broken = |s: f32| 0.07 * ridged(s * 34.0, 0.3, seed + 2, 4) + 0.14 * rough((s * TAU).cos() * 2.0, (s * TAU).sin() * 2.0, seed + 4, 3, 0.5);
    let outer = Shape::sheet(around + 1, along + 1, |s, t| {
        let (a, high) = (s * TAU, bark(s, long * t));
        let x = -broken(s) * (1.0 - t).powi(8) + long * t;
        let w = wide(a, x.max(0.0)) + 0.030 * (high - 0.45);
        ([x, w * a.cos(), w * a.sin() + slope * x], [0.0, 0.0, 1.0], [named(BARK, 0.8), 0.22 + 0.78 * step(0.10, 0.62, high), s, x.max(0.0) / 15.0])
    });
    shape.put(&outer, [0.0; 3], 0.0, 1.0);
    // Within it is rotten, and paler where it broke.
    let inner = Shape::sheet(around + 1, 60, |s, t| {
        let a = s * TAU;
        let x = -broken(s) * (1.0 - t).powi(8) + 1.1 * t;
        let rot = ridged(s * 26.0, x * 2.0, seed + 6, 3);
        let w = wide(a, x.max(0.0)) * (0.985 - 0.20 * step(0.0, 0.10, t) - 0.10 * rot * step(0.0, 0.1, t));
        ([x, w * a.cos(), w * a.sin() + slope * x], [0.0, 0.0, 1.0], [named(BARK, 0.02 + 0.08 * (1.0 - t)), (0.85 * (1.0 - t).powi(2) + 0.15) * (0.45 + 0.55 * rot), s, x.max(0.0) / 15.0])
    });
    let first = shape.order.len();
    shape.put(&inner, [0.0; 3], 0.0, 1.0);
    for t in shape.order[first..].as_chunks_mut::<3>().0 {
        t.swap(1, 2);
    }
    shape.smooth_from(0, 0);
    shape
}

/// Shelves of fungus on the side of something round, seen from -y: `on` says
/// where that is `x` along it and `a` round it.
pub(super) fn shelves(seed: u32, many: usize, long: f32, on_: impl Fn(f32, f32) -> V3) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..many {
        let (x, size) = (dice.between(0.25, long), dice.between(0.035, 0.125));
        let at = on_(x, PI - 0.25 + dice.about(0.55));
        // They grow over one another in rows.
        for row in 0..1 + (dice.roll() * 3.0) as usize {
            let size = size * (1.0 - 0.22 * row as f32);
            shelf(&mut shape, &mut dice, add(at, [0.03 * row as f32, 0.0, 0.055 * row as f32]), size);
        }
    }
    shape
}

/// Half a disc with rings on it and a wavy rim, thick at its root, toward -y.
fn shelf(shape: &mut Shape, dice: &mut Dice, at: V3, size: f32) {
    let (which, k) = (dice.roll(), dice.roll() * TAU);
    for under in [false, true] {
        let (first, from) = (shape.len(), shape.order.len());
        let half = Shape::sheet(37, 14, |s, t| {
            let a = PI * (s * 1.10 - 0.05);
            let r = size * t * (1.0 + 0.09 * (a * 3.0 + k).sin() + 0.05 * (a * 7.0 + 2.0 * k).sin());
            let rings = 0.018 * (t * 30.0 + 0.8 * (a * 3.0).sin()).sin() * t;
            let top = size * (0.20 * (1.0 - t * t) + 0.12 * t * t * t + rings + 0.05 * t * (a * 5.0 + k).sin());
            let z = if under { top - size * (0.40 * (1.0 - t).powf(0.7) + 0.03) * (1.0 - t.powi(9)) } else { top };
            ([r * a.cos(), -r * a.sin() * 0.85, z], [0.0, 0.0, 1.0], [named(FUNGUS, which), if under { 0.0 } else { 0.55 + 0.45 * t }, 0.0, t])
        });
        shape.put(&half, at, 0.0, 1.0);
        if under {
            for t in shape.order[from..].as_chunks_mut::<3>().0 {
                t.swap(1, 2);
            }
        }
        shape.smooth_from(first, from);
    }
}

/// Little toadstools that stand together, with caps light shines through.
pub(super) fn toadstools(seed: u32, many: usize) -> Shape {
    const BELL: &Curve = &[(0.0, 0.0), (0.12, 0.42), (0.35, 0.76), (0.65, 0.95), (0.90, 1.0), (1.0, 0.97)];
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..many {
        let (r, a) = (0.055 * (i as f32 / many as f32).sqrt(), 2.399_96 * i as f32);
        let (high, cap) = (dice.between(0.035, 0.095), dice.between(0.010, 0.021));
        let foot = [r * a.cos(), r * a.sin(), -0.012];
        let top = add(foot, [dice.about(0.018) + r * 0.5 * a.cos(), dice.about(0.018) + r * 0.5 * a.sin(), high]);
        let bend = add(times(add(foot, top), 0.5), [dice.about(0.008), dice.about(0.008), 0.0]);
        let path = eased(&[foot, bend, top], 8);
        let which = dice.roll();
        shape.tube(&path, &[cap * 0.13; 9], 7, |t| [named(FUNGUS, which), 0.35 + 0.65 * t, 1.0, 0.2]);
        let (lean, tall) = (unit([dice.about(0.25), dice.about(0.25), 1.0]), dice.between(0.62, 1.15));
        let (side, other) = across(lean);
        let (first, from) = (shape.len(), shape.order.len());
        // Over the cap to its rim, and back under it to the stem.
        let bell = Shape::sheet(33, 22, |s, t| {
            let a = s * TAU;
            let (u, under) = if t < 0.62 { (t / 0.62, false) } else { ((1.0 - t) / 0.38, true) };
            let flute = 1.0 - 0.035 * u * (0.5 + 0.5 * (a * 16.0).cos());
            let w = cap * if under { 0.12 + 0.86 * u } else { on(BELL, u) } * flute;
            let z = cap * tall * (1.0 - u.powf(1.7)) - if under { cap * 0.16 * (1.0 - u) } else { 0.0 };
            let p = add(top, add(add(times(side, w * a.cos()), times(other, w * a.sin())), times(lean, z - cap * tall * 0.75)));
            (p, lean, [named(FUNGUS, which), if under { 0.35 } else { 1.0 }, 1.0, u])
        });
        shape.put(&bell, [0.0; 3], 0.0, 1.0);
        shape.smooth_from(first, from);
    }
    shape
}

/// A stone, broken along a few planes and worn since.
pub(super) fn rock(seed: u32, fine: (usize, usize)) -> Shape {
    let mut shape = Shape::default();
    let mut dice = Dice::new(seed);
    let planes: Vec<(V3, f32)> = (0..9).map(|_| (unit([dice.about(1.0), dice.about(1.0), dice.about(0.8)]), dice.between(0.66, 0.98))).collect();
    let k = seed as f32 * 2.3;
    let swell = |v: V3, _: f32| {
        // As far as the first of the planes in the way.
        let cut = planes.iter().fold(1.15_f32, |r, (n, d)| {
            let to = v[0] * n[0] + v[1] * n[1] + v[2] * n[2];
            if to > 0.05 { smaller(r, d / to) } else { r }
        });
        let coarse = rough(v[0] * 1.3 + k, v[1] * 1.3 + v[2], seed, 4, 0.55);
        let pits = ridged(v[0] * 5.0 + v[2] * 2.0, v[1] * 5.0 - v[2] * 3.0 + k, seed + 5, 4);
        cut * (1.0 + 0.16 * coarse) + 0.035 * (pits - 0.5) + 0.014 * rough(v[0] * 19.0 + v[2] * 9.0, v[1] * 19.0 - v[2] * 11.0, seed + 8, 3, 0.6)
    };
    ball(&mut shape, [0.0, 0.0, 0.05], 0.5, fine, swell, |_| [named(ROCK, 0.5), 1.0, 0.0, 0.0]);
    shape
}

/// The smaller of two, without a corner where they meet.
fn smaller(a: f32, b: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / 0.10).clamp(0.0, 1.0);
    mix(b, a, h) - 0.10 * h * (1.0 - h)
}

/// One of the brook, rolled round.
pub(super) fn pebble(seed: u32) -> Shape {
    let mut shape = Shape::default();
    let mut dice = Dice::new(seed);
    let (flat, long, k) = (dice.between(0.45, 0.75), dice.between(0.62, 0.95), seed as f32);
    ball(&mut shape, [0.0; 3], 0.5, (18, 11), |v, _| 1.0 + 0.16 * rough(v[0] * 1.2 + k, v[1] * 1.2 + v[2], seed, 2, 0.5), |_| [named(PEBBLE, 0.5), 1.0, 0.0, 0.0]);
    for p in shape.points.as_chunks_mut::<{ super::super::shape::POINT }>().0 {
        (p[1], p[2]) = (p[1] * long, p[2] * flat);
        let n = unit([p[3], p[4] / long, p[5] / flat]);
        p[3..6].copy_from_slice(&n);
    }
    shape
}

/// A cushion of moss, 1 across: stems that stand close, each with a star of
/// leaves at its end. How many stems, how many of the stars are on each, one
/// over the other, and of how many leaves goes by how close to the eye it is.
pub(super) fn moss(seed: u32, (stems, rows, leaves): (usize, usize, usize)) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..stems {
        let r = 0.50 * ((i as f32 + 0.5) / stems as f32).sqrt();
        let (s, c) = (2.399_96 * i as f32 + dice.about(0.4)).sin_cos();
        let high = (0.36 - 0.80 * r * r) * dice.between(0.75, 1.25);
        let foot = [r * c, r * s, -0.05];
        let way = unit([c * r * 1.3 + dice.about(0.25), s * r * 1.3 + dice.about(0.25), 1.0]);
        let (side, other) = across(way);
        let which = dice.roll();
        for row in 0..rows {
            let t = (row as f32 + 1.0) / rows as f32;
            let at = add(foot, times(way, 0.05 + high * mix(0.35, 1.0, t)));
            for k in 0..leaves {
                let (s, c) = (TAU * (k as f32 + 0.5 * (row % 2) as f32) / leaves as f32 + dice.about(0.2)).sin_cos();
                let out = add(times(side, c), times(other, s));
                let long = 0.115 * dice.between(0.75, 1.2) * mix(1.1, 0.8, t);
                let up = mix(0.35, 0.95, t);
                let end = add(at, add(times(out, long), times(way, long * up)));
                let wide = times(cross(way, out), long * 0.20);
                let mid = add(at, add(times(out, long * 0.45), times(way, long * up * 0.30)));
                let faces = unit(add(way, times(out, -0.35)));
                let first = shape.len() as u32;
                for (p, young) in [(at, t * 0.55), (add(mid, wide), t * 0.85), (add(mid, times(wide, -1.0)), t * 0.85), (end, t)] {
                    shape.point(p, faces, [named(MOSS, which), 0.25 + 0.75 * t, 0.05, young]);
                }
                shape.face(first, first + 1, first + 3);
                shape.face(first, first + 3, first + 2);
            }
        }
    }
    shape
}

/// A leaf that fell, dry and rolled up.
pub(super) fn fallen(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let l = Leaf {
        kind: LITTER,
        long: 1.0,
        wide: dice.between(0.34, 0.55),
        edge: OVAL,
        up: dice.between(0.05, 0.30),
        droop: dice.between(0.2, 0.9),
        hang: dice.between(-1.0, 0.5),
        ripple: (0.07, 2.5),
        sway: 0.5,
        cells: (14, 8),
        veins: (8.0, 0.28, 0.006),
        cut: Cut::Whole,
        lobes: 0.0,
    };
    leaf(&mut shape, &mut dice, [-0.45, 0.0, 0.03], 0.0, l);
    shape.tube(&[[-0.60, 0.02, 0.05], [-0.45, 0.0, 0.03]], &[0.008, 0.012], 5, |t| [named(STALK, 0.9), 1.0, 0.01, t]);
    shape
}

/// A twig that fell.
pub(super) fn twig(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let mut path = vec![[-0.5, 0.0, 0.03]];
    let mut way = [1.0, 0.0, 0.0];
    for _ in 0..9 {
        way = unit(add(way, [0.0, dice.about(0.30), dice.about(0.12)]));
        path.push(add(path[path.len() - 1], times(way, 0.11)));
    }
    limb(&mut shape, &path, |t| 0.020 * (1.0 - 0.6 * t), 8, seed, 0.6);
    for k in [3, 6] {
        let end = add(path[k], [0.14, 0.13 * if k == 3 { 1.0 } else { -1.0 }, 0.05]);
        limb(&mut shape, &eased(&[path[k], times(add(path[k], end), 0.5), end], 4), |t| 0.010 * (1.0 - 0.6 * t), 6, seed + 2, 0.6);
    }
    shape
}

/// A liana along `way`, two or three stems about each other that wind `turns`
/// radians, with moss and roots that hang from it.
pub(super) fn liana(seed: u32, way: &[V3], turns: f32, thick: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    const STEPS: usize = 150;
    let (hangs, k) = (eased(way, STEPS), seed as f32);
    let line = |i: usize, off: f32, wide: f32| -> V3 {
        let t = i as f32 / STEPS as f32;
        // It winds tighter in some places than in others.
        let a = t * turns + 1.4 * (t * 7.0 + k).sin() + off;
        let strays = [0.06 * (t * 11.0 + k).sin(), 0.06 * (t * 11.0 + k + 1.0).sin(), 0.05 * (t * 17.0 + 2.0 * k).sin()];
        add(add(hangs[i], strays), times([0.4 * a.cos(), a.cos(), a.sin()], wide))
    };
    for (n, (off, r)) in [(0.0, 1.0), (2.1, 0.72), (4.2, 0.5)].into_iter().enumerate() {
        let path: Vec<V3> = (0..=STEPS).map(|i| line(i, off, thick * 1.05)).collect();
        limb(&mut shape, &path, |_| thick * r, 11, seed + n as u32, 0.60);
    }
    // Tufts and threads of moss that hang from it, more in some places.
    for _ in 0..240 {
        let t = dice.roll();
        if rough(t * 9.0, 0.5, seed, 2, 0.5) < -0.10 {
            continue;
        }
        let top = add(line((t * STEPS as f32) as usize, 0.0, 0.0), [0.0, dice.about(thick), -thick * 0.8]);
        let long = 0.05 + 0.34 * dice.roll().powi(3);
        thread(&mut shape, &mut dice, top, long, MOSS);
    }
    for _ in 0..11 {
        let top = line((dice.between(0.08, 0.92) * STEPS as f32) as usize, 0.0, 0.0);
        let long = dice.between(0.4, 1.9);
        let path: Vec<V3> = (0..=16).map(|i| i as f32 / 16.0).map(|t| add(top, [0.03 * (t * 8.0 + top[0]).sin(), 0.02 * (t * 5.0).sin(), -long * t])).collect();
        shape.tube(&path, &[0.0048; 17], 6, |t| [named(STALK, 0.80), 1.0, 0.005, t]);
    }
    shape
}

/// A thread that hangs, in a few turns, with fringes.
fn thread(shape: &mut Shape, dice: &mut Dice, top: V3, long: f32, kind: f32) {
    let (which, turn) = (dice.roll(), dice.roll() * TAU);
    let wide = 0.004 + 0.014 * long;
    let (s, c) = turn.sin_cos();
    let first = shape.len() as u32;
    const ROWS: u32 = 7;
    for i in 0..=ROWS {
        let t = i as f32 / ROWS as f32;
        let w = wide * (1.0 - t).powf(0.6) * (1.0 + 0.5 * (i as f32 * 2.4 + turn).sin());
        let mid = add(top, [0.02 * (t * 7.0 + turn).sin() * long, 0.0, -long * t]);
        for side in [-1.0, 1.0] {
            shape.point(add(mid, [side * w * c, side * w * s, 0.0]), [-s, c, 0.2], [named(kind, which), 0.6 + 0.4 * t, 0.05, 0.35 + 0.65 * t]);
        }
    }
    for i in 0..ROWS {
        let a = first + 2 * i;
        shape.quad(a, a + 1, a + 3, a + 2);
    }
}

/// Leaves of a climber along `path`, which it holds on to.
pub(super) fn climb(shape: &mut Shape, dice: &mut Dice, path: &[V3], (often, small, large): (f32, f32, f32), cells: (usize, usize), out: impl Fn(V3) -> f32) {
    for p in path {
        if dice.roll() < often {
            let size = dice.between(small, large);
            let l = Leaf {
                kind: EAR,
                long: size,
                wide: size * 0.74,
                edge: HEART,
                up: 0.15 + dice.about(0.4),
                droop: 1.3,
                hang: 0.25,
                lobes: 0.26,
                ripple: (0.03, 2.5),
                sway: 0.35,
                cells,
                veins: (6.0, 0.30, if cells.0 > 12 { 0.008 } else { 0.0 }),
                cut: if cells.0 > 12 { Cut::Eaten } else { Cut::Whole },
            };
            let turn = out(*p) + dice.about(0.9);
            leaf(shape, dice, *p, turn, l);
        }
    }
}

/// Climbers up the trunk that [`trunk`] makes of the same numbers.
pub(super) fn climbers(seed: u32, r: f32, many: usize, high: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed + 50), Shape::default());
    let k = seed as f32;
    for n in 0..many {
        let from = dice.roll() * TAU;
        let thick = dice.between(0.009, 0.020);
        let path: Vec<V3> = (0..=70)
            .map(|i| {
                let z = i as f32 * high / 70.0;
                let a = from + z * (0.40 - 0.25 * n as f32) + 0.3 * (z * 1.3).sin();
                let w = r * (1.10 + 0.34 * (-z / 0.6).exp()) * (1.0 - 0.016 * z) + thick;
                [w * a.cos() + 0.10 * (z * 0.33 + k).sin() * (z * 0.25).min(1.0), w * a.sin(), z]
            })
            .collect();
        shape.tube(&path, &[thick; 71], 8, |t| [named(STALK, 0.80), 1.0, thick, t]);
        let (small, large) = if n % 2 == 0 { (0.14, 0.40) } else { (0.07, 0.16) };
        climb(&mut shape, &mut dice, &path[4..], (0.62, small, large), if n % 2 == 0 { (20, 14) } else { (10, 8) }, |p| p[1].atan2(p[0]));
    }
    shape
}

/// Small ones that stand in moss and litter: seedlings of two round leaves,
/// blades, and clover.
pub(super) fn seedlings(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..7 {
        let (r, a) = (0.5 * dice.roll().sqrt(), dice.roll() * TAU);
        let foot = [r * a.cos(), r * a.sin(), -0.03];
        let high = dice.between(0.08, 0.26);
        let top = add(foot, [dice.about(0.05), dice.about(0.05), high]);
        shape.tube(&eased(&[foot, times(add(foot, top), 0.5), top], 5), &[0.0065; 6], 5, |t| [named(STALK, 0.3), 1.0, 0.007, t]);
        let turn = dice.roll() * TAU;
        let many = 2 + (dice.roll() * 3.0) as usize;
        for k in 0..many {
            let long = dice.between(0.10, 0.19);
            let l = Leaf { kind: CREEPER, long, wide: long * 0.72, up: 0.35, droop: 0.8, hang: 0.2, ripple: (0.04, 2.0), cells: (8, 6), veins: (4.0, 0.30, 0.010), ..PLAIN };
            leaf(&mut shape, &mut dice, top, turn + TAU * k as f32 / many as f32, l);
        }
    }
    for _ in 0..5 {
        let (r, a) = (0.5 * dice.roll().sqrt(), dice.roll() * TAU);
        let l = Leaf { kind: GRASS, long: dice.between(0.2, 0.5), wide: 0.018, edge: super::super::leaves::BLADE, up: 1.3, droop: 1.6, hang: -0.5, sway: 0.5, cells: (8, 2), veins: (1.0, 0.0, 0.0), ..PLAIN };
        let turn = dice.roll() * TAU;
        leaf(&mut shape, &mut dice, [r * a.cos(), r * a.sin(), -0.02], turn, l);
    }
    shape
}
