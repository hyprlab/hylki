//! The rabbits of the winter wood: brown cottontails in their thick coats.
//! Each is built of a few stiff parts under tufts of fur, as the birds are,
//! and drawn as they are; warren.rs moves them. A rabbit faces along x, its
//! left is along y.

use super::birds::{packed, Quill, Trunk, DOWN, EYE, EYES, HEAD, HORN, PARTS, TAIL};
use super::conifers::what;
use super::joints::{bent, turned, Pose, Stance};
use super::plants::ball;
use super::shape::{add, cross, dot, mix, on, step, sub, times, unit, Dice, Shape, V3};

/// The parts it has where a bird has others; its head, its eyes and its tail
/// are where those of a bird are.
const RUMP: usize = 0;
const CHEST: usize = 3;
const EAR: usize = 5;
const WAIST: usize = 7;
const NECK: usize = 8;
const HAUNCH: usize = 9;
const SHIN: usize = 11;
const SOLE: usize = 13;
const ARM: usize = 15;
const PAW: usize = 17;

/// How long the bones of its legs are, in meters: the upper and the lower one
/// behind, the foot from its heel to its toes, and the two before.
const THIGH: f32 = 0.088;
const LOWER: f32 = 0.088;
const FOOT: f32 = 0.070;
const UPPER: f32 = 0.052;
const FORE: f32 = 0.060;

/// How much larger its head is than SKULL has it.
const GROWN: f32 = 1.14;

/// Where a leg is joined, on the left.
const HIP: V3 = [-0.030, 0.036, 0.010];
const SHOULDER: V3 = [0.022, 0.026, -0.010];

