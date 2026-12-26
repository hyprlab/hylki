//! The fish of the reef and the turtle, each modeled after a real one. Fish
//! have their nose toward +x and are 1 long with their tail.

use std::f32::consts::{PI, TAU};

use super::shape::{add, cross, mix, on, sub, times, unit, Curve, Shape, V3};

/// The parts of an animal, for the shader.
pub(super) const BODY: f32 = 0.0;
pub(super) const TAIL: f32 = 1.0;
/// Any fin that stands still on the body.
pub(super) const FIN: f32 = 2.0;
/// What beats: how far out on it a point is goes with it.
pub(super) const LIMB: f32 = 3.0;
/// The fins behind the gills, which row.
const OAR: f32 = 4.0;
pub(super) const EYE: f32 = 5.0;
/// The turtle's head, neck and tail.
pub(super) const SKIN: f32 = 6.0;

/// Where a fish's body begins and where its tail does.
const NOSE: f32 = 0.5;
const ROOT: f32 = -0.30;

/// A fin along the back or the belly.
struct Ridge {
    /// From where to where on the body, 0 its nose and 1 its tail.
    along: (f32, f32),
    /// How far it stands out, along itself, and how far that leans back.
    high: &'static Curve,
    lean: f32,
    /// How many of its rays there are, and how deep the skin between them is
    /// cut at the first of them.
    rays: f32,
    cut: f32,
}

/// What makes one fish another.
pub(super) struct Kind {
    /// The body's back, belly and half its width, from nose to tail.
    back: &'static Curve,
    belly: &'static Curve,
    half: &'static Curve,
    ridges: &'static [Ridge],
    /// The same at the belly.
    keels: &'static [Ridge],
    /// The tail: how long it is in its middle and at its tips, how sudden
    /// the change is, and how far it opens.
    tail: (f32, f32, f32, f32),
    /// The fins behind the gills: where, how long and how wide.
    oar: (f32, f32, f32, f32),
    /// Those below: where, how long and how wide.
    belly_fin: (f32, f32, f32),
    /// Where the eye is and how large.
    eye: (f32, f32, f32),
}

impl Kind {
    /// The way round the body at `t`, by an angle.
    fn skin(&self, t: f32, a: f32) -> V3 {
        let (back, belly, half) = (on(self.back, t), on(self.belly, t), on(self.half, t));
        let (s, c) = a.sin_cos();
        let mid = (back + belly) * 0.5;
        // Rather a lens than an egg.
        [mix(NOSE, ROOT, t), half * c.signum() * c.abs().powf(1.12), mid + (back - belly) * 0.5 * s]
    }

    /// How far out the skin is at a place seen from the side.
    fn out_at(&self, x: f32, z: f32) -> f32 {
        let t = (NOSE - x) / (NOSE - ROOT);
        let (back, belly) = (on(self.back, t), on(self.belly, t));
        let up = ((z - (back + belly) * 0.5) / ((back - belly) * 0.5).max(1e-4)).clamp(-1.0, 1.0);
        on(self.half, t) * (1.0 - up * up).sqrt().powf(1.12)
    }

    /// `grain` times as fine as will do from far off.
    pub(super) fn shape(&self, grain: usize) -> Shape {
        let (rings, sides) = (30 * grain, 18 * grain);
        let mut shape = Shape::default();
        for i in 0..=rings {
            // Closer together where the head is round.
            let t = (i as f32 / rings as f32).powf(1.45);
            for k in 0..sides {
                let a = TAU * k as f32 / sides as f32;
                shape.point(self.skin(t, a), [0.0, 0.0, 1.0], [BODY, t, 0.0, a.sin()]);
            }
        }
        let n = sides as u32;
        for i in 0..rings as u32 {
            for k in 0..n {
                let (a, b) = (i * n + k, i * n + (k + 1) % n);
                shape.quad(a, a + n, b + n, b);
            }
        }
        shape.smooth_from(0, 0);
        for (side, all) in [(1.0_f32, self.ridges), (-1.0, self.keels)] {
            for ridge in all {
                self.ridge(&mut shape, ridge, side, grain);
            }
        }
        self.tail_on(&mut shape, grain);
        for side in [1.0_f32, -1.0] {
            self.sides(&mut shape, side, grain);
        }
        shape
    }

    fn ridge(&self, shape: &mut Shape, ridge: &Ridge, side: f32, grain: usize) {
        let edge = if side > 0.0 { self.back } else { self.belly };
        let many = (ridge.rays * 2.0) as usize * grain;
        fan(shape, (many, 4 * grain), |s, t| {
            let at = mix(ridge.along.0, ridge.along.1, s);
            let high = on(ridge.high, s);
            // The skin hangs between the rays, less so toward the tail.
            let between = 1.0 - (2.0 * (s * ridge.rays).fract() - 1.0).abs();
            let high = high * (1.0 - ridge.cut * between * (1.0 - s) * t);
            let x = mix(NOSE, ROOT, at) - ridge.lean * high * t.powf(1.2);
            ([x, 0.0, on(edge, at) * 0.96 + side * high * t], [FIN, s * ridge.rays, t, side])
        });
    }

    fn tail_on(&self, shape: &mut Shape, grain: usize) {
        let (mid, tip, sudden, open) = self.tail;
        let (up, down) = (on(self.back, 1.0) * 0.96, on(self.belly, 1.0) * 0.96);
        fan(shape, (24 * grain, 6 * grain), |s, t| {
            let v = s * 2.0 - 1.0;
            let long = mix(mid, tip, v.abs().powf(sudden));
            let (sin, cos) = (v * open).sin_cos();
            let root = [ROOT + 0.012, 0.0, mix(down, up, s)];
            let edge = [ROOT - long * cos, 0.0, mix(down, up, s) + long * sin];
            // Each ray leaves straight back and bends to its side.
            let bent = [ROOT - long * 0.45 * cos.max(0.6), 0.0, mix(down, up, s) + long * 0.32 * sin];
            let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            (add(add(times(root, a), times(bent, b)), times(edge, c)), [TAIL, s * 15.0, t, v])
        });
    }

