//! The birds of the winter wood, feather by feather: red cardinals and their
//! brown hens, mourning doves, and a barred owl. Each is built of a few stiff
//! parts that flock.rs moves. A bird faces along x, its left is along y.

use super::conifers::what;
use super::plants::ball;
use super::shape::{add, cross, mix, noise, on, step, sub, times, unit, Curve, Dice, Shape, V3};

/// What a bird has: soft feathers, those it flies with, horn, and eyes.
pub(super) const DOWN: f32 = 20.0;
const VANE: f32 = 21.0;
pub(super) const HORN: f32 = 22.0;
pub(super) const EYE: f32 = 23.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Cardinal,
    Hen,
    Dove,
    Owl,
}

impl Kind {
    pub(super) const ALL: [Kind; 4] = [Kind::Cardinal, Kind::Hen, Kind::Dove, Kind::Owl];
}

/// The stiff parts of a bird, in this order. An arm is a wing's inner half
/// when it is spread, a hand its outer.
pub(super) const TORSO: usize = 0;
pub(super) const HEAD: usize = 1;
pub(super) const TAIL: usize = 2;
pub(super) const FOLDED: usize = 3;
pub(super) const EYES: usize = 4;
pub(super) const ARM: usize = 5;
pub(super) const HAND: usize = 6;
/// Those of the other side.
pub(super) const ARM_R: usize = 7;
pub(super) const HAND_R: usize = 8;
/// The neck's pieces, from the body up. An owl has no neck to speak of.
pub(super) const NECK: usize = 9;
pub(super) const NECKS: usize = 4;
/// The legs', each left and right.
pub(super) const THIGH: usize = NECK + NECKS;
pub(super) const SHANK: usize = THIGH + 2;
pub(super) const TOES: usize = SHANK + 2;
pub(super) const PARTS: usize = TOES + 2;

/// How large a bird is and where its parts are joined, in meters.
pub(super) struct Frame {
    /// Where the neck, the rump and the shoulder are on the torso.
    pub(super) neck: V3,
    pub(super) rump: V3,
    pub(super) shoulder: V3,
    /// How far out along the arm the hand is joined.
    pub(super) wrist: f32,
    /// How high its middle is over what it holds on to, and over the ground
    /// it walks on.
    pub(super) high: f32,
    pub(super) stands: f32,
    /// Where the neck leaves the body, and where it comes to the head.
    pub(super) nape: [V3; 2],
    /// Where a leg is joined, and how long its two bones are.
    pub(super) hip: V3,
    pub(super) thigh: f32,
    pub(super) shank: f32,
    /// How far off the middle its feet are.
    pub(super) apart: f32,
}

pub(super) fn frame(kind: Kind) -> Frame {
    match kind {
        Kind::Cardinal | Kind::Hen => Frame {
            neck: [0.043, 0.0, 0.010],
            rump: [-0.056, 0.0, 0.004],
            shoulder: [0.024, 0.024, 0.012],
            wrist: 0.060,
            high: 0.046,
            stands: 0.060,
            nape: [[0.034, 0.0, 0.006], [-0.004, 0.0, -0.006]],
            hip: [-0.016, 0.012, -0.018],
            thigh: 0.030,
            shank: 0.026,
            apart: 0.0115,
        },
        Kind::Dove => Frame {
            neck: [0.074, 0.0, 0.026],
            rump: [-0.080, 0.0, 0.006],
            shoulder: [0.038, 0.032, 0.016],
            wrist: 0.095,
            high: 0.056,
            stands: 0.074,
            nape: [[0.062, 0.0, 0.013], [-0.004, 0.0, -0.005]],
            hip: [-0.012, 0.017, -0.026],
            thigh: 0.034,
            shank: 0.027,
            apart: 0.0140,
        },
        Kind::Owl => Frame {
            neck: [0.125, 0.0, 0.004],
            rump: [-0.120, 0.0, -0.010],
            shoulder: [0.075, 0.070, 0.020],
            wrist: 0.210,
            high: 0.140,
            stands: 0.140,
            nape: [[0.0; 3]; 2],
            hip: [-0.055, 0.036, -0.030],
            thigh: 0.068,
            shank: 0.052,
            apart: 0.0360,
        },
    }
}

/// How long a piece of the neck is, from its middle to the next one's.
pub(super) fn neck_long(kind: Kind) -> f32 {
    if kind == Kind::Dove { 0.0080 } else { 0.0062 }
}

/// The torso: along it from the breast, 0, to the rump, 1.
pub(super) struct Trunk {
    pub(super) front: f32,
    pub(super) back: f32,
    pub(super) wide: &'static Curve,
    pub(super) up: &'static Curve,
    pub(super) down: &'static Curve,
}

