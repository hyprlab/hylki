//! What grows on the reef under the sea: each kind after a real one, about 1
//! across, in a fine make for near by and a plain one for far off.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

pub(super) use super::plants::ball;
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, Shape, POINT, V3};

/// What a thing is made like, for the shader: the second of a point's four.
/// The first is how open it lies, the last how young it is there.
pub(super) const BRANCH: f32 = 0.0;
pub(super) const MAZE: f32 = 1.0;
pub(super) const LOBES: f32 = 2.0;
pub(super) const PLATE: f32 = 3.0;
pub(super) const LEAF: f32 = 4.0;
pub(super) const ROCK: f32 = 5.0;
pub(super) const FLUFF: f32 = 6.0;
pub(super) const SPONGE: f32 = 7.0;
pub(super) const FLESH: f32 = 8.0;
const MANTLE: f32 = 9.0;
/// The first and the third of a fan's four are where on the picture of it.
const FAN: f32 = 10.0;

/// The colors, as the shader numbers them.
pub(super) const TAN: u8 = 0;
pub(super) const GREEN: u8 = 1;
const VIOLET: u8 = 2;
const PINK: u8 = 3;
const BLUE: u8 = 4;
const ORANGE: u8 = 5;
const CREAM: u8 = 6;
pub(super) const STONE: u8 = 7;
pub(super) const RED: u8 = 8;
const YELLOW: u8 = 9;
const BLACK: u8 = 10;

/// Soft noise in space, -1 to 1.
pub(super) fn lumps(p: V3, seed: u32) -> f32 {
    let at = |c: [i32; 3]| {
        let mut h = (c[0] as u32).wrapping_mul(0x8DA6_B343) ^ (c[1] as u32).wrapping_mul(0xD816_3841) ^ (c[2] as u32).wrapping_mul(0x1B87_3593) ^ seed.wrapping_mul(0xCB1A_B31F);
        h = (h ^ (h >> 13)).wrapping_mul(0x5BD1_E995);
        ((h ^ (h >> 15)) & 0xFFFF) as f32 / 32_767.5 - 1.0
    };
    let low = p.map(|v| v.floor() as i32);
    let ease: V3 = std::array::from_fn(|c| {
        let t = p[c] - p[c].floor();
        t * t * (3.0 - 2.0 * t)
    });
    let line = |b: i32, c: i32| mix(at([low[0], low[1] + b, low[2] + c]), at([low[0] + 1, low[1] + b, low[2] + c]), ease[0]);
    mix(mix(line(0, 0), line(1, 0), ease[1]), mix(line(0, 1), line(1, 1), ease[1]), ease[2])
}

/// The same with finer noise on it.
pub(super) fn uneven(p: V3, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut part, mut size) = (0.0, 0.5, 1.0);
    for o in 0..octaves {
        sum += part * lumps(times(p, size), seed + o);
        part *= 0.5;
        size *= 2.1;
    }
    sum
}