    fn sides(&self, shape: &mut Shape, side: f32, grain: usize) {
        let (x, z, long, wide) = self.oar;
        let out = self.out_at(x, z) * 0.9;
        fan(shape, (12 * grain, 5 * grain), |s, t| {
            let v = s - 0.5;
            let reach = long * (1.0 - 1.5 * v * v - 0.25 * v) * t;
            let spread = wide * v * (0.30 + 0.70 * t.powf(0.8));
            let at = [x - 0.93 * reach, side * (out + 0.42 * reach), z + spread - 0.16 * reach];
            (at, [OAR, s * 9.0, t, reach])
        });
        let (x, long, wide) = self.belly_fin;
        if long > 0.0 {
            let t = (NOSE - x) / (NOSE - ROOT);
            let (low, half) = (on(self.belly, t), on(self.half, t));
            fan(shape, (8 * grain, 4 * grain), |s, t| {
                let reach = long * (1.0 - 0.75 * s) * t;
                let at = [x - wide * s - 0.62 * reach, side * (half * 0.35 + 0.30 * reach), low * 0.93 - 0.74 * reach];
                (at, [FIN, s * 5.0, t, -1.0])
            });
        }
        let (x, z, r) = self.eye;
        eye(shape, [x, side * self.out_at(x, z), z], side, r, grain);
    }
}

/// A thin thing of `cells`, each point of it where `at` puts it: along it,
/// and out from its root.
fn fan(shape: &mut Shape, cells: (usize, usize), at: impl Fn(f32, f32) -> (V3, [f32; 4])) {
    let (first, from) = (shape.len(), shape.order.len());
    for i in 0..=cells.0 {
        for k in 0..=cells.1 {
            let (p, tint) = at(i as f32 / cells.0 as f32, k as f32 / cells.1 as f32);
            shape.point(p, [0.0, 1.0, 0.0], tint);
        }
    }
    let w = cells.1 as u32 + 1;
    for i in 0..cells.0 as u32 {
        for k in 0..cells.1 as u32 {
            let a = first as u32 + i * w + k;
            shape.quad(a, a + 1, a + w + 1, a + w);
        }
    }
    shape.smooth_from(first, from);
}

/// An eye that stands out of the skin a little; its tint says where on it a
/// point is.
fn eye(shape: &mut Shape, at: V3, side: f32, r: f32, grain: usize) {
    let first = shape.len() as u32;
    let (rows, round) = (5 * grain as u32, 14 * grain as u32);
    for i in 0..=rows {
        let out = i as f32 / rows as f32;
        for k in 0..round {
            let (s, c) = (TAU * k as f32 / round as f32).sin_cos();
            let bulge = (1.0 - out * out).sqrt();
            let p = [at[0] + r * out * c, at[1] + side * r * (0.50 * bulge - 0.14), at[2] + r * out * s];
            shape.point(p, unit([0.9 * out * c, side * (0.35 + bulge), 0.9 * out * s]), [EYE, out * c, out * s, out]);
        }
    }
    for i in 0..rows {
        for k in 0..round {
            let (a, b) = (first + i * round + k, first + i * round + (k + 1) % round);
            shape.quad(a, a + round, b + round, b);
        }
    }
}

/// Stout and round-tailed, among the anemones.
pub(super) const CLOWN: Kind = Kind {
    back: &[(0.0, -0.010), (0.015, 0.034), (0.06, 0.082), (0.17, 0.126), (0.36, 0.152), (0.55, 0.148), (0.76, 0.102), (0.92, 0.064), (1.0, 0.062)],
    belly: &[(0.0, -0.010), (0.015, -0.050), (0.06, -0.088), (0.17, -0.121), (0.36, -0.142), (0.55, -0.138), (0.76, -0.098), (0.92, -0.062), (1.0, -0.060)],
    half: &[(0.0, 0.0), (0.015, 0.028), (0.07, 0.050), (0.22, 0.070), (0.42, 0.074), (0.68, 0.050), (0.90, 0.020), (1.0, 0.011)],
    ridges: &[
        Ridge { along: (0.27, 0.62), high: &[(0.0, 0.02), (0.18, 0.062), (0.60, 0.066), (1.0, 0.040)], lean: 0.45, rays: 10.0, cut: 0.35 },
        Ridge { along: (0.60, 0.93), high: &[(0.0, 0.040), (0.35, 0.098), (0.72, 0.098), (1.0, 0.030)], lean: 0.75, rays: 12.0, cut: 0.06 },
    ],
    keels: &[Ridge { along: (0.62, 0.92), high: &[(0.0, 0.02), (0.35, 0.090), (0.72, 0.092), (1.0, 0.025)], lean: 0.75, rays: 11.0, cut: 0.06 }],
    tail: (0.205, 0.165, 2.0, 0.50),
    oar: (0.235, -0.030, 0.170, 0.170),
    belly_fin: (0.200, 0.135, 0.060),
    eye: (0.405, 0.034, 0.029),
};

/// The blue tang: an oval with a small mouth low on its head.
pub(super) const TANG: Kind = Kind {
    back: &[(0.0, -0.040), (0.02, -0.012), (0.08, 0.062), (0.18, 0.135), (0.36, 0.190), (0.56, 0.186), (0.78, 0.112), (0.94, 0.042), (1.0, 0.040)],
    belly: &[(0.0, -0.040), (0.02, -0.066), (0.08, -0.112), (0.18, -0.154), (0.36, -0.192), (0.56, -0.184), (0.78, -0.112), (0.94, -0.042), (1.0, -0.040)],
    half: &[(0.0, 0.0), (0.02, 0.017), (0.08, 0.034), (0.24, 0.056), (0.44, 0.058), (0.70, 0.040), (0.92, 0.014), (1.0, 0.009)],
    ridges: &[Ridge { along: (0.17, 0.95), high: &[(0.0, 0.012), (0.10, 0.050), (0.70, 0.072), (0.92, 0.066), (1.0, 0.018)], lean: 0.80, rays: 26.0, cut: 0.18 }],
    keels: &[Ridge { along: (0.40, 0.95), high: &[(0.0, 0.012), (0.12, 0.045), (0.70, 0.066), (0.92, 0.060), (1.0, 0.018)], lean: 0.80, rays: 22.0, cut: 0.10 }],
    tail: (0.150, 0.225, 1.8, 0.62),
    oar: (0.220, 0.000, 0.165, 0.130),
    belly_fin: (0.200, 0.110, 0.030),
    eye: (0.392, 0.052, 0.024),
};

