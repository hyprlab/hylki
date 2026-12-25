//! What flowers in the meadow, and the seed heads of its grasses.

use std::f32::consts::{PI, TAU};

use super::plants::ball;
use super::shape::{add, mix, unit, Dice, Shape, V3};

/// What a point belongs to, for the shader: the first of its four. Then how
/// far out it is on that, how far up the plant, and a shade of its own.
const GREEN: f32 = 0.0;
const PETAL: f32 = 1.0;
const HEART: f32 = 2.0;
const SEED: f32 = 3.0;

/// One plant put together: `high` to where its head sits.
struct Plant {
    shape: Shape,
    dice: Dice,
    high: f32,
    near: bool,
}

impl Plant {
    fn new(seed: u32, high: f32, near: bool) -> Self {
        Self { shape: Shape::default(), dice: Dice::new(seed), high, near }
    }

    /// A stem from the ground, or from another, to where it ends.
    fn stem(&mut self, from: V3, to: V3, r: f32) {
        let high = self.high;
        let mid = add([0.5 * (from[0] + to[0]), 0.5 * (from[1] + to[1]), 0.55 * from[2] + 0.45 * to[2]], [0.04 * high * (to[1] - from[1]), 0.0, 0.0]);
        let (a, b) = (from[2] / high, to[2] / high);
        self.shape.tube(&[from, mid, to], &[r, r * 0.9, r * 0.7], if self.near { 4 } else { 3 }, |t| [GREEN, 0.5, mix(a, b, t).clamp(0.0, 1.0), 0.4]);
    }

    /// A leaf from `at` on the stem, `long` and `wide`.
    fn leaf(&mut self, at: V3, turn: f32, up: f32, long: f32, wide: f32) {
        let (s, c) = turn.sin_cos();
        let high = self.high;
        let mut last = [0; 2];
        let steps = if self.near { 4 } else { 2 };
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let (out, z) = (long * t * up.cos(), long * (t * up.sin() - 0.55 * t * t));
            let half = wide * 0.5 * (PI * (0.08 + 0.92 * t)).sin().max(0.02);
            let mid = [at[0] + c * out, at[1] + s * out, (at[2] + z).max(0.0)];
            let n = unit([-c * 0.4, -s * 0.4, 1.0]);
            let row = [-half, half].map(|w| self.shape.point([mid[0] - s * w, mid[1] + c * w, mid[2] + 0.2 * w.abs()], n, [GREEN, t, (mid[2] / high).clamp(0.0, 1.0), 0.6]));
            if k > 0 {
                self.shape.quad(last[0], last[1], row[1], row[0]);
            }
            last = row;
        }
    }

    /// A ring of petals about `at`, that open so far: `cup` 0 is flat.
    fn petals(&mut self, at: V3, count: usize, reach: f32, cup: f32, wide: f32, ruffled: f32) {
        let turn = self.dice.roll() * TAU;
        for i in 0..count {
            let a = turn + TAU * i as f32 / count as f32 + self.dice.about(0.05);
            let (s, c) = a.sin_cos();
            let (tone, lift) = (self.dice.roll(), cup + self.dice.about(0.10));
            let half = PI / count as f32 * wide;
            let rows: &[(f32, f32)] = if self.near { &[(0.14, 0.45), (0.55, 0.95), (0.86, 0.90), (1.0, 0.34)] } else { &[(0.1, 0.6), (1.0, 0.8)] };
            let mut last = [0; 2];
            for (k, (r, w)) in rows.iter().enumerate() {
                let z = reach * lift * r.powf(1.5) + reach * ruffled * self.dice.about(1.0) * r;
                let w = reach * r * half * w;
                let n = unit([-c * lift, -s * lift, 1.0]);
                let row = [-w, w].map(|w| self.shape.point([at[0] + c * reach * r * (1.0 - 0.3 * lift.abs()) - s * w, at[1] + s * reach * r * (1.0 - 0.3 * lift.abs()) + c * w, at[2] + z], n, [PETAL, *r, 1.0, tone]));
                if k > 0 {
                    self.shape.quad(last[0], last[1], row[1], row[0]);
                }
                last = row;
            }
        }
    }

    fn knob(&mut self, at: V3, r: f32, flat: f32, part: f32) {
        let first = self.shape.len();
        let cells = if self.near { (8, 5) } else { (5, 3) };
        ball(&mut self.shape, at, r, cells, |_, _| 1.0, |t| [part, 1.0 - t, 1.0, 0.5]);
        for p in self.shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
            p[2] = at[2] + (p[2] - at[2]) * flat;
        }
    }
}

fn daisy(near: bool) -> Shape {
    let mut p = Plant::new(1, 0.44, near);
    let head = [0.012, 0.006, 0.44];
    p.stem([0.0; 3], head, 0.0022);
    if near {
        for k in 0..5 {
            let t = 0.07 + 0.06 * k as f32;
            p.leaf([0.0, 0.0, t], 2.4 * k as f32, 0.9, 0.07, 0.014);
        }
    }
    p.petals(head, if near { 17 } else { 7 }, 0.027, 0.05, 0.92, 0.03);
    p.knob(add(head, [0.0, 0.0, 0.002]), 0.0088, 0.55, HEART);
    p.shape
}

