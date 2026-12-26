//! The eels: morays that look out of the reef and now and then swim along it,
//! and garden eels that stand in the sand. Each is modeled straight, 1 long
//! with its nose toward +x, and laid along a line after that.

use std::f32::consts::PI;

use super::shape::{add, cross, mix, on, step, times, unit, Curve, Shape, V3};
use super::swimmers::{BODY, EYE, FIN, LIMB};

/// What makes one eel another. All goes from the nose, 0, to the tail, 1.
struct Eel {
    back: &'static Curve,
    belly: &'static Curve,
    half: &'static Curve,
    /// How high the fin down its back stands.
    fin: Option<&'static Curve>,
    /// The lower jaw, as far as it is one: its top is flat.
    jaw: Option<(&'static Curve, &'static Curve)>,
    eye: (f32, f32, f32),
}

const MORAY: Eel = Eel {
    back: &[(0.0, -0.004), (0.008, 0.007), (0.030, 0.015), (0.055, 0.022), (0.085, 0.034), (0.125, 0.045), (0.19, 0.047), (0.5, 0.041), (0.8, 0.024), (1.0, 0.002)],
    belly: &[(0.0, -0.007), (0.008, -0.010), (0.075, -0.011), (0.095, -0.028), (0.13, -0.040), (0.19, -0.044), (0.5, -0.040), (0.8, -0.023), (1.0, -0.002)],
    half: &[(0.0, 0.0), (0.008, 0.007), (0.030, 0.014), (0.055, 0.018), (0.085, 0.025), (0.125, 0.032), (0.19, 0.033), (0.5, 0.029), (0.8, 0.015), (1.0, 0.0012)],
    fin: Some(&[(0.0, 0.0), (0.06, 0.012), (0.2, 0.021), (0.6, 0.024), (0.92, 0.018), (1.0, 0.004)]),
    jaw: Some((&[(0.0, -0.013), (0.02, -0.021), (0.06, -0.028), (0.10, -0.036), (0.13, -0.038)], &[(0.0, 0.0), (0.008, 0.007), (0.030, 0.013), (0.07, 0.019), (0.10, 0.025), (0.13, 0.026)])),
    eye: (0.040, 0.0085, 0.0062),
};

const GARDEN: Eel = Eel {
    back: &[(0.0, -0.003), (0.010, 0.007), (0.035, 0.014), (0.07, 0.016), (0.5, 0.016), (1.0, 0.012)],
    belly: &[(0.0, -0.004), (0.010, -0.009), (0.035, -0.013), (0.07, -0.015), (0.5, -0.016), (1.0, -0.012)],
    half: &[(0.0, 0.0), (0.010, 0.007), (0.035, 0.012), (0.07, 0.014), (0.5, 0.015), (1.0, 0.011)],
    fin: None,
    jaw: None,
    eye: (0.026, 0.004, 0.0062),
};

/// Where the mouth opens.
const HINGE: f32 = 0.092;

impl Eel {
    fn ring(back: &Curve, belly: &Curve, half: &Curve, t: f32, a: f32) -> V3 {
        let (up, down, wide) = (on(back, t), on(belly, t), on(half, t));
        let (s, c) = a.sin_cos();
        [0.5 - t, wide * c, (up + down) * 0.5 + (up - down) * 0.5 * s]
    }