/// A branch along `path` with a round end and `rough` knobs on it.
pub(super) fn limb(shape: &mut Shape, path: &[V3], radii: &[f32], sides: usize, rough: f32, tint: impl Fn(f32) -> [f32; 4]) {
    let (first, from) = (shape.len(), shape.order.len());
    let last = path.len() - 1;
    let end = unit(sub(path[last], path[last - 1]));
    let mut side = unit(cross(end, [0.31, 0.22, 0.92]));
    let mut ring = |shape: &mut Shape, at: V3, ahead: V3, r: f32, tint: [f32; 4], n: usize| {
        side = unit(sub(side, times(ahead, dot(side, ahead))));
        let other = cross(ahead, side);
        for k in 0..sides {
            let (s, c) = (TAU * (k as f32 + 0.5 * (n % 2) as f32) / sides as f32).sin_cos();
            let out = add(times(side, c), times(other, s));
            let knob = 1.0 + rough * (((n * 7 + k * 5) % 11) as f32 / 5.0 - 1.0);
            shape.point(add(at, times(out, r * knob)), out, tint);
        }
    };
    for (i, (at, r)) in path.iter().zip(radii).enumerate() {
        let ahead = unit(sub(path[(i + 1).min(last)], path[i.saturating_sub(1)]));
        ring(shape, *at, ahead, *r, tint(i as f32 / last as f32), i);
    }
    let r = radii[last];
    ring(shape, add(path[last], times(end, r * 0.62)), end, r * 0.74, tint(1.0), last + 1);
    let n = sides as u32;
    let rows = last as u32 + 1;
    for i in 0..rows {
        for k in 0..n {
            let (a, b) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    let tip = shape.point(add(path[last], times(end, r)), end, tint(1.0));
    for k in 0..n {
        shape.face(first as u32 + rows * n + k, first as u32 + rows * n + (k + 1) % n, tip);
    }
    shape.smooth_from(first, from);
}

/// One branch and those that part from it.
fn branch(shape: &mut Shape, dice: &mut Dice, (at, way): (V3, V3), (long, r): (f32, f32), left: u32, (sides, bends): (usize, usize)) {
    let (mut path, mut radii, mut way) = (vec![at], vec![r], way);
    for i in 1..=bends {
        way = unit(add(way, [dice.about(0.55), dice.about(0.55), 0.24 + dice.about(0.25)].map(|v| v / bends as f32)));
        path.push(add(path[i - 1], times(way, long / bends as f32)));
        radii.push(r * (1.0 - 0.30 * i as f32 / bends as f32));
    }
    // The tips are the young part, and the palest.
    let from = [1.0, 0.66, 0.36, 0.22][left as usize];
    limb(shape, &path, &radii, sides, 0.10, |t| [from * (0.60 + 0.40 * t), BRANCH, 0.0, if left == 0 { t * t * t } else { 0.0 }]);
    if left > 0 {
        for i in 0..2 + usize::from(dice.roll() > 0.45) {
            let turn = unit(add(way, [dice.about(0.95), dice.about(0.95), dice.about(0.45)]));
            let from = path[if i == 0 { bends } else { bends - 1 }];
            let long = long * dice.between(0.62, 0.86);
            branch(shape, dice, (from, turn), (long, r * 0.80), left - 1, (sides, bends));
        }
    }
}

/// Staghorn: a thicket of branches, wider than high.
fn staghorn(seed: u32, stems: usize, r: f32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (stems, how) = if fine { (stems, (7, 4)) } else { (stems * 2 / 3, (4, 2)) };
    for i in 0..stems {
        let off = 0.32 * ((i as f32 + 0.5) / stems as f32).sqrt();
        let (s, c) = (2.4 * i as f32 + dice.about(0.4)).sin_cos();
        let lean = 0.30 + 2.1 * off;
        let way = unit([c * lean + dice.about(0.3), s * lean + dice.about(0.3), 0.8]);
        let r = if fine { r } else { r * 1.25 };
        branch(&mut shape, &mut dice, ([off * c, off * s, -0.06], way), (0.22, r), 2, how);
    }
    shape
}

/// A cushion of stout fingers that end in a dome.
fn cushion(seed: u32, count: usize, (wide, high): (f32, f32), r: f32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    ball(&mut shape, [0.0; 3], 1.0, (14, 7), |v, _| 0.60 / ((v[0].hypot(v[1]) / wide).powi(2) + (v[2] / high).powi(2)).sqrt(), |_| [0.16, BRANCH, 0.0, 0.0]);
    let (count, r, sides) = if fine { (count, r, 6) } else { (count / 2, r * 1.4, 4) };
    for i in 0..count {
        let q = ((i as f32 + 0.5) / count as f32).sqrt();
        let (s, c) = (2.399_963 * i as f32 + dice.about(0.2)).sin_cos();
        let tall = (1.0 - 0.88 * q * q).sqrt() * dice.between(0.84, 1.08);
        let end = [wide * q * c, wide * q * s, high * tall];
        let from = times(end, 0.42);
        let r = r * dice.between(0.78, 1.18);
        let along = |t: f32, off: f32| add(add(from, times(sub(end, from), t)), [off * c * 0.3, off * s * 0.3, -off * 0.1]);
        let path = [from, along(0.45, dice.about(0.03)), along(0.8, dice.about(0.03)), end];
        limb(&mut shape, &path, &[r * 0.70, r * 0.92, r * 1.08, r * 0.98], sides, 0.07, |t| [0.12 + 0.88 * t * t, BRANCH, 0.0, t.powi(4)]);
        if fine && dice.roll() > 0.35 {
            // Many part once more just below their ends.
            let (s, c) = (TAU * dice.roll()).sin_cos();
            let (a, b) = (along(0.72, 0.0), add(end, [r * 1.9 * c, r * 1.9 * s, -r * 1.1]));
            limb(&mut shape, &[a, times(add(a, b), 0.5), b], &[r * 0.7, r * 0.8, r * 0.8], sides, 0.07, |t| [0.40 + 0.55 * t, BRANCH, 0.0, t.powi(4)]);
        }
    }
    shape
}

/// A plate on a stalk, set all over with short twigs.
fn table(seed: u32, tiers: usize, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for tier in 0..tiers {
        let (wide, up, (ox, oy)) = [(0.62, 0.27, (0.0, 0.0)), (0.42, 0.41, (0.17, 0.12)), (0.30, 0.52, (-0.10, 0.18))][tier];
        limb(&mut shape, &[[ox, oy, -0.1], [ox, oy, up * 0.55], [ox, oy, up - 0.12]], &[0.11, 0.07, 0.10], 9, 0.05, |_| [0.22, PLATE, 0.0, 0.0]);
        let k = seed as f32 * 2.3 + 1.7 * tier as f32;
        // Not round: it has grown farther where there was room.
        let edge = |a: f32| 1.0 + 0.13 * (2.0 * a + k).sin() + 0.09 * (3.0 * a + 2.0 * k).sin() + 0.05 * (7.0 * a + 2.0 * k).sin() + 0.03 * (13.0 * a + k).sin();
        let lies = |r: f32, a: f32| up + 0.08 * r * r + 0.030 * (3.0 * a + k).sin() * r - 0.03 * r.powi(6);
        let (rings, sides) = if fine { (7_u32, 56_u32) } else { (4, 22) };
        // Above and below, with a rim that is as thick as a finger.
        for under in [false, true] {
            let (first, from) = (shape.len(), shape.order.len());
            for ring in 0..rings {
                for n in 0..sides {
                    let (a, t) = (TAU * n as f32 / sides as f32, ring as f32 / (rings - 1) as f32);
                    let (r, (s, c)) = (0.04 + 0.96 * t, a.sin_cos());
                    let d = wide * r * edge(a);
                    let z = lies(r, a) - if under { 0.028 * (1.0 - t.powi(6)) + 0.004 } else { 0.0 };
                    let tint = if under { [0.30 + 0.30 * t, PLATE, r, 0.0] } else { [0.16 + 0.34 * t.powi(3), PLATE, r, 0.8 * t.powi(12)] };
                    shape.point([ox + d * c, oy + d * s, z], [0.0, 0.0, 1.0], tint);
                }
            }
            for ring in 0..rings - 1 {
                for n in 0..sides {
                    let (a, b) = (first as u32 + ring * sides + n, first as u32 + ring * sides + (n + 1) % sides);
                    if under { shape.quad(b, a, a + sides, b + sides) } else { shape.quad(a, b, b + sides, a + sides) }
                }
            }
            shape.smooth_from(first, from);
        }
        let twigs = (wide * wide * if fine { 2300.0 } else { 430.0 }) as usize;
        let thick = if fine { 0.0105 } else { 0.020 };
        for i in 0..twigs {
            let r = ((i as f32 + 0.5) / twigs as f32).sqrt();
            let a = 2.399_963 * i as f32 + dice.about(0.1);
            let (s, c) = a.sin_cos();
            let d = wide * r * edge(a) * 0.99;
            let at = [ox + d * c, oy + d * s, lies(r, a) - 0.006];
            // At the rim they point outward.
            let lean = 0.15 + 2.4 * r.powi(6);
            let way = unit([c * lean + dice.about(0.35), s * lean + dice.about(0.35), 1.0]);
            let long = dice.between(0.026, 0.056);
            shape.tube(&[at, add(at, times(way, long))], &[thick, thick * 0.72], if fine { 5 } else { 3 }, |t| [0.34 + 0.66 * t, PLATE, r, 0.75 * t + 0.25 * r.powi(8)]);
        }
    }
    shape
}

/// A head that has grown in lobes, or nearly smooth and drawn into a maze.
fn head(seed: u32, flat: f32, lobes: usize, how: f32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let knobs: Vec<(V3, f32)> = (0..lobes)
        .map(|i| {
            let z = 1.0 - 1.45 * (i as f32 + 0.5) / lobes as f32;
            let (s, c) = (2.399_963 * i as f32 + dice.about(0.5)).sin_cos();
            let flat = (1.0 - z * z).sqrt();
            ([flat * c, flat * s, z], dice.between(0.7, 1.25))
        })
        .collect();
    // How far out of the furrows a place on it is.
    let knob = |v: V3| knobs.iter().map(|(at, r)| (1.0 - (1.0 - dot(*at, v)) * lobes as f32 * 0.42 / (r * r)).max(0.0).sqrt() * r).fold(0.0, f32::max).min(1.0);
    let cells = match (fine, lobes > 0) {
        (true, true) => (96, 52),
        (true, false) => (64, 36),
        (false, true) => (30, 16),
        (false, false) => (20, 12),
    };
    ball(
        &mut shape,
        [0.0; 3],
        0.5,
        cells,
        |v, _| 0.86 + 0.34 * uneven(times(v, 1.7), seed, 3) + if lobes > 0 { 0.26 * knob(v) } else { 0.12 },
        |t| [0.20 + 0.80 * step(0.25, 0.75, t), how, 0.0, 0.0],
    );
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        if lobes > 0 {
            let open = knob(unit([p[0], p[1], p[2]]));
            p[6] *= 0.22 + 0.78 * open;
            p[9] = 0.6 * open * open;
        }
        p[2] = p[2] * flat + 0.12;
    }
    shape
}

/// Thin leaves of coral about each other, like a rose.
fn rose(seed: u32, leaves: usize, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (across, out) = if fine { (40, 9) } else { (13, 4) };
    for leaf in 0..leaves {
        let n = leaf as f32 / (leaves - 1) as f32;
        let (turn, wide) = (2.4 * leaf as f32 + dice.about(0.3), mix(0.9, 1.35, n));
        let (inner, outer) = (0.02 + 0.13 * n, mix(0.16, 0.52, n) * dice.between(0.88, 1.12));
        let (k, high) = (dice.roll() * TAU, mix(0.36, 0.13, n) * dice.between(0.85, 1.15));
        let sheet = Shape::sheet(across, out, |s, t| {
            let a = turn + (s - 0.5) * 2.0 * wide;
            // Its edge runs in waves, and it is widest amid.
            let edge = (1.0 - (2.0 * s - 1.0).powi(4)) * (1.0 + 0.10 * (9.0 * s + k).sin() + 0.05 * (23.0 * s + 2.0 * k).sin());
            let r = mix(inner, inner + (outer - inner) * (0.30 + 0.70 * edge), t);
            let z = 0.02 + high * t.powf(0.75) * (0.55 + 0.45 * edge) + t * t * (0.032 * (13.0 * s + k).sin() + 0.014 * (31.0 * s + k).sin());
            ([r * a.cos(), r * a.sin(), z], [0.0, 0.0, 1.0], [0.14 + 0.84 * t, LEAF, t, t.powi(7)])
        });
        shape.put(&sheet, [0.0; 3], 0.0, 1.0);
    }
    shape.smooth_from(0, 0);
    shape
}

/// A soft coral: a clear stalk that parts into twigs, each with its tuft of
/// polyps.
fn tree(seed: u32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    // Rooted deep and broadly: a steep wall falls away below it.
    let stalk = [[-0.02, 0.0, -0.42], [0.0, 0.0, -0.10], [0.02, 0.01, 0.16], [-0.01, 0.03, 0.34], [0.03, 0.0, 0.52]];
    limb(&mut shape, &stalk, &[0.24, 0.105, 0.062, 0.052, 0.036], if fine { 12 } else { 5 }, 0.03, |t| [0.20 + 0.40 * t, FLUFF, 0.0, 0.0]);
    let boughs = if fine { 15 } else { 9 };
    for i in 0..boughs {
        let n = (i as f32 + 0.5) / boughs as f32;
        let (s, c) = (2.4 * i as f32 + dice.about(0.4)).sin_cos();
        let at = [0.02 * c, 0.02 * s, mix(0.16, 0.52, n)];
        let long = mix(0.27, 0.13, n) * dice.between(0.85, 1.15);
        let way = unit([c, s, mix(0.25, 1.3, n)]);
        let end = add(at, times(way, long));
        limb(&mut shape, &[at, add(at, times(way, long * 0.5)), end], &[0.026, 0.020, 0.015], if fine { 7 } else { 3 }, 0.0, |t| [0.45 + 0.2 * t, FLUFF, 0.0, 0.0]);
        for k in 0..if fine { 24 } else { 6 } {
            let from = add(at, times(way, long * dice.between(0.45, 1.0)));
            let out = unit(add(way, [dice.about(1.3), dice.about(1.3), dice.about(1.3)]));
            let r = if fine { dice.between(0.015, 0.028) } else { 0.050 };
            let tuft = if k == 0 { add(end, times(way, r * 0.5)) } else { add(from, times(out, dice.between(0.030, 0.080))) };
            if fine && k > 0 {
                shape.tube(&[from, tuft], &[0.007, 0.005], 3, |_| [0.5, FLUFF, 0.0, 0.1]);
            }
            let up = tuft[2];
            ball(&mut shape, tuft, r, if fine { (6, 4) } else { (5, 3) }, |v, _| 1.0 + 0.62 * lumps(times(v, 9.7), seed + k as u32), |t| [(0.42 + 0.58 * t) * (0.70 + 0.5 * up).min(1.0), FLUFF, 0.0, 1.0]);
        }
    }
    shape
}

/// A leather coral: a cap in folds on a thick foot.
fn leather(seed: u32, fine: bool) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32 * 1.9;
    let (around, out) = if fine { (90, 16) } else { (42, 7) };
    let cap = Shape::sheet(around + 1, out, |s, t| {
        let (a, t) = (TAU * s, 0.01 + 0.99 * t);
        let fold = t * t * t;
        let r = 0.44 * t * (1.0 + 0.10 * (2.0 * a + k).sin() + fold * (0.075 * (6.0 * a + k).sin() + 0.030 * (11.0 * a + 2.0 * k).sin()));
        let z = 0.27 + 0.10 * t * t - 0.05 * t.powi(8) + fold * (0.060 * (6.0 * a + k + 0.9).sin() + 0.022 * (11.0 * a + k).cos());
        ([r * a.cos(), r * a.sin(), z], [0.0, 0.0, 1.0], [0.62 + 0.38 * t, FLESH, t, 0.35 + 0.4 * fold])
    });
    shape.put(&cap, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let (first, from) = (shape.len(), shape.order.len());
    let foot = Shape::sheet(if fine { 29 } else { 11 }, 6, |s, t| {
        let (sin, cos) = (TAU * s).sin_cos();
        let r = (0.17 - 0.07 * (PI * t).sin() + 0.20 * t.powi(4)) * (1.0 + 0.05 * (TAU * 7.0 * s).sin());
        ([r * cos, r * sin, -0.08 + 0.37 * t], [cos, sin, 0.0], [0.45 - 0.25 * t, FLESH, 0.0, 0.0])
    });
    shape.put(&foot, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(first, from);
    shape
}

/// Fingers that sway in the water, each with a tuft at its end; an anemone
/// when they are long, thin and close.
fn swaying(seed: u32, many: usize, (wide, long, r): (f32, f32, f32), tip: f32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (many, r, sides) = if fine { (many, r, 6) } else { (many / 3, r * 1.7, 4) };
    let bends = if fine { 6 } else { 3 };
    for i in 0..many {
        let off = ((i as f32 + 0.5) / many as f32).sqrt();
        let (s, c) = (i as f32 * 2.399_96).sin_cos();
        let mut path = vec![[wide * off * c, wide * off * s, 0.04 - 0.09 * off * off]];
        let mut way = unit([c * off * 1.2 + dice.about(0.2), s * off * 1.2 + dice.about(0.2), 1.0]);
        let long = long * dice.between(0.75, 1.15) / bends as f32;
        for _ in 0..bends {
            way = unit(add(way, [c * off * 0.16 + dice.about(0.26), s * off * 0.16 + dice.about(0.26), 0.02]));
            path.push(add(path[path.len() - 1], times(way, long)));
        }
        let radii: Vec<f32> = (0..=bends).map(|b| r * mix(1.0, 0.62, b as f32 / bends as f32)).collect();
        let mut radii = radii;
        radii[bends] = r * tip;
        limb(&mut shape, &path, &radii, sides, 0.0, |t| [0.16 + 0.84 * t, FLESH, 1.0, if t > 0.99 { 1.0 } else { 0.30 * t }]);
    }
    // Something to sit on.
    ball(&mut shape, [0.0, 0.0, -0.12], wide * 0.98, (20, 9), |v, _| 1.0 + 0.05 * (v[0].atan2(v[1]) * 9.0).sin(), |_| [0.24, FLESH, 0.0, 0.0]);
    shape
}

/// Sponges like organ pipes, open at the top; one alone and with ribs is a
/// barrel.
fn pipes(seed: u32, many: usize, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let barrel = many == 1;
    let (around, up) = match (fine, barrel) {
        (true, true) => (88, 16),
        (true, false) => (22, 12),
        (false, true) => (30, 6),
        (false, false) => (9, 4),
    };
    for i in 0..many {
        let (s, c) = (TAU * (i as f32 + 0.6 * dice.roll()) / many as f32).sin_cos();
        let off = if barrel { 0.0 } else { mix(0.05, 0.20, dice.roll().sqrt()) };
        let (high, r) = if barrel { (0.72, 0.30) } else { (dice.between(0.38, 1.0), dice.between(0.050, 0.078)) };
        // A barrel reaches down into the slope: it stands upright on it.
        let sunk = if barrel { 0.34 } else { 0.06 };
        let high = if barrel { high + sunk } else { high };
        let (foot, bend, k) = ([off * c, off * s, -sunk], if barrel { 0.0 } else { dice.between(0.08, 0.34) }, dice.roll() * TAU);
        let (first, from) = (shape.len(), shape.order.len());
        let rows = up + 6;
        for j in 0..=rows {
            // Up on the outside, over the lip and down again within.
            let (t, wide, open, inside) = match j {
                j if j <= up => {
                    let t = j as f32 / up as f32;
                    let belly = if barrel { 0.62 + 0.62 * (PI * (0.12 + 0.60 * t)).sin() } else { 0.82 + 0.20 * t + 0.10 * (5.0 * t + k).sin() };
                    (t, belly, 0.35 + 0.65 * t, 0.0)
                }
                j => {
                    let q = (j - up) as f32;
                    let lip = if barrel { 0.62 + 0.62 * (PI * 0.72).sin() } else { 1.02 + 0.10 * (5.0 + k).sin() };
                    let t = [1.012, 1.004, 0.97, 0.88, 0.74, 0.50][(q - 1.0) as usize];
                    (t, lip * [0.94, 0.84, 0.76, 0.72, 0.66, 0.50][(q - 1.0) as usize], [0.95, 0.75, 0.42, 0.20, 0.08, 0.02][(q - 1.0) as usize], 1.0)
                }
            };
            let lean = off * 1.4 * t + bend * t * t * high;
            let at = add(foot, [c * lean, s * lean, high * t]);
            for n in 0..around {
                let a = TAU * n as f32 / around as f32;
                let (sin, cos) = a.sin_cos();
                let ribs = if barrel { 0.075 * (22.0 * a + 1.2 * (3.0 * t + k).sin()).sin() * (1.0 - 0.6 * inside) } else { 0.035 * (3.0 * a + 9.0 * t + k).sin() };
                let wide = r * wide * (1.0 + ribs + 0.05 * (2.0 * a + k).sin());
                let deep = if barrel { 0.75 + 3.4 * ribs } else { 1.0 };
                shape.point(add(at, [wide * cos, wide * sin, 0.0]), [cos, sin, 0.0], [(open * deep).clamp(0.0, 1.0), SPONGE, inside, 0.6 * step(0.86, 1.0, t) * open]);
            }
        }
        let n = around as u32;
        // Closed below, or one would look right through it.
        let last = (first + rows * around) as u32;
        let at = shape.points.as_chunks::<POINT>().0[last as usize..].iter().fold([0.0; 3], |sum, p| add(sum, [p[0], p[1], p[2]]));
        shape.point(add(times(at, 1.0 / around as f32), [0.0, 0.0, -0.02]), [0.0, 0.0, 1.0], [0.0, SPONGE, 1.0, 0.0]);
        for k in 0..n {
            shape.order.extend([last + k, last + (k + 1) % n, last + n]);
        }
        for j in 0..rows as u32 {
            for k in 0..n {
                let (a, b) = (first as u32 + j * n + k, first as u32 + j * n + (k + 1) % n);
                shape.quad(a, b, b + n, a + n);
            }
        }
        shape.smooth_from(first, from);
    }
    shape
}

/// The rock all this grows on: full of holes, ledges and knobs.
fn rock(seed: u32, flat: f32, fine: bool) -> Shape {
    let mut shape = Shape::default();
    let cells = if fine { (92, 54) } else { (26, 15) };
    let swell = |v: V3, _: f32| {
        let coarse = uneven(times(v, 1.5), seed, 3);
        let knobs = 1.0 - (2.0 * lumps(times(v, 4.6), seed + 9)).abs().min(1.0);
        let holes = step(0.35, 0.70, lumps(times(v, 5.3), seed + 5));
        1.0 + 0.62 * coarse + 0.09 * knobs - 0.20 * holes + 0.07 * uneven(times(v, 11.0), seed + 7, 2)
    };
    ball(&mut shape, [0.0; 3], 0.5, cells, swell, |t| [0.30 + 0.70 * t, ROCK, 0.0, 0.0]);
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        let v = unit([p[0], p[1], p[2]]);
        p[6] *= 1.0 - 0.75 * step(0.35, 0.70, lumps(times(v, 5.3), seed + 5));
        p[2] = p[2] * flat + 0.10;
    }
    shape
}

/// A sea fan: one large leaf and small ones by it, each a part of the
/// picture `branches` draws. `half` says which half of that.
fn fan(seed: u32, half: usize, fine: bool) -> Shape {
    let mut dice = Dice::new(seed);
    let mut shape = Shape::default();
    let (across, up) = if fine { (21, 15) } else { (7, 6) };
    for (turn, size, off) in [(0.0, 1.0, [0.0, 0.0]), (0.45, 0.50, [0.42, 0.10]), (-0.60, 0.42, [-0.40, -0.12])] {
        let (a, b, c) = (dice.roll() * TAU, dice.between(0.05, 0.11), dice.about(0.12));
        let (first, from) = (shape.len(), shape.order.len());
        let leaf = Shape::sheet(across, up, |s, t| {
            let x = (s - 0.5) * WIDE;
            // Bent like a hand that is held up.
            let y = b * (3.2 * x + a).sin() * t + c * t * t + 0.16 * x * x;
            ([x, y, t * HIGH - 0.03], [0.0, -1.0, 0.0], [(s + half as f32) * 0.5, FAN, t, t])
        });
        shape.put(&leaf, [off[0], off[1], 0.0], turn, size);
        shape.smooth_from(first, from);
    }
    limb(&mut shape, &[[0.0, 0.0, -0.12], [0.0, 0.0, -0.02], [0.0, 0.0, 0.05]], &[0.045, 0.026, 0.018], 7, 0.0, |_| [0.45, BRANCH, 0.0, 0.0]);
    shape
}

const WIDE: f32 = 1.70;
pub(super) const HIGH: f32 = 1.10;
/// How many points the picture of a fan has, a side.
pub(super) const LEAF_SIDE: usize = 1024;

/// The seeds of the two fans there are, and how far they have grown.
const HALVES: [(u32, f32); 2] = [(77, 1.0), (31, 0.94)];

/// The branches of one of them, each a line of places from where it parts to
/// where it parts again, with how thick it is at each.
pub(super) fn twigs(half: usize) -> Vec<Vec<([f32; 2], f32)>> {
    let (seed, long) = HALVES[half];
    let all = grown(seed, long);
    let key = |p: [f32; 2]| p.map(f32::to_bits);
    let mut from: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    let mut ends = HashSet::new();
    // The cross twigs come first, and hold on to places the others pass.
    let held = all.iter().take_while(|t| t.2 == HELD).count();
    for (i, (a, b, _)) in all.iter().enumerate().skip(held) {
        from.entry(key(*a)).or_default().push(i);
        ends.insert(key(*b));
    }
    let mut paths: Vec<Vec<_>> = all[..held].iter().map(|(a, b, r)| vec![(*a, *r), (*b, *r)]).collect();
    for (i, (a, _, _)) in all.iter().enumerate().skip(held) {
        // One begins at the root, or where more than one goes on.
        if ends.contains(&key(*a)) && from[&key(*a)].len() == 1 {
            continue;
        }
        let (mut path, mut now, mut skipped) = (vec![(*a, all[i].2)], i, 0);
        loop {
            let (_, b, r) = all[now];
            let next = from.get(&key(b)).filter(|n| n.len() == 1).map(|n| n[0]);
            skipped += 1;
            // Every third place will do: the steps are short.
            if next.is_none() || skipped == 3 {
                path.push((b, r));
                skipped = 0;
            }
            match next {
                Some(n) => now = n,
                None => break,
            }
        }
        paths.push(path);
    }
    paths
}

/// How two fans have branched, side by side: how much of a branch there is
/// at each point, and how thick that is.
pub(super) fn branches() -> Vec<u8> {
    let mut into = vec![0_u8; LEAF_SIDE * 2 * LEAF_SIDE * 2];
    for (half, (seed, long)) in HALVES.into_iter().enumerate() {
        draw(&mut into, half, &grown(seed, long));
    }
    into
}

/// How thick a cross twig is.
pub(super) const HELD: f32 = 0.0017;

/// A bit of a branch: from where to where, and how thick.
type Twig = ([f32; 2], [f32; 2], f32);

/// Tips that move out side by side. Where there is room between two of them
/// one parts, and here and there a cross twig holds them together.
fn grown(seed: u32, long: f32) -> Vec<Twig> {
    const GAP: f32 = 0.0225;
    const STEP: f32 = 0.0085;
    let mut dice = Dice::new(seed);
    let k = dice.roll() * TAU;
    let ends = |a: f32| long * (1.0 - 0.13 * a * a) * (1.0 + 0.07 * (3.1 * a + k).sin() + 0.05 * (7.3 * a + 2.0 * k).sin() + 0.022 * (19.0 * a + k).sin());
    // Every place reached: where it is, and from where.
    let mut nodes: Vec<([f32; 2], usize)> = vec![([0.0, 0.0], 0)];
    let mut held = Vec::new();
    // The tips, by their angle; what each is at, and how it drifts.
    let mut tips: Vec<(f32, usize, f32)> = (0..7).map(|i| (-1.05 + 0.35 * i as f32, 0, 0.0)).collect();
    let mut r = 0.0;
    while !tips.is_empty() {
        r += STEP;
        let was = tips.clone();
        let mut next: Vec<(f32, usize, f32)> = Vec::with_capacity(was.len() + 8);
        for (i, &(a, from, drift)) in was.iter().enumerate() {
            if r > ends(a) {
                continue;
            }
            let left = i.checked_sub(1).map_or((a - 0.05).max(-1.42), |j| was[j].0);
            let right = was.get(i + 1).map_or((a + 0.05).min(1.42), |t| t.0);
            // Each keeps to the middle between those next to it.
            let drift = 0.80 * drift + dice.about(0.0042) / r.max(0.05);
            let most = 0.35 * (right - left).max(0.0);
            let a = a + (0.16 * ((left + right) * 0.5 - a) + drift).clamp(-most, most);
            let at = |a: f32| [r * a.sin(), r * a.cos()];
            let room = (right - left) * 0.5 * r;
            if room > GAP * 1.12 && dice.roll() < 0.10 + 0.5 * (room / GAP - 1.12) {
                let apart = 0.24 * room / r;
                for (side, goes) in [(-apart, -0.0010), (apart, 0.0010)] {
                    nodes.push((at(a + side), from));
                    next.push((a + side, nodes.len() - 1, goes / r));
                }
            } else {
                nodes.push((at(a), from));
                next.push((a, nodes.len() - 1, drift));
            }
        }
        for pair in next.windows(2) {
            if (pair[1].0 - pair[0].0) * r < GAP * 1.7 && dice.roll() < 0.34 {
                held.push((nodes[pair[0].1].0, nodes[pair[1].1].0, HELD));
            }
        }
        tips = next;
    }
    // A branch is as thick as what it has to carry.
    let mut carries = vec![1.0_f32; nodes.len()];
    for i in (1..nodes.len()).rev() {
        carries[nodes[i].1] += carries[i];
    }
    let twigs = (1..nodes.len()).map(|i| (nodes[nodes[i].1].0, nodes[i].0, 0.0018 + 0.00021 * carries[i].powf(0.47)));
    held.into_iter().chain(twigs).collect()
}

fn draw(into: &mut [u8], half: usize, twigs: &[Twig]) {
    let side = LEAF_SIDE as f32;
    let place = |p: [f32; 2]| [(p[0] / WIDE + 0.5) * side, (p[1] + 0.03) / HIGH * side];
    // Of the two ways a point is not as wide as it is high.
    let (px, py) = (WIDE / side, HIGH / side);
    for &(a, b, r) in twigs {
        let (p, q) = (place(a), place(b));
        let reach = [r / px + 1.5, r / py + 1.5];
        let span = |c: usize| ((p[c].min(q[c]) - reach[c]).max(0.0) as usize, ((p[c].max(q[c]) + reach[c]).max(0.0) as usize).min(LEAF_SIDE - 1));
        let ((x0, x1), (y0, y1)) = (span(0), span(1));
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = (way[0] * way[0] + way[1] * way[1]).max(1e-9);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let off = [(x as f32 + 0.5 - p[0]) * px, (y as f32 + 0.5 - p[1]) * py];
                let t = ((off[0] * way[0] + off[1] * way[1]) / long).clamp(0.0, 1.0);
                let d = (off[0] - t * way[0]).hypot(off[1] - t * way[1]);
                let cover = ((r - d) / px.max(py) * 0.7 + 0.5).clamp(0.0, 1.0);
                // Round, and the thick ones stand out farthest.
                let high = (1.0 - (d / r).powi(2)).max(0.0).sqrt() * (r / 0.010).min(1.0).sqrt();
                let at = (y * LEAF_SIDE * 2 + x + half * LEAF_SIDE) * 2;
                into[at] = into[at].max((cover * 255.0) as u8);
                into[at + 1] = into[at + 1].max((high * cover * 255.0) as u8);
            }
        }
    }
}

