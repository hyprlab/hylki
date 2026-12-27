//! What else stands in the winter woods: birches, bushes and beeches that
//! kept their leaves, dry grass, stones, a stump and a fallen tree.

use std::f32::consts::TAU;

use super::conifers::{pillow, what, SNOW, SPRUCE};
use super::limbs::Both;
use super::plants::ball;
use super::shape::{add, cross, mix, noise, rough, step, times, unit, Dice, Shape, POINT, V3};

pub(super) const BIRCH: f32 = 5.0;
pub(super) const TWIG: f32 = 6.0;
pub(super) const STONE: f32 = 7.0;
pub(super) const STRAW: f32 = 8.0;
pub(super) const LEAF: f32 = 9.0;
pub(super) const BERRY: f32 = 12.0;

/// How bare wood branches.
#[derive(Clone, Copy)]
struct Grows {
    /// How far the next ones turn away, how much they strive up or hang.
    turns: f32,
    up: f32,
    /// How much shorter they are, and how many there are.
    less: f32,
    each: usize,
    /// How likely a dry leaf is on the last ones.
    leaves: f32,
    snow: f32,
    /// Whether the snow on them is seen from so near that it has to end in
    /// something else than an edge.
    soft: bool,
}

fn limb(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, (long, r): (f32, f32), left: u32, g: Grows) {
    let parts = if left > 0 { 4 } else { 3 };
    let (mut path, mut way) = (vec![at], way);
    for _ in 0..parts {
        way = unit(add(way, [dice.about(0.16), dice.about(0.16), dice.about(0.12) + 0.10 * g.up]));
        path.push(add(path[path.len() - 1], times(way, long / parts as f32)));
    }
    let radii: Vec<f32> = (0..=parts).map(|i| r * mix(1.0, if left > 0 { 0.45 } else { 0.2 }, i as f32 / parts as f32)).collect();
    shape.tube(&path, &radii, if r > 0.012 { 5 } else { 3 }, |_| [what(TWIG, 0.9), 0.0, own_of(r), 0.0]);
    if r > 0.0026 && way[2].abs() < 0.86 && dice.roll() < g.snow {
        if g.soft {
            settled(shape, dice, &path, r);
        } else {
            pillow(shape, dice, &path, |t| (r * (1.35 - 0.6 * t) + 0.0025, r * 0.9 + 0.007 * (1.2 - t)), 4, 0.95);
        }
    }
    if left == 0 {
        while dice.roll() < g.leaves {
            let from = path[1 + (dice.roll() * parts as f32) as usize % parts];
            leaf(shape, dice, from);
        }
        return;
    }
    for n in 0..g.each {
        // The first goes on where this one ends.
        let (from, turns) = if n == 0 { (path[parts], 0.25) } else { (path[(1 + n).min(parts)], g.turns) };
        let side = unit(cross(way, unit([dice.about(1.0), dice.about(1.0), 0.4])));
        let turn = unit(add(add(times(way, 1.0), times(side, turns * dice.between(0.6, 1.2))), [0.0, 0.0, 0.25 * g.up]));
        let next = (long * g.less * dice.between(0.7, 1.15), r * if n == 0 { 0.45 } else { 0.40 });
        limb(shape, dice, from, turn, next, left - 1, g);
    }
}

/// Snow along a twig `r` thick, in lumps that thin out to both ends.
fn settled(shape: &mut Shape, dice: &mut Dice, path: &[V3], r: f32) {
    let (last, own) = (path.len() - 1, dice.roll() * 60.0);
    let fine: Vec<V3> = (0..=last * 4)
        .map(|i| {
            let (k, t) = ((i / 4).min(last - 1), i as f32 / 4.0 - (i / 4).min(last - 1) as f32);
            std::array::from_fn(|c| mix(path[k][c], path[k + 1][c], t))
        })
        .collect();
    pillow(shape, dice, &fine, |t| {
        let end = (t * 5.0).min((1.0 - t) * 5.0).clamp(0.0, 1.0).sqrt();
        let lump = 0.45 + 0.85 * noise(t * 7.0 + own, own, 77);
        ((r * (1.20 - 0.6 * t) + 0.0015) * end, (r * 0.8 + 0.006 * (1.2 - t)) * end * lump)
    }, 5, 0.95);
}

/// What its shader takes the color of wood this thick from.
fn own_of(r: f32) -> f32 {
    (r * 40.0).clamp(0.0, 1.0)
}