const SMALL: Trunk = Trunk {
    front: 0.052,
    back: -0.064,
    wide: &[(0.0, 0.010), (0.10, 0.0200), (0.30, 0.0315), (0.50, 0.0340), (0.72, 0.0270), (0.90, 0.0150), (1.0, 0.0080)],
    up: &[(0.0, 0.010), (0.10, 0.0190), (0.30, 0.0270), (0.50, 0.0270), (0.72, 0.0215), (0.90, 0.0130), (1.0, 0.0080)],
    down: &[(0.0, 0.012), (0.10, 0.0250), (0.30, 0.0370), (0.50, 0.0385), (0.72, 0.0300), (0.90, 0.0150), (1.0, 0.0070)],
};
const PLUMP: Trunk = Trunk {
    front: 0.092,
    back: -0.092,
    wide: &[(0.0, 0.010), (0.12, 0.0175), (0.28, 0.0370), (0.48, 0.0480), (0.70, 0.0390), (0.90, 0.0190), (1.0, 0.0100)],
    up: &[(0.0, 0.018), (0.12, 0.0250), (0.28, 0.0340), (0.48, 0.0360), (0.70, 0.0290), (0.90, 0.0160), (1.0, 0.0100)],
    down: &[(0.0, 0.006), (0.12, 0.0190), (0.28, 0.0480), (0.48, 0.0560), (0.70, 0.0400), (0.90, 0.0180), (1.0, 0.0090)],
};
const LARGE: Trunk = Trunk {
    front: 0.160,
    back: -0.150,
    wide: &[(0.0, 0.050), (0.15, 0.0830), (0.38, 0.0980), (0.60, 0.0900), (0.82, 0.0560), (1.0, 0.0220)],
    up: &[(0.0, 0.040), (0.15, 0.0640), (0.38, 0.0740), (0.60, 0.0700), (0.82, 0.0470), (1.0, 0.0200)],
    down: &[(0.0, 0.050), (0.15, 0.0800), (0.38, 0.0960), (0.60, 0.0880), (0.82, 0.0540), (1.0, 0.0200)],
};

impl Trunk {
    /// The skin at `t` along it and an angle from its back, to the left.
    pub(super) fn at(&self, t: f32, a: f32) -> V3 {
        let (s, c) = a.sin_cos();
        let high = if c > 0.0 { on(self.up, t) } else { on(self.down, t) };
        [mix(self.front, self.back, t), on(self.wide, t) * s, high * c]
    }

    /// The way out of it there.
    pub(super) fn out(&self, t: f32, a: f32) -> V3 {
        let (t, d) = (t.clamp(0.02, 0.98), 0.015);
        let along = sub(self.at(t + d, a), self.at(t - d, a));
        let round = sub(self.at(t, a + 0.05), self.at(t, a - 0.05));
        unit(cross(round, along))
    }

    /// By how far along x it is.
    fn side(&self, x: f32, a: f32, off: f32) -> V3 {
        let t = ((self.front - x) / (self.front - self.back)).clamp(0.02, 1.0);
        let p = add(self.at(t, a), times(self.out(t, a), off));
        [x, p[1], p[2]]
    }
}

/// A color in one number: seven bits each of their square roots.
pub(super) fn packed(c: V3) -> f32 {
    let bits = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 127.0).round();
    bits(c[0]) * 16384.0 + bits(c[1]) * 128.0 + bits(c[2])
}

/// And out of it again, in bytes that rays read.
pub(super) fn unpacked(v: f32) -> V3 {
    let v = v.round();
    [(v / 16384.0).floor(), (v / 128.0).floor() % 128.0, v % 128.0].map(|c| (c / 127.0) * (c / 127.0))
}

/// Which feathers they are, for the paint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tract {
    Body,
    Neck,
    Head,
    Crest,
    Cover,
    Flight,
    Tail,
}

