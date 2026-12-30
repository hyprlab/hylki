//! What the birds of the winter wood have in common: how large each is, how it
//! is put together, and their legs. plumed.rs has their skins, wings.rs their
//! wings when they are spread, and flock.rs moves them. A bird faces along x,
//! its left is along y.

use super::kept::keeps;
use super::conifers::what;
use super::plants::ball;
use super::wings;
use super::shape::{add, cross, mix, noise, on, sub, times, unit, Dice, Shape, V3};

/// What a bird has: soft feathers, those it flies with, horn, and eyes.
pub(super) const DOWN: f32 = 20.0;
pub(super) const VANE: f32 = 21.0;
pub(super) const HORN: f32 = 22.0;
#[cfg(test)]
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

/// The stiff parts of a bird, in this order.
pub(super) const TORSO: usize = 0;
pub(super) const HEAD: usize = 1;
pub(super) const TAIL: usize = 2;
pub(super) const FOLDED: usize = 3;
pub(super) const EYES: usize = 4;
/// The pieces of the neck that rays meet in place of the skin, from the body
/// up.
pub(super) const NECK: usize = 5;
pub(super) const NECKS: usize = 4;
/// The legs', each left and right.
pub(super) const THIGH: usize = NECK + NECKS;
pub(super) const SHANK: usize = THIGH + 2;
pub(super) const TOES: usize = SHANK + 2;
/// A cardinal's crest, which it raises and lays back, or an owl's eyelids.
pub(super) const CREST: usize = TOES + 2;
/// Those of the two wings when they are not shut.
pub(super) const WING: usize = CREST + 1;
pub(super) const PARTS: usize = WING + 2 * wings::PIECES;

/// How large a bird is and where its parts are joined, in meters.
pub(super) struct Frame {
    /// Where the head is at ease, or its neck starts, and where the rump and
    /// the shoulder are on the torso.
    pub(super) neck: V3,
    pub(super) rump: V3,
    pub(super) shoulder: V3,
    /// How far a wing reaches from there when it is spread.
    pub(super) span: f32,
    /// How high its middle is over what it holds on to, and over the ground
    /// it walks on.
    pub(super) high: f32,
    pub(super) stands: f32,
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
            neck: [0.0557, 0.0, 0.0356],
            rump: [-0.0533, 0.0, 0.0192],
            shoulder: [0.022, 0.022, 0.013],
            span: 0.133,
            high: 0.041,
            stands: 0.047,
            hip: [-0.0100, 0.0120, -0.0120],
            thigh: 0.0245,
            shank: 0.0245,
            apart: 0.0125,
        },
        Kind::Dove => Frame {
            neck: [0.0960, 0.0, 0.0512],
            rump: [-0.0506, 0.0, 0.0076],
            shoulder: [0.040, 0.028, 0.017],
            span: 0.215,
            high: 0.054,
            stands: 0.066,
            hip: [-0.010, 0.017, -0.024],
            thigh: 0.031,
            shank: 0.025,
            apart: 0.0140,
        },
        Kind::Owl => Frame {
            neck: [0.1398, 0.0, 0.0545],
            rump: [-0.1165, 0.0, 0.0145],
            shoulder: [0.056, 0.050, 0.034],
            span: 0.484,
            high: 0.128,
            stands: 0.128,
            hip: [-0.052, 0.034, -0.026],
            thigh: 0.064,
            shank: 0.052,
            apart: 0.0320,
        },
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
pub(super) enum Tract {
    Body,
    Cover,
    Flight,
}

/// The color of a feather on their legs and their spread wings: which kind of
/// bird, where on it, and a number of its own.
pub(super) fn paint(kind: Kind, tract: Tract, luck: f32) -> V3 {
    let shade = 0.82 + 0.36 * luck;
    let c = match kind {
        Kind::Cardinal => match tract {
            Tract::Body => [0.490, 0.040, 0.032],
            Tract::Flight => [0.270, 0.040, 0.034],
            _ => [0.290, 0.054, 0.048],
        },
        Kind::Hen => match tract {
            Tract::Body => [0.470, 0.340, 0.205],
            Tract::Flight => [0.235, 0.058, 0.042],
            _ => [0.225, 0.110, 0.078],
        },
        Kind::Dove => match tract {
            Tract::Flight => [0.112, 0.088, 0.076],
            Tract::Body => [0.550, 0.415, 0.280],
            _ => [0.225, 0.166, 0.126],
        },
        Kind::Owl => match tract {
            Tract::Body => [0.640, 0.560, 0.430],
            Tract::Flight => [0.085, 0.050, 0.031],
            Tract::Cover => [0.135, 0.080, 0.050],
        },
    };
    c.map(|v| v * shade)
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

pub(super) fn mirrored(left: &Shape) -> Shape {
    let mut right = left.clone();
    for p in right.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        (p[1], p[4]) = (-p[1], -p[4]);
    }
    right
}