/// A dry leaf that never fell, curled and hanging.
fn leaf(shape: &mut Shape, dice: &mut Dice, at: V3) {
    let (long, a, luck) = (dice.between(0.045, 0.075), dice.roll() * TAU, dice.roll());
    let way = unit([0.55 * a.cos(), 0.55 * a.sin(), -1.0]);
    let side = unit(cross(way, [a.sin(), -a.cos(), dice.about(0.8)]));
    let out = cross(side, way);
    let first = shape.len() as u32;
    for (t, w) in [(0.0_f32, 0.04), (0.4, 0.30), (0.75, 0.22), (1.0, 0.02)] {
        for v in [-1.0_f32, 0.0, 1.0] {
            let p = add(at, add(times(way, long * t), add(times(side, v * w * long), times(out, long * (0.16 * v.abs() + 0.28 * t * t)))));
            shape.point(p, unit(add(out, times(side, -0.5 * v))), [what(LEAF, 0.9), v, luck, t]);
        }
    }
    for i in 0..3 {
        for k in 0..2 {
            let a = first + i * 3 + k;
            shape.quad(a, a + 1, a + 4, a + 3);
        }
    }
}

/// A birch: a slender white bole that leans, and twigs that hang.
pub(super) fn birch(seed: u32, high: f32, r: f32, (fine, soft): (bool, bool)) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let k = seed as f32;
    let lean = dice.about(0.09);
    let at = move |z: f32| [lean * z + 0.10 * (z * 0.45 + k).sin() * (z * 0.2).min(1.0), 0.05 * (z * 0.6 + k).cos() * (z * 0.2).min(1.0), z];
    let (around, up) = if fine { (25, 70) } else { (9, 18) };
    let bole = Shape::sheet(around, up, |s, t| {
        let (a, z) = (s * TAU, -0.2 + (high + 0.2) * t.powf(1.2));
        let low = z.max(0.0);
        let w = r * (1.0 - 0.90 * low / high) * (1.0 + 0.55 * (-low / 0.22).exp() + 0.05 * rough(a.cos() * 2.0 + k, a.sin() * 2.0 + z * 2.0, seed, 3, 0.5));
        let mid = at(z);
        ([mid[0] + w * a.cos(), mid[1] + w * a.sin(), z], [0.0, 0.0, 1.0], [what(BIRCH, 0.95), s, 0.5, z])
    });
    shape.put(&bole, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let grows = Grows { turns: 0.75, up: -0.75, less: 0.62, each: 3, leaves: 0.0, snow: 0.85, soft };
    let many = if fine { 26 } else { 16 };
    for n in 0..many {
        let t = 0.20 + 0.78 * (n as f32 + dice.roll()) / many as f32;
        let a = n as f32 * 2.4 + dice.about(0.4);
        let rise = dice.between(0.55, 1.1);
        let long = high * 0.15 * (1.25 - t) * dice.between(0.7, 1.2);
        limb(&mut shape, &mut dice, at(high * t), unit([a.cos(), a.sin(), rise]), (long, r * 0.30 * (1.1 - t)), if fine { 3 } else { 2 }, grows);
    }
    shape
}

/// A bush of bare rods.
pub(super) fn bush(seed: u32, high: f32, rods: usize, soft: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let grows = Grows { turns: 0.62, up: 0.35, less: 0.60, each: 3, leaves: 0.0, snow: 0.7, soft };
    for n in 0..rods {
        let (s, c) = (n as f32 * 2.4 + dice.roll()).sin_cos();
        let (out, long) = (dice.between(0.15, 0.75), high * dice.between(0.35, 0.60));
        limb(&mut shape, &mut dice, [0.10 * c, 0.10 * s, -0.08], unit([out * c, out * s, 1.0]), (long, 0.0075), 2, grows);
    }
    shape
}

/// A young beech, which keeps its dead leaves until spring.
pub(super) fn beech(seed: u32, high: f32, soft: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let grows = Grows { turns: 0.80, up: 0.05, less: 0.62, each: 3, leaves: 0.66, snow: 0.75, soft };
    let bole: Vec<V3> = (0..=8).map(|i| [0.05 * (i as f32 * 0.8 + seed as f32).sin(), 0.04 * (i as f32 * 0.6).cos(), high * (i as f32 / 8.0 * 1.05 - 0.05)]).collect();
    shape.tube(&bole, &[0.020, 0.018, 0.016, 0.014, 0.012, 0.010, 0.008, 0.006, 0.004], 6, |_| [what(TWIG, 0.8), 0.0, 0.9, 0.0]);
    for n in 0..17 {
        let t = 0.15 + 0.82 * n as f32 / 17.0;
        let (s, c) = (n as f32 * 2.4 + dice.roll()).sin_cos();
        let (at, rise) = (bole[(t * 8.0) as usize], dice.between(0.1, 0.6));
        limb(&mut shape, &mut dice, [at[0], at[1], high * t], unit([c, s, rise]), (high * 0.26 * (1.2 - t), 0.007), 2, grows);
    }
    shape
}