/// The yellow tang: a disc with a snout and tall fins.
pub(super) const SAIL: Kind = Kind {
    back: &[(0.0, -0.050), (0.02, -0.030), (0.08, 0.012), (0.16, 0.098), (0.28, 0.190), (0.44, 0.222), (0.64, 0.190), (0.84, 0.085), (0.95, 0.040), (1.0, 0.038)],
    belly: &[(0.0, -0.050), (0.02, -0.066), (0.08, -0.092), (0.16, -0.140), (0.28, -0.200), (0.44, -0.226), (0.64, -0.190), (0.84, -0.085), (0.95, -0.040), (1.0, -0.038)],
    half: &[(0.0, 0.0), (0.02, 0.012), (0.08, 0.024), (0.22, 0.044), (0.42, 0.050), (0.68, 0.034), (0.92, 0.012), (1.0, 0.008)],
    ridges: &[Ridge { along: (0.20, 0.96), high: &[(0.0, 0.030), (0.10, 0.090), (0.50, 0.140), (0.78, 0.150), (0.93, 0.100), (1.0, 0.020)], lean: 0.62, rays: 28.0, cut: 0.16 }],
    keels: &[Ridge { along: (0.42, 0.96), high: &[(0.0, 0.020), (0.15, 0.080), (0.62, 0.128), (0.85, 0.110), (1.0, 0.020)], lean: 0.62, rays: 22.0, cut: 0.08 }],
    tail: (0.165, 0.195, 2.0, 0.52),
    oar: (0.205, 0.000, 0.165, 0.130),
    belly_fin: (0.200, 0.130, 0.030),
    eye: (0.368, 0.072, 0.023),
};

/// The raccoon butterflyfish.
pub(super) const BUTTERFLY: Kind = Kind {
    back: &[(0.0, -0.045), (0.02, -0.030), (0.09, -0.002), (0.17, 0.082), (0.30, 0.182), (0.48, 0.226), (0.68, 0.200), (0.86, 0.098), (0.95, 0.050), (1.0, 0.048)],
    belly: &[(0.0, -0.045), (0.02, -0.058), (0.09, -0.082), (0.17, -0.130), (0.30, -0.184), (0.48, -0.206), (0.68, -0.184), (0.86, -0.096), (0.95, -0.050), (1.0, -0.048)],
    half: &[(0.0, 0.0), (0.02, 0.011), (0.09, 0.022), (0.22, 0.044), (0.42, 0.050), (0.68, 0.036), (0.92, 0.012), (1.0, 0.008)],
    ridges: &[Ridge { along: (0.24, 0.96), high: &[(0.0, 0.020), (0.12, 0.066), (0.55, 0.074), (0.84, 0.092), (0.95, 0.070), (1.0, 0.020)], lean: 0.60, rays: 24.0, cut: 0.42 }],
    keels: &[Ridge { along: (0.60, 0.96), high: &[(0.0, 0.030), (0.18, 0.075), (0.70, 0.088), (0.92, 0.062), (1.0, 0.020)], lean: 0.60, rays: 16.0, cut: 0.14 }],
    tail: (0.165, 0.160, 2.0, 0.44),
    oar: (0.195, -0.020, 0.165, 0.120),
    belly_fin: (0.190, 0.140, 0.032),
    eye: (0.372, 0.030, 0.027),
};

/// The Moorish idol, with a streamer from its back.
pub(super) const IDOL: Kind = Kind {
    back: &[(0.0, -0.036), (0.02, -0.018), (0.10, 0.018), (0.17, 0.088), (0.30, 0.205), (0.48, 0.240), (0.68, 0.180), (0.86, 0.078), (0.95, 0.044), (1.0, 0.042)],
    belly: &[(0.0, -0.036), (0.02, -0.052), (0.10, -0.078), (0.17, -0.128), (0.30, -0.204), (0.48, -0.236), (0.68, -0.180), (0.86, -0.078), (0.95, -0.044), (1.0, -0.042)],
    half: &[(0.0, 0.0), (0.02, 0.013), (0.10, 0.026), (0.22, 0.044), (0.42, 0.048), (0.68, 0.032), (0.92, 0.012), (1.0, 0.008)],
    ridges: &[
        Ridge { along: (0.30, 0.52), high: &[(0.0, 0.06), (0.10, 0.52), (0.22, 0.56), (0.36, 0.30), (0.62, 0.17), (1.0, 0.125)], lean: 0.95, rays: 12.0, cut: 0.0 },
        Ridge { along: (0.50, 0.96), high: &[(0.0, 0.132), (0.35, 0.098), (0.80, 0.060), (1.0, 0.018)], lean: 0.80, rays: 18.0, cut: 0.0 },
    ],
    keels: &[Ridge { along: (0.46, 0.96), high: &[(0.0, 0.040), (0.16, 0.150), (0.45, 0.110), (0.85, 0.055), (1.0, 0.018)], lean: 0.80, rays: 20.0, cut: 0.0 }],
    tail: (0.140, 0.185, 1.6, 0.56),
    oar: (0.190, -0.020, 0.150, 0.110),
    belly_fin: (0.190, 0.150, 0.026),
    eye: (0.362, 0.060, 0.023),
};