/// The color of a feather: which kind of bird, where on it, and a number of
/// its own. `p` is in the part it belongs to.
fn paint(kind: Kind, tract: Tract, p: V3, luck: f32) -> V3 {
    let shade = 0.82 + 0.36 * luck;
    let c = match kind {
        Kind::Cardinal => match tract {
            Tract::Head => {
                // The black about its bill, down to the chin.
                let mask = step(0.0065, 0.0100, (p[0] - 0.0165).hypot(p[1] * 0.62).hypot((p[2] + 0.0035) * 0.80));
                let red = [0.560, 0.022, 0.014];
                [mix(0.008, red[0], mask), mix(0.007, red[1], mask), mix(0.007, red[2], mask)]
            }
            Tract::Crest => [0.500, 0.018, 0.012],
            Tract::Neck => [0.585, 0.025, 0.015],
            Tract::Body if p[2] > 0.010 => [mix(0.420, 0.250, step(0.010, 0.022, p[2])), 0.030, 0.024],
            Tract::Body => [0.610, 0.028, 0.016],
            Tract::Cover => [0.330, 0.028, 0.022],
            Tract::Flight | Tract::Tail => [0.260, 0.022, 0.018],
        },
        Kind::Hen => match tract {
            Tract::Head => {
                let mask = step(0.0060, 0.0105, (p[0] - 0.0165).hypot(p[1] * 0.62).hypot((p[2] + 0.0035) * 0.80));
                [mix(0.050, 0.330, mask), mix(0.042, 0.215, mask), mix(0.038, 0.130, mask)]
            }
            Tract::Crest => [0.330, 0.085, 0.050],
            Tract::Neck => [mix(0.400, 0.270, step(-0.004, 0.010, p[2])), mix(0.255, 0.180, step(-0.004, 0.010, p[2])), 0.125],
            Tract::Body if p[2] > 0.008 => [0.235, 0.165, 0.112],
            Tract::Body => [0.420, 0.270, 0.155],
            Tract::Cover => [0.240, 0.125, 0.085],
            Tract::Flight | Tract::Tail => [0.260, 0.070, 0.045],
        },
        Kind::Dove => match tract {
            Tract::Head | Tract::Crest => {
                // Rosy below, gray on the crown, and a dark spot under the ear.
                let crown = step(0.002, 0.012, p[2]);
                let spot = step(0.0036, 0.0022, (p[0] + 0.0045).hypot((p[2] + 0.0075) * 1.2)) * step(0.004, 0.008, p[1].abs());
                let c = [mix(0.500, 0.330, crown), mix(0.320, 0.225, crown), mix(0.215, 0.155, crown)];
                c.map(|v| mix(v, 0.030, spot * 0.9))
            }
            Tract::Neck => {
                let back = step(0.000, 0.012, p[2]);
                [mix(0.545, 0.340, back), mix(0.330, 0.225, back), mix(0.222, 0.150, back)]
            }
            Tract::Body => {
                let back = step(-0.004, 0.020, p[2]);
                let breast = step(0.0, 0.060, p[0]);
                [mix(mix(0.520, 0.560, breast), 0.300, back), mix(mix(0.375, 0.330, breast), 0.190, back), mix(mix(0.235, 0.220, breast), 0.115, back)]
            }
            // A few of them have a black spot each.
            Tract::Cover if luck > 0.88 => return [0.020, 0.018, 0.018],
            Tract::Cover => [0.320, 0.215, 0.140],
            Tract::Flight => [0.150, 0.112, 0.088],
            Tract::Tail => [0.260, 0.185, 0.130],
        },
        Kind::Owl => match tract {
            Tract::Head | Tract::Crest => {
                if p[0] > 0.018 {
                    // Rings about each eye, dark and pale by turns.
                    let far = (p[1].abs() - 0.028).hypot(p[2] - 0.004);
                    let ring = 0.5 + 0.5 * (far * 820.0).sin();
                    let brow = step(0.016, 0.004, p[1].abs());
                    let pale = mix(mix(0.135, 0.330, ring), 0.520, brow);
                    let rim = step(0.040, 0.047, far);
                    [mix(pale, 0.080, rim), mix(pale * 0.90, 0.058, rim), mix(pale * 0.76, 0.040, rim)]
                } else {
                    bars(p[0] * 0.9 + p[2] * 0.5, 0.017, luck)
                }
            }
            Tract::Neck => bars(p[0], 0.018, luck),
            Tract::Body if p[2] < 0.012 => {
                // Bars across the breast, and streaks down the belly.
                if p[0] > 0.055 {
                    bars(p[0], 0.018, luck)
                } else {
                    let streak = step(0.66, 0.74, 0.5 + 0.5 * (p[1] * 330.0).sin());
                    let c = [0.560, 0.470, 0.350];
                    let d = [0.115, 0.066, 0.036];
                    [0, 1, 2].map(|i| mix(c[i], d[i], streak))
                }
            }
            Tract::Body | Tract::Cover => {
                if luck > 0.66 { [0.500, 0.430, 0.330] } else { [0.135, 0.085, 0.052] }
            }
            Tract::Flight | Tract::Tail => [0.150, 0.098, 0.062],
        },
    };
    c.map(|v| v * shade)
}

/// Pale and dark by turns.
fn bars(at: f32, apart: f32, luck: f32) -> V3 {
    let dark = step(0.35, 0.65, 0.5 + 0.5 * (at / apart * std::f32::consts::TAU).sin()) * (0.85 + 0.15 * luck);
    [mix(0.500, 0.120, dark), mix(0.420, 0.072, dark), mix(0.310, 0.042, dark)]
}

/// One feather that grows at `root` along `way` on what faces `out`.
pub(super) struct Quill {
    pub(super) root: V3,
    pub(super) way: V3,
    pub(super) out: V3,
    pub(super) long: f32,
    pub(super) wide: f32,
    /// How far its tip stands off.
    pub(super) lifts: f32,
    pub(super) kind: f32,
    pub(super) open: f32,
    pub(super) color: V3,
}

pub(super) fn quill(shape: &mut Shape, q: &Quill) {
    let side = unit(cross(q.out, q.way));
    let out = cross(q.way, side);
    let first = shape.len() as u32;
    let stiff = q.kind == VANE;
    let rows: &[(f32, f32)] = if stiff { &[(0.0, 0.40), (0.22, 0.90), (0.50, 1.0), (0.78, 0.92), (0.93, 0.62), (1.0, 0.12)] } else { &[(0.0, 0.45), (0.35, 0.95), (0.68, 0.95), (0.90, 0.60), (1.0, 0.10)] };
    let color = packed(q.color);
    for (t, w) in rows {
        for v in [-1.0_f32, 0.0, 1.0] {
            let arch = -0.30 * q.wide * w * v * v;
            let p = add(q.root, add(times(q.way, q.long * t), add(times(side, v * w * q.wide), times(out, arch + q.lifts * q.long * t * (1.5 - 0.5 * t)))));
            let n = unit(add(add(out, times(side, 0.60 * v)), times(q.way, 0.30 * t - 0.10)));
            shape.point(p, n, [what(q.kind, q.open * mix(0.55, 1.0, *t)), v, color, *t]);
        }
    }
    for j in 0..rows.len() as u32 - 1 {
        for k in 0..2 {
            let a = first + j * 3 + k;
            shape.quad(a, a + 1, a + 4, a + 3);
        }
    }
}

