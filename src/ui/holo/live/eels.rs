//! What a moray looks like. It is modeled straight, 1 long with its nose
//! toward +x.

use std::f32::consts::PI;

use super::shape::{add, mix, on, times, Curve, Shape, V3};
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

/// A moray. dwellers.vert lays it along the way it goes.
pub(super) fn moray(grain: usize) -> Shape {
    MORAY.shape(grain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moray_is_whole() {
        let shape = moray(1);
        assert!(shape.order.iter().all(|i| (*i as usize) < shape.len()) && shape.points.iter().all(|v| v.is_finite()));
    }
}