fn buttercup(near: bool) -> Shape {
    let mut p = Plant::new(2, 0.40, near);
    let fork = [0.004, 0.0, 0.22];
    p.stem([0.0; 3], fork, 0.0020);
    for (k, end) in [[0.01, 0.01, 0.40], [0.06, -0.03, 0.36], [-0.05, 0.05, 0.33]].into_iter().enumerate() {
        if near || k < 2 {
            p.stem(fork, end, 0.0014);
            p.petals(end, 5, 0.0145, 0.52, 1.15, 0.05);
            p.knob(add(end, [0.0, 0.0, 0.004]), 0.0042, 0.8, HEART);
        }
    }
    if near {
        for k in 0..4 {
            p.leaf([0.0, 0.0, 0.05 + 0.05 * k as f32], 1.7 * k as f32, 0.7, 0.075, 0.030);
        }
    }
    p.shape
}

fn poppy(near: bool) -> Shape {
    let mut p = Plant::new(3, 0.50, near);
    let head = [0.02, -0.01, 0.50];
    p.stem([0.0; 3], head, 0.0022);
    // Broad petals over others.
    p.petals(head, 4, 0.037, 0.50, 1.10, 0.10);
    p.petals(add(head, [0.0, 0.0, 0.003]), 3, 0.030, 0.72, 1.05, 0.12);
    p.knob(add(head, [0.0, 0.0, 0.008]), 0.0085, 1.0, HEART);
    if near {
        // A bud that still hangs, and leaves in tatters.
        p.stem([0.0; 3], [-0.07, 0.04, 0.38], 0.0016);
        p.knob([-0.076, 0.044, 0.365], 0.011, 1.6, GREEN);
        for k in 0..6 {
            p.leaf([0.0, 0.0, 0.04 + 0.045 * k as f32], 2.2 * k as f32, 0.8, 0.10, 0.016);
        }
    }
    p.shape
}

fn cornflower(near: bool) -> Shape {
    let mut p = Plant::new(4, 0.52, near);
    let head = [-0.01, 0.012, 0.52];
    p.stem([0.0; 3], head, 0.0018);
    p.knob(add(head, [0.0, 0.0, -0.009]), 0.0085, 1.3, GREEN);
    p.petals(head, if near { 9 } else { 6 }, 0.024, 0.32, 0.70, 0.10);
    p.petals(head, if near { 8 } else { 4 }, 0.013, 1.0, 0.75, 0.10);
    if near {
        p.stem([0.0, 0.0, 0.18], [0.09, 0.03, 0.42], 0.0014);
        p.petals([0.09, 0.03, 0.42], 8, 0.020, 0.45, 0.70, 0.10);
        for k in 0..5 {
            p.leaf([0.0, 0.0, 0.06 + 0.07 * k as f32], 2.4 * k as f32, 1.0, 0.09, 0.007);
        }
    }
    p.shape
}

fn clover(near: bool) -> Shape {
    let mut p = Plant::new(5, 0.24, near);
    for end in [[0.0, 0.0, 0.24], [0.07, 0.04, 0.19]] {
        p.stem([0.0; 3], end, 0.0016);
        // A ball of small lips.
        for (k, (r, up)) in [(0.0115, -0.004), (0.0125, 0.001), (0.0095, 0.006)].into_iter().enumerate() {
            p.petals(add(end, [0.0, 0.0, up]), if near { 9 } else { 5 }, r, 0.55 + 0.45 * k as f32, 0.75, 0.12);
        }
        for k in 0..3 {
            // Its leaf is in three.
            let turn = TAU * k as f32 / 3.0;
            p.leaf([end[0] * 0.8, end[1] * 0.8, end[2] - 0.04], turn, 0.35, 0.030, 0.019);
            if near {
                p.leaf([end[0] * 0.3 - 0.03, end[1] * 0.3, 0.10], turn + 0.5, 0.35, 0.034, 0.022);
            }
        }
    }
    p.shape
}

/// Cow parsley: white umbels on spokes.
fn parsley(near: bool) -> Shape {
    let mut p = Plant::new(6, 0.78, near);
    let top = [0.02, 0.01, 0.66];
    p.stem([0.0; 3], top, 0.0034);
    for (from, end, wide) in [(top, [0.02, 0.01, 0.78], 0.060), ([0.012, 0.006, 0.42], [0.16, 0.05, 0.68], 0.045), ([0.010, 0.005, 0.34], [-0.12, 0.10, 0.61], 0.042)] {
        p.stem(from, end, 0.0018);
        let spokes = if near { 11 } else { 5 };
        for k in 0..spokes {
            let r = wide * ((k as f32 + 0.5) / spokes as f32).sqrt();
            let (s, c) = (2.4 * k as f32).sin_cos();
            let tip = [end[0] + r * c, end[1] + r * s, end[2] + 0.045 - 5.0 * r * r];
            if near {
                p.stem(end, tip, 0.0007);
            }
            p.petals(tip, if near { 6 } else { 3 }, if near { 0.0125 } else { 0.022 }, 0.08, 0.80, 0.10);
        }
    }
    for k in 0..if near { 7 } else { 2 } {
        p.leaf([0.0, 0.0, 0.08 + 0.05 * k as f32], 2.4 * k as f32, 0.6, 0.15, 0.036);
    }
    p.shape
}