/// Feathers all over a trunk, each row over the next behind it.
fn plumage(shape: &mut Shape, dice: &mut Dice, trunk: &Trunk, kind: Kind, size: f32) {
    // What is seen between them.
    shape.loft((22, 16), |t, a| {
        // Round in front, or one could look into it past the neck.
        let (on_, ring) = ((t * 1.2 - 0.2).max(0.0), (t / 0.17).min(1.0));
        let p = trunk.at(on_, a);
        let ring = 0.93 * (1.0 - (1.0 - ring) * (1.0 - ring)).sqrt();
        [p[0] + (0.17 - t).max(0.0) * 0.012, p[1] * ring, p[2] * ring]
    }, |t, a| [what(DOWN, 0.35), 0.5, packed(times(paint(kind, Tract::Body, trunk.at((t * 1.2 - 0.2).max(0.0), a), 0.4), if t < 0.2 { 0.8 } else { 0.45 })), 0.5]);
    let long = trunk.front - trunk.back;
    let rows = (long / (size * 0.42)) as usize;
    for i in 0..rows {
        let t = (i as f32 + 0.3) / rows as f32 * 0.97;
        let round = 3.2 * (on(trunk.wide, t) + 0.5 * on(trunk.up, t) + 0.5 * on(trunk.down, t));
        let many = (round / (size * 0.46)).max(7.0) as usize;
        for k in 0..many {
            let a = (k as f32 + 0.5 * (i % 2) as f32 + dice.about(0.20)) / many as f32 * std::f32::consts::TAU;
            let t = (t + dice.about(0.010)).clamp(0.0, 0.97);
            let (root, out) = (trunk.at(t, a), trunk.out(t, a));
            let way = unit(sub(trunk.at((t + 0.05).min(1.0), a + dice.about(0.05)), root));
            // The ruffled ones stand off a little more.
            let lifts = 0.10 + 0.10 * dice.roll();
            let color = paint(kind, Tract::Body, root, dice.roll());
            quill(shape, &Quill { root, way, out, long: size * dice.between(0.90, 1.20), wide: size * 0.36, lifts, kind: DOWN, open: 0.80 + 0.2 * dice.roll(), color });
        }
    }
}

/// Feathers over a head, from the bill back. `at` is its skin by how far back
/// and an angle, as a trunk's.
fn crown(shape: &mut Shape, dice: &mut Dice, (kind, tract): (Kind, Tract), at: &impl Fn(f32, f32) -> V3, size: f32, long: f32) {
    shape.loft((14, 16), |t, a| times(at(t, a), 0.95), |t, a| [what(DOWN, 0.4), 0.5, packed(times(paint(kind, tract, at(t, a), 0.4), 0.55)), 0.5]);
    let rows = (long / (size * 0.40)) as usize;
    for i in 0..rows {
        let t = 0.04 + 0.94 * i as f32 / rows as f32;
        let wide = at(t, 1.57)[1].abs();
        let many = ((wide * 6.3) / (size * 0.46)).max(6.0) as usize;
        for k in 0..many {
            let a = (k as f32 + 0.5 * (i % 2) as f32 + dice.about(0.2)) / many as f32 * std::f32::consts::TAU;
            let (root, next) = (at(t, a), at((t + 0.06).min(1.0), a));
            let round = sub(at(t, a + 0.05), at(t, a - 0.05));
            let along = sub(at((t + 0.02).min(1.0), a), at((t - 0.02).max(0.0), a));
            let out = unit(cross(round, along));
            let color = paint(kind, tract, root, dice.roll());
            quill(shape, &Quill { root, way: unit(sub(next, root)), out, long: size * dice.between(0.9, 1.2), wide: size * 0.36, lifts: 0.10 + 0.12 * dice.roll(), kind: DOWN, open: 1.0, color });
        }
    }
}

/// A bill: `long` from its root, which is `r` thick up and aside, bent down
/// by `hook` at its tip.
fn bill(shape: &mut Shape, root: V3, long: f32, r: (f32, f32), hook: f32, color: V3) {
    let c = packed(color);
    for (part, share) in [(0.62_f32, 1.0_f32), (-0.38, 0.86)] {
        shape.loft((9, 10), |t, a| {
            let thin = (1.0 - t).powf(0.72);
            let (s, co) = a.sin_cos();
            let up = if (co > 0.0) == (part > 0.0) { co } else { co * 0.10 };
            add(root, [long * share * t, r.1 * thin * s, r.0 * 2.0 * part.abs() * thin * up - hook * t * t * f32::from(part > 0.0) - 0.3 * hook * t * t * f32::from(part < 0.0)])
        }, |t, _| [what(HORN, 0.95), 0.5, c, t]);
    }
}

