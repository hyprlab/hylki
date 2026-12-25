//! What else lives in the reef: the soft and the flat, about 1 long and with
//! their nose toward +x, and the corals the lagoon does not have.

use std::f32::consts::{PI, TAU};

use super::plants::ball;
use super::shape::{add, on, sub, times, unit, Curve, Dice, Shape, V3};
use super::swimmers::{BODY, FIN, LIMB, TAIL};

/// A thin fin between two edges, each given by how far along it one is.
fn fin(shape: &mut Shape, part: f32, root: impl Fn(f32) -> V3, edge: impl Fn(f32) -> V3) {
    let (first, from) = (shape.len(), shape.order.len());
    const ALONG: usize = 28;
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

/// A manta: wings that end in a point swept back, two horns before its mouth
/// and a thin tail.
pub(super) fn manta() -> Shape {
    // From its middle out to a tip: the front edge, the back one, and how
    // thick it is.
    const FRONT: &Curve = &[(0.0, 0.250), (0.13, 0.245), (0.19, 0.225), (0.32, 0.170), (0.52, 0.070), (0.72, -0.050), (0.88, -0.165), (1.0, -0.275)];
    const BACK: &Curve = &[(0.0, -0.265), (0.10, -0.250), (0.24, -0.205), (0.42, -0.165), (0.62, -0.170), (0.82, -0.215), (1.0, -0.278)];
    const THICK: &Curve = &[(0.0, 0.092), (0.12, 0.085), (0.26, 0.052), (0.50, 0.024), (0.80, 0.009), (1.0, 0.001)];
    let mut shape = Shape::default();
    for under in [1.0_f32, -1.0] {
        let (first, from) = (shape.len(), shape.order.len());
        let mut half = Shape::sheet(61, 21, |s, t| {
            // Closer together toward the tips.
            let v = s * 2.0 - 1.0;
            let y = v.signum() * (1.0 - (1.0 - v.abs()).powf(1.35));
            let out = y.abs();
            let (nose, back) = (on(FRONT, out), on(BACK, out));
            // Blunt in front, thin behind, and flatter below than above.
            let swell = (PI * t.powf(0.62)).sin().max(0.0).powf(0.62);
            let high = on(THICK, out) * swell * if under > 0.0 { 1.0 } else { 0.62 };
            ([nose + (back - nose) * t, y * 0.86, under * high], [0.0, 0.0, under], [BODY, y, t, out])
        });
        if under < 0.0 {
            half.order.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
        }
        shape.put(&half, [0.0; 3], 0.0, 1.0);
        shape.smooth_from(first, from);
    }
    for side in [1.0_f32, -1.0] {
        // They roll inward on their way down and forward.
        fin(&mut shape, FIN, |s| [0.235 - 0.035 * s, side * (0.105 + 0.060 * s), 0.010 - 0.02 * s], |s| {
            let v = s - 0.5;
            [0.395 - 0.22 * v * v - 0.02 * s, side * (0.100 + 0.022 * s), -0.035 - 0.030 * s]
        });
    }
    // A small fin where the tail begins.
    fin(&mut shape, FIN, |s| [-0.200 - 0.055 * s, 0.0, 0.012 - 0.010 * s], |s| [-0.240 - 0.035 * s, 0.0, 0.040 - 0.022 * s]);
    let tail: Vec<V3> = (0..=12).map(|i| [-0.22 - 0.062 * i as f32, 0.0, 0.0]).collect();
    let thin: Vec<f32> = (0..=12).map(|i| 0.015 * (1.0 - i as f32 / 12.5).powf(1.3) + 0.0012).collect();
    shape.tube(&tail, &thin, 8, |_| [TAIL, 0.0, 0.0, 0.0]);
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
        fin(&mut shape, LIMB, |t| [0.05 * c, 0.05 * s, 0.24 - 1.44 * t], |t| {
            let w = 0.13 * (t * 5.0).min(1.0).sqrt() * (1.0 - 0.80 * t) * (1.0 + 0.30 * (t * 40.0).sin());
            [0.05 * c + w * c, 0.05 * s + w * s, 0.22 - 1.44 * t]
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
        let all = [manta(), jelly(), fan(1), pipes(2, 6), anemone(3)];
        for (n, shape) in all.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n} {p:?}");
            }
        }
    }
}