const BACK: Trunk = Trunk {
    front: 0.092,
    back: -0.094,
    wide: &[(0.0, 0.006), (0.05, 0.027), (0.16, 0.045), (0.42, 0.0600), (0.66, 0.0580), (0.86, 0.0400), (0.96, 0.0210), (1.0, 0.005)],
    up: &[(0.0, 0.006), (0.05, 0.026), (0.16, 0.044), (0.42, 0.0580), (0.66, 0.0560), (0.86, 0.0400), (0.96, 0.0220), (1.0, 0.005)],
    down: &[(0.0, 0.006), (0.05, 0.024), (0.16, 0.040), (0.42, 0.0520), (0.66, 0.0560), (0.86, 0.0420), (0.96, 0.0220), (1.0, 0.005)],
};
const FRONT: Trunk = Trunk {
    front: 0.062,
    back: -0.074,
    wide: &[(0.0, 0.005), (0.06, 0.022), (0.22, 0.0370), (0.50, 0.0430), (0.80, 0.0380), (0.95, 0.0200), (1.0, 0.005)],
    up: &[(0.0, 0.005), (0.06, 0.020), (0.22, 0.0340), (0.50, 0.0420), (0.80, 0.0400), (0.95, 0.0220), (1.0, 0.005)],
    down: &[(0.0, 0.006), (0.06, 0.028), (0.22, 0.0440), (0.50, 0.0480), (0.80, 0.0400), (0.95, 0.0200), (1.0, 0.005)],
};
/// The belly between those two, and the neck.
const MIDDLE: Trunk = Trunk {
    front: 0.074,
    back: -0.074,
    wide: &[(0.0, 0.005), (0.07, 0.028), (0.25, 0.0450), (0.55, 0.0520), (0.80, 0.0480), (0.94, 0.0280), (1.0, 0.005)],
    up: &[(0.0, 0.005), (0.07, 0.028), (0.25, 0.0440), (0.55, 0.0500), (0.80, 0.0460), (0.94, 0.0280), (1.0, 0.005)],
    down: &[(0.0, 0.005), (0.07, 0.028), (0.25, 0.0440), (0.55, 0.0490), (0.80, 0.0450), (0.94, 0.0280), (1.0, 0.005)],
};
const NAPE: Trunk = Trunk {
    front: 0.044,
    back: -0.050,
    wide: &[(0.0, 0.004), (0.08, 0.017), (0.30, 0.0255), (0.62, 0.0320), (0.90, 0.0240), (1.0, 0.004)],
    up: &[(0.0, 0.004), (0.08, 0.016), (0.30, 0.0240), (0.62, 0.0310), (0.90, 0.0240), (1.0, 0.004)],
    down: &[(0.0, 0.004), (0.08, 0.018), (0.30, 0.0290), (0.62, 0.0360), (0.90, 0.0260), (1.0, 0.004)],
};
/// Its head: a blunt nose, full cheeks, and an arched skull.
const SKULL: Trunk = Trunk {
    front: 0.044,
    back: -0.040,
    wide: &[(0.0, 0.0050), (0.04, 0.0112), (0.16, 0.0172), (0.36, 0.0222), (0.58, 0.0254), (0.80, 0.0225), (0.94, 0.0130), (1.0, 0.003)],
    up: &[(0.0, 0.0040), (0.04, 0.0088), (0.16, 0.0148), (0.36, 0.0215), (0.58, 0.0255), (0.80, 0.0238), (0.94, 0.0142), (1.0, 0.003)],
    down: &[(0.0, 0.0060), (0.04, 0.0120), (0.16, 0.0180), (0.36, 0.0225), (0.58, 0.0240), (0.80, 0.0208), (0.94, 0.0125), (1.0, 0.003)],
};
/// The limbs go along x from the joint they hang on. The haunch is broad and
/// flat, from the hip to the knee.
const BROAD: Trunk = Trunk {
    front: 0.104,
    back: -0.046,
    wide: &[(0.0, 0.003), (0.07, 0.0110), (0.25, 0.0185), (0.52, 0.0250), (0.80, 0.0240), (0.94, 0.0140), (1.0, 0.003)],
    up: &[(0.0, 0.004), (0.07, 0.0160), (0.25, 0.0290), (0.52, 0.0440), (0.80, 0.0430), (0.94, 0.0260), (1.0, 0.004)],
    down: &[(0.0, 0.004), (0.07, 0.0160), (0.25, 0.0280), (0.52, 0.0410), (0.80, 0.0400), (0.94, 0.0250), (1.0, 0.004)],
};
const SLIM: Trunk = Trunk {
    front: 0.096,
    back: -0.014,
    wide: &[(0.0, 0.003), (0.08, 0.0080), (0.35, 0.0095), (0.75, 0.0150), (0.93, 0.0110), (1.0, 0.003)],
    up: &[(0.0, 0.003), (0.08, 0.0085), (0.35, 0.0105), (0.75, 0.0180), (0.93, 0.0130), (1.0, 0.003)],
    down: &[(0.0, 0.003), (0.08, 0.0085), (0.35, 0.0105), (0.75, 0.0180), (0.93, 0.0130), (1.0, 0.003)],
};
const LONG: Trunk = Trunk {
    front: 0.090,
    back: -0.012,
    wide: &[(0.0, 0.004), (0.10, 0.0110), (0.30, 0.0130), (0.70, 0.0105), (0.93, 0.0085), (1.0, 0.003)],
    up: &[(0.0, 0.003), (0.10, 0.0070), (0.30, 0.0090), (0.70, 0.0100), (0.93, 0.0095), (1.0, 0.003)],
    down: &[(0.0, 0.003), (0.10, 0.0065), (0.30, 0.0075), (0.70, 0.0075), (0.93, 0.0070), (1.0, 0.003)],
};
const SLEEVE: Trunk = Trunk {
    front: 0.060,
    back: -0.022,
    wide: &[(0.0, 0.003), (0.10, 0.0085), (0.40, 0.0120), (0.75, 0.0165), (0.93, 0.0120), (1.0, 0.003)],
    up: &[(0.0, 0.003), (0.10, 0.0090), (0.40, 0.0140), (0.75, 0.0210), (0.93, 0.0150), (1.0, 0.003)],
    down: &[(0.0, 0.003), (0.10, 0.0090), (0.40, 0.0140), (0.75, 0.0210), (0.93, 0.0150), (1.0, 0.003)],
};
const WRIST: Trunk = Trunk {
    front: 0.066,
    back: -0.010,
    wide: &[(0.0, 0.005), (0.05, 0.0092), (0.22, 0.0098), (0.60, 0.0080), (0.90, 0.0100), (1.0, 0.003)],
    up: &[(0.0, 0.006), (0.05, 0.0128), (0.22, 0.0130), (0.60, 0.0085), (0.90, 0.0105), (1.0, 0.003)],
    down: &[(0.0, 0.003), (0.08, 0.0060), (0.28, 0.0070), (0.60, 0.0085), (0.90, 0.0105), (1.0, 0.003)],
};

