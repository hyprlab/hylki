//! What lives in the reef: the animals, each built once with its nose
//! toward +x and about 1 long, and the corals the lagoon does not have.

use std::f32::consts::{PI, TAU};

use super::plants::ball;
use super::shape::{add, sub, times, unit, Dice, Shape, V3};

/// The parts of an animal, for the shader.
const BODY: f32 = 0.0;
const TAIL: f32 = 1.0;
const FIN: f32 = 2.0;
/// What beats: how far out on it a point is goes with it.
const LIMB: f32 = 3.0;

/// A thin fin between two edges, each given by how far along it one is.
fn fin(shape: &mut Shape, part: f32, root: impl Fn(f32) -> V3, edge: impl Fn(f32) -> V3) {
    let (first, from) = (shape.len(), shape.order.len());
    const ALONG: usize = 8;
    const OUT: usize = 4;
    for i in 0..=ALONG {
        let s = i as f32 / ALONG as f32;
        let (a, b) = (root(s), edge(s));
        for k in 0..=OUT {
            let t = k as f32 / OUT as f32;
            shape.point(add(a, times(sub(b, a), t)), [0.0, 1.0, 0.0], [part, s, t, t]);
        }
    }
    let w = OUT as u32 + 1;
    for i in 0..ALONG as u32 {
        for k in 0..OUT as u32 {
            let a = first as u32 + i * w + k;
            shape.quad(a, a + 1, a + w + 1, a + w);
        }
    }
    shape.smooth_from(first, from);
}

/// A body from nose to tail: `size` says how high and how wide it is where.
fn body(shape: &mut Shape, (rings, sides): (usize, usize), long: (f32, f32), size: impl Fn(f32) -> (f32, f32, f32)) {
    let (first, from) = (shape.len(), shape.order.len());
    for i in 0..=rings {
        let t = i as f32 / rings as f32;
        let x = long.0 + (long.1 - long.0) * t;
        let (high, wide, lift) = size(t);
        for k in 0..sides {
            let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
            shape.point([x, wide * c, high * s + lift], [0.0, c, s], [BODY, t, s, 0.0]);
        }
    }
    let n = sides as u32;
    for i in 0..rings as u32 {
        for k in 0..n {
            let (a, b) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
            shape.quad(a, a + n, b + n, b);
        }
    }
    shape.smooth_from(first, from);
}

/// A fish so high and so wide; `fork` is how deep its tail is cut.
pub(super) fn fish(high: f32, wide: f32, fork: f32, tall_fins: f32) -> Shape {
    let mut shape = Shape::default();
    let swell = move |t: f32| (PI * (0.02 + 0.96 * t).powf(0.72)).sin().max(0.0).powf(0.75);
    let back = move |t: f32| high * 0.5 * swell(t).max(0.10 + 0.05 * t);
    body(&mut shape, (18, 12), (0.5, -0.30), |t| (back(t), wide * 0.5 * swell(t).powf(0.9).max(0.04), 0.0));
    let root = back(1.0);
    let spread = high * 0.62 + 0.05;
    fin(
        &mut shape,
        TAIL,
        |s| [-0.29, 0.0, root * (s * 2.0 - 1.0)],
        |s| {
            let v = s * 2.0 - 1.0;
            [-0.50 + fork * (1.0 - v.abs()).powf(1.2) + 0.02, 0.0, spread * v]
        },
    );
    let at = move |x: f32| (0.5 - x) / 0.80;
    for side in [1.0_f32, -1.0] {
        let from = if side > 0.0 { 0.22 } else { 0.02 };
        fin(
            &mut shape,
            FIN,
            move |s| {
                let x = from - (from + 0.26) * s;
                [x, 0.0, side * back(at(x)) * 0.95]
            },
            move |s| {
                let x = from - (from + 0.26) * s;
                [x - 0.07, 0.0, side * (back(at(x)) + tall_fins * (PI * (0.10 + 0.80 * s)).sin().powf(0.6))]
            },
        );
        fin(
            &mut shape,
            FIN,
            move |s| [0.20 - 0.03 * s, side * wide * 0.46, -high * (0.06 + 0.10 * s)],
            move |s| [0.05 - 0.05 * s, side * (wide * 0.5 + 0.07), -high * (0.02 + 0.34 * s)],
        );
    }
    shape
}