/// A leg's upper half in its feathers, its lower half, and its toes. The
/// first two go along x from the joint they hang on.
fn leg(kind: Kind, dice: &mut Dice) -> [Shape; 3] {
    let f = frame(kind);
    // How thick the feathers are, the bone, and how long a toe is.
    let (thick, r, toe, color) = match kind {
        Kind::Cardinal | Kind::Hen => (0.0080, 0.0013, 0.0125, [0.235, 0.088, 0.062]),
        Kind::Dove => (0.0105, 0.0017, 0.0140, [0.420, 0.110, 0.095]),
        Kind::Owl => (0.0330, 0.0078, 0.0300, [0.560, 0.480, 0.360]),
    };
    let owl = kind == Kind::Owl;
    let c = packed(color);
    let tint = |_: f32| [what(HORN, 0.6), 0.5, c, 0.5];
    let mut thigh = Shape::default();
    let long = f.thigh;
    // From the joint below up into the belly, so that its feathers point down.
    // They go over into its belly without a dent.
    let at = move |t: f32, a: f32| {
        let ring = thick * on(&[(0.0, 0.70), (0.20, 1.02), (0.45, 0.94), (0.72, 0.58), (0.92, 0.27), (1.0, 0.13)], t);
        [mix(-0.10, 0.98, t) * long, ring * a.sin(), ring * a.cos()]
    };
    // How many feathers there are along it and around, how large and how close
    // they lie, and how dark it is between them.
    let ((down, round), size, (broad, lifts), between) = if owl { ((13, 17), thick * 0.60, (0.40, 0.020), 0.80) } else { ((13, 15), thick * 0.62, (0.52, 0.015), 0.92) };
    thigh.loft((12, 12), |t, a| times(at(t, a), 0.96), |_, _| [what(DOWN, 0.4), 0.5, packed(times(paint(kind, Tract::Body, 0.4), between)), 0.5]);
    for i in 0..down {
        let t = 0.05 + 0.86 * i as f32 / down as f32;
        for k in 0..round {
            let a = (k as f32 + 0.5 * (i % 2) as f32 + dice.about(0.2)) / round as f32 * std::f32::consts::TAU;
            let (root, next) = (at(t, a), at((t + 0.10).min(1.0), a));
            let color = paint(kind, Tract::Body, dice.between(0.35, 0.60));
            quill(&mut thigh, &Quill { root, way: unit(sub(next, root)), out: [0.0, a.sin(), a.cos()], long: size * dice.between(0.9, 1.2), wide: size * broad, lifts, kind: DOWN, open: 0.7, color });
        }
    }
    let mut shank = Shape::default();
    let line = [[-0.06 * f.shank, 0.0, 0.0], [0.5 * f.shank, 0.0, 0.0], [f.shank, 0.0, 0.0]];
    let mut toes = Shape::default();
    if owl {
        // An owl's are feathered down to its claws.
        sleeve(&mut shank, dice, &line, &[r * 1.55, r * 1.15, r * 1.10], 0.0135, color);
        ball(&mut toes, [0.0; 3], r * 1.20, (10, 7), |_, _| 1.0, |_| [what(DOWN, 0.6), 0.5, c, 0.5]);
        for (a, share) in [(-0.30_f32, 1.0), (0.24, 1.0), (1.25, 0.86), (std::f32::consts::PI, 0.70)] {
            let ((s, co), l) = (a.sin_cos(), toe * share);
            let at = |t: f32, z: f32| [l * t * co, l * t * s, z];
            sleeve(&mut toes, dice, &[at(0.0, 0.002), at(0.35, 0.003), at(0.70, 0.0005), at(0.98, -0.0050)], &[r * 0.82, r * 0.72, r * 0.64, r * 0.46], 0.0072, color);
            // Its horn is yellow only where a claw comes out of it.
            toes.tube(&[at(0.88, -0.0030), at(1.06, -0.0075)], &[r * 0.42, r * 0.36], 7, |_| [what(HORN, 0.6), 0.5, packed([0.470, 0.300, 0.080]), 0.5]);
            toes.tube(&[at(1.0, -0.0050), at(1.22, -0.0090), at(1.33, -0.0165), at(1.30, -0.0240)], &[r * 0.31, r * 0.25, r * 0.15, r * 0.02], 7, |_| [what(HORN, 0.8), 0.5, packed([0.022, 0.019, 0.019]), 0.5]);
        }
        return [thigh, shank, toes];
    }
    shank.tube(&line, &[r * 1.45, r * 1.05, r * 1.15], 8, tint);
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

/// Short feathers all round a line, each row over the next one on, `long` at
/// most.
fn sleeve(shape: &mut Shape, dice: &mut Dice, line: &[V3], thick: &[f32], long: f32, color: V3) {
    shape.tube(line, thick, 9, |_| [what(DOWN, 0.6), 0.5, packed(times(color, 0.80)), 0.5]);
    for (two, r) in line.windows(2).zip(thick.windows(2)) {
        let way = sub(two[1], two[0]);
        let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        let way = times(way, 1.0 / far);
        let side = unit(cross([0.13, 0.31, 0.94], way));
        let up = cross(way, side);
        let rows = (far / (0.34 * long)).ceil() as usize;
        for i in 0..rows {
            let t = (i as f32 + 0.5) / rows as f32;
            for k in 0..9 {
                let (s, c) = ((k as f32 + 0.5 * (i % 2) as f32 + dice.about(0.25)) / 9.0 * std::f32::consts::TAU).sin_cos();
                let out = add(times(side, c), times(up, s));
                let root = add(add(two[0], times(way, far * t)), times(out, mix(r[0], r[1], t) * 0.95));
                quill(shape, &Quill { root, way: unit(add(way, times(side, dice.about(0.14)))), out, long: long * dice.between(0.75, 1.0), wide: mix(r[0], r[1], t) * 0.46, lifts: 0.03, kind: DOWN, open: 0.8, color: times(color, dice.between(0.85, 1.10)) });
            }
        }
    }
}

/// A bird as it is drawn.
#[derive(Clone)]
pub(super) struct Body {
    /// Its parts, each about the joint it moves in.
    pub(super) parts: Vec<Shape>,
    /// What bends, in place of its torso, its neck and its head.
    pub(super) skin: Shape,
}
keeps!(Body { parts, skin });

pub(super) fn build(kind: Kind) -> Body {
    let mut dice = Dice::new(kind as u32 * 77 + 5);
    let mut parts: [Shape; PARTS] = std::array::from_fn(|_| Shape::default());
    for (part, shape) in parts[WING..].iter_mut().zip(wings::build(kind, &mut dice)) {
        *part = shape;
    }
    for (n, one) in leg(kind, &mut dice).into_iter().enumerate() {
        // Left and right are alike.
        (parts[THIGH + 2 * n], parts[THIGH + 2 * n + 1]) = (one.clone(), one);
    }
    let skin = super::plumed::build(kind, &mut parts);
    Body { parts: parts.into(), skin }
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
            let (parts, f) = (build(kind).parts, frame(kind));
            assert_eq!(parts.len(), PARTS);
            for p in parts.iter().flat_map(|s| s.points.as_chunks::<POINT>().0) {
                assert!(p.iter().all(|v| v.is_finite()) && (20.0..24.0).contains(&p[6]), "{kind:?} {p:?}");
            }
            let reach = |part: usize, sign: f32| parts[part].points.as_chunks::<POINT>().0.iter().map(|p| p[0] * sign).fold(f32::MIN, f32::max);
            // Its head is built where it is on the body.
            let all = reach(HEAD, 1.0) - f.rump[0] + reach(TAIL, -1.0);
            assert!((all / long - 1.0).abs() < 0.22, "{kind:?} is {all} m long");
            let faces: usize = parts.iter().map(|s| s.order.len() / 3).sum::<usize>();
            assert!(faces < if kind == Kind::Owl { 230_000 } else { 110_000 }, "{kind:?}: {faces}");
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