    /// The tint of a point has the part, how far down the eel it is, how far
    /// before the hinge of its mouth, and a number of the part's own.
    fn shape(&self, grain: usize) -> Shape {
        let mut shape = Shape::default();
        let ahead = |t: f32| (HINGE - t).max(0.0);
        // Closer together at the head.
        let along = |t: f32| t.powf(1.8);
        shape.loft((56 * grain, 14 * grain), |t, a| Self::ring(self.back, self.belly, self.half, along(t), a), |t, a| [BODY, along(t), ahead(along(t)), a.sin()]);
        if let Some((below, half)) = self.jaw {
            let top: &Curve = &[(0.0, -0.010), (0.10, -0.010), (0.13, -0.020)];
            shape.loft((14 * grain, 12 * grain), |t, a| Self::ring(top, below, half, 0.004 + 0.12 * t, a), |t, a| [LIMB, 0.004 + 0.12 * t, ahead(0.004 + 0.12 * t), a.sin()]);
        }
        if let Some(fin) = self.fin {
            let (first, from) = (shape.len(), shape.order.len());
            for (side, edge, start) in [(1.0_f32, self.back, 0.12), (-1.0, self.belly, 0.48)] {
                let sheet = Shape::sheet(3 * grain + 1, 60 * grain, |out, s| {
                    let t = mix(start, 1.0, s);
                    let lean = 0.35 * on(fin, s) * out;
                    ([0.5 - t - lean, 0.0, on(edge, t) * 0.92 + side * on(fin, s) * out], [0.0, 1.0, 0.0], [FIN, t, 0.0, out])
                });
                shape.put(&sheet, [0.0; 3], 0.0, 1.0);
            }
            shape.smooth_from(first, from);
        }
        let (t, z, r) = self.eye;
        let up = ((z - (on(self.back, t) + on(self.belly, t)) * 0.5) / ((on(self.back, t) - on(self.belly, t)) * 0.5)).clamp(-0.95, 0.95);
        let out = on(self.half, t) * (1.0 - up * up).sqrt();
        for side in [1.0_f32, -1.0] {
            let ball = Shape::sheet(8 * grain + 1, 5 * grain + 1, |s, k| {
                let ((sin, cos), (deep, wide)) = ((2.0 * PI * s).sin_cos(), (k * PI * 0.5).sin_cos());
                let n = [cos * deep, side * wide, sin * deep];
                (add([0.5 - t, side * (out - 0.35 * r), z], times(n, r)), n, [EYE, t, ahead(t), deep])
            });
            shape.put(&ball, [0.0; 3], 0.0, 1.0);
        }
        shape
    }
}

/// Lay one along a line that is steep by `pitch` and off to its side by `yaw`
/// so far behind its nose. What is `stands` of the way down comes to lie at
/// the middle of all.
fn laid(mut shape: Shape, stands: f32, pitch: impl Fn(f32) -> f32, yaw: impl Fn(f32) -> f32) -> Shape {
    const STEPS: usize = 200;
    let way = |d: f32| {
        let ((ps, pc), (ys, yc)) = (pitch(d).sin_cos(), yaw(d).sin_cos());
        [pc * yc, pc * ys, ps]
    };
    let mut line = vec![[0.0_f32; 3]];
    for n in 0..STEPS {
        line.push(add(line[n], times(way((n as f32 + 0.5) / STEPS as f32), -1.0 / STEPS as f32)));
    }
    let at = |d: f32| {
        let u = d.clamp(0.0, 1.0) * STEPS as f32;
        let i = (u as usize).min(STEPS - 1);
        std::array::from_fn(|c| mix(line[i][c], line[i + 1][c], u - i as f32))
    };
    let foot: V3 = at(stands);
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        let d = 0.5 - p[0];
        let ahead = way(d.clamp(0.0, 1.0));
        let side = unit(cross([0.0, 0.0, 1.0], ahead));
        let up = cross(ahead, side);
        let turned = |v: V3| -> V3 { std::array::from_fn(|c| ahead[c] * v[0] + side[c] * v[1] + up[c] * v[2]) };
        let (to, on, n) = (at(d), turned([0.0, p[1], p[2]]), turned([p[3], p[4], p[5]]));
        for c in 0..3 {
            p[c] = to[c] + on[c] - foot[c];
            p[3 + c] = n[c];
        }
    }
    shape
}

/// Where a moray that looks out leaves its hole.
const OUT: f32 = 0.56;

/// A moray that looks out of its hole at 0.
pub(super) fn moray(grain: usize) -> Shape {
    laid(MORAY.shape(grain), OUT, |d| 0.12 + 1.15 * step(0.10, 0.52, d), |d| 0.55 * step(0.08, 0.30, d) - 0.9 * step(0.25, 0.60, d))
}

/// The same on its way.
pub(super) fn eel(grain: usize) -> Shape {
    MORAY.shape(grain)
}

/// A garden eel, its tail in the sand.
pub(super) fn garden(grain: usize) -> Shape {
    laid(GARDEN.shape(grain), 0.92, |d| -0.15 + 1.62 * step(0.02, 0.36, d) - 0.22 * step(0.4, 0.9, d), |_| 0.0)
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn an_eel_is_whole_and_stands_in_its_hole() {
        for (n, shape) in [moray(1), eel(1), garden(1)].iter().enumerate() {
            assert!(shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            assert!(shape.points.iter().all(|v| v.is_finite()), "{n}");
        }
        for shape in [moray(1), garden(1)] {
            let points = shape.points.as_chunks::<POINT>().0;
            let head = points.iter().filter(|p| p[7] < 0.1).map(|p| p[2]).fold(f32::MAX, f32::min);
            let tail = points.iter().filter(|p| p[7] > 0.97).map(|p| p[2]).fold(f32::MIN, f32::max);
            assert!(head > 0.2 && tail < 0.0, "{head} {tail}");
        }
    }
}