fn heads(kind: Kind, dice: &mut Dice) -> (Shape, Shape) {
    let (mut head, mut eyes) = (Shape::default(), Shape::default());
    // Its middle, how long, wide and high half of it is.
    let (mid, half): (V3, V3) = match kind {
        Kind::Cardinal | Kind::Hen => ([0.0; 3], [0.0190, 0.0150, 0.0155]),
        Kind::Dove => ([0.0; 3], [0.0180, 0.0128, 0.0142]),
        Kind::Owl => ([0.0; 3], [0.0580, 0.0760, 0.0680]),
    };
    let at = move |t: f32, a: f32| {
        let (ring, along) = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin_cos();
        let (s, c) = a.sin_cos();
        let mut p = [half[0] * along, half[1] * ring * s, half[2] * ring * c];
        if kind == Kind::Owl && p[0] > 0.0 {
            // Its face is flat, and hollow about each eye.
            let far = (p[1].abs() - 0.028).hypot(p[2] - 0.004);
            p[0] = p[0] * 0.62 + 0.010 - 0.012 * (-(far / 0.024).powi(2)).exp() + 0.010 * (-(p[1] / 0.010).powi(2)).exp();
        }
        add(mid, p)
    };
    let (size, long) = match kind {
        Kind::Owl => (0.0150, 0.21),
        Kind::Dove => (0.0046, 0.050),
        _ => (0.0060, 0.052),
    };
    crown(&mut head, dice, (kind, Tract::Head), &at, size, long);
    let (eye, r) = match kind {
        Kind::Cardinal | Kind::Hen => ([0.0062, 0.0128, 0.0028], 0.0026),
        Kind::Dove => ([0.0050, 0.0108, 0.0024], 0.0026),
        Kind::Owl => ([0.0335, 0.0280, 0.0040], 0.0105),
    };
    for side in [1.0, -1.0] {
        let at = [eye[0], eye[1] * side, eye[2]];
        ball(&mut eyes, at, r, (12, 8), |_, _| 1.0, |_| [what(EYE, 0.9), 0.0, packed([0.012, 0.007, 0.005]), 0.0]);
        // The lids about it: blue on a dove.
        let lid = match kind {
            Kind::Dove => [0.300, 0.420, 0.480],
            Kind::Owl => [0.045, 0.034, 0.028],
            Kind::Cardinal => [0.110, 0.010, 0.008],
            Kind::Hen => [0.120, 0.085, 0.060],
        };
        let out = unit(at);
        ball(&mut head, sub(at, times(out, r * 0.42)), r * 1.16, (10, 7), |_, _| 1.0, |_| [what(HORN, 0.7), 0.0, packed(lid), 0.0]);
    }
    match kind {
        Kind::Cardinal => bill(&mut head, [0.0150, 0.0, -0.0022], 0.0150, (0.0062, 0.0056), 0.0028, [0.640, 0.130, 0.045]),
        Kind::Hen => bill(&mut head, [0.0150, 0.0, -0.0022], 0.0148, (0.0060, 0.0054), 0.0028, [0.600, 0.170, 0.070]),
        Kind::Dove => bill(&mut head, [0.0160, 0.0, -0.0010], 0.0150, (0.0019, 0.0019), 0.0020, [0.045, 0.038, 0.036]),
        Kind::Owl => {
            let mut beak = Shape::default();
            bill(&mut beak, [0.0; 3], 0.026, (0.0085, 0.0075), 0.012, [0.560, 0.390, 0.100]);
            // It points down more than ahead.
            let (s, c) = (-1.05_f32).sin_cos();
            for p in beak.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
                let turned = |x: f32, z: f32| (x * c - z * s, x * s + z * c);
                ((p[0], p[2]), (p[3], p[5])) = (turned(p[0], p[2]), turned(p[3], p[5]));
            }
            head.put(&beak, [0.0400, 0.0, -0.0080], 0.0, 1.0);
        }
    }
    if matches!(kind, Kind::Cardinal | Kind::Hen) {
        // The crest: the longer the farther back, all toward one peak.
        for n in 0..90 {
            let t = (n % 18) as f32 / 17.0;
            let a = ((n / 18) as f32 - 2.0) * 0.26 + dice.about(0.12);
            let root = at(mix(0.20, 0.64, t), a);
            // Thin from side to side, and ragged along its edge.
            let peak = [mix(-0.0060, -0.0250, t) + dice.about(0.002), dice.about(0.0016), mix(0.0290, 0.0275, t) + dice.about(0.003)];
            let way = unit(sub(peak, root));
            let out = unit([0.55, a, 0.75]);
            let far = sub(peak, root);
            let long = (far[0].hypot(far[2]) * dice.between(0.70, 1.04)).min(0.024);
            quill(&mut head, &Quill { root, way, out, long, wide: 0.0024, lifts: 0.0, kind: DOWN, open: 1.0, color: paint(kind, Tract::Crest, root, dice.roll()) });
        }
    }
    (head, eyes)
}

/// How a kind's wings and tail are.
struct Wing {
    /// Along the body: where the wrist lies when it is folded, where its long
    /// feathers end and where the shorter ones do.
    wrist: f32,
    ends: f32,
    short: f32,
    /// Spread: how deep from front to back, and how long the hand is.
    deep: f32,
    hand: f32,
    /// The tail: how long, how wide each of its feathers, and how much longer
    /// those amid are.
    tail: f32,
    vane: f32,
    points: f32,
}

fn wing(kind: Kind) -> Wing {
    match kind {
        Kind::Cardinal | Kind::Hen => Wing { wrist: 0.030, ends: -0.076, short: -0.056, deep: 0.062, hand: 0.082, tail: 0.104, vane: 0.0068, points: 0.10 },
        Kind::Dove => Wing { wrist: 0.050, ends: -0.128, short: -0.074, deep: 0.088, hand: 0.142, tail: 0.142, vane: 0.0078, points: 0.48 },
        Kind::Owl => Wing { wrist: 0.095, ends: -0.215, short: -0.165, deep: 0.230, hand: 0.290, tail: 0.200, vane: 0.0230, points: 0.08 },
    }
}

fn trunk(kind: Kind) -> &'static Trunk {
    match kind {
        Kind::Cardinal | Kind::Hen => &SMALL,
        Kind::Dove => &PLUMP,
        Kind::Owl => &LARGE,
    }
}