/// A small shark, long and gray.
pub(super) fn shark() -> Shape {
    let mut shape = Shape::default();
    let swell = |t: f32| (PI * (0.03 + 0.93 * t).powf(0.66)).sin().max(0.0).powf(0.9);
    body(&mut shape, (26, 14), (0.5, -0.36), |t| (0.078 * swell(t) + 0.010, 0.070 * swell(t) + 0.006, 0.012 * (t - 0.5)));
    // The tail's upper half is the longer.
    fin(&mut shape, TAIL, |s| [-0.35, 0.0, 0.012 * (s * 2.0 - 1.0)], |s| {
        let v = s * 2.0 - 1.0;
        [-0.42 - 0.12 * v.max(0.0) - 0.02 * v.abs(), 0.0, if v > 0.0 { 0.19 * v } else { 0.10 * v }]
    });
    fin(&mut shape, FIN, |s| [0.12 - 0.13 * s, 0.0, 0.070], |s| [0.02 - 0.05 * s, 0.0, 0.17 - 0.05 * s]);
    fin(&mut shape, FIN, |s| [-0.22 - 0.05 * s, 0.0, 0.028], |s| [-0.27 - 0.03 * s, 0.0, 0.060]);
    for side in [1.0_f32, -1.0] {
        fin(&mut shape, FIN, |s| [0.20 - 0.12 * s, side * 0.055, -0.03], |s| [0.05 - 0.05 * s, side * (0.23 - 0.03 * s), -0.075]);
    }
    shape
}

/// A flipper from `at`, reaching out to a side and back.
fn flipper(shape: &mut Shape, at: V3, reach: V3, wide: f32) {
    let (first, from) = (shape.len(), shape.order.len());
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        let half = wide * 0.5 * (PI * (0.18 + 0.82 * t).powf(0.8)).sin().max(0.0).powf(0.6);
        let bow = [-0.12 * (t * PI).sin() * wide * -2.0, 0.0, 0.0];
        for k in 0..=4 {
            let v = k as f32 / 2.0 - 1.0;
            let p = add(add(at, times(reach, t)), add(bow, [half * v, 0.0, 0.012 * (1.0 - v * v)]));
            shape.point(p, [0.0, 0.0, 1.0], [LIMB, v, t, t * (reach[1] * reach[1] + reach[0] * reach[0]).sqrt()]);
        }
    }
    for i in 0..10 {
        for k in 0..4 {
            let a = first as u32 + i * 5 + k;
            shape.quad(a, a + 1, a + 6, a + 5);
        }
    }
    shape.smooth_from(first, from);
}

pub(super) fn turtle() -> Shape {
    let mut shape = Shape::default();
    // The shell, then what is beneath it, the head and the tail.
    let first = shape.len();
    ball(&mut shape, [0.0, 0.0, 0.0], 0.5, (36, 20), |_, _| 1.0, |t| [BODY, t, 0.0, 1.0]);
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
        let taper = 1.0 - 0.28 * (-p[0] * 2.0).max(0.0).powi(2);
        (p[7], p[8]) = (p[0] * 2.0, p[1] * 2.0);
        p[1] *= 0.80 * taper;
        p[2] *= if p[2] > 0.0 { 0.42 } else { 0.18 };
    }
    ball(&mut shape, [0.60, 0.0, -0.005], 0.10, (14, 10), |v, _| 1.0 + 0.25 * v[0].max(0.0), |_| [LIMB, 0.0, 0.0, 0.0]);
    shape.tube(&[[0.40, 0.0, -0.03], [0.56, 0.0, -0.01]], &[0.085, 0.07], 10, |_| [LIMB, 0.0, 0.0, 0.0]);
    for side in [1.0_f32, -1.0] {
        flipper(&mut shape, [0.32, side * 0.26, -0.04], [-0.22, side * 0.60, -0.02], 0.21);
        flipper(&mut shape, [-0.36, side * 0.18, -0.04], [-0.26, side * 0.20, -0.01], 0.15);
    }
    shape
}