/// What of it a tuft is on, for the paint.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Coat {
    Body,
    Nape,
    Head,
    Leg,
    Foot,
}

/// The color of a tuft. Its coat is grizzled: some hairs are nearly black and
/// some pale at the tip, brown above, buff along the sides and white below.
fn paint(coat: Coat, p: V3, high: f32, luck: f32) -> V3 {
    let blend = |a: V3, b: V3, t: f32| -> V3 { std::array::from_fn(|c| mix(a[c], b[c], t)) };
    let (back, side, white) = ([0.345, 0.205, 0.112], [0.470, 0.310, 0.185], [0.680, 0.610, 0.510]);
    let up = p[2] / high;
    let c = match coat {
        Coat::Body => blend(blend(white, side, step(-0.92, -0.55, up)), back, step(-0.15, 0.62, up)),
        Coat::Nape => blend(blend(white, [0.480, 0.300, 0.170], step(-0.80, -0.35, up)), [0.500, 0.235, 0.095], step(0.0, 0.7, up)),
        Coat::Head => {
            let top = blend([0.480, 0.325, 0.200], [0.350, 0.212, 0.120], step(-0.1, 0.6, up));
            // White about the mouth and under the chin, and a pale ring about
            // the eye.
            let mouth = step(0.024, 0.038, p[0]) * step(0.30, -0.25, up);
            let chin = step(-0.35, -0.80, up);
            let ring = step(0.0145, 0.0095, (p[0] - 0.010).hypot((p[2] - 0.0072) * 1.15)) * step(0.008, 0.014, p[1].abs());
            blend(top, [0.590, 0.500, 0.390], mouth.max(chin).max(0.60 * ring))
        }
        Coat::Leg => blend([0.480, 0.315, 0.190], [0.370, 0.222, 0.124], step(-0.2, 0.7, up)),
        Coat::Foot => blend([0.520, 0.425, 0.325], [0.400, 0.275, 0.175], step(0.0, 0.7, up)),
    };
    // The ticking, less of it where it is pale.
    let plain = step(0.36, 0.50, c[1]);
    let c = if luck < 0.26 {
        blend(c, [0.070, 0.042, 0.027], 0.40 * (1.0 - plain))
    } else if luck > 0.80 {
        blend(c, [0.520, 0.380, 0.245], 0.26 * (1.0 - plain))
    } else {
        c
    };
    c.map(|v| v * (0.92 + 0.16 * (luck * 7.3).fract()))
}