/// The emperor angelfish: large and high, with a blunt face.
pub(super) const ANGEL: Kind = Kind {
    back: &[(0.0, -0.020), (0.02, 0.012), (0.08, 0.072), (0.18, 0.140), (0.36, 0.192), (0.58, 0.194), (0.78, 0.132), (0.93, 0.064), (1.0, 0.062)],
    belly: &[(0.0, -0.020), (0.02, -0.048), (0.08, -0.094), (0.18, -0.144), (0.36, -0.188), (0.58, -0.186), (0.78, -0.130), (0.93, -0.064), (1.0, -0.062)],
    half: &[(0.0, 0.0), (0.02, 0.022), (0.08, 0.040), (0.24, 0.064), (0.44, 0.066), (0.70, 0.044), (0.92, 0.018), (1.0, 0.011)],
    ridges: &[Ridge { along: (0.22, 0.97), high: &[(0.0, 0.016), (0.12, 0.048), (0.55, 0.066), (0.84, 0.112), (0.95, 0.090), (1.0, 0.030)], lean: 0.95, rays: 28.0, cut: 0.26 }],
    keels: &[Ridge { along: (0.52, 0.97), high: &[(0.0, 0.020), (0.18, 0.060), (0.70, 0.098), (0.92, 0.086), (1.0, 0.030)], lean: 0.95, rays: 20.0, cut: 0.10 }],
    tail: (0.190, 0.165, 2.0, 0.42),
    oar: (0.215, -0.025, 0.170, 0.130),
    belly_fin: (0.205, 0.150, 0.036),
    eye: (0.385, 0.050, 0.023),
};

/// Anthias: small and slim, with a tail of two threads.
pub(super) const ANTHIAS: Kind = Kind {
    back: &[(0.0, -0.004), (0.02, 0.026), (0.08, 0.058), (0.20, 0.094), (0.38, 0.112), (0.60, 0.094), (0.82, 0.054), (0.95, 0.036), (1.0, 0.036)],
    belly: &[(0.0, -0.004), (0.02, -0.030), (0.08, -0.056), (0.20, -0.084), (0.38, -0.100), (0.60, -0.086), (0.82, -0.050), (0.95, -0.034), (1.0, -0.034)],
    half: &[(0.0, 0.0), (0.02, 0.020), (0.08, 0.036), (0.24, 0.050), (0.44, 0.048), (0.72, 0.028), (0.93, 0.012), (1.0, 0.008)],
    ridges: &[Ridge { along: (0.24, 0.90), high: &[(0.0, 0.02), (0.10, 0.095), (0.18, 0.066), (0.60, 0.062), (0.85, 0.082), (1.0, 0.018)], lean: 0.70, rays: 20.0, cut: 0.32 }],
    keels: &[Ridge { along: (0.62, 0.90), high: &[(0.0, 0.025), (0.35, 0.075), (0.78, 0.085), (1.0, 0.018)], lean: 0.95, rays: 11.0, cut: 0.10 }],
    tail: (0.085, 0.265, 2.6, 0.52),
    oar: (0.225, -0.020, 0.160, 0.110),
    belly_fin: (0.200, 0.140, 0.030),
    eye: (0.412, 0.022, 0.028),
};

/// Chromis: a small oval with a forked tail.
pub(super) const CHROMIS: Kind = Kind {
    back: &[(0.0, -0.004), (0.02, 0.028), (0.08, 0.070), (0.20, 0.120), (0.40, 0.148), (0.60, 0.126), (0.82, 0.064), (0.95, 0.036), (1.0, 0.036)],
    belly: &[(0.0, -0.004), (0.02, -0.032), (0.08, -0.068), (0.20, -0.112), (0.40, -0.140), (0.60, -0.120), (0.82, -0.062), (0.95, -0.036), (1.0, -0.036)],
    half: &[(0.0, 0.0), (0.02, 0.020), (0.08, 0.036), (0.24, 0.052), (0.44, 0.050), (0.72, 0.030), (0.93, 0.012), (1.0, 0.008)],
    ridges: &[Ridge { along: (0.28, 0.90), high: &[(0.0, 0.014), (0.16, 0.050), (0.60, 0.056), (0.82, 0.074), (1.0, 0.016)], lean: 0.80, rays: 20.0, cut: 0.30 }],
    keels: &[Ridge { along: (0.58, 0.90), high: &[(0.0, 0.020), (0.35, 0.066), (0.78, 0.066), (1.0, 0.016)], lean: 0.85, rays: 12.0, cut: 0.08 }],
    tail: (0.090, 0.245, 1.35, 0.56),
    oar: (0.215, -0.010, 0.155, 0.110),
    belly_fin: (0.205, 0.120, 0.030),
    eye: (0.408, 0.026, 0.033),
};

/// Fusiliers: made for speed, always in a school.
pub(super) const FUSILIER: Kind = Kind {
    back: &[(0.0, 0.002), (0.02, 0.022), (0.08, 0.048), (0.20, 0.078), (0.40, 0.096), (0.62, 0.080), (0.84, 0.042), (0.96, 0.022), (1.0, 0.024)],
    belly: &[(0.0, 0.002), (0.02, -0.022), (0.08, -0.048), (0.20, -0.076), (0.40, -0.092), (0.62, -0.076), (0.84, -0.040), (0.96, -0.022), (1.0, -0.024)],
    half: &[(0.0, 0.0), (0.02, 0.017), (0.08, 0.032), (0.24, 0.050), (0.44, 0.052), (0.72, 0.032), (0.94, 0.012), (1.0, 0.008)],
    ridges: &[Ridge { along: (0.32, 0.88), high: &[(0.0, 0.012), (0.14, 0.052), (0.50, 0.036), (1.0, 0.012)], lean: 0.80, rays: 20.0, cut: 0.18 }],
    keels: &[Ridge { along: (0.62, 0.88), high: &[(0.0, 0.012), (0.20, 0.044), (0.60, 0.028), (1.0, 0.010)], lean: 0.80, rays: 11.0, cut: 0.05 }],
    tail: (0.062, 0.258, 1.10, 0.60),
    oar: (0.240, -0.012, 0.150, 0.070),
    belly_fin: (0.215, 0.090, 0.024),
    eye: (0.420, 0.018, 0.025),
};