/// Both wings laid along the body: the long feathers below, the shorter over
/// them, and rows of small ones over the roots of those.
fn folded(kind: Kind, dice: &mut Dice) -> Shape {
    let (t, w) = (trunk(kind), wing(kind));
    let mut left = Shape::default();
    let thick = on(t.wide, 0.5);
    let lay = |shape: &mut Shape, from: (f32, f32), to: (f32, f32), off: (f32, f32), wide: f32, tract: Tract, luck: f32| {
        let (root, tip) = (t.side(from.0, from.1, off.0), t.side(to.0, to.1, off.1));
        let mid = t.side(0.5 * (from.0 + to.0), 0.5 * (from.1 + to.1), 0.0);
        let out = unit([0.0, mid[1], mid[2] + 0.15 * thick]);
        let way = sub(tip, root);
        let long = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
        let kind_ = if matches!(tract, Tract::Flight) { VANE } else { DOWN };
        quill(shape, &Quill { root, way: unit(way), out, long, wide, lifts: 0.02, kind: kind_, open: 0.95, color: paint(kind, tract, root, luck) });
    };
    let e = thick * 0.012;
    // The hand's, one beside the other along the lower edge.
    for n in 0..8 {
        let f = n as f32 / 7.0;
        lay(&mut left, (mix(0.0, -0.3 * thick, f), mix(1.78, 1.55, f)), (mix(w.ends, w.short * 1.02, f), mix(0.52, 0.80, f)), (e * (1.0 + f), e * (2.0 + 2.0 * f)), thick * 0.20, Tract::Flight, 0.3 + 0.4 * (n % 2) as f32);
    }
    // The arm's, up to those that lie on the back.
    for n in 0..8 {
        let f = n as f32 / 7.0;
        lay(&mut left, (mix(0.10, 0.25, f) * thick, mix(1.72, 0.85, f)), (mix(w.short, w.short * 0.62, f), mix(1.05, 0.34, f)), (e * (3.0 + 2.0 * f), e * (4.0 + 3.0 * f)), thick * 0.24, Tract::Flight, 0.25 + 0.5 * (n % 2) as f32);
    }
    for (row, (many, back, long, off)) in [(12, -0.10, 0.75, 6.0), (13, 0.18, 0.56, 7.5), (13, 0.40, 0.46, 9.0), (12, 0.58, 0.40, 10.0), (11, 0.74, 0.34, 10.5)].into_iter().enumerate() {
        for n in 0..many {
            let f = (n as f32 + 0.5 * (row % 2) as f32 + dice.about(0.15)) / many as f32;
            let x = w.wrist * 0.55 * (back + 0.35) - 0.25 * thick * (1.0 - f) * (1.0 - back) + 0.012 * thick;
            let a = mix(1.92, 0.42, f);
            lay(&mut left, (x, a), (x - thick * long * 1.15, a - 0.12), (e * off, e * (off + 1.0)), thick * 0.135, Tract::Cover, dice.roll());
        }
    }
    both_sides(&left)
}

/// It and its mirror image.
fn both_sides(left: &Shape) -> Shape {
    let mut all = left.clone();
    all.put(&mirrored(left), [0.0; 3], 0.0, 1.0);
    all
}

fn mirrored(left: &Shape) -> Shape {
    let mut right = left.clone();
    for p in right.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        (p[1], p[4]) = (-p[1], -p[4]);
    }
    right
}

/// A spread wing's inner half, out along y from the shoulder, and its hand,
/// from the wrist.
fn spread(kind: Kind, dice: &mut Dice) -> (Shape, Shape) {
    let (w, wrist) = (wing(kind), frame(kind).wrist);
    let (mut arm, mut hand) = (Shape::default(), Shape::default());
    let up = [0.0, 0.0, 1.0];
    let mut lay = |shape: &mut Shape, root: V3, way: V3, long: f32, wide: f32, tract: Tract, over: f32| {
        let kind_ = if tract == Tract::Flight { VANE } else { DOWN };
        let color = paint(kind, tract, [0.0, 0.0, 0.02], dice.roll());
        quill(shape, &Quill { root: add(root, [0.0, 0.0, over]), way: unit(way), out: up, long, wide, lifts: -0.05, kind: kind_, open: 0.95, color });
    };
    let thin = w.deep * 0.012;
    for n in 0..9 {
        let y = wrist * (n as f32 + 0.3) / 9.0;
        lay(&mut arm, [-0.12 * w.deep, y, 0.0], [-1.0, 0.10, 0.0], w.deep * 0.86, w.deep * 0.115, Tract::Flight, thin * 0.2 * n as f32);
    }
    for n in 0..10 {
        // Fanned from straight back to nearly straight out.
        let f = n as f32 / 9.0;
        let a = mix(0.10, 1.38, f.powf(0.85));
        let long = mix(w.deep * 0.84, w.hand, step(0.0, 0.85, f)) * mix(1.0, 0.86, step(0.80, 1.0, f));
        lay(&mut hand, [-0.10 * w.deep * (1.0 - f), 0.30 * w.hand * f, 0.0], [-a.cos(), a.sin(), 0.0], long, w.deep * mix(0.120, 0.080, f), Tract::Flight, thin * 0.2 * n as f32);
    }
    for (row, (long, back)) in [(0.46, 0.10), (0.34, 0.02), (0.25, -0.05)].into_iter().enumerate() {
        for over in [1.0, -1.0] {
            let lift = over * thin * (3.0 + row as f32);
            for n in 0..11 {
                let y = wrist * (n as f32 + 0.5 * (row % 2) as f32) / 10.5;
                lay(&mut arm, [-back * w.deep, y, 0.0], [-1.0, 0.12, 0.0], w.deep * long, w.deep * 0.085, Tract::Cover, lift);
                let f = n as f32 / 10.0;
                let a = mix(0.15, 1.30, f);
                lay(&mut hand, [-back * w.deep * (1.0 - f), 0.36 * w.hand * f, 0.0], [-a.cos(), a.sin(), 0.0], w.deep * long * 0.85, w.deep * 0.075, Tract::Cover, lift);
            }
        }
    }
    // The bones along its front edge.
    let bone = packed(paint(kind, Tract::Cover, [0.0, 0.0, 0.02], 0.5));
    arm.tube(&[[-0.02 * w.deep, -0.1 * wrist, 0.0], [0.05 * w.deep, 0.5 * wrist, 0.0], [0.0, 1.02 * wrist, 0.0]], &[w.deep * 0.085, w.deep * 0.065, w.deep * 0.050], 8, |_| [what(DOWN, 0.9), 0.5, bone, 0.5]);
    hand.tube(&[[0.0, 0.0, 0.0], [-0.01, 0.22 * w.hand, 0.0], [-0.03, 0.40 * w.hand, 0.0]], &[w.deep * 0.050, w.deep * 0.036, w.deep * 0.012], 8, |_| [what(DOWN, 0.9), 0.5, bone, 0.5]);
    (arm, hand)
}