/// A tuft of hairs, plainer than a feather: there are thousands of them.
fn tuft(shape: &mut Shape, q: &Quill) {
    let side = unit(cross(q.out, q.way));
    let out = cross(q.way, side);
    let color = packed(q.color);
    let first = shape.len() as u32;
    for (t, w) in [(0.0_f32, 0.75_f32), (0.42, 1.0), (0.78, 0.62), (1.0, 0.0)] {
        let mid = add(q.root, add(times(q.way, q.long * t), times(out, q.lifts * q.long * t * (1.5 - 0.5 * t))));
        for v in if w > 0.0 { &[-1.0_f32, 1.0][..] } else { &[0.0][..] } {
            let n = unit(add(add(out, times(side, 0.38 * v)), times(q.way, 0.30 * t - 0.10)));
            shape.point(add(mid, times(side, v * w * q.wide)), n, [what(q.kind, q.open * mix(0.55, 1.0, t)), *v, color, t]);
        }
    }
    shape.quad(first, first + 1, first + 3, first + 2);
    shape.quad(first + 2, first + 3, first + 5, first + 4);
    shape.face(first + 4, first + 5, first + 6);
}

/// Fur over a trunk, `size` long: toward its back, or on a limb toward its
/// front.
fn fur(shape: &mut Shape, dice: &mut Dice, trunk: &Trunk, coat: Coat, size: f32) {
    let onward = !matches!(coat, Coat::Leg | Coat::Foot);
    let high = on(trunk.up, 0.6);
    // What is seen between the tufts.
    shape.loft((18, 14), |t, a| trunk.at(t, a).map(|v| v * 0.985), |t, a| [what(DOWN, 0.4), 0.5, packed(times(paint(coat, trunk.at(t, a), high, 0.5), 0.50)), 0.5]);
    let long = trunk.front - trunk.back;
    let rows = (long / (size * 0.36)) as usize;
    for i in 0..rows {
        let t = (i as f32 + 0.5) / rows as f32;
        let round = 3.2 * (on(trunk.wide, t) + 0.5 * on(trunk.up, t) + 0.5 * on(trunk.down, t));
        let many = (round / (size * 0.19)).max(6.0) as usize;
        for k in 0..many {
            let a = (k as f32 + 0.5 * (i % 2) as f32 + dice.about(0.40)) / many as f32 * std::f32::consts::TAU;
            let t = (t + dice.about(0.45 / rows as f32)).clamp(0.012, 0.985);
            let (root, out) = (trunk.at(t, a), trunk.out(t, a));
            let next = if onward { (t + 0.05).min(1.0) } else { (t - 0.05).max(0.0) };
            let way = unit(add(unit(sub(trunk.at(next, a + dice.about(0.10)), root)), times(out, 0.10)));
            let color = paint(coat, root, high, dice.roll());
            // Those at the tip of a limb are short, or they would meet in a
            // point.
            let size = if onward { size } else { size * mix(0.45, 1.0, step(0.02, 0.22, t)) };
            // Thin tufts, some of which stand off.
            tuft(shape, &Quill { root: sub(root, times(out, 0.0010)), way, out, long: size * dice.between(0.80, 1.40), wide: size * dice.between(0.070, 0.115), lifts: 0.05 + 0.16 * dice.roll(), kind: DOWN, open: 0.80 + 0.2 * dice.roll(), color });
        }
    }
}