/// The parrotfish: heavy, with a beak.
pub(super) const PARROT: Kind = Kind {
    back: &[(0.0, -0.020), (0.008, 0.012), (0.04, 0.056), (0.12, 0.108), (0.30, 0.148), (0.52, 0.146), (0.76, 0.098), (0.92, 0.070), (1.0, 0.072)],
    belly: &[(0.0, -0.020), (0.008, -0.052), (0.04, -0.080), (0.12, -0.112), (0.30, -0.142), (0.52, -0.138), (0.76, -0.092), (0.92, -0.066), (1.0, -0.068)],
    half: &[(0.0, 0.0), (0.008, 0.024), (0.04, 0.046), (0.14, 0.068), (0.36, 0.080), (0.62, 0.062), (0.88, 0.030), (1.0, 0.014)],
    ridges: &[Ridge { along: (0.25, 0.92), high: &[(0.0, 0.020), (0.08, 0.046), (0.70, 0.056), (0.94, 0.054), (1.0, 0.020)], lean: 0.60, rays: 20.0, cut: 0.10 }],
    keels: &[Ridge { along: (0.58, 0.92), high: &[(0.0, 0.020), (0.16, 0.044), (0.85, 0.052), (1.0, 0.020)], lean: 0.60, rays: 12.0, cut: 0.06 }],
    tail: (0.148, 0.225, 2.6, 0.44),
    oar: (0.235, 0.012, 0.185, 0.130),
    belly_fin: (0.215, 0.120, 0.034),
    eye: (0.405, 0.052, 0.019),
};

/// The coral grouper: a wide mouth and a round tail.
pub(super) const GROUPER: Kind = Kind {
    back: &[(0.0, -0.024), (0.015, 0.004), (0.08, 0.048), (0.20, 0.106), (0.38, 0.138), (0.58, 0.130), (0.80, 0.084), (0.94, 0.060), (1.0, 0.060)],
    belly: &[(0.0, -0.024), (0.015, -0.060), (0.08, -0.092), (0.20, -0.122), (0.38, -0.136), (0.58, -0.124), (0.80, -0.080), (0.94, -0.058), (1.0, -0.058)],
    half: &[(0.0, 0.0), (0.015, 0.026), (0.08, 0.050), (0.22, 0.072), (0.42, 0.074), (0.70, 0.048), (0.92, 0.022), (1.0, 0.012)],
    ridges: &[
        Ridge { along: (0.26, 0.64), high: &[(0.0, 0.026), (0.20, 0.058), (0.70, 0.054), (1.0, 0.044)], lean: 0.50, rays: 9.0, cut: 0.50 },
        Ridge { along: (0.62, 0.93), high: &[(0.0, 0.044), (0.35, 0.082), (0.76, 0.088), (1.0, 0.024)], lean: 0.70, rays: 13.0, cut: 0.05 },
    ],
    keels: &[Ridge { along: (0.66, 0.92), high: &[(0.0, 0.020), (0.35, 0.072), (0.76, 0.080), (1.0, 0.024)], lean: 0.70, rays: 10.0, cut: 0.05 }],
    tail: (0.205, 0.170, 2.0, 0.50),
    oar: (0.215, -0.040, 0.175, 0.160),
    belly_fin: (0.190, 0.125, 0.040),
    eye: (0.392, 0.046, 0.021),
};

/// The royal gramma: small and slim, half purple and half gold.
pub(super) const GRAMMA: Kind = Kind {
    back: &[(0.0, -0.006), (0.02, 0.022), (0.08, 0.056), (0.20, 0.092), (0.40, 0.110), (0.62, 0.098), (0.84, 0.066), (1.0, 0.050)],
    belly: &[(0.0, -0.006), (0.02, -0.032), (0.08, -0.060), (0.20, -0.088), (0.40, -0.102), (0.62, -0.090), (0.84, -0.062), (1.0, -0.048)],
    ridges: &[Ridge { along: (0.22, 0.93), high: &[(0.0, 0.020), (0.10, 0.058), (0.55, 0.068), (0.86, 0.098), (1.0, 0.024)], lean: 0.75, rays: 19.0, cut: 0.24 }],
    keels: &[Ridge { along: (0.56, 0.93), high: &[(0.0, 0.020), (0.30, 0.066), (0.82, 0.088), (1.0, 0.022)], lean: 0.85, rays: 12.0, cut: 0.08 }],
    tail: (0.150, 0.200, 2.0, 0.42),
    belly_fin: (0.210, 0.170, 0.026),
    ..ANTHIAS
};

/// The flame angelfish: a small red oval.
pub(super) const FLAME: Kind = Kind {
    back: &[(0.0, -0.020), (0.02, 0.012), (0.08, 0.070), (0.18, 0.130), (0.36, 0.170), (0.58, 0.168), (0.78, 0.118), (0.93, 0.062), (1.0, 0.060)],
    belly: &[(0.0, -0.020), (0.02, -0.050), (0.08, -0.092), (0.18, -0.134), (0.36, -0.166), (0.58, -0.160), (0.78, -0.114), (0.93, -0.062), (1.0, -0.060)],
    ridges: &[Ridge { along: (0.20, 0.97), high: &[(0.0, 0.018), (0.12, 0.056), (0.55, 0.074), (0.82, 0.128), (0.94, 0.094), (1.0, 0.028)], lean: 0.90, rays: 24.0, cut: 0.26 }],
    keels: &[Ridge { along: (0.50, 0.97), high: &[(0.0, 0.024), (0.18, 0.072), (0.72, 0.118), (0.92, 0.086), (1.0, 0.028)], lean: 0.90, rays: 18.0, cut: 0.10 }],
    tail: (0.185, 0.160, 2.0, 0.46),
    eye: (0.390, 0.046, 0.028),
    ..ANGEL
};

/// The queen angelfish, whose back and belly fins trail past its tail.
pub(super) const QUEEN: Kind = Kind {
    ridges: &[Ridge { along: (0.20, 0.97), high: &[(0.0, 0.016), (0.12, 0.050), (0.52, 0.076), (0.76, 0.150), (0.88, 0.235), (0.95, 0.130), (1.0, 0.030)], lean: 1.25, rays: 30.0, cut: 0.18 }],
    keels: &[Ridge { along: (0.50, 0.97), high: &[(0.0, 0.020), (0.18, 0.062), (0.62, 0.130), (0.84, 0.215), (0.94, 0.120), (1.0, 0.030)], lean: 1.25, rays: 21.0, cut: 0.06 }],
    ..ANGEL
};