/// Sage: a spike of small lips.
fn sage(near: bool) -> Shape {
    let mut p = Plant::new(7, 0.56, near);
    let top = [0.015, 0.0, 0.56];
    p.stem([0.0; 3], top, 0.0024);
    let whorls = if near { 11 } else { 5 };
    for k in 0..whorls {
        let t = k as f32 / (whorls - 1) as f32;
        let at = [0.015 * t, 0.0, mix(0.29, 0.555, t)];
        p.petals(at, if near { 6 } else { 4 }, mix(0.024, 0.009, t) * if near { 1.0 } else { 1.25 }, 0.55, 0.55, 0.12);
    }
    for k in 0..if near { 6 } else { 2 } {
        p.leaf([0.0, 0.0, 0.03 + 0.035 * k as f32], 2.4 * k as f32, 0.6, 0.10, 0.030);
    }
    p.shape
}

/// A grass gone to seed: a stalk over the others, and what hangs off it.
fn seeds(seed: u32, high: f32, open: f32, near: bool) -> Shape {
    let mut p = Plant::new(seed, high, near);
    let top = [0.05 * high, 0.0, high];
    p.stem([0.0; 3], top, 0.0012);
    let count = if near { 26 } else { 9 };
    for k in 0..count {
        let t = k as f32 / count as f32;
        let (s, c) = (2.399 * k as f32).sin_cos();
        let out = open * (1.0 - 0.75 * t) * p.dice.between(0.5, 1.1);
        let at = [0.05 * high * mix(0.62, 1.0, t), 0.0, high * mix(0.70, 1.0, t)];
        let (long, wide) = if near { (0.017, 0.0034) } else { (0.040, 0.008) };
        let end = [at[0] + out * c, at[1] + out * s, at[2] + 0.5 * out + 0.25 * long];
        let n = unit([c, s, 0.4]);
        let tone = p.dice.roll();
        let mut put = |x: f32, y: f32, z: f32, r: f32| p.shape.point([x, y, z], n, [SEED, r, (z / high).min(1.0), tone]);
        let a = put(at[0] + 0.6 * out * c, at[1] + 0.6 * out * s, at[2] + 0.2 * out, 0.0);
        let b = put(end[0] - s * wide, end[1] + c * wide, end[2], 0.6);
        let d = put(end[0] + s * wide, end[1] - c * wide, end[2], 0.6);
        let e = put(end[0] + 0.4 * long * c, end[1] + 0.4 * long * s, end[2] + long * 0.8, 1.0);
        p.shape.quad(a, b, e, d);
    }
    if near {
        p.leaf([0.0, 0.0, 0.25 * high], 1.0, 1.1, 0.16, 0.005);
        p.leaf([0.0, 0.0, 0.45 * high], 4.0, 1.1, 0.13, 0.004);
    }
    p.shape
}

/// Broad leaves flat on the ground, as plantain has.
fn rosette(near: bool) -> Shape {
    let mut p = Plant::new(9, 0.30, near);
    for k in 0..if near { 9 } else { 4 } {
        let (up, long) = (p.dice.between(0.45, 1.0), p.dice.between(0.12, 0.20));
        p.leaf([0.0; 3], 2.4 * k as f32, up, long, long * 0.42);
    }
    p.shape
}

pub(super) const KINDS: usize = 10;

/// One of each kind, in the order the shader knows them in: for near by, or
/// for where only their color tells.
pub(super) fn flowers(near: bool) -> [Shape; KINDS] {
    [daisy(near), buttercup(near), poppy(near), cornflower(near), clover(near), parsley(near), sage(near), seeds(10, 0.62, 0.055, near), seeds(11, 0.72, 0.012, near), rosette(near)]
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn every_flower_is_whole_and_simpler_far_off() {
        for (n, (near, far)) in flowers(true).iter().zip(&flowers(false)).enumerate() {
            assert!(far.order.len() * 2 < near.order.len(), "{n}");
            for shape in [near, far] {
                assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
                for p in shape.points.as_chunks::<POINT>().0 {
                    assert!(p.iter().all(|v| v.is_finite()) && p[7..].iter().all(|v| (0.0..=1.0).contains(v)), "{n}: {p:?}");
                    assert!(p[2] < 1.0 && p[0].hypot(p[1]) < 0.3, "{n}: {p:?}");
                }
            }
        }
    }
}