fn tail(kind: Kind, dice: &mut Dice) -> Shape {
    let w = wing(kind);
    let mut shape = Shape::default();
    for n in 0..12 {
        // From the outside in, those amid on top.
        let f = 1.0 - (n / 2) as f32 / 5.0;
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        let long = w.tail * (1.0 - w.points * f);
        let mut color = paint(kind, Tract::Tail, [-0.1, 0.0, 0.02], 0.35 + 0.3 * dice.roll());
        if kind == Kind::Dove && f > 0.35 {
            // Its outer ones are edged with white.
            color = color.map(|c| mix(c, 0.62, 0.55));
        }
        let way = unit([-1.0, side * f * 0.075, 0.0]);
        quill(&mut shape, &Quill { root: [0.012, side * f * w.vane * 0.55, (1.0 - f) * w.vane * 0.12], way, out: [0.0, side * f * 0.25, 1.0], long: long + 0.012, wide: w.vane, lifts: -0.03, kind: VANE, open: 0.9, color });
    }
    // Small ones over their roots, above and below.
    for n in 0..26 {
        let (f, over) = (dice.about(1.0), if n % 2 == 0 { 1.0 } else { -1.0 });
        let root = [0.018 - 0.2 * w.vane * (n % 3) as f32, f * w.vane * 0.9, over * w.vane * 0.55];
        let color = paint(kind, Tract::Body, [-0.05, 0.0, over * 0.03], dice.roll());
        quill(&mut shape, &Quill { root, way: unit([-1.0, f * 0.15, -0.10 * over]), out: [0.0, 0.0, over], long: w.tail * 0.30, wide: w.vane * 0.55, lifts: 0.02, kind: DOWN, open: 0.9, color });
    }
    shape
}

/// A leg's upper half in its feathers, its lower half, and its toes. The
/// first two go along x from the joint they hang on.
fn leg(kind: Kind, dice: &mut Dice) -> [Shape; 3] {
    let f = frame(kind);
    // How thick the feathers are, the bone, and how long a toe is.
    let (thick, r, toe, color) = match kind {
        Kind::Cardinal | Kind::Hen => (0.0085, 0.0014, 0.0125, [0.120, 0.050, 0.040]),
        Kind::Dove => (0.0105, 0.0017, 0.0140, [0.420, 0.110, 0.095]),
        Kind::Owl => (0.0250, 0.0095, 0.0360, [0.420, 0.350, 0.250]),
    };
    let c = packed(color);
    let tint = |_: f32| [what(HORN, 0.6), 0.5, c, 0.5];
    let mut thigh = Shape::default();
    let long = f.thigh;
    // From the joint below up into the belly, so that its feathers point down.
    let at = move |t: f32, a: f32| {
        let ring = thick * on(&[(0.0, 0.10), (0.12, 0.72), (0.40, 1.0), (0.70, 0.62), (0.92, 0.26), (1.0, 0.06)], t);
        [mix(-0.10, 0.98, t) * long, ring * a.sin(), ring * a.cos()]
    };
    let under = [0.0, 0.0, -0.03];
    let size = thick * 0.75;
    thigh.loft((12, 12), |t, a| times(at(t, a), 0.96), |t, a| [what(DOWN, 0.4), 0.5, packed(times(paint(kind, Tract::Body, add(at(t, a), under), 0.4), 0.55)), 0.5]);
    for i in 0..8 {
        let t = 0.05 + 0.86 * i as f32 / 8.0;
        for k in 0..9 {
            let a = (k as f32 + 0.5 * (i % 2) as f32 + dice.about(0.2)) / 9.0 * std::f32::consts::TAU;
            let (root, next) = (at(t, a), at((t + 0.10).min(1.0), a));
            let color = paint(kind, Tract::Body, add([0.0, root[1], root[2] * 0.3], under), dice.roll());
            quill(&mut thigh, &Quill { root, way: unit(sub(next, root)), out: [0.0, a.sin(), a.cos()], long: size * dice.between(0.9, 1.2), wide: size * 0.40, lifts: 0.08, kind: DOWN, open: 0.7, color });
        }
    }
    let mut shank = Shape::default();
    shank.tube(&[[-0.06 * f.shank, 0.0, 0.0], [0.5 * f.shank, 0.0, 0.0], [f.shank, 0.0, 0.0]], &[r * 1.45, r * 1.05, r * 1.15], 8, tint);
    let mut toes = Shape::default();
    ball(&mut toes, [0.0; 3], r * 1.25, (8, 6), |_, _| 1.0, tint);
    for a in [-0.45_f32, 0.0, 0.45, std::f32::consts::PI] {
        let (s, co) = a.sin_cos();
        let l = if a > 2.0 { toe * 0.75 } else { toe };
        // Bent over what they hold.
        let at = |t: f32, z: f32| [l * t * co, l * t * s, z];
        toes.tube(&[at(0.0, 0.0), at(0.45, r * 0.5), at(0.85, -r * 0.5), at(1.0, -r * 2.3)], &[r * 0.85, r * 0.80, r * 0.65, r * 0.25], 6, tint);
    }
    [thigh, shank, toes]
}