/// A giant clam, open: two shells in folds and the bright flesh between.
fn clam(fine: bool) -> Shape {
    let mut shape = Shape::default();
    let (along, out) = if fine { (61, 9) } else { (25, 4) };
    let fold = |s: f32| (TAU * 3.5 * s + 0.6).sin();
    for side in [1.0_f32, -1.0] {
        // How the rim runs: from end to end, and out in waves.
        let rim = |s: f32| {
            let v = 2.0 * s - 1.0;
            let bow = (1.0 - v * v).max(0.0).sqrt();
            [0.46 * v, side * (0.085 + 0.055 * bow + 0.055 * fold(s) * bow * side), 0.16 + 0.17 * bow + 0.018 * fold(s)]
        };
        let (first, from) = (shape.len(), shape.order.len());
        let shell = Shape::sheet(along, out, |s, t| {
            let top = rim(s);
            let v = 2.0 * s - 1.0;
            let foot = [0.30 * v, side * 0.03, -0.10];
            let belly = (PI * t).sin() * 0.17 * (1.0 - v * v).max(0.0).sqrt();
            let p = add(foot, times(sub(top, foot), t));
            ([p[0], p[1] + side * (belly + 0.035 * fold(s) * side * t * (1.0 - t)), p[2]], [0.0, side, 0.0], [0.35 + 0.6 * t, ROCK, 0.0, 0.8])
        });
        shape.put(&shell, [0.0; 3], 0.0, 1.0);
        shape.smooth_from(first, from);
        let (first, from) = (shape.len(), shape.order.len());
        let lips = Shape::sheet(along, out, |s, t| {
            // From the slit amid out over the edge of the shell.
            let top = rim(s);
            let inner = [top[0] * 0.90, side * 0.012, top[2] - 0.075];
            let p = add(inner, times(sub(top, inner), t * 1.16));
            let ruffle = 0.018 * t * (TAU * 9.0 * s + 2.0 * side).sin();
            ([p[0], p[1], p[2] + 0.055 * (PI * t.powf(0.7)).sin() + ruffle - 0.030 * t.powi(5)], [0.0, 0.0, 1.0], [0.35 + 0.65 * (PI * (0.12 + 0.75 * t)).sin(), MANTLE, t, s])
        });
        shape.put(&lips, [0.0; 3], 0.0, 1.0);
        shape.smooth_from(first, from);
    }
    shape
}