/// The powder blue tang.
pub(super) const POWDER: Kind = Kind {
    ridges: &[Ridge { along: (0.15, 0.95), high: &[(0.0, 0.016), (0.10, 0.060), (0.70, 0.086), (0.92, 0.078), (1.0, 0.018)], lean: 0.75, rays: 28.0, cut: 0.12 }],
    keels: &[Ridge { along: (0.40, 0.95), high: &[(0.0, 0.014), (0.12, 0.052), (0.70, 0.076), (0.92, 0.068), (1.0, 0.018)], lean: 0.75, rays: 24.0, cut: 0.08 }],
    tail: (0.145, 0.215, 1.9, 0.56),
    ..TANG
};

/// The clown triggerfish: a thick wedge with a big head and small, soft fins
/// far behind.
pub(super) const TRIGGER: Kind = Kind {
    back: &[(0.0, -0.010), (0.015, 0.016), (0.08, 0.062), (0.22, 0.126), (0.40, 0.176), (0.54, 0.180), (0.74, 0.120), (0.91, 0.050), (1.0, 0.048)],
    belly: &[(0.0, -0.010), (0.015, -0.042), (0.08, -0.092), (0.22, -0.150), (0.40, -0.190), (0.54, -0.184), (0.74, -0.116), (0.91, -0.048), (1.0, -0.046)],
    half: &[(0.0, 0.0), (0.015, 0.024), (0.08, 0.044), (0.24, 0.066), (0.46, 0.070), (0.72, 0.044), (0.92, 0.018), (1.0, 0.011)],
    ridges: &[
        Ridge { along: (0.33, 0.47), high: &[(0.0, 0.020), (0.16, 0.096), (0.50, 0.056), (1.0, 0.008)], lean: 0.70, rays: 3.0, cut: 0.30 },
        Ridge { along: (0.56, 0.90), high: &[(0.0, 0.040), (0.22, 0.104), (0.60, 0.084), (1.0, 0.030)], lean: 0.55, rays: 24.0, cut: 0.0 },
    ],
    keels: &[Ridge { along: (0.60, 0.90), high: &[(0.0, 0.036), (0.22, 0.096), (0.60, 0.078), (1.0, 0.030)], lean: 0.55, rays: 21.0, cut: 0.0 }],
    tail: (0.180, 0.165, 2.0, 0.48),
    oar: (0.190, -0.010, 0.100, 0.100),
    belly_fin: (0.0, 0.0, 0.0),
    eye: (0.292, 0.082, 0.021),
};

/// The copperband butterflyfish, with a beak to reach into cracks.
pub(super) const COPPER: Kind = Kind {
    back: &[(0.0, -0.036), (0.012, -0.024), (0.09, -0.018), (0.155, -0.002), (0.22, 0.068), (0.32, 0.158), (0.48, 0.208), (0.68, 0.188), (0.86, 0.094), (0.95, 0.050), (1.0, 0.048)],
    belly: &[(0.0, -0.036), (0.012, -0.048), (0.09, -0.056), (0.155, -0.074), (0.22, -0.122), (0.32, -0.172), (0.48, -0.196), (0.68, -0.176), (0.86, -0.092), (0.95, -0.050), (1.0, -0.048)],
    half: &[(0.0, 0.0), (0.012, 0.009), (0.09, 0.013), (0.155, 0.024), (0.24, 0.042), (0.44, 0.048), (0.68, 0.036), (0.92, 0.012), (1.0, 0.008)],
    ridges: &[Ridge { along: (0.30, 0.96), high: &[(0.0, 0.020), (0.12, 0.070), (0.50, 0.094), (0.80, 0.134), (0.94, 0.086), (1.0, 0.020)], lean: 0.50, rays: 24.0, cut: 0.34 }],
    keels: &[Ridge { along: (0.56, 0.96), high: &[(0.0, 0.030), (0.18, 0.086), (0.68, 0.118), (0.92, 0.072), (1.0, 0.020)], lean: 0.50, rays: 17.0, cut: 0.12 }],
    tail: (0.150, 0.140, 2.0, 0.42),
    oar: (0.170, -0.020, 0.150, 0.110),
    belly_fin: (0.165, 0.130, 0.032),
    eye: (0.322, 0.014, 0.024),
};

/// The blacktip shark.
pub(super) const SHARK: Kind = Kind {
    back: &[(0.0, 0.004), (0.02, 0.018), (0.08, 0.034), (0.20, 0.056), (0.38, 0.076), (0.56, 0.062), (0.78, 0.034), (0.95, 0.018), (1.0, 0.020)],
    belly: &[(0.0, 0.004), (0.02, -0.010), (0.08, -0.030), (0.20, -0.052), (0.38, -0.066), (0.56, -0.054), (0.78, -0.026), (0.95, -0.010), (1.0, -0.010)],
    half: &[(0.0, 0.0), (0.02, 0.024), (0.08, 0.042), (0.20, 0.056), (0.38, 0.064), (0.56, 0.050), (0.78, 0.026), (0.95, 0.012), (1.0, 0.009)],
    ridges: &[
        Ridge { along: (0.37, 0.52), high: &[(0.0, 0.0), (0.45, 0.085), (0.68, 0.118), (0.82, 0.060), (1.0, 0.016)], lean: 0.55, rays: 6.0, cut: 0.0 },
        Ridge { along: (0.78, 0.85), high: &[(0.0, 0.0), (0.55, 0.030), (1.0, 0.008)], lean: 0.80, rays: 4.0, cut: 0.0 },
    ],
    keels: &[Ridge { along: (0.79, 0.86), high: &[(0.0, 0.0), (0.55, 0.034), (1.0, 0.008)], lean: 0.80, rays: 4.0, cut: 0.0 }],
    tail: (0.050, 0.200, 1.3, 0.86),
    oar: (0.0, 0.0, 0.0, 0.0),
    belly_fin: (-0.030, 0.060, 0.030),
    eye: (0.425, 0.014, 0.0085),
};