/// An ear, along x from its root, open toward -z: brown behind, pale and thin
/// within, with a dark rim at its tip.
fn ear(dice: &mut Dice) -> Shape {
    const LONG: f32 = 0.066;
    const WIDE: [(f32, f32); 6] = [(0.0, 0.0085), (0.18, 0.0128), (0.48, 0.0158), (0.78, 0.0136), (0.94, 0.0080), (1.0, 0.0022)];
    let at = |t: f32, v: f32, off: f32| -> V3 {
        let w = on(&WIDE, t);
        // Rolled up at its root, and open farther up.
        let cup = mix(1.75, 0.95, step(0.0, 0.45, t));
        let (s, c) = (v * cup).sin_cos();
        [LONG * t, w * s / cup.min(1.4).sin(), w * (c - 1.0) + off - 0.006 * t * t]
    };
    let mut shape = Shape::default();
    for (off, inner) in [(-0.0007_f32, true), (0.0007, false)] {
        let (first, from) = (shape.len(), shape.order.len());
        let one = Shape::sheet(9, 14, |v, t| {
            let v = v * 2.0 - 1.0;
            let rim = step(0.80, 1.0, v.abs()).max(step(0.86, 1.0, t));
            let c = if inner { [mix(0.480, 0.330, rim), mix(0.300, 0.215, rim), mix(0.225, 0.140, rim)] } else { [mix(0.350, 0.100, rim), mix(0.210, 0.060, rim), mix(0.120, 0.038, rim)] };
            (at(t, v, off * (1.0 - 0.8 * rim)), [0.0, 0.0, if inner { -1.0 } else { 1.0 }], [what(DOWN, 0.9), 0.5, packed(c), 0.6])
        });
        shape.put(&one, [0.0; 3], 0.0, 1.0);
        shape.smooth_from(first, from);
        if inner {
            // The two sides of a sheet face one way: this one is seen from
            // the other.
            for i in first..shape.len() {
                for c in 3..6 {
                    shape.points[i * super::shape::POINT + c] *= -1.0;
                }
            }
        }
    }
    // Short fur along its back.
    for i in 0..15 {
        for k in 0..7 {
            let (t, v) = (0.02 + 0.90 * (i as f32 + dice.roll()) / 15.0, (k as f32 + 0.5 + dice.about(0.4)) / 3.5 - 1.0);
            let root = at(t, v * 0.92, 0.0006);
            let way = unit(sub(at((t + 0.05).min(1.0), v * 0.92, 0.0006), root));
            let side = sub(at(t, v * 0.92 + 0.05, 0.0), at(t, v * 0.92 - 0.05, 0.0));
            let color = paint(Coat::Leg, [0.0, 0.0, 0.8], 1.0, dice.roll());
            tuft(&mut shape, &Quill { root, way, out: unit(cross(way, unit(side))), long: 0.0085, wide: 0.0016, lifts: 0.05, kind: DOWN, open: 0.9, color });
        }
    }
    shape
}

fn head(dice: &mut Dice) -> (Shape, Shape) {
    let (mut head, mut eyes) = (Shape::default(), Shape::default());
    fur(&mut head, dice, &SKULL, Coat::Head, 0.0072);
    for side in [1.0, -1.0] {
        let at = [0.0100, side * 0.0228, 0.0072];
        ball(&mut eyes, at, 0.0060, (14, 9), |_, _| 1.0, |_| [what(EYE, 0.9), 0.0, packed([0.018, 0.008, 0.004]), 0.0]);
        // Its lid is dark.
        ball(&mut head, [at[0], at[1] - side * 0.0022, at[2]], 0.0064, (12, 8), |_, _| 1.0, |_| [what(HORN, 0.7), 0.0, packed([0.060, 0.034, 0.022]), 0.0]);
        // The two halves of its upper lip.
        ball(&mut head, [0.0390, side * 0.0050, -0.0040], 0.0060, (10, 7), |_, _| 1.0, |_| [what(DOWN, 0.8), 0.5, packed([0.580, 0.480, 0.370]), 0.6]);
    }
    // The nose, broad above and narrow below.
    ball(&mut head, [0.0440, 0.0, 0.0030], 0.0038, (10, 7), |_, _| 1.0, |_| [what(HORN, 0.6), 0.0, packed([0.230, 0.110, 0.085]), 0.0]);
    (head, eyes)
}