/// A sea star, flat on the bottom.
fn star(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..5 {
        let a = TAU * (i as f32 + dice.about(0.12)) / 5.0;
        let bend = dice.about(0.35);
        let path: Vec<V3> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                let a = a + bend * t * t;
                [0.48 * t * a.cos(), 0.48 * t * a.sin(), 0.060 - 0.035 * t]
            })
            .collect();
        limb(&mut shape, &path, &[0.095, 0.092, 0.082, 0.072, 0.063, 0.054, 0.042], 9, 0.03, |t| [0.85 + 0.15 * t, LOBES, 0.0, 0.15 + 0.3 * t]);
    }
    shape
}

/// A sea urchin with long spines.
fn urchin(seed: u32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    ball(&mut shape, [0.0, 0.0, 0.14], 0.17, (14, 9), |_, _| 1.0, |t| [0.3 + 0.5 * t, BRANCH, 0.0, 0.0]);
    let many = if fine { 170 } else { 60 };
    for i in 0..many {
        let z = 1.0 - 1.30 * (i as f32 + 0.5) / many as f32;
        let (s, c) = (2.399_963 * i as f32).sin_cos();
        let flat = (1.0 - z * z).sqrt();
        let way = unit([flat * c + dice.about(0.12), flat * s + dice.about(0.12), z + dice.about(0.12)]);
        let from = add([0.0, 0.0, 0.14], times(way, 0.15));
        let long = dice.between(0.20, 0.36);
        shape.tube(&[from, add(from, times(way, long))], &[0.0085, 0.0015], 3, |t| [0.4 + 0.6 * t, BRANCH, 0.0, 0.5 * t]);
    }
    shape
}