/// A body along a middle line, of slices that lie across it: thick as a wing
/// is, blunt in front and thin behind. `tint`
/// hears how far ahead a point is of the middle line, how far along that and
/// how far out.
fn wing(shape: &mut Shape, way: [V3; 3], wide: &Curve, thick: &Curve, grain: usize, tint: impl Fn(f32, f32, f32) -> [f32; 4]) {
    let (length, round) = (22 * grain, 14 * grain);
    let (first, from) = (shape.len(), shape.order.len());
    let [a, b, c] = way;
    let side = if c[1] < 0.0 { -1.0 } else { 1.0 };
    for i in 0..=length {
        let t = i as f32 / length as f32;
        let at = add(add(times(a, (1.0 - t) * (1.0 - t)), times(b, 2.0 * t * (1.0 - t))), times(c, t * t));
        let ahead = unit(add(times(sub(b, a), 1.0 - t), times(sub(c, b), t)));
        let across = times(unit(cross([0.0, 0.0, 1.0], ahead)), -side);
        for k in 0..round {
            let (s, c) = (TAU * k as f32 / round as f32).sin_cos();
            let up = on(thick, t) * s * (0.62 + 0.38 * c);
            let p = add(add(at, times(across, 0.5 * on(wide, t) * c)), [0.0, 0.0, up]);
            shape.point(p, [0.0, 0.0, 1.0], tint(c * on(wide, t) / 0.17, t, p[1].abs()));
        }
    }
    let n = round as u32;
    for i in 0..length as u32 {
        for k in 0..n {
            let (p, q) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
            // The other side is the mirror image.
            if side < 0.0 {
                shape.quad(p, q, q + n, p + n);
            } else {
                shape.quad(p, p + n, q + n, q);
            }
        }
    }
    shape.smooth_from(first, from);
}

/// The rim of a turtle's shell, seen from above.
fn rim(a: f32) -> (f32, f32) {
    let (s, c) = a.sin_cos();
    let x = if c > 0.0 { 0.44 * c } else { 0.56 * c };
    // Broad at the shoulders, pointed behind, a little hollow at the neck.
    let taper = 1.0 - 0.34 * (-c).max(0.0).powf(1.7);
    let neck = 1.0 - 0.055 * (c - 0.86).max(0.0) / 0.14;
    // The plates of the edge stand apart toward the tail.
    let saw = 1.0 + 0.026 * step_down(c) * ((a / PI * 12.0).fract() - 0.5);
    (x * neck * saw, 0.415 * s.signum() * s.abs().powf(0.94) * taper * saw)
}

fn step_down(c: f32) -> f32 {
    ((0.2 - c) / 0.9).clamp(0.0, 1.0)
}

/// A green turtle, its shell 1 long.
pub(super) fn turtle(grain: usize) -> Shape {
    let (round, within) = (96 * grain, 16 * grain);
    let mut shape = Shape::default();
    // The shell, then what is beneath it. The tint has the place on the
    // shell as if that were a disc.
    for under in [false, true] {
        let (first, from) = (shape.len(), shape.order.len());
        for i in 0..=within {
            let r = (i as f32 / within as f32).powf(0.8);
            for k in 0..round {
                let a = TAU * k as f32 / round as f32;
                let ((x, y), (s, c)) = (rim(a), a.sin_cos());
                let z = if under {
                    -0.012 - 0.100 * (1.0 - r.powf(2.4)).max(0.0).powf(1.15)
                } else {
                    let dome = (1.0 - r.powf(2.3)).max(0.0).powf(0.80);
                    // Highest before the middle, with a hint of a keel.
                    let keel = 0.012 * (1.0 - (r * s).abs() * 7.0).max(0.0);
                    0.205 * dome * (1.0 + 0.10 * r * c) + keel * dome + 0.010 * ((r - 0.86) / 0.14).max(0.0)
                };
                shape.point([x * r, y * r, z], [0.0, 0.0, 1.0], [BODY, r * c, r * s, if under { -1.0 } else { 1.0 }]);
            }
        }
        let n = round as u32;
        for i in 0..within as u32 {
            for k in 0..n {
                let (a, b) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
                if under {
                    shape.quad(a, b, b + n, a + n);
                } else {
                    shape.quad(a, a + n, b + n, b);
                }
            }
        }
        shape.smooth_from(first, from);
    }
    // Between the two at the rim.
    let edge = (within * round) as u32;
    let lower = ((within + 1) * round) as u32 + edge;
    for k in 0..round as u32 {
        let next = (k + 1) % round as u32;
        shape.quad(edge + k, lower + k, lower + next, edge + next);
    }
    // The neck and the head, down to the beak.
    let head = Kind {
        back: &[(0.0, -0.030), (0.03, 0.004), (0.12, 0.040), (0.30, 0.074), (0.48, 0.078), (0.62, 0.060), (0.78, 0.056), (1.0, 0.075)],
        belly: &[(0.0, -0.030), (0.03, -0.062), (0.12, -0.070), (0.30, -0.076), (0.48, -0.078), (0.62, -0.074), (0.78, -0.078), (1.0, -0.095)],
        half: &[(0.0, 0.0), (0.03, 0.020), (0.12, 0.042), (0.30, 0.066), (0.48, 0.074), (0.62, 0.064), (0.78, 0.072), (1.0, 0.125)],
        ridges: &[],
        keels: &[],
        ..GROUPER
    };
    const LONG: f32 = 0.47;
    const FRONT: f32 = 0.775;
    let (first, from) = (shape.len(), shape.order.len());
    let place = |t: f32, a: f32| {
        let [_, y, z] = head.skin(t, a);
        [FRONT - LONG * t, y, z + 0.012 * (1.0 - t)]
    };
    let (rows, sides) = (26 * grain as u32, 20 * grain as u32);
    for i in 0..=rows {
        let t = (i as f32 / rows as f32).powf(1.3);
        for k in 0..sides {
            let a = TAU * k as f32 / sides as f32;
            shape.point(place(t, a), [0.0, 0.0, 1.0], [SKIN, t, a.cos(), a.sin()]);
        }
    }
    for i in 0..rows {
        for k in 0..sides {
            let (a, b) = (first as u32 + i * sides + k, first as u32 + i * sides + (k + 1) % sides);
            shape.quad(a, a + sides, b + sides, b);
        }
    }
    shape.smooth_from(first, from);
    for side in [1.0_f32, -1.0] {
        let [x, y, z] = place(0.235, 0.42);
        eye(&mut shape, [x, side * y * 0.97, z], side, 0.021, grain);
        wing(
            &mut shape,
            [[0.27, side * 0.19, -0.035], [0.50, side * 0.56, -0.040], [-0.06, side * 0.96, -0.050]],
            &[(0.0, 0.17), (0.18, 0.140), (0.42, 0.168), (0.62, 0.146), (0.80, 0.096), (0.92, 0.050), (0.98, 0.022), (1.0, 0.004)],
            &[(0.0, 0.050), (0.20, 0.040), (0.55, 0.022), (0.9, 0.010), (1.0, 0.002)],
            grain,
            |c, t, out| [LIMB, c, t, (out - 0.19).max(0.0)],
        );
        wing(
            &mut shape,
            [[-0.26, side * 0.13, -0.045], [-0.47, side * 0.31, -0.040], [-0.70, side * 0.30, -0.055]],
            &[(0.0, 0.09), (0.30, 0.105), (0.64, 0.140), (0.84, 0.112), (0.95, 0.060), (1.0, 0.004)],
            &[(0.0, 0.036), (0.30, 0.026), (0.70, 0.013), (1.0, 0.002)],
            grain,
            |c, t, out| [LIMB, c, t, (out - 0.13).max(0.0)],
        );
    }
    shape.tube(&[[-0.40, 0.0, -0.022], [-0.50, 0.0, -0.026], [-0.575, 0.0, -0.036], [-0.615, 0.0, -0.046]], &[0.030, 0.026, 0.014, 0.003], 12 * grain, |t| [SKIN, 1.0 - 0.45 * t, 0.0, -1.0]);
    shape
}

