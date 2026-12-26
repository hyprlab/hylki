//! What grows on the reef as it is close by: the same kinds as in colony.rs
//! and in the same places of the list, with every polyp and twig there.

use std::f32::consts::{PI, TAU};

use super::super::colony::{self, ball, limb, lumps, uneven, Kind, BRANCH, FLESH, FLUFF, LEAF, LOBES, MAZE, PLATE, ROCK, SPONGE};
use super::super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, Shape, POINT, V3};
use super::skins::Furrows;

/// Made like this only here, for the shader.
const TURF: f32 = 11.0;
const STARS: f32 = 12.0;
const TWIGS: f32 = 13.0;

/// What there is besides those kinds, after them in the list.
pub(super) const TUFT: usize = colony::KINDS;
pub(super) const BLADES: usize = TUFT + 1;
pub(super) const RUBBLE: usize = TUFT + 2;
pub(super) const ALL: usize = TUFT + 3;

/// Two ways across `ahead`.
fn across(ahead: V3) -> (V3, V3) {
    let side = unit(cross(ahead, if ahead[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    (side, cross(ahead, side))
}

/// A little cup that stands out of the skin: a polyp's.
fn cup(shape: &mut Shape, at: V3, way: V3, (long, r): (f32, f32), sides: usize, tint: [f32; 4]) {
    let first = shape.len() as u32;
    let (side, other) = across(way);
    let n = sides as u32;
    for (up, wide, lean, open) in [(0.0, 1.25, 0.5, 0.70), (0.80, 1.0, 0.2, 1.0), (1.0, 0.80, 1.4, 1.0), (0.55, 0.30, 0.6, 0.25)] {
        for k in 0..sides {
            let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
            let out = add(times(side, c), times(other, s));
            let p = add(at, add(times(way, long * up), times(out, r * wide)));
            shape.point(p, unit(add(out, times(way, lean))), [tint[0] * open, tint[1], tint[2], tint[3] * open]);
        }
    }
    for row in 0..3 {
        for k in 0..n {
            let (a, b) = (first + row * n + k, first + row * n + (k + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    for k in 1..n - 1 {
        shape.face(first + 3 * n, first + 3 * n + k, first + 3 * n + k + 1);
    }
}

/// A curve through `path`, `many` places on it.
fn eased(path: &[V3], many: usize) -> Vec<V3> {
    let last = path.len() - 1;
    let at = |i: isize| path[i.clamp(0, last as isize) as usize];
    (0..=many)
        .map(|n| {
            let t = n as f32 / many as f32 * last as f32;
            let i = (t.floor() as isize).min(last as isize - 1);
            let u = t - i as f32;
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            std::array::from_fn(|k| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * u + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * u * u + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * u * u * u))
        })
        .collect()
}

/// One branch of a staghorn with its cups, and those that part from it.
fn branch(shape: &mut Shape, dice: &mut Dice, (at, way): (V3, V3), (long, r): (f32, f32), left: u32) {
    let bends = 4;
    let (mut path, mut way) = (vec![at], way);
    for i in 1..=bends {
        way = unit(add(way, [dice.about(0.42), dice.about(0.42), 0.30 + dice.about(0.20)].map(|v| v / bends as f32)));
        path.push(add(path[i - 1], times(way, long / bends as f32)));
    }
    let fine = eased(&path, 12);
    let from = [1.0, 0.72, 0.42, 0.24][left as usize];
    let ends = left == 0;
    let thick = |t: f32| r * (1.0 - 0.34 * t) * if ends { 1.0 - 0.45 * t.powi(6) } else { 1.0 };
    let radii: Vec<f32> = (0..=12).map(|i| thick(i as f32 / 12.0)).collect();
    let young = |t: f32| if ends { step(0.62, 1.0, t) } else { 0.0 };
    limb(shape, &fine, &radii, 9, 0.06, |t| [from * (0.62 + 0.38 * t), BRANCH, 0.0, young(t)]);
    // Cups all round, in turning rows, all leaning toward the tip.
    let many = (long / 0.0088) as usize;
    for i in 0..many {
        let t = (i as f32 + dice.roll()) / many as f32 * 0.97;
        let k = ((t * 12.0) as usize).min(11);
        let u = t * 12.0 - k as f32;
        let ahead = unit(sub(fine[k + 1], fine[k]));
        let (side, other) = across(ahead);
        let (s, c) = (2.399_963 * i as f32 + dice.about(0.35)).sin_cos();
        let out = add(times(side, c), times(other, s));
        let place = add(add(fine[k], times(sub(fine[k + 1], fine[k]), u)), times(out, thick(t) * 0.86));
        let size = dice.between(0.75, 1.25);
        cup(shape, place, unit(add(out, times(ahead, 1.15))), (0.0115 * size, 0.0040 * size), 5, [from * (0.75 + 0.25 * t), BRANCH, 0.0, (0.22 + young(t)).min(1.0)]);
    }
    if ends {
        cup(shape, fine[12], way, (r * 0.75, r * 0.50), 8, [1.0, BRANCH, 0.0, 1.0]);
        return;
    }
    for i in 0..2 + usize::from(dice.roll() > 0.40) {
        let turn = unit(add(way, [dice.about(0.95), dice.about(0.95), dice.about(0.45)]));
        let from = path[if i == 0 { bends } else { bends - 1 }];
        let long = long * dice.between(0.66, 0.92);
        branch(shape, dice, (from, turn), (long, r * 0.82), left - 1);
    }
}

fn staghorn(seed: u32, stems: usize, r: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..stems {
        let off = 0.32 * ((i as f32 + 0.5) / stems as f32).sqrt();
        let (s, c) = (2.4 * i as f32 + dice.about(0.4)).sin_cos();
        let lean = 0.30 + 2.1 * off;
        let way = unit([c * lean + dice.about(0.3), s * lean + dice.about(0.3), 0.8]);
        branch(&mut shape, &mut dice, ([off * c, off * s, -0.06], way), (0.22, r), 2);
    }
    shape
}

/// Plates on a foot, of twigs grown together, each twig a bunch of cups.
fn table(seed: u32, tiers: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for tier in 0..tiers {
        let (wide, up, (ox, oy)) = [(0.62_f32, 0.27, (0.0, 0.0)), (0.42, 0.41, (0.17, 0.12)), (0.30, 0.52, (-0.10, 0.18))][tier];
        limb(&mut shape, &eased(&[[ox, oy, -0.1], [ox, oy, up * 0.45], [ox, oy, up - 0.185]], 8), &[0.12, 0.10, 0.085, 0.076, 0.072, 0.078, 0.092, 0.12, 0.17], 26, 0.06, |_| [0.26, PLATE, 0.0, 0.0]);
        let k = seed as f32 * 2.3 + 1.7 * tier as f32;
        let edge = |a: f32| 1.0 + 0.13 * (2.0 * a + k).sin() + 0.09 * (3.0 * a + 2.0 * k).sin() + 0.05 * (7.0 * a + 2.0 * k).sin() + 0.035 * (13.0 * a + k).sin() + 0.022 * (29.0 * a + 3.0 * k).sin();
        let lies = |r: f32, a: f32| up + 0.08 * r * r + 0.030 * (3.0 * a + k).sin() * r - 0.03 * r.powi(6);
        let (rings, sides) = (26_u32, 180_u32);
        for under in [false, true] {
            let (first, from) = (shape.len(), shape.order.len());
            for ring in 0..rings {
                for n in 0..sides {
                    let (a, t) = (TAU * n as f32 / sides as f32, ring as f32 / (rings - 1) as f32);
                    let (r, (s, c)) = (0.04 + 0.96 * t, a.sin_cos());
                    let d = wide * r * edge(a);
                    // Below one sees the branches it is made of, running out.
                    let ribs = 0.5 + 0.5 * (34.0 * a + 2.2 * (r * 9.0 + 3.0 * a).sin()).sin();
                    let z = lies(r, a) - if under { (0.020 + 0.018 * ribs * t.sqrt()) * (1.0 - t.powi(6)) + 0.004 } else { 0.0 };
                    let tint = if under { [0.22 + 0.40 * t * ribs, PLATE, r, 0.0] } else { [0.16 + 0.30 * t.powi(3), PLATE, r, 0.6 * t.powi(12)] };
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
        let twigs = (wide * wide * 5200.0) as usize;
        for i in 0..twigs {
            let r = ((i as f32 + 0.5) / twigs as f32).sqrt();
            let a = 2.399_963 * i as f32 + dice.about(0.1);
            let (s, c) = a.sin_cos();
            let d = wide * r * edge(a) * 0.995;
            let at = [ox + d * c, oy + d * s, lies(r, a) - 0.006];
            // At the rim they point outward.
            let lean = 0.15 + 2.6 * r.powi(6);
            let way = unit([c * lean + dice.about(0.38), s * lean + dice.about(0.38), 1.0]);
            let long = dice.between(0.024, 0.052);
            let end = add(at, times(way, long));
            let grown = |t: f32| [0.24 + 0.72 * t, PLATE, r, 0.62 * t * t + 0.25 * r.powi(8)];
            shape.tube(&[at, add(at, times(way, long * 0.55)), end], &[0.0085, 0.0070, 0.0050], 6, grown);
            let (side, other) = across(way);
            for k in 0..5 {
                let (s, c) = (2.4 * k as f32 + i as f32).sin_cos();
                let t = 0.36 + 0.13 * k as f32;
                let out = add(times(side, c), times(other, s));
                cup(&mut shape, add(add(at, times(way, long * t)), times(out, 0.0045)), unit(add(out, times(way, 1.2))), (0.0095, 0.0032), 4, grown(t + 0.1));
            }
        }
    }
    shape
}

/// A brain coral: its walls wind about each other all over it.
fn brain(seed: u32, flat: f32, fine: (usize, usize), furrows: &Furrows) -> Shape {
    let mut shape = Shape::default();
    let out = |v: V3| 0.88 + 0.30 * uneven(times(v, 1.6), seed, 3) + 0.10 * lumps(times(v, 3.4), seed + 4);
    let wall = |v: V3| {
        // Where it winds is shifted about, or one sees that they repeat.
        let p = times(v, 0.5 * out(v) / 0.040);
        let shift = [lumps(times(v, 2.3), 61), lumps(times(v, 2.3), 62), lumps(times(v, 2.3), 63)];
        step(-0.55, 0.60, furrows.at(add(p, times(shift, 0.9))))
    };
    ball(&mut shape, [0.0; 3], 0.5, fine, |v, _| out(v) + 0.040 * wall(v), |t| [0.35 + 0.65 * step(0.22, 0.60, t), MAZE, 0.0, 0.0]);
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        let ridge = wall(unit([p[0], p[1], p[2]]));
        p[6] *= 0.40 + 0.60 * ridge;
        p[8] = ridge;
        p[2] = p[2] * flat + 0.12;
    }
    shape
}

/// The same farther off, nearer and farther: its walls still show there.
pub(super) fn brains_off() -> [Shape; 2] {
    [(230, 115), (120, 60)].map(|fine| brain(8, 0.80, fine, Furrows::get()))
}

/// A head of lobes, or of cups as large as coins.
fn head(seed: u32, flat: f32, lobes: usize, how: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let knobs: Vec<(V3, f32)> = (0..lobes)
        .map(|i| {
            let z = 1.0 - 1.45 * (i as f32 + 0.5) / lobes as f32;
            let (s, c) = (2.399_963 * i as f32 + dice.about(0.5)).sin_cos();
            let flat = (1.0 - z * z).sqrt();
            ([flat * c, flat * s, z], dice.between(0.7, 1.25))
        })
        .collect();
    let knob = |v: V3| knobs.iter().map(|(at, r)| (1.0 - (1.0 - dot(*at, v)) * lobes as f32 * 0.42 / (r * r)).max(0.0).sqrt() * r).fold(0.0, f32::max).min(1.0);
    let lift = if lobes > 0 { 0.26 } else { 0.10 };
    ball(
        &mut shape,
        [0.0; 3],
        0.5,
        (240, 130),
        |v, _| 0.86 + 0.30 * uneven(times(v, 1.7), seed, 4) + lift * if lobes > 0 { knob(v) } else { 1.0 } + 0.018 * uneven(times(v, 9.0), seed + 3, 3),
        |t| [0.30 + 0.70 * step(0.22, 0.70, t), how, 0.0, 0.0],
    );
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        if lobes > 0 {
            let open = knob(unit([p[0], p[1], p[2]]));
            p[6] *= 0.30 + 0.70 * open;
            p[9] = 0.5 * open * open;
        }
        p[2] = p[2] * flat + 0.12;
    }
    shape
}

/// A cushion of stout fingers, all over warts.
fn cushion(seed: u32, count: usize, (wide, high): (f32, f32), r: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    ball(&mut shape, [0.0; 3], 1.0, (40, 20), |v, _| 0.60 / ((v[0].hypot(v[1]) / wide).powi(2) + (v[2] / high).powi(2)).sqrt(), |_| [0.16, BRANCH, 0.0, 0.0]);
    let finger = |shape: &mut Shape, dice: &mut Dice, path: &[V3], radii: [f32; 4], low: f32| {
        const RINGS: usize = 11;
        const SIDES: usize = 12;
        let fine = eased(path, RINGS);
        let (first, from) = (shape.len(), shape.order.len());
        let own = dice.roll() * 40.0;
        let wart = |i: usize, k: usize| {
            // Warts in rows that turn about it.
            let (u, v) = (k as f32 / SIDES as f32 * 5.0 + 0.5 * (i % 4 / 2) as f32, i as f32 * 0.5 + own);
            0.5 + 0.5 * (u * TAU).cos() * (v * TAU).cos()
        };
        let end = unit(sub(fine[RINGS], fine[RINGS - 1]));
        for i in 0..=RINGS + 2 {
            let t = (i as f32 / RINGS as f32).min(1.0);
            let ahead = unit(sub(fine[(i + 1).min(RINGS)], fine[i.min(RINGS).saturating_sub(1)]));
            let (side, other) = across(ahead);
            let q = t * 3.0;
            let j = (q as usize).min(2);
            let r = mix(radii[j], radii[j + 1], q - j as f32);
            let (r, past) = match i.saturating_sub(RINGS) {
                0 => (r, 0.0),
                1 => (r * 0.78, r * 0.48),
                _ => (r * 0.34, r * 0.72),
            };
            let at = add(fine[i.min(RINGS)], times(end, past));
            for k in 0..SIDES {
                let (s, c) = (TAU * k as f32 / SIDES as f32).sin_cos();
                let out = add(times(side, c), times(other, s));
                let knob = wart(i, k);
                shape.point(add(at, times(out, r * (0.90 + 0.24 * knob))), out, [(low + (1.0 - low) * t * t) * (0.62 + 0.38 * knob), BRANCH, 0.0, t.powi(4) * (0.35 + 0.65 * knob)]);
            }
        }
        let n = SIDES as u32;
        for i in 0..(RINGS + 2) as u32 {
            for k in 0..n {
                let (a, b) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
                shape.quad(a, b, b + n, a + n);
            }
        }
        let tip = shape.point(add(fine[RINGS], times(end, radii[3] * 0.80)), end, [1.0, BRANCH, 0.0, 1.0]);
        let ring = first as u32 + (RINGS as u32 + 2) * n;
        for k in 0..n {
            shape.face(ring + k, ring + (k + 1) % n, tip);
        }
        shape.smooth_from(first, from);
    };
    for i in 0..count {
        let q = ((i as f32 + 0.5) / count as f32).sqrt();
        let (s, c) = (2.399_963 * i as f32 + dice.about(0.2)).sin_cos();
        let tall = (1.0 - 0.88 * q * q).sqrt() * dice.between(0.84, 1.08);
        let end = [wide * q * c, wide * q * s, high * tall];
        let from = times(end, 0.42);
        let r = r * dice.between(0.78, 1.18);
        let along = |t: f32, off: f32| add(add(from, times(sub(end, from), t)), [off * c * 0.3, off * s * 0.3, -off * 0.1]);
        let path = [from, along(0.45, dice.about(0.03)), along(0.8, dice.about(0.03)), end];
        finger(&mut shape, &mut dice, &path, [r * 0.70, r * 0.92, r * 1.08, r * 0.92], 0.12);
        for _ in 0..2 {
            if dice.roll() > 0.30 {
                let (s, c) = (TAU * dice.roll()).sin_cos();
                let (a, b) = (along(dice.between(0.6, 0.8), 0.0), add(end, [r * 1.8 * c, r * 1.8 * s, -r * dice.between(0.6, 1.6)]));
                finger(&mut shape, &mut dice, &[a, times(add(a, b), 0.5), b], [r * 0.6, r * 0.72, r * 0.80, r * 0.72], 0.40);
            }
        }
    }
    shape
}

/// Thin leaves of coral about each other, like a rose.
fn rose(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for leaf in 0..leaves {
        let n = leaf as f32 / (leaves - 1) as f32;
        let (turn, wide) = (2.4 * leaf as f32 + dice.about(0.3), mix(0.9, 1.35, n));
        let (inner, outer) = (0.02 + 0.13 * n, mix(0.16, 0.52, n) * dice.between(0.88, 1.12));
        let (k, high) = (dice.roll() * TAU, mix(0.36, 0.13, n) * dice.between(0.85, 1.15));
        // Two skins with an edge between them: it is a leaf of stone.
        for under in [false, true] {
            let sheet = Shape::sheet(110, 26, |s, t| {
                let a = turn + (s - 0.5) * 2.0 * wide;
                let edge = (1.0 - (2.0 * s - 1.0).powi(4)) * (1.0 + 0.10 * (9.0 * s + k).sin() + 0.05 * (23.0 * s + 2.0 * k).sin() + 0.025 * (57.0 * s + k).sin());
                let r = mix(inner, inner + (outer - inner) * (0.30 + 0.70 * edge), t);
                let knobs = 0.0032 * (t * 40.0 + 2.0 * (s * 13.0).sin()).sin() * (s * 120.0 + k).sin() * step(0.05, 0.3, t);
                let z = 0.02 + high * t.powf(0.75) * (0.55 + 0.45 * edge) + t * t * (0.034 * (13.0 * s + k).sin() + 0.017 * (31.0 * s + k).sin()) + knobs - if under { 0.012 * (1.0 - t.powi(5)) } else { 0.0 };
                ([r * a.cos(), r * a.sin(), z], [0.0, 0.0, 1.0], [if under { 0.10 + 0.5 * t } else { 0.20 + 0.80 * t }, LEAF, t, t.powi(6)])
            });
            shape.put(&sheet, [0.0; 3], 0.0, 1.0);
        }
    }
    shape.smooth_from(0, 0);
    shape
}

/// A soft coral: a clear stalk that parts into twigs, each with its bunches of
/// polyps.
fn tree(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let stalk = eased(&[[-0.02, 0.0, -0.42], [0.0, 0.0, -0.10], [0.02, 0.01, 0.16], [-0.01, 0.03, 0.34], [0.03, 0.0, 0.52]], 16);
    let radii: Vec<f32> = (0..=16).map(|i| super::super::shape::on(&[(0.0, 0.24), (0.25, 0.105), (0.5, 0.062), (0.75, 0.052), (1.0, 0.034)], i as f32 / 16.0)).collect();
    limb(&mut shape, &stalk, &radii, 26, 0.03, |t| [0.25 + 0.45 * t, FLUFF, 0.0, 0.0]);
    let boughs = 18;
    for i in 0..boughs {
        let n = (i as f32 + 0.5) / boughs as f32;
        let (s, c) = (2.4 * i as f32 + dice.about(0.4)).sin_cos();
        let at = [0.02 * c, 0.02 * s, mix(0.13, 0.52, n)];
        let long = mix(0.27, 0.13, n) * dice.between(0.85, 1.15);
        let way = unit([c, s, mix(0.25, 1.3, n)]);
        let end = add(at, times(way, long));
        let bent = add(add(at, times(way, long * 0.5)), [0.0, 0.0, -0.02]);
        limb(&mut shape, &eased(&[at, bent, end], 7), &[0.030, 0.027, 0.024, 0.022, 0.020, 0.018, 0.016, 0.013], 12, 0.03, |t| [0.5 + 0.2 * t, FLUFF, 0.0, 0.0]);
        for k in 0..30 {
            let from = add(at, times(way, long * dice.between(0.35, 1.0)));
            let out = unit(add(way, [dice.about(1.4), dice.about(1.4), dice.about(1.4)]));
            let tuft = if k == 0 { add(end, times(way, 0.008)) } else { add(from, times(out, dice.between(0.030, 0.085))) };
            if k > 0 {
                shape.tube(&[from, times(add(from, tuft), 0.5), tuft], &[0.0085, 0.0065, 0.0055], 6, |_| [0.55, FLUFF, 0.0, 0.12]);
            }
            let r = dice.between(0.011, 0.018);
            let open = (0.72 + 0.5 * tuft[2]).min(1.0);
            for m in 0..11 {
                let z = 1.0 - 1.7 * (m as f32 + 0.5) / 11.0;
                let (s, c) = (2.4 * m as f32 + dice.about(0.4)).sin_cos();
                let flat = (1.0 - z * z).sqrt();
                let (side, other) = across(out);
                let to = unit(add(add(times(side, flat * c), times(other, flat * s)), times(out, z)));
                let polyp = add(tuft, times(to, r));
                // Each a short neck with a crown that is open.
                cup(&mut shape, polyp, to, (r * 0.75, r * 0.34), 6, [open, FLUFF, 0.0, 1.0]);
            }
        }
    }
    shape
}

/// A leather coral: a cap in folds on a thick foot, its polyps out.
fn leather(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let k = seed as f32 * 1.9;
    let place = |s: f32, t: f32| {
        let (a, t) = (TAU * s, 0.01 + 0.99 * t);
        let fold = t * t * t;
        let r = 0.44 * t * (1.0 + 0.10 * (2.0 * a + k).sin() + fold * (0.080 * (6.0 * a + k).sin() + 0.034 * (11.0 * a + 2.0 * k).sin() + 0.014 * (23.0 * a + k).sin()));
        let z = 0.27 + 0.10 * t * t - 0.07 * t.powi(8) + fold * (0.064 * (6.0 * a + k + 0.9).sin() + 0.028 * (11.0 * a + k).cos() + 0.010 * (23.0 * a).cos());
        [r * a.cos(), r * a.sin(), z]
    };
    let cap = Shape::sheet(281, 44, |s, t| (place(s, t), [0.0, 0.0, 1.0], [0.55 + 0.35 * t, FLESH, t * 0.99, 0.30 + 0.3 * t * t * t]));
    shape.put(&cap, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let (first, from) = (shape.len(), shape.order.len());
    let foot = Shape::sheet(97, 20, |s, t| {
        let (sin, cos) = (TAU * s).sin_cos();
        let r = (0.17 - 0.07 * (PI * t).sin() + 0.20 * t.powi(4)) * (1.0 + 0.05 * (TAU * 7.0 * s).sin() + 0.02 * (TAU * 19.0 * s).sin());
        ([r * cos, r * sin, -0.08 + 0.37 * t], [cos, sin, 0.0], [0.45 - 0.25 * t, FLESH, 0.0, 0.0])
    });
    shape.put(&foot, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(first, from);
    for i in 0..2600 {
        let t = ((i as f32 + 0.5) / 2600.0).sqrt() * 0.97;
        let s = (0.618_034 * i as f32 + dice.about(0.01)).rem_euclid(1.0);
        let at = place(s, t);
        let (u, v) = (sub(place(s + 0.004, t), at), sub(place(s, t + 0.01), at));
        let mut up = unit(cross(v, u));
        if up[2] < 0.0 {
            up = times(up, -1.0);
        }
        let way = unit(add(up, [dice.about(0.35), dice.about(0.35), 0.2]));
        let long = dice.between(0.012, 0.024);
        let end = add(at, times(way, long));
        shape.tube(&[sub(at, times(way, 0.003)), end], &[0.0020, 0.0014], 4, |_| [0.85, FLESH, 1.0, 0.45]);
        cup(&mut shape, end, way, (0.0045, 0.0042), 6, [1.0, FLESH, 1.0, 1.0]);
    }
    shape
}

/// Fingers that sway in the water; `crowns` have a star of arms at each end,
/// the others are an anemone's.
fn swaying(seed: u32, many: usize, (wide, long, r): (f32, f32, f32), crowns: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    const BENDS: usize = 12;
    for i in 0..many {
        let off = ((i as f32 + 0.5) / many as f32).sqrt();
        let (s, c) = (i as f32 * 2.399_96).sin_cos();
        let mut path = vec![[wide * off * c, wide * off * s, 0.04 - 0.09 * off * off]];
        let mut way = unit([c * off * 1.2 + dice.about(0.2), s * off * 1.2 + dice.about(0.2), 1.0]);
        let long = long * dice.between(0.70, 1.18) / BENDS as f32;
        let (mut lean, reach) = ([dice.about(0.20), dice.about(0.20), 0.0], 0.16 / 2.0);
        for _ in 0..BENDS {
            lean = times(add(lean, [dice.about(0.12), dice.about(0.12), dice.about(0.05)]), 0.92);
            way = unit(add(way, add(times(lean, 0.7), [c * off * reach, s * off * reach, 0.015])));
            path.push(add(path[path.len() - 1], times(way, long)));
        }
        let r = r * dice.between(0.88, 1.12);
        let radii: Vec<f32> = (0..=BENDS)
            .map(|b| {
                let t = b as f32 / BENDS as f32;
                // An anemone's arm swells before its end.
                let bulb = if crowns { 0.0 } else { 0.62 * (-((t - 0.86) / 0.075).powi(2)).exp() };
                r * (mix(1.05, 0.66, t) + bulb) * if crowns { 1.0 } else { 1.0 - 0.30 * t.powi(20) }
            })
            .collect();
        let young = |t: f32| if crowns { 0.35 * t } else { (0.25 * t + 0.75 * step(0.76, 0.98, t)).min(1.0) };
        limb(&mut shape, &path, &radii, 10, 0.0, |t| [0.22 + 0.78 * t, FLESH, 1.0, young(t)]);
        if crowns {
            let (side, other) = across(way);
            for k in 0..8 {
                let (s, c) = (TAU * k as f32 / 8.0 + i as f32).sin_cos();
                let out = add(times(side, c), times(other, s));
                let end = path[BENDS];
                let arm = [end, add(end, add(times(out, r * 1.6), times(way, r * 1.3))), add(end, add(times(out, r * 3.3), times(way, r * 1.6))), add(end, add(times(out, r * 4.6), times(way, r * 0.8)))];
                shape.tube(&eased(&arm, 6), &[r * 0.42, r * 0.38, r * 0.34, r * 0.30, r * 0.24, r * 0.17, r * 0.08], 5, |t| [0.85 + 0.15 * t, FLESH, 1.0, 0.45 + 0.55 * t]);
            }
        }
    }
    ball(&mut shape, [0.0, 0.0, -0.12], wide * 0.98, (72, 30), |v, _| 1.0 + 0.05 * (v[0].atan2(v[1]) * 9.0).sin(), |_| [0.24, FLESH, 0.0, 0.0]);
    shape
}

/// Sponges like organ pipes, open at the top; one alone and with ribs is a
/// barrel.
fn pipes(seed: u32, many: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let barrel = many == 1;
    let (around, up) = if barrel { (264, 60) } else { (56, 54) };
    for i in 0..many {
        let (s, c) = (TAU * (i as f32 + 0.6 * dice.roll()) / many as f32).sin_cos();
        let off = if barrel { 0.0 } else { mix(0.05, 0.20, dice.roll().sqrt()) };
        let (high, r) = if barrel { (0.72, 0.30) } else { (dice.between(0.38, 1.0), dice.between(0.050, 0.078)) };
        let sunk = if barrel { 0.34 } else { 0.06 };
        let high = if barrel { high + sunk } else { high };
        let (foot, bend, k) = ([off * c, off * s, -sunk], if barrel { 0.0 } else { dice.between(0.08, 0.34) }, dice.roll() * TAU);
        let (first, from) = (shape.len(), shape.order.len());
        // The lip and the way down within, each as (up, out, open).
        let lip = [(1.010, 0.985, 0.98), (1.014, 0.95, 0.95), (1.012, 0.90, 0.88), (1.002, 0.855, 0.74), (0.985, 0.82, 0.60), (0.955, 0.79, 0.46), (0.90, 0.76, 0.30), (0.82, 0.73, 0.18), (0.70, 0.69, 0.09), (0.52, 0.56, 0.03)];
        let rows = up + lip.len();
        let belly = |t: f32| if barrel { 0.62 + 0.62 * (PI * (0.12 + 0.60 * t)).sin() } else { 0.80 + 0.20 * t + 0.09 * (5.0 * t + k).sin() + 0.05 * (13.0 * t + 2.0 * k).sin() };
        for j in 0..=rows {
            let (t, wide, open, inside) = if j <= up {
                let t = j as f32 / up as f32;
                (t, belly(t), 0.40 + 0.60 * t, 0.0)
            } else {
                let (t, out, open) = lip[j - up - 1];
                (t, belly(1.0) * out, open, step(0.0, 3.0, (j - up) as f32))
            };
            let lean = off * 1.4 * t + bend * t * t * high;
            let at = add(foot, [c * lean, s * lean, high * t]);
            for n in 0..around {
                let a = TAU * n as f32 / around as f32;
                let (sin, cos) = a.sin_cos();
                let v = [cos * 1.4, sin * 1.4, t * high / r * 0.55];
                let ribs = if barrel {
                    // Ribs that split and join on their way up.
                    let w = 22.0 * a + 1.6 * (3.0 * t + k).sin() + 1.8 * lumps(times(v, 0.9), seed + 2);
                    (0.085 * w.sin().abs().powf(0.7) + 0.035 * uneven(times(v, 3.0), seed + 5, 3)) * (1.0 - 0.7 * inside)
                } else {
                    0.030 * (3.0 * a + 9.0 * t + k).sin() + 0.075 * uneven(times(v, 1.9), seed + i as u32, 3) * (1.0 - 0.5 * inside)
                };
                let wide = r * wide * (1.0 + ribs + 0.05 * (2.0 * a + k).sin());
                let edge = if j > up.saturating_sub(3) { 0.012 * lumps(times([cos, sin, k], 4.0), seed + 8) } else { 0.0 };
                let deep = if barrel { 0.55 + 5.0 * ribs.max(0.0) } else { 1.0 };
                shape.point(add(at, [wide * cos, wide * sin, edge]), [cos, sin, 0.0], [(open * deep).clamp(0.0, 1.0), SPONGE, inside * step(0.80, 0.30, open), 0.6 * step(0.86, 1.0, t) * open]);
            }
        }
        let n = around as u32;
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

/// The rock all this grows on: bored, ledged and knobbed.
fn rock(seed: u32, flat: f32) -> Shape {
    let mut shape = Shape::default();
    let holes = |v: V3| step(0.30, 0.62, lumps(times(v, 5.3), seed + 5)).max(0.8 * step(0.40, 0.66, lumps(times(v, 10.7), seed + 15)));
    let swell = |v: V3, _: f32| {
        let coarse = uneven(times(v, 1.5), seed, 3);
        let knobs = 1.0 - (2.0 * lumps(times(v, 4.6), seed + 9)).abs().min(1.0);
        let small = 1.0 - (2.0 * lumps(times(v, 13.0), seed + 19)).abs().min(1.0);
        // Worn in layers.
        let ledge = 0.05 * ((v[2] * 5.0 + 1.6 * uneven(times(v, 2.0), seed + 3, 2)) * TAU).sin();
        1.0 + 0.62 * coarse + 0.10 * knobs + 0.045 * small - 0.20 * holes(v) + 0.09 * uneven(times(v, 9.0), seed + 7, 4) + ledge
    };
    ball(&mut shape, [0.0; 3], 0.5, (230, 130), swell, |t| [0.30 + 0.70 * t, ROCK, 0.0, 0.0]);
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        let v = unit([p[0], p[1], p[2]]);
        p[6] *= 1.0 - 0.60 * holes(v);
        p[2] = p[2] * flat + 0.10;
    }
    shape
}

/// How far a twig stands out of its leaf, by its number.
fn stands_out(n: usize) -> f32 {
    0.55 * (n as f32 * 2.399_963).sin()
}

/// A sea fan, twig by twig.
fn fan(seed: u32, half: usize) -> Shape {
    let mut dice = Dice::new(seed);
    let mut shape = Shape::default();
    let twigs = colony::twigs(half);
    for (turn, size, off) in [(0.0, 1.0, [0.0, 0.0]), (0.45, 0.50, [0.42, 0.10]), (-0.60, 0.42, [-0.40, -0.12])] {
        let (a, b, c) = (dice.roll() * TAU, dice.between(0.05, 0.11), dice.about(0.12));
        // Where the leaf is bent to, as in colony.rs.
        let place = |[x, z]: [f32; 2]| {
            let t = (z + 0.03) / colony::HIGH;
            [x, b * (3.2 * x + a).sin() * t + c * t * t + 0.16 * x * x + 0.006 * (47.0 * x + 31.0 * z).sin() * t, z]
        };
        let mut leaf = Shape::default();
        // What holds its twigs together shows as a net from afar only.
        for path in twigs.iter().filter(|p| p[0].1 != colony::HELD) {
            let points: Vec<V3> = path.iter().map(|(p, _)| place(*p)).collect();
            let radii: Vec<f32> = path.iter().map(|(_, r)| r * 1.18).collect();
            let far = |t: f32| {
                let i = ((t * (path.len() - 1) as f32) as usize).min(path.len() - 1);
                let p = path[i].0;
                p[0].hypot(p[1]).min(1.0)
            };
            let thick = radii[0] > 0.0055;
            leaf.tube(&points, &radii, if thick { 8 } else { 5 }, |t| [0.55 + 0.45 * far(t), TWIGS, 0.0, far(t)]);
            // Short side twigs, by turns left and right.
            for (n, pair) in path.windows(2).enumerate() {
                let ([x, z], [to_x, to_z]) = (pair[0].0, pair[1].0);
                let (dx, dz) = (to_x - x, to_z - z);
                let step = dx.hypot(dz);
                if step < 1e-4 || dice.roll() < 0.30 {
                    continue;
                }
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let (s, c) = (side * dice.between(0.55, 1.0)).sin_cos();
                let way = [(dx * c - dz * s) / step, (dx * s + dz * c) / step];
                let long = dice.between(0.010, 0.026);
                let on = |t: f32, up: f32| add(place([x + way[0] * long * t + dx / step * up, z + way[1] * long * t + dz / step * up]), [0.0, stands_out(n) * long * t, 0.0]);
                let out = 0.45 + 0.55 * far(n as f32 / path.len() as f32);
                leaf.tube(&[on(0.0, 0.0), on(0.55, 0.001), on(1.0, 0.0035)], &[0.0022, 0.0021, 0.0017], 4, |t| [0.7 + 0.3 * t, TWIGS, 0.0, (out + 0.2 * t).min(1.0)]);
            }
        }
        shape.put(&leaf, [off[0], off[1], 0.0], turn, size);
    }
    limb(&mut shape, &eased(&[[0.0, 0.0, -0.12], [0.0, 0.0, -0.02], [0.0, 0.0, 0.05]], 6), &[0.050, 0.042, 0.034, 0.028, 0.024, 0.021, 0.018], 14, 0.05, |_| [0.45, TWIGS, 0.0, 0.0]);
    shape
}

/// A sea star, flat on the bottom, with rows of knobs.
fn star(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..5 {
        let a = TAU * (i as f32 + dice.about(0.12)) / 5.0;
        let bend = dice.about(0.35);
        let line: Vec<V3> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                let a = a + bend * t * t;
                [0.48 * t * a.cos(), 0.48 * t * a.sin(), 0.060 - 0.035 * t]
            })
            .collect();
        let path = eased(&line, 24);
        let radii: Vec<f32> = (0..=24).map(|k| mix(0.095, 0.040, (k as f32 / 24.0).powf(0.85))).collect();
        limb(&mut shape, &path, &radii, 24, 0.03, |t| [0.85 + 0.15 * t, LOBES, 0.0, 0.15 + 0.25 * t]);
        for k in 1..24 {
            let ahead = unit(sub(path[k], path[k - 1]));
            let side = unit([-ahead[1], ahead[0], 0.0]);
            for (across, high) in [(-0.62_f32, 0.78_f32), (0.0, 1.0), (0.62, 0.78)] {
                let out = add(times(side, across), [0.0, 0.0, high]);
                ball(&mut shape, add(path[k], times(out, radii[k] * 0.93)), radii[k] * 0.16, (7, 5), |_, _| 1.0, |_| [1.0, LOBES, 0.0, 1.0]);
            }
        }
    }
    shape
}

/// A sea urchin with long spines.
fn urchin(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    ball(&mut shape, [0.0, 0.0, 0.14], 0.17, (40, 24), |v, _| 1.0 + 0.03 * (10.0 * v[1].atan2(v[0])).sin(), |t| [0.3 + 0.5 * t, BRANCH, 0.0, 0.0]);
    for i in 0..460 {
        let z = 1.0 - 1.30 * (i as f32 + 0.5) / 460.0;
        let (s, c) = (2.399_963 * i as f32).sin_cos();
        let flat = (1.0 - z * z).sqrt();
        let way = unit([flat * c + dice.about(0.12), flat * s + dice.about(0.12), z + dice.about(0.12)]);
        let from = add([0.0, 0.0, 0.14], times(way, 0.15));
        let long = if i % 3 == 0 { dice.between(0.24, 0.38) } else { dice.between(0.08, 0.20) };
        shape.tube(&[from, add(from, times(way, long * 0.5)), add(from, times(way, long))], &[0.0065, 0.0046, 0.0010], 6, |t| [0.4 + 0.6 * t, BRANCH, 0.0, 0.6 * t]);
    }
    shape
}

/// A feather star: arms that curl up from one point, each like a feather.
fn feathers(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (arms, bits) = (26, 64);
    for i in 0..arms {
        let a = TAU * (i as f32 + dice.about(0.2)) / arms as f32;
        let (s, c) = a.sin_cos();
        let curl = dice.between(1.5, 2.7);
        let (mut at, mut path) = ([0.03 * c, 0.03 * s, 0.05], Vec::new());
        for k in 0..=bits {
            path.push(at);
            let b = curl * (k as f32 / bits as f32).powf(1.4);
            at = add(at, times([c * b.cos(), s * b.cos(), b.sin()], 0.48 / bits as f32));
        }
        let thin: Vec<f32> = (0..=bits).map(|k| 0.0075 * (1.1 - k as f32 / bits as f32)).collect();
        shape.tube(&path, &thin, 6, |t| [0.4 + 0.5 * t, BRANCH, 0.0, 0.3 * t]);
        for k in 1..bits {
            let t = k as f32 / bits as f32;
            let ahead = unit(sub(path[k + 1], path[k]));
            for side in [1.0_f32, -1.0] {
                let way = unit(add([-s * side, c * side, 0.0], times(ahead, 0.55)));
                let long = 0.085 * (PI * (0.10 + 0.86 * t)).sin().max(0.1) * dice.between(0.85, 1.1);
                let droop = times(cross(ahead, way), 0.10 * side);
                let (mid, tip) = (add(path[k], times(add(way, times(droop, 0.4)), long * 0.55)), add(path[k], times(add(way, droop), long)));
                shape.tube(&[path[k], mid, tip], &[0.0024, 0.0019, 0.0007], 3, |t| [0.6 + 0.4 * t, BRANCH, 0.0, 0.25 + 0.75 * t]);
            }
        }
    }
    shape
}

/// Turf: threads of weed, no longer than a finger.
fn tuft(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..130 {
        let off = ((i as f32 + 0.5) / 130.0).sqrt();
        let (s, c) = (2.399_963 * i as f32).sin_cos();
        let mut at = [0.42 * off * c, 0.42 * off * s, -0.06];
        let mut way = unit([c * off * 0.9 + dice.about(0.5), s * off * 0.9 + dice.about(0.5), 1.0]);
        let mut path = vec![at];
        let long = dice.between(0.25, 0.85) * (1.0 - 0.4 * off) / 4.0;
        for _ in 0..4 {
            way = unit(add(way, [dice.about(0.4), dice.about(0.4), -0.05]));
            at = add(at, times(way, long));
            path.push(at);
        }
        shape.tube(&path, &[0.012, 0.014, 0.013, 0.010, 0.004], 4, |t| [0.15 + 0.85 * t, TURF, 0.0, t * t]);
    }
    shape
}

/// A weed of round blades, one on the other.
fn blades(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..16 {
        let (s, c) = (2.4 * i as f32 + dice.about(0.4)).sin_cos();
        let mut at = [0.08 * c, 0.08 * s, -0.05];
        let mut way = unit([c * 0.6 + dice.about(0.4), s * 0.6 + dice.about(0.4), 1.0]);
        let count = 4 + (dice.roll() * 4.0) as usize;
        for k in 0..count {
            let r = mix(0.075, 0.055, k as f32 / count as f32) * dice.between(0.85, 1.15);
            let (side, other) = across(way);
            let turn = dice.roll() * TAU;
            let flat = add(times(side, turn.cos()), times(other, turn.sin()));
            let thin = cross(way, flat);
            let mid = add(at, times(way, r * 0.95));
            let first = shape.len() as u32;
            let t = 0.25 + 0.75 * k as f32 / count as f32;
            for (front, face) in [(0.012_f32, 1.0_f32), (-0.012, -1.0)] {
                shape.point(add(mid, times(thin, front)), times(thin, face), [t, TURF, 0.0, 0.1]);
                for n in 0..14 {
                    let (s, c) = (TAU * n as f32 / 14.0).sin_cos();
                    let edge = add(mid, add(times(flat, r * 1.12 * c), times(way, r * s)));
                    shape.point(add(edge, times(thin, front * 0.4)), unit(add(times(thin, face), times(sub(edge, mid), 6.0))), [t, TURF, 0.0, 0.55]);
                }
            }
            for n in 0..14 {
                let next = (n + 1) % 14;
                shape.face(first, first + 1 + next, first + 1 + n);
                shape.face(first + 15, first + 16 + n, first + 16 + next);
                shape.quad(first + 1 + n, first + 1 + next, first + 16 + next, first + 16 + n);
            }
            at = add(mid, times(way, r * 0.90));
            way = unit(add(way, [dice.about(0.7), dice.about(0.7), 0.15]));
        }
    }
    shape
}

/// Bits of dead coral, as they lie about in the sand.
fn rubble(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..9 {
        let (s, c) = (2.4 * i as f32 + dice.about(0.6)).sin_cos();
        let off = 0.45 * ((i as f32 + 0.3) / 9.0).sqrt();
        let at = [off * c, off * s, dice.between(0.0, 0.05)];
        let turn = dice.roll() * TAU;
        let way = unit([turn.cos(), turn.sin(), dice.about(0.35)]);
        if i % 3 == 2 {
            let k = seed + i as u32;
            ball(&mut shape, at, dice.between(0.05, 0.11), (18, 11), |v, _| 0.85 + 0.35 * uneven(times(v, 2.2), k, 3), |t| [0.45 + 0.55 * t, ROCK, 0.0, 0.55]);
            continue;
        }
        let long = dice.between(0.09, 0.24);
        let r = dice.between(0.018, 0.034);
        let path = eased(&[sub(at, times(way, long * 0.5)), add(at, [dice.about(0.03), dice.about(0.03), 0.01]), add(at, times(way, long * 0.5))], 6);
        limb(&mut shape, &path, &[r * 0.8, r, r * 1.05, r, r * 0.95, r * 0.9, r * 0.7], 10, 0.10, |_| [0.85, ROCK, 0.0, 0.75]);
        if dice.roll() > 0.4 {
            let side = unit(add(way, [dice.about(1.6), dice.about(1.6), 0.3]));
            limb(&mut shape, &[path[3], add(path[3], times(side, long * 0.22)), add(path[3], times(side, long * 0.42))], &[r * 0.8, r * 0.75, r * 0.55], 8, 0.10, |_| [0.85, ROCK, 0.0, 0.75]);
        }
    }
    shape
}

/// All of them, those of colony.rs first and in its order. What is as good
/// there is taken from there.
pub(super) fn kinds() -> Vec<Kind> {
    let mut all = colony::kinds(true);
    std::thread::scope(|s| {
        let jobs: Vec<(usize, std::thread::ScopedJoinHandle<Shape>)> = vec![
            (0, s.spawn(|| staghorn(3, 13, 0.0185))),
            (1, s.spawn(|| staghorn(14, 17, 0.0145))),
            (colony::TABLE, s.spawn(|| table(6, 1))),
            (colony::TABLES, s.spawn(|| table(7, 3))),
            (colony::BRAIN, s.spawn(|| brain(8, 0.80, (460, 230), Furrows::get()))),
            (colony::KNOBS, s.spawn(|| head(5, 0.76, 34, LOBES))),
            (colony::CUSHION, s.spawn(|| cushion(9, 120, (0.36, 0.32), 0.023))),
            (colony::CUSHION + 1, s.spawn(|| head(12, 0.74, 0, STARS))),
            (colony::ROSE, s.spawn(|| rose(10, 15))),
            (colony::TREE, s.spawn(|| tree(23))),
            (colony::LEATHER, s.spawn(|| leather(24))),
            (colony::LEATHER + 1, s.spawn(|| swaying(11, 80, (0.24, 0.24, 0.011), true))),
            (colony::PIPES, s.spawn(|| pipes(34, 6))),
            (colony::BARREL, s.spawn(|| pipes(35, 1))),
            (colony::ANEMONE, s.spawn(|| swaying(36, 330, (0.36, 0.30, 0.0125), false))),
            (colony::FAN_A, s.spawn(|| fan(41, 0))),
            (colony::FAN_B, s.spawn(|| fan(42, 1))),
            (colony::ROCKS, s.spawn(|| rock(21, 0.62))),
            (colony::ROCKS + 1, s.spawn(|| rock(22, 0.70))),
            (colony::STAR, s.spawn(|| star(25))),
            (colony::URCHIN, s.spawn(|| urchin(26))),
            (colony::FEATHERS, s.spawn(|| feathers(27))),
        ];
        for (kind, job) in jobs {
            all[kind].shape = job.join().expect("a coral");
        }
    });
    for kind in &mut all {
        kind.measure();
    }
    all.push(Kind::of(tuft(51), 1.0, 1.0, (0.10, 0.22), &[colony::GREEN, colony::TAN, colony::RED]));
    all.push(Kind::of(blades(52), 0.5, 1.0, (0.18, 0.36), &[colony::GREEN]));
    all.push(Kind::of(rubble(53), 0.0, 1.0, (0.25, 0.60), &[colony::STONE]));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_near_by_is_whole() {
        let kinds = kinds();
        assert_eq!(kinds.len(), ALL);
        let mut all = 0;
        for (n, kind) in kinds.iter().enumerate() {
            let shape = &kind.shape;
            all += shape.order.len() / 3;
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            assert!(kind.reach < 1.15 && kind.high < 1.25, "{n}: {} {}", kind.reach, kind.high);
            // Only the outer side of most is drawn. Within a cup the faces look
            // in, and the points they share do not.
            let points = shape.points.as_chunks::<POINT>().0;
            let outward = shape.order.as_chunks::<3>().0.iter().filter(|f| {
                let [a, b, c] = f.map(|i| points[i as usize]);
                let at = |p: [f32; POINT]| [p[0], p[1], p[2]];
                let faces: V3 = std::array::from_fn(|k| a[k + 3] + b[k + 3] + c[k + 3]);
                dot(cross(sub(at(b), at(a)), sub(at(c), at(a))), faces) >= 0.0
            });
            assert!(outward.count() * 3 > shape.order.len() / 3 * 2, "{n} is laid inside out");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()) && (0.0..=1.0).contains(&p[6]) && (0.0..=1.0).contains(&p[9]), "{n}: {p:?}");
                assert!((dot([p[3], p[4], p[5]], [p[3], p[4], p[5]]) - 1.0).abs() < 0.1, "{n}: {p:?}");
            }
        }
        // As many as a card can hold a tree of, and no more.
        assert!((1_000_000..6_000_000).contains(&all), "{all}");
    }
}