/// A feather star: arms that curl up from one point, each like a feather.
fn feathers(seed: u32, fine: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (arms, bits) = if fine { (18, 26) } else { (9, 9) };
    for i in 0..arms {
        let a = TAU * (i as f32 + dice.about(0.2)) / arms as f32;
        let (s, c) = a.sin_cos();
        let curl = dice.between(1.5, 2.7);
        let (mut at, mut path) = ([0.03 * c, 0.03 * s, 0.05], Vec::new());
        for k in 0..=bits {
            path.push(at);
            // Out first, then up, and at last back in.
            let b = curl * (k as f32 / bits as f32).powf(1.4);
            at = add(at, times([c * b.cos(), s * b.cos(), b.sin()], 0.48 / bits as f32));
        }
        let thin: Vec<f32> = (0..=bits).map(|k| 0.0075 * (1.1 - k as f32 / bits as f32)).collect();
        shape.tube(&path, &thin, 3, |t| [0.4 + 0.5 * t, BRANCH, 0.0, 0.3 * t]);
        for k in 1..bits {
            let t = k as f32 / bits as f32;
            let ahead = unit(sub(path[k + 1], path[k]));
            for side in [1.0_f32, -1.0] {
                let way = unit(add([-s * side, c * side, 0.0], times(ahead, 0.55)));
                let long = 0.085 * (PI * (0.10 + 0.86 * t)).sin().max(0.1);
                let tip = add(path[k], times(way, long));
                let wide = times(ahead, if fine { 0.0055 } else { 0.014 });
                let n = unit(cross(ahead, way));
                let (p, q) = (shape.point(sub(path[k], wide), n, [0.5 + 0.3 * t, BRANCH, 0.0, 0.2]), shape.point(add(path[k], wide), n, [0.5 + 0.3 * t, BRANCH, 0.0, 0.2]));
                let end = shape.point(tip, n, [0.9, BRANCH, 0.0, 0.9]);
                shape.face(p, q, end);
            }
        }
    }
    shape
}