/// A manta: wings, two horns before its mouth and a thin tail.
pub(super) fn manta() -> Shape {
    let sheet = |under: f32| {
        Shape::sheet(37, 15, move |s, t| {
            let y = s * 2.0 - 1.0;
            let out = y.abs();
            // Swept back, pointed at the tips.
            let nose = 0.30 - 0.40 * out.powf(1.7) - 0.10 * (1.0 - (out * 7.0).min(1.0));
            let back = -0.26 - 0.12 * out.powf(0.8) + 0.13 * (out * 3.0).min(1.0);
            let x = nose + (back - nose) * t;
            let thick = 0.105 * (1.0 - out).powf(1.7) * (PI * (0.04 + 0.92 * t)).sin().max(0.0).powf(0.7);
            ([x, y * 0.82, under * thick], [0.0, 0.0, under], [BODY, y, t, out])
        })
    };
    let mut shape = Shape::default();
    for under in [1.0, -1.0] {
        let (first, from) = (shape.len(), shape.order.len());
        let mut half = sheet(under);
        if under < 0.0 {
            half.order.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
        }
        shape.put(&half, [0.0; 3], 0.0, 1.0);
        shape.smooth_from(first, from);
    }
    for side in [1.0_f32, -1.0] {
        fin(&mut shape, FIN, |s| [0.24, side * (0.10 + 0.05 * s), 0.0], |s| [0.40, side * (0.085 + 0.02 * s), -0.03]);
    }
    let tail: Vec<V3> = (0..=8).map(|i| [-0.24 - 0.085 * i as f32, 0.0, 0.0]).collect();
    shape.tube(&tail, &[0.016, 0.012, 0.009, 0.007, 0.006, 0.005, 0.004, 0.003, 0.002], 6, |_| [TAIL, 0.0, 0.0, 0.0]);
    shape
}

/// A jellyfish: its bell, open below, frilled arms and long threads. It
/// swims upward, so its top is toward +z.
pub(super) fn jelly() -> Shape {
    let mut shape = Shape::sheet(33, 14, |s, t| {
        let (sin, cos) = (TAU * s).sin_cos();
        let a = t * 1.85;
        let edge = 1.0 + 0.05 * (TAU * s * 8.0).cos() * t.powi(4);
        let r = 0.5 * a.sin() * edge;
        ([r * cos, r * sin, 0.42 * a.cos()], unit([a.sin() * cos, a.sin() * sin, a.cos()]), [BODY, s, t, t])
    });
    for i in 0..4 {
        let (s, c) = (TAU * (i as f32 + 0.4) / 4.0).sin_cos();
        fin(&mut shape, LIMB, |t| [0.05 * c, 0.05 * s, 0.05 - 1.25 * t], |t| {
            let w = 0.13 * (1.0 - 0.75 * t) * (1.0 + 0.35 * (t * 40.0).sin());
            [0.05 * c + w * c, 0.05 * s + w * s, 0.03 - 1.25 * t]
        });
    }
    for i in 0..18 {
        let (s, c) = (TAU * i as f32 / 18.0).sin_cos();
        let path: Vec<V3> = (0..=9).map(|k| [0.46 * c, 0.46 * s, -0.10 - 0.17 * k as f32]).collect();
        shape.tube(&path, &[0.0045; 10], 3, |t| [TAIL, i as f32 / 18.0, t, t]);
    }
    shape
}