/// The shark's own fins in front, stiff as wings.
pub(super) fn shark(grain: usize) -> Shape {
    let mut shape = Kind { oar: (0.2, 0.0, 0.0, 0.0), ..SHARK }.shape(grain);
    // Its tail has the longer half above.
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        if p[6] == TAIL {
            let up = p[9] > 0.0;
            let out = (ROOT - p[0]).max(0.0);
            p[0] -= if up { 0.30 * out } else { -0.30 * out };
            p[2] *= if up { 1.0 } else { 0.62 };
        }
    }
    for side in [1.0_f32, -1.0] {
        wing(
            &mut shape,
            [[0.150, side * 0.045, -0.030], [0.115, side * 0.150, -0.050], [0.000, side * 0.235, -0.078]],
            &[(0.0, 0.105), (0.35, 0.080), (0.80, 0.036), (1.0, 0.003)],
            &[(0.0, 0.012), (0.6, 0.006), (1.0, 0.001)],
            grain,
            |_, t, _| [FIN, t * 6.0, t, 0.0],
        );
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    const ALL: [Kind; 11] = [CLOWN, TANG, SAIL, BUTTERFLY, IDOL, ANGEL, ANTHIAS, CHROMIS, FUSILIER, PARROT, GROUPER];

    #[test]
    fn a_curve_goes_through_its_places_and_not_past_them() {
        for curve in ALL.iter().flat_map(|k| [k.back, k.belly, k.half]) {
            assert!(curve.is_sorted_by(|a, b| a.0 < b.0));
            for (x, y) in curve {
                assert!((on(curve, *x) - y).abs() < 1e-5);
            }
            let (low, high) = curve.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.1), h.max(p.1)));
            assert!((0..=200).map(|i| on(curve, i as f32 / 200.0)).all(|y| y >= low - 1e-5 && y <= high + 1e-5));
        }
    }

    /// What is solid is lit by which way it faces, so that is out.
    #[test]
    fn skin_faces_out() {
        for (n, kind) in ALL.iter().chain([&SHARK]).enumerate() {
            let shape = kind.shape(1);
            for p in shape.points.as_chunks::<POINT>().0.iter().filter(|p| p[6] == BODY && p[7] > 0.0) {
                let mid = (on(kind.back, p[7]) + on(kind.belly, p[7])) * 0.5;
                assert!(p[4] * p[1] + p[5] * (p[2] - mid) > 0.0, "{n}: {p:?}");
            }
        }
        for p in turtle(1).points.as_chunks::<POINT>().0.iter().filter(|p| p[6] == BODY && p[7].hypot(p[8]) < 0.9) {
            assert!(p[5] * p[9] > 0.0, "{p:?}");
        }
    }

    /// No part of an animal hangs in the water beside it: every fin and limb
    /// has its root on what bears it.
    #[test]
    fn nothing_floats_beside_its_body() {
        for (n, shape) in ALL.iter().map(|k| k.shape(1)).chain([shark(1), turtle(1)]).enumerate() {
            let points = shape.points.as_chunks::<POINT>().0;
            assert!(points.iter().all(|p| p.iter().all(|v| v.is_finite())), "{n}");
            assert!(shape.order.iter().all(|i| (*i as usize) < points.len()), "{n}");
            let bears: Vec<_> = points.iter().filter(|p| p[6] == BODY).collect();
            for p in points.iter().filter(|p| p[6] != BODY && p[6] != SKIN && p[6] != EYE && p[8] == 0.0) {
                let near = bears.iter().map(|b| (b[0] - p[0]).hypot(b[1] - p[1]).hypot(b[2] - p[2])).fold(f32::MAX, f32::min);
                assert!(near < 0.09, "{n}: {p:?} is {near} off");
            }
        }
    }
}