/// One kind: its shape, how far it reaches and how high, how much it gives
/// way to the water, how often there is one, how large they are, and the
/// colors it comes in.
pub(super) struct Kind {
    pub(super) shape: Shape,
    pub(super) reach: f32,
    pub(super) high: f32,
    pub(super) soft: f32,
    pub(super) often: f32,
    pub(super) sizes: (f32, f32),
    pub(super) hues: &'static [u8],
}

impl Kind {
    pub(super) fn of(shape: Shape, soft: f32, often: f32, sizes: (f32, f32), hues: &'static [u8]) -> Self {
        let mut kind = Self { shape, reach: 0.0, high: 0.0, soft, often, sizes, hues };
        kind.measure();
        kind
    }

    /// See how far its shape reaches.
    pub(super) fn measure(&mut self) {
        let points = self.shape.points.as_chunks::<POINT>().0;
        (self.reach, self.high) = points.iter().fold((0.0_f32, 0.0_f32), |(r, h), p| (r.max(p[0].hypot(p[1])), h.max(p[2])));
    }
}

/// The kinds by their places in the list; those before `ROCKS` make up the
/// reef, and the last ones are strewn about on it.
pub(super) const STAGHORN: usize = 0;
pub(super) const TABLE: usize = 2;
pub(super) const TABLES: usize = 3;
pub(super) const BRAIN: usize = 4;
pub(super) const KNOBS: usize = 5;
pub(super) const CUSHION: usize = 6;
pub(super) const ROSE: usize = 8;
pub(super) const TREE: usize = 9;
pub(super) const LEATHER: usize = 10;
pub(super) const PIPES: usize = 12;
pub(super) const BARREL: usize = 13;
pub(super) const ANEMONE: usize = 14;
pub(super) const FAN_A: usize = 15;
pub(super) const FAN_B: usize = 16;
pub(super) const ROCKS: usize = 17;
pub(super) const CLAM: usize = 19;
pub(super) const STAR: usize = 20;
pub(super) const URCHIN: usize = 21;
pub(super) const FEATHERS: usize = 22;
pub(super) const KINDS: usize = 23;