/// A sea fan: one flat leaf, which the shader makes a net of.
pub(super) fn fan(seed: u32) -> Shape {
    let mut dice = Dice::new(seed);
    let (a, b) = (dice.roll() * TAU, dice.between(0.05, 0.16));
    let mut shape = Shape::sheet(25, 17, |s, t| {
        let v = s * 2.0 - 1.0;
        let way = v * 1.15;
        let long = 1.05 * (1.0 - 0.30 * v * v) * (1.0 + 0.10 * (v * 7.0 + a).sin()) * (0.05 + 0.95 * t);
        ([long * way.sin(), b * (v * 3.0 + a).sin() * t, long * way.cos()], [0.0, -1.0, 0.0], [0.65 + 0.35 * t, 1.0, v, t])
    });
    shape.smooth_from(0, 0);
    shape.tube(&[[0.0, 0.0, -0.1], [0.0, 0.0, 0.12]], &[0.045, 0.030], 7, |_| [0.45, 0.0, 0.0, 0.0]);
    shape
}

/// Sponges like organ pipes, open at the top.
pub(super) fn pipes(seed: u32, many: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..many {
        let (s, c) = (TAU * dice.roll()).sin_cos();
        let off = 0.24 * dice.roll().sqrt();
        let (high, r) = (dice.between(0.35, 1.0), dice.between(0.055, 0.095));
        let foot = [off * c, off * s, -0.05];
        let top = add(foot, [0.22 * c * high, 0.22 * s * high, high]);
        let (first, from) = (shape.len(), shape.order.len());
        // Up on the outside and down again within.
        for i in 0..=11 {
            let (t, wide, dark) = match i {
                0..=7 => (i as f32 / 7.0, 0.80 + 0.28 * i as f32 / 7.0, 1.0),
                8 => (1.0, 0.86, 0.8),
                _ => (1.0 - 0.10 * (i - 8) as f32, 0.74, 0.35 - 0.10 * (i - 9) as f32),
            };
            let at = add(foot, times(sub(top, foot), t));
            for k in 0..14 {
                let (s, c) = (TAU * k as f32 / 14.0).sin_cos();
                let bump = 1.0 + 0.05 * (k as f32 * 2.7 + t * 23.0).sin();
                shape.point(add(at, [r * wide * bump * c, r * wide * bump * s, 0.0]), [c, s, 0.0], [(0.45 + 0.55 * t) * dark, 0.0, 0.0, 0.35 * t * dark]);
            }
        }
        for i in 0..11_u32 {
            for k in 0..14_u32 {
                let (a, b) = (first as u32 + i * 14 + k, first as u32 + i * 14 + (k + 1) % 14);
                shape.quad(a, b, b + 14, a + 14);
            }
        }
        shape.smooth_from(first, from);
    }
    shape
}

/// An anemone: a carpet of fat fingers.
pub(super) fn anemone(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..90 {
        let off = (i as f32 / 90.0).sqrt();
        let (s, c) = (i as f32 * 2.399_96).sin_cos();
        let mut at = [0.36 * off * c, 0.36 * off * s, 0.05 - 0.10 * off * off];
        let mut way = unit([c * off * 0.9, s * off * 0.9, 1.0]);
        let mut path = vec![at];
        for _ in 0..4 {
            way = unit(add(way, [dice.about(0.25), dice.about(0.25), 0.05]));
            at = add(at, times(way, 0.075));
            path.push(at);
        }
        shape.tube(&path, &[0.024, 0.021, 0.019, 0.019, 0.023], 6, |t| [0.35 + 0.65 * t, 0.0, 0.0, 0.25 * t + 0.75 * t.powi(6)]);
    }
    // Something to sit on.
    ball(&mut shape, [0.0, 0.0, -0.10], 0.36, (18, 8), |_, _| 1.0, |_| [0.30, 0.0, 0.0, 0.0]);
    shape
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn what_lives_there_is_whole() {
        let all = [fish(0.4, 0.14, 0.1, 0.05), shark(), turtle(), manta(), jelly(), fan(1), pipes(2, 6), anemone(3)];
        for (n, shape) in all.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n} {p:?}");
            }
        }
    }
}