/// Dry grass that stands out of the snow, some of it with its ears on.
pub(super) fn straw(seed: u32, blades: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..blades {
        let (a, luck, long) = (dice.roll() * TAU, dice.roll(), dice.between(0.22, 0.62));
        let from = [dice.about(0.10), dice.about(0.10), -0.04];
        let (bent, wide) = (dice.between(0.10, 0.75), dice.between(0.0016, 0.0032));
        let (s, c) = a.sin_cos();
        let first = shape.len() as u32;
        let ear = dice.roll() < 0.3;
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            let out = bent * long * t * t;
            let p = add(from, [out * c, out * s, long * t * (1.0 - 0.35 * bent * t)]);
            let w = if ear && t > 0.72 { 0.007 * (1.15 - t) / 0.4 } else { wide * (1.15 - t) };
            for side in [-1.0, 1.0] {
                shape.point(add(p, [-s * w * side, c * w * side, 0.0]), unit([c * 0.6, s * 0.6, 0.8]), [what(STRAW, 0.9), side, luck, t]);
            }
        }
        for i in 0..6 {
            let a = first + i * 2;
            shape.quad(a, a + 1, a + 3, a + 2);
        }
    }
    shape
}

/// A stone with as much snow on it as will lie there.
pub(super) fn boulder(seed: u32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32;
    let stone = move |v: V3| 1.0 + 0.26 * rough(v[0] * 1.2 + k, v[1] * 1.2 + 1.7 * v[2], seed, 5, 0.55);
    ball(&mut shape, [0.0, 0.0, 0.12], 0.5, (44, 26), |v, _| stone(v) * (1.0 - 0.22 * v[2].abs()), |t| [what(STONE, 0.35 + 0.65 * t), 0.0, 0.5, t]);
    let (first, from) = (shape.len(), shape.order.len());
    // A cap that swells over its edge.
    let (around, up) = (44, 14);
    for j in 0..=up {
        for i in 0..around {
            let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
            let rim = 1.12 + 0.26 * rough(c * 1.4 + k, s * 1.4, seed + 5, 3, 0.5);
            let t = j as f32 / up as f32;
            let (out, z) = (rim * t).sin_cos();
            let v = [out * c, out * s, z];
            let thick = 0.24 * (1.0 - t.powi(5)) + 0.03 * rough(c * 3.0 * t + k, s * 3.0 * t, seed + 9, 3, 0.5) * (1.0 - t);
            let r = 0.5 * stone(v) * (1.0 - 0.22 * z.abs()) + thick * 0.55 - 0.012 * step(0.92, 1.0, t);
            shape.point(add([0.0, 0.0, 0.12], [v[0] * r, v[1] * r, v[2] * r]), v, [what(SNOW, 1.0), t, 0.5, thick]);
        }
    }
    let n = around as u32;
    for j in 0..up as u32 {
        for i in 0..n {
            let (a, b) = (first as u32 + j * n + i, first as u32 + j * n + (i + 1) % n);
            shape.quad(a, a + n, b + n, b);
        }
    }
    shape.smooth_from(first, from);
    shape
}

/// A tree that fell, on its side along x, with the stubs of its limbs and a
/// long bank of snow.
pub(super) fn fallen(seed: u32, long: f32, r: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let at = |t: f32| [long * t, 0.10 * (t * 5.0).sin(), r * (0.75 - 0.35 * t)];
    let thick = |t: f32| r * (1.0 - 0.45 * t);
    let path: Vec<V3> = (0..=24).map(|i| at(i as f32 / 24.0)).collect();
    // Where it broke: rings of pale wood, across.
    let cut = shape.point(at(0.0), [-1.0, 0.0, 0.1], [what(SPRUCE, 0.7), 0.0, 1.0, -1.0]);
    for i in 0..=18 {
        let (s, c) = (TAU * i as f32 / 18.0).sin_cos();
        shape.point(add(at(0.0), [-0.02 * (i as f32 * 2.3).sin(), r * c, r * s]), [-1.0, 0.0, 0.1], [what(SPRUCE, 0.7), 1.0, 1.0, -1.0]);
        if i > 0 {
            shape.face(cut, cut + i, cut + i + 1);
        }
    }
    shape.tube(&path, &(0..=24).map(|i| thick(i as f32 / 24.0) * (1.0 + 0.05 * (i as f32 * 2.1).sin())).collect::<Vec<_>>(), 16, |t| [what(SPRUCE, 0.6), t, 1.0, t * long]);
    let bank: Vec<V3> = (0..=40).map(|i| add(at(i as f32 / 40.0), [0.0, 0.0, thick(i as f32 / 40.0) * 0.72])).collect();
    pillow(&mut shape, &mut dice, &bank, |t| {
        let some = 0.85 + 0.20 * (t * 17.0).sin() + 0.12 * (t * 41.0).sin();
        (thick(t) * 0.86 * (0.93 + 0.07 * some), (0.13 * some + 0.03) * ((1.0 - t) * 12.0).min(1.0) * (t * 14.0 + 0.3).min(1.0))
    }, 11, 1.0);
    for _ in 0..9 {
        let t = dice.between(0.15, 0.95);
        let a = dice.between(-0.4, 2.2);
        let way = unit([dice.between(0.2, 0.7), -a.cos(), a.sin().max(0.1)]);
        let from = add(at(t), times(way, thick(t) * 0.5));
        let l = dice.between(0.18, 0.75);
        let end = [from, add(from, times(way, l * 0.5)), add(from, add(times(way, l), [0.05, 0.0, 0.04]))];
        shape.tube(&end, &[0.026, 0.019, 0.009], 6, |_| [what(SPRUCE, 0.8), 0.0, 0.5, 0.0]);
        pillow(&mut shape, &mut dice, &end, |t| (0.024 * (1.1 - 0.7 * t), 0.030 * (1.15 - t)), 4, 1.0);
    }
    shape
}