/// All of them, in their fine make or the plain one.
pub(super) fn kinds(fine: bool) -> Vec<Kind> {
    let kind = Kind::of;
    vec![
        kind(staghorn(3, 13, 0.021, fine), 0.0, 1.5, (0.75, 1.45), &[BLUE, TAN, CREAM, VIOLET, TAN]),
        kind(staghorn(14, 17, 0.016, fine), 0.0, 1.3, (0.70, 1.35), &[TAN, YELLOW, PINK, GREEN, CREAM]),
        kind(table(6, 1, fine), 0.0, 1.0, (0.80, 1.60), &[TAN, GREEN, VIOLET, TAN]),
        kind(table(7, 3, fine), 0.0, 0.8, (0.80, 1.50), &[TAN, BLUE, CREAM, GREEN]),
        kind(head(8, 0.80, 0, MAZE, fine), 0.0, 1.0, (0.50, 1.20), &[GREEN, TAN, YELLOW, TAN]),
        kind(head(5, 0.76, 34, LOBES, fine), 0.0, 1.0, (0.60, 1.45), &[TAN, YELLOW, VIOLET, GREEN, CREAM]),
        kind(cushion(9, 120, (0.36, 0.32), 0.023, fine), 0.0, 1.6, (0.50, 1.05), &[PINK, PINK, VIOLET, CREAM, ORANGE]),
        kind(cushion(12, 58, (0.32, 0.38), 0.034, fine), 0.0, 1.2, (0.50, 1.10), &[YELLOW, TAN, BLUE, GREEN, PINK]),
        kind(rose(10, 15, fine), 0.0, 1.3, (0.65, 1.50), &[TAN, ORANGE, GREEN, VIOLET, TAN]),
        kind(tree(23, fine), 0.55, 1.5, (0.55, 1.15), &[RED, PINK, ORANGE, RED, VIOLET, YELLOW]),
        kind(leather(24, fine), 0.12, 0.45, (0.50, 1.00), &[TAN, GREEN, YELLOW]),
        kind(swaying(11, 60, (0.24, 0.26, 0.015), 1.5, fine), 1.0, 0.7, (0.60, 1.15), &[CREAM, PINK, VIOLET]),
        kind(pipes(34, 6, fine), 0.0, 0.6, (0.60, 1.15), &[YELLOW, VIOLET, PINK, BLUE]),
        kind(pipes(35, 1, fine), 0.0, 0.35, (0.70, 1.30), &[ORANGE, TAN, VIOLET]),
        kind(swaying(36, 190, (0.36, 0.30, 0.014), 1.25, fine), 1.0, 0.45, (0.70, 1.15), &[GREEN, TAN, CREAM]),
        kind(fan(41, 0, fine), 0.20, 0.75, (0.70, 1.40), &[RED, VIOLET, ORANGE, YELLOW]),
        kind(fan(42, 1, fine), 0.20, 0.75, (0.70, 1.40), &[VIOLET, RED, YELLOW, PINK]),
        kind(rock(21, 0.62, fine), 0.0, 1.0, (0.80, 1.60), &[STONE]),
        kind(rock(22, 0.70, fine), 0.0, 1.0, (0.70, 1.50), &[STONE]),
        kind(clam(fine), 0.0, 0.5, (0.45, 0.80), &[BLUE, GREEN, VIOLET]),
        kind(star(25), 0.0, 1.0, (0.28, 0.42), &[BLUE, ORANGE, RED]),
        kind(urchin(26, fine), 0.0, 1.0, (0.35, 0.60), &[BLACK]),
        kind(feathers(27, fine), 0.35, 1.0, (0.40, 0.70), &[YELLOW, RED, ORANGE, BLACK]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_grows_is_whole() {
        for fine in [true, false] {
            let kinds = kinds(fine);
            assert_eq!(kinds.len(), KINDS);
            for (n, kind) in kinds.iter().enumerate() {
                let shape = &kind.shape;
                assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
                assert!(kind.reach < 1.1 && kind.high < 1.2 && kind.hues.iter().all(|h| *h <= BLACK), "{n}: {} {}", kind.reach, kind.high);
                for p in shape.points.as_chunks::<POINT>().0 {
                    assert!(p.iter().all(|v| v.is_finite()) && (0.0..=1.0).contains(&p[6]) && (0.0..=1.0).contains(&p[9]), "{n}: {p:?}");
                    assert!((dot([p[3], p[4], p[5]], [p[3], p[4], p[5]]) - 1.0).abs() < 0.1, "{n}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_fan_is_open_between_its_branches() {
        let leaves = branches();
        assert_eq!(leaves.len(), LEAF_SIDE * LEAF_SIDE * 4);
        for half in 0..2 {
            // Amid the leaf, about as much branch as there is water.
            let (mut full, mut all) = (0, 0);
            for y in LEAF_SIDE / 3..LEAF_SIDE / 2 {
                for x in LEAF_SIDE / 3..2 * LEAF_SIDE / 3 {
                    full += usize::from(leaves[(y * LEAF_SIDE * 2 + x + half * LEAF_SIDE) * 2] > 127);
                    all += 1;
                }
            }
            let part = full as f32 / all as f32;
            assert!((0.25..0.75).contains(&part), "{half}: {part}");
            // And nothing where a leaf ends.
            assert!((0..LEAF_SIDE).all(|x| leaves[((LEAF_SIDE - 1) * LEAF_SIDE * 2 + x + half * LEAF_SIDE) * 2] == 0));
        }
    }
}