/// A puff that is white from behind and below.
fn tail(dice: &mut Dice) -> Shape {
    let mut shape = Shape::default();
    let white = packed([0.70, 0.66, 0.60]);
    ball(&mut shape, [-0.014, 0.0, 0.004], 0.0135, (12, 8), |_, _| 1.0, |_| [what(DOWN, 0.6), 0.5, white, 0.4]);
    for _ in 0..420 {
        let out = unit([dice.about(1.0) - 0.25, dice.about(1.0), dice.about(1.0)]);
        let root = add([-0.014, 0.0, 0.004], times(out, 0.0115));
        let color = if out[2] > 0.45 && out[0] > -0.55 { paint(Coat::Body, [0.0, 0.0, 0.7], 1.0, dice.roll()) } else { [0.76, 0.72, 0.66].map(|v| v * (0.88 + 0.12 * out[0].abs())) };
        let way = unit(add(times(out, 0.75), [-0.55, 0.0, 0.28]));
        let flat = unit(cross(cross(way, [0.1, 0.2, 0.97]), way));
        tuft(&mut shape, &Quill { root, way, out: flat, long: dice.between(0.011, 0.019), wide: 0.0022, lifts: 0.06, kind: DOWN, open: 0.95, color });
    }
    shape
}

/// Its parts, each about the joint it moves in.
pub(super) fn build() -> Vec<Shape> {
    let mut dice = Dice::new(1789);
    let mut one = |trunk: &Trunk, coat: Coat, size: f32| {
        let mut shape = Shape::default();
        fur(&mut shape, &mut dice, trunk, coat, size);
        shape
    };
    let (rump, chest) = (one(&BACK, Coat::Body, 0.0190).sized([1.0, 1.05, 1.05]), one(&FRONT, Coat::Body, 0.0180).sized([1.0, 1.20, 1.14]));
    let (waist, neck) = (one(&MIDDLE, Coat::Body, 0.0190).sized([1.0, 1.15, 1.12]), one(&NAPE, Coat::Nape, 0.0170).sized([0.85, 1.18, 1.12]));
    let (haunch, shin, sole) = (one(&BROAD, Coat::Leg, 0.0165), one(&SLIM, Coat::Leg, 0.0095), one(&LONG, Coat::Foot, 0.0080));
    let (arm, paw) = (one(&SLEEVE, Coat::Leg, 0.0100), one(&WRIST, Coat::Foot, 0.0075));
    let (head, eyes) = head(&mut dice);
    let (head, eyes) = (head.sized([GROWN; 3]), eyes.sized([GROWN; 3]));
    let ear = ear(&mut dice);
    let tail = tail(&mut dice);
    let parts = vec![rump, head, tail, chest, eyes, ear.clone(), ear, waist, neck, haunch.clone(), haunch, shin.clone(), shin, sole.clone(), sole, arm.clone(), arm, paw.clone(), paw];
    debug_assert_eq!(parts.len(), PARTS);
    parts
}

/// How a rabbit holds itself.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Crouched {
    /// The middle of its hindquarters, which way it goes, and how far its
    /// front is raised.
    pub(super) at: V3,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    /// Its chest and its head from there: ahead, to the left, and up.
    pub(super) chest: V3,
    pub(super) chest_pitch: f32,
    pub(super) head: V3,
    pub(super) looks: V3,
    /// Each ear: from laid back, 0, to upright, 1; and how far out it is
    /// turned.
    pub(super) ears: [[f32; 2]; 2],
    /// Its toes behind, how far its heels are lifted, and its paws.
    pub(super) soles: [V3; 2],
    pub(super) heels: f32,
    pub(super) paws: [V3; 2],
    /// How far its paws hang before its chest, and how far they are at its
    /// mouth.
    pub(super) hangs: f32,
    pub(super) washes: f32,
    pub(super) breath: f32,
}

/// How many numbers that is.
pub(super) const HOLDS: usize = 35;

impl Crouched {
    pub(super) fn all(&self) -> [f32; HOLDS] {
        let (p, c, h, l, [[a, b], [d, e]]) = (self.at, self.chest, self.head, self.looks, self.ears);
        let ([s, t], [v, w]) = (self.soles, self.paws);
        [
            p[0], p[1], p[2], self.yaw, self.pitch, c[0], c[1], c[2], self.chest_pitch, h[0], h[1], h[2], l[0], l[1], l[2], a, b, d, e, s[0], s[1], s[2], t[0], t[1], t[2], self.heels, v[0], v[1], v[2], w[0], w[1], w[2], self.hangs, self.washes, self.breath,
        ]
    }