/// The neck's pieces, along x from the body to the head, each with feathers
/// that lie over the one before.
fn necks(kind: Kind, dice: &mut Dice, size: f32) -> [Shape; NECKS] {
    // How wide and high it is where it leaves the body, and at the head.
    let ((wide, high), (thin, low)) = match kind {
        Kind::Dove => ((0.0190, 0.0215), (0.0116, 0.0126)),
        _ => ((0.0172, 0.0178), (0.0138, 0.0142)),
    };
    let half = neck_long(kind) * 1.75;
    std::array::from_fn(|n| {
        let mut piece = Shape::default();
        let t = n as f32 / (NECKS - 1) as f32;
        let (w, h) = (mix(wide, thin, t), mix(high, low, t));
        let at = move |t: f32, a: f32| {
            let (ring, along) = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin_cos();
            let ring = ring.max(0.0).powf(0.7);
            [half * along, w * ring * a.sin(), h * ring * a.cos()]
        };
        crown(&mut piece, dice, (kind, Tract::Neck), &at, size, half * 2.6);
        piece
    })
}

/// A kind's parts, each about the joint it moves in.
pub(super) fn build(kind: Kind) -> Vec<Shape> {
    let mut dice = Dice::new(kind as u32 * 77 + 5);
    let size = match kind {
        Kind::Owl => 0.026,
        Kind::Dove => 0.0082,
        _ => 0.0080,
    };
    let mut torso = Shape::default();
    plumage(&mut torso, &mut dice, trunk(kind), kind, size);
    // Where the neck starts, whichever way the head is turned.
    let (mid, half): (V3, V3) = match kind {
        Kind::Dove => ([0.068, 0.0, 0.010], [0.0225, 0.0190, 0.0245]),
        Kind::Owl => ([0.120, 0.0, 0.002], [0.050, 0.066, 0.058]),
        _ => ([0.037, 0.0, 0.005], [0.0165, 0.0172, 0.0185]),
    };
    let at = move |t: f32, a: f32| {
        let (ring, along) = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin_cos();
        [mid[0] + half[0] * along, mid[1] + half[1] * ring * a.sin(), mid[2] + half[2] * ring * a.cos()]
    };
    crown(&mut torso, &mut dice, (kind, Tract::Body), &at, size * 0.8, half[0] * 2.8);
    let (head, eyes) = heads(kind, &mut dice);
    let (arm, hand) = spread(kind, &mut dice);
    let (arm_r, hand_r) = (mirrored(&arm), mirrored(&hand));
    let tail = tail(kind, &mut dice);
    let folded = folded(kind, &mut dice);
    let mut parts = vec![torso, head, tail, folded, eyes, arm, hand, arm_r, hand_r];
    parts.extend(necks(kind, &mut dice, size * 0.8));
    // Left and right of a leg are alike.
    parts.extend(leg(kind, &mut dice).into_iter().flat_map(|one| [one.clone(), one]));
    parts
}

/// A number that is the same for the same two.
pub(super) fn luck(a: f32, b: f32) -> f32 {
    noise(a * 17.31 + 0.5, b * 9.73 + 0.5, 4242)
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn a_bird_is_whole_and_as_large_as_its_kind() {
        for (kind, long) in [(Kind::Cardinal, 0.22), (Kind::Hen, 0.22), (Kind::Dove, 0.31), (Kind::Owl, 0.48)] {
            let (parts, f) = (build(kind), frame(kind));
            assert_eq!(parts.len(), PARTS);
            for p in parts.iter().flat_map(|s| s.points.as_chunks::<POINT>().0) {
                assert!(p.iter().all(|v| v.is_finite()) && (20.0..24.0).contains(&p[6]), "{kind:?} {p:?}");
            }
            let reach = |part: usize, sign: f32| parts[part].points.as_chunks::<POINT>().0.iter().map(|p| p[0] * sign).fold(f32::MIN, f32::max);
            let all = f.neck[0] + reach(HEAD, 1.0) - f.rump[0] + reach(TAIL, -1.0);
            assert!((all / long - 1.0).abs() < 0.22, "{kind:?} is {all} m long");
            let faces: usize = parts.iter().map(|s| s.order.len() / 3).sum();
            assert!(faces < 110_000, "{kind:?}: {faces}");
        }
    }

    #[test]
    fn colors_come_out_as_they_went_in() {
        for c in [[0.56, 0.022, 0.014], [1.0, 1.0, 1.0], [0.0, 0.3, 0.9]] {
            let back = unpacked(packed(c));
            assert!((0..3).all(|i| (back[i] - c[i]).abs() < 0.012), "{c:?} {back:?}");
        }
    }
}