/// What is left of a felled tree, under what the winter has piled on it.
pub(super) fn stump(seed: u32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32;
    let round = move |a: f32, z: f32| {
        let roots = (0.5 + 0.5 * (a * 4.0 + k).cos()).powi(2);
        0.185 * (1.0 + (-z.max(0.0) / 0.11).exp() * (0.15 + 0.85 * roots) + 0.10 * rough(a.cos() * 2.0 + k, a.sin() * 2.0 + z, seed, 4, 0.55))
    };
    let bole = Shape::sheet(97, 40, |s, t| {
        let (a, z) = (s * TAU, -0.15 + 0.53 * t);
        ([round(a, z) * a.cos(), round(a, z) * a.sin(), z], [0.0, 0.0, 1.0], [what(SPRUCE, 0.75), s, 1.0, z])
    });
    shape.put(&bole, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let (first, from) = (shape.len(), shape.order.len());
    let cap = Shape::sheet(65, 30, |s, t| {
        // The other way around, so that it faces out.
        let a = -s * TAU;
        // Flat on top, round at its rim, and rolled in under that.
        let turn = 2.05 * t;
        let (out, up) = (turn.sin().powf(0.62), turn.cos());
        let (x, y) = (out * a.cos(), out * a.sin());
        let lumps = rough(x * 1.3 + k, y * 1.3, seed + 3, 3, 0.5);
        let r = 0.215 * (1.0 + 0.10 * (a + k).sin() + 0.10 * lumps * out) * if turn > 1.57 { 1.0 - 0.25 * (turn - 1.57) } else { 1.0 };
        let high = 0.385 + 0.125 * (1.0 + 0.30 * lumps * out + 0.20 * x) * up.signum() * up.abs().powf(0.75);
        ([r * x, r * y, high.max(0.345)], [0.0, 0.0, 1.0], [what(SNOW, 1.0), t, 0.5, 0.2])
    });
    shape.put(&cap, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(first, from);
    shape
}

/// A bush whose berries are still on it, each with a crumb of snow.
pub(super) fn berried(seed: u32, high: f32, soft: bool) -> Both {
    let bare = bush(seed, high, 12, soft);
    let mut dice = Dice::new(seed + 60);
    let mut into = Both::same(bare.clone());
    let points = bare.points.as_chunks::<POINT>().0;
    for _ in 0..190 {
        let p = &points[(dice.roll() * (points.len() - 1) as f32) as usize];
        if p[2] < 0.38 * high || p[6] < 1.0 {
            continue;
        }
        let at = [p[0], p[1], p[2] - 0.008];
        let (r, luck) = (dice.between(0.0040, 0.0062), dice.roll());
        ball(&mut into.drawn, at, r, (9, 7), |_, _| 1.0, |t| [what(BERRY, 0.4 + 0.6 * t), t, luck, 0.0]);
        ball(&mut into.met, at, r, (4, 3), |_, _| 1.0, |t| [what(BERRY, 0.9), t, luck, 0.0]);
        if dice.roll() < 0.55 {
            ball(&mut into.drawn, add(at, [0.0, 0.0, r * 0.75]), r * 0.95, (8, 5), |v, _| 1.0 - 0.3 * v[2].abs(), |_| [what(SNOW, 1.0), 0.0, luck, 0.01]);
        }
    }
    into
}

/// A stone the creek has made round, of so many points around and up.
pub(super) fn pebble(sides: (usize, usize)) -> Shape {
    let mut one = Shape::default();
    ball(&mut one, [0.0, 0.0, 0.25], 1.0, sides, |v, _| (1.0 + 0.30 * (noise(v[0] * 1.4 + 3.0, v[1] * 1.4 + v[2], 33) - 0.5)) * (1.0 - 0.38 * v[2].abs()), |t| [what(STONE, 0.4 + 0.6 * t), 1.0, 0.5, t]);
    one
}