    pub(super) fn of(v: &[f32; HOLDS]) -> Self {
        let three = |n: usize| [v[n], v[n + 1], v[n + 2]];
        Self {
            at: three(0),
            yaw: v[3],
            pitch: v[4],
            chest: three(5),
            chest_pitch: v[8],
            head: three(9),
            looks: three(12),
            ears: [[v[15], v[16]], [v[17], v[18]]],
            soles: [three(19), three(22)],
            heels: v[25],
            paws: [three(26), three(29)],
            hangs: v[32],
            washes: v[33],
            breath: v[34],
        }
    }
}

/// A piece between two others that bends with them: its middle, its axis, and
/// how far it is drawn out.
fn between(a: (V3, V3), b: (V3, V3), up: V3, long: f32) -> Stance {
    let apart = sub(b.0, a.0);
    let far = dot(apart, apart).sqrt().max(1e-4);
    let mid = add(times(add(a.0, b.0), 0.5), times(sub(a.1, b.1), far * 0.125));
    let ahead = unit(sub(times(apart, 1.5 / far), times(add(a.1, b.1), 0.25)));
    let drawn = (far / long).clamp(0.85, 1.45);
    let thin = drawn.max(1.0).powf(-0.4);
    Stance::along(mid, ahead, up).scaled([drawn, thin, thin])
}

