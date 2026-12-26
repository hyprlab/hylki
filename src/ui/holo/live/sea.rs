//! What else lives in the reef: the soft and the flat, about 1 long and with
//! their nose toward +x.

use std::f32::consts::PI;

use super::shape::{add, on, sub, times, Curve, Shape, V3};
use super::swimmers::{BODY, EYE, FIN, LIMB, SKIN, TAIL};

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
pub(super) fn manta(grain: usize) -> Shape {
    // From its middle out to a tip: the front edge, the back one, and how
    // thick it is.
    const FRONT: &Curve = &[(0.0, 0.250), (0.13, 0.245), (0.19, 0.225), (0.32, 0.170), (0.52, 0.070), (0.72, -0.050), (0.88, -0.165), (1.0, -0.275)];
    const BACK: &Curve = &[(0.0, -0.265), (0.10, -0.250), (0.24, -0.205), (0.42, -0.165), (0.62, -0.170), (0.82, -0.215), (1.0, -0.278)];
    const THICK: &Curve = &[(0.0, 0.092), (0.12, 0.085), (0.26, 0.052), (0.50, 0.024), (0.80, 0.009), (1.0, 0.001)];
    let mut shape = Shape::default();
    for under in [1.0_f32, -1.0] {
        let (first, from) = (shape.len(), shape.order.len());
        let mut half = Shape::sheet(60 * grain + 1, 20 * grain + 1, |s, t| {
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
    shape.tube(&tail, &thin, 8 * grain, |_| [TAIL, 0.0, 0.0, 0.0]);
    shape
}

/// A reef squid, the tip of its mantle ahead and its arms behind: that is how
/// it goes when it is in a hurry.
pub(super) fn squid(grain: usize) -> Shape {
    const MANTLE: &Curve = &[(0.0, 0.0), (0.03, 0.017), (0.10, 0.038), (0.25, 0.068), (0.48, 0.088), (0.75, 0.090), (0.95, 0.080), (1.0, 0.070)];
    const HEAD: &Curve = &[(0.0, 0.050), (0.30, 0.056), (0.60, 0.058), (0.85, 0.046), (1.0, 0.020)];
    let mut shape = Shape::default();
    let ring = |x: f32, r: f32, a: f32| [x, r * a.cos(), 0.90 * r * a.sin()];
    shape.loft((30 * grain, 20 * grain), |t, a| ring(0.5 - 0.53 * t, on(MANTLE, t), a), |t, a| [BODY, t, 0.0, a.sin()]);
    shape.loft((10 * grain, 16 * grain), |t, a| ring(0.02 - 0.17 * t, on(HEAD, t), a), |t, a| [SKIN, t, 0.0, a.sin()]);
    for side in [1.0_f32, -1.0] {
        // The fins run down nearly all of it.
        fin(&mut shape, FIN, |s| [0.485 - 0.485 * s, side * 0.93 * on(MANTLE, 0.028 + 0.915 * s), 0.012], |s| {
            let out = (PI * s.powf(1.25)).sin().max(0.0).powf(0.75);
            [0.485 - 0.500 * s - 0.012 * out, side * (0.93 * on(MANTLE, 0.028 + 0.915 * s) + 0.105 * out), 0.016]
        });
        let eye = Shape::sheet(12 * grain + 1, 6 * grain + 1, |s, k| {
            let ((sin, cos), (deep, wide)) = ((2.0 * PI * s).sin_cos(), (k * PI * 0.5).sin_cos());
            let n = [cos * deep, side * wide, sin * deep];
            (add([-0.082, side * 0.040, 0.004], times(n, 0.030)), n, [EYE, sin * deep, cos * deep, deep])
        });
        shape.put(&eye, [0.0; 3], 0.0, 1.0);
    }
    for arm in 0..10 {
        // Eight short ones around the mouth, and the two it catches with.
        let long = arm >= 8;
        let round = if long { PI * (arm as f32 - 8.0) } else { (arm as f32 + 0.5) * PI / 4.0 };
        let (s, c) = round.sin_cos();
        let reach = if long { 0.375 } else { 0.235 + 0.045 * (arm as f32 * 2.2).sin() };
        let rows = 14 * grain;
        let path: Vec<V3> = (0..=rows)
            .map(|i| {
                let t = i as f32 / rows as f32;
                let out = 0.026 + 0.016 * (PI * t).sin() - 0.014 * t;
                [-0.125 - reach * t, c * out, s * out - 0.030 * t * t]
            })
            .collect();
        let thick: Vec<f32> = (0..=rows)
            .map(|i| {
                let t = i as f32 / rows as f32;
                if long { 0.0065 - 0.002 * t + 0.0085 * super::shape::step(0.72, 0.86, t) * super::shape::step(1.04, 0.90, t) } else { 0.0155 * (1.0 - t).powf(0.8) + 0.0012 }
            })
            .collect();
        shape.tube(&path, &thick, 8 * grain, |t| [LIMB, t, arm as f32, if long { 1.0 } else { 0.0 }]);
    }
    shape
}

/// The parts of a jellyfish, for the shader, which bends them all: nothing
/// of it keeps its shape. The other three of a point's four are how far round
/// it is, how far down, and what else there is to say.
const BELL: f32 = 0.0;
/// The bell's lining, a little way in.
const LINING: f32 = 1.0;
const THREAD: f32 = 2.0;
const FRILL: f32 = 3.0;

/// How many threads hang from its edge, and how many frilled arms from its
/// mouth.
const THREADS: usize = 24;
const ARMS: usize = 4;

/// A jellyfish that swims toward +z. Inside comes first: one sees through it.
pub(super) fn jelly(grain: usize) -> Shape {
    let mut shape = Shape::default();
    for arm in 0..ARMS {
        let round = (arm as f32 + 0.4) / ARMS as f32;
        // Two frills to an arm, across each other.
        for fold in [-1.0_f32, 1.0] {
            let frill = Shape::sheet(6 * grain + 1, 96 * grain, |s, t| ([s - 0.5, 0.0, -t], [0.0, 1.0, 0.0], [FRILL, round, t, (2.0 * s - 1.0) + 4.0 * fold]));
            shape.put(&frill, [0.0; 3], 0.0, 1.0);
        }
    }
    for i in 0..THREADS {
        // Flat bands: they are too thin for one to see that.
        let uneven = ((i * 7) % THREADS) as f32 / THREADS as f32;
        let round = (i as f32 + 0.2 + 0.6 * uneven) / THREADS as f32;
        let long = 0.42 + 0.78 * uneven;
        let thread = Shape::sheet(2, 52 * grain, |s, t| ([s - 0.5, 0.0, -t], [0.0, 1.0, 0.0], [THREAD, round, t, (2.0 * s - 1.0) * long]));
        shape.put(&thread, [0.0; 3], 0.0, 1.0);
    }
    for part in [LINING, BELL] {
        shape.put(&Shape::sheet(96 * grain + 1, 26 * grain, |s, t| ([0.0, 0.0, 1.0 - t], [0.0, 0.0, 1.0], [part, s, t, 0.0])), [0.0; 3], 0.0, 1.0);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn what_lives_there_is_whole() {
        let all = [manta(1), squid(1), jelly(1)];
        for (n, shape) in all.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n} {p:?}");
            }
        }
    }
}