/// Its parts, each where the one it hangs on has it.
pub(super) fn joined(h: &Crouched) -> Pose {
    let mut parts = [None; PARTS];
    let rump = Stance::turned(h.at, h.yaw, h.pitch, 0.0);
    let to = |v: V3| add(h.at, turned(v, h.yaw));
    // The chest turns to where it is from the hindquarters, and beyond.
    let bends = (h.chest[1] / h.chest[0].max(0.05)).atan();
    let chest = Stance::turned(to(h.chest), h.yaw + 1.5 * bends, h.chest_pitch, 0.0);
    // No farther off than the neck lets it.
    let root = chest.place([0.040, 0.0, 0.018]);
    let off = sub(to(h.head), root);
    let far = dot(off, off).sqrt().max(1e-4);
    let head = Stance::turned(add(root, times(off, (0.076 / far).min(1.0))), h.yaw + bends + h.looks[0], h.looks[1], h.looks[2]);
    let puff = 1.0 + 0.012 * h.breath;
    parts[RUMP] = Some(rump);
    parts[CHEST] = Some(chest.scaled([1.0, puff, puff]));
    parts[HEAD] = Some(head);
    parts[EYES] = Some(head);
    parts[WAIST] = Some(between((rump.place([0.018, 0.0, 0.002]), rump.way([1.0, 0.0, 0.0])), (chest.place([-0.016, 0.0, 0.0]), chest.way([1.0, 0.0, 0.0])), add(rump.way([0.0, 0.0, 1.0]), chest.way([0.0, 0.0, 1.0])), 0.090).scaled([1.0, puff, puff]));
    parts[NECK] = Some(between((chest.place([0.026, 0.0, 0.010]), chest.way(unit([0.8, 0.0, 0.6]))), (head.place([-0.014, 0.0, -0.004]), head.way(unit([0.8, 0.0, 0.6]))), add(chest.way([-0.5, 0.0, 1.0]), head.way([-0.5, 0.0, 1.0])), 0.052));
    parts[TAIL] = Some(rump.then(Stance::turned([-0.080, 0.0, 0.022], 0.0, -0.25 - 0.5 * h.pitch, 0.0)));
    for (n, side) in [1.0_f32, -1.0].into_iter().enumerate() {
        let [raised, out] = h.ears[n];
        let (s, c) = mix(2.75, 1.72, raised).sin_cos();
        let way = unit([c, side * mix(0.10, 0.24, raised), s]);
        // What it hears with is on its open side.
        let (so, co) = out.sin_cos();
        let back = [-co * s, -side * so, co * c + 0.25];
        parts[EAR + n] = Some(head.then(Stance::along([-0.021, side * 0.0115, 0.0200].map(|v| v * GROWN), way, back)));

        let hip = rump.place([HIP[0], side * HIP[1], HIP[2]]);
        // On its toes as far as it takes for them to reach the ground.
        let ankle = |lift: f32| {
            let (s, c) = lift.sin_cos();
            add(h.soles[n], turned([-FOOT * c, 0.0, FOOT * s + 0.009], h.yaw))
        };
        let reach = |lift: f32| {
            let v = sub(ankle(lift), hip);
            dot(v, v).sqrt() < 0.975 * (THIGH + LOWER)
        };
        let mut lift = h.heels.clamp(0.0, 1.5);
        if !reach(lift) {
            let mut high = 1.5;
            for _ in 0..12 {
                let mid = 0.5 * (lift + high);
                if reach(mid) { high = mid } else { lift = mid }
            }
            lift = high;
        }
        let ahead = add(turned([1.0, side * 0.16, 0.0], h.yaw), [0.0, 0.0, 0.20]);
        let (knee, heel) = bent(hip, ankle(lift), (THIGH, LOWER), unit(ahead));
        let up = [0.0, 0.0, 1.0];
        parts[HAUNCH + n] = Some(Stance::along(hip, unit(sub(knee, hip)), add(turned([-0.8, 0.0, 0.0], h.yaw), up)));
        parts[SHIN + n] = Some(Stance::along(knee, unit(sub(heel, knee)), add(turned([1.0, 0.0, 0.0], h.yaw), times(up, 0.2))));
        parts[SOLE + n] = Some(Stance::turned(heel, h.yaw + side * 0.10, -lift, 0.0));

        let shoulder = chest.place([SHOULDER[0], side * SHOULDER[1], SHOULDER[2]]);
        let hung = chest.place([0.052, side * 0.017, -0.072]);
        let washed = head.place([0.036, side * 0.0135, -0.024]);
        let paw: V3 = std::array::from_fn(|c| mix(mix(h.paws[n][c] + if c == 2 { 0.008 } else { 0.0 }, hung[c], h.hangs), washed[c], h.washes));
        let (elbow, wrist) = bent(shoulder, paw, (UPPER, FORE), unit(turned([-1.0, side * 0.15, 0.0], h.yaw)));
        let front = turned([1.0, 0.0, 0.0], h.yaw);
        parts[ARM + n] = Some(Stance::along(shoulder, unit(sub(elbow, shoulder)), front));
        parts[PAW + n] = Some(Stance::along(elbow, unit(sub(wrist, elbow)), add(front, times(up, 0.3))));
    }
    let mid = times(add(h.at, chest.at), 0.5);
    Pose { parts, mid, wide: 0.20 }
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn a_rabbit_is_whole() {
        let parts = build();
        assert_eq!(parts.len(), PARTS);
        for p in parts.iter().flat_map(|s| s.points.as_chunks::<POINT>().0) {
            assert!(p.iter().all(|v| v.is_finite()) && (20.0..24.0).contains(&p[6]), "{p:?}");
            let n = p[3].hypot(p[4]).hypot(p[5]);
            assert!((n - 1.0).abs() < 0.02, "{p:?}");
        }
        let faces: usize = parts.iter().map(|s| s.order.len() / 3).sum();
        assert!((20_000..130_000).contains(&faces), "{faces}");
    }

    #[test]
    fn held_comes_out_as_it_went_in() {
        let v: [f32; HOLDS] = std::array::from_fn(|n| n as f32 / 40.0);
        assert_eq!(Crouched::of(&v).all(), v);
    }
}
