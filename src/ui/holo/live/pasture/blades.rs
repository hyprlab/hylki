//! The grasses of the pasture, blade by blade: how they stand in a tuft, and
//! what they flower and seed with.

use std::f32::consts::{PI, TAU};

use super::super::shape::{add, cross, mix, on, times, unit, Curve, Dice, Shape, V3};

/// What a point belongs to, as kinds.glsl numbers it.
pub(super) const BLADE: f32 = 0.0;
pub(super) const STRAW: f32 = 1.0;
pub(super) const SEED: f32 = 2.0;
pub(super) const LEAF: f32 = 3.0;
pub(super) const STEM: f32 = 4.0;
pub(super) const DAISY: f32 = 5.0;
pub(super) const BUTTERCUP: f32 = 6.0;
pub(super) const POPPY: f32 = 7.0;
pub(super) const CORNFLOWER: f32 = 8.0;
pub(super) const CLOVER: f32 = 9.0;
pub(super) const PARSLEY: f32 = 10.0;
pub(super) const SAGE: f32 = 11.0;
pub(super) const BELL: f32 = 12.0;
pub(super) const HEART: f32 = 13.0;
pub(super) const DARK: f32 = 14.0;
pub(super) const SOIL: f32 = 15.0;
pub(super) const RANGE: f32 = 16.0;
pub(super) const HILL: f32 = 17.0;
/// How many there are, with the wings and the bodies of butterflies.
#[cfg(test)]
pub(super) const KINDS: usize = 20;

/// Which of the like a thing is goes behind the point of what it is.
pub(super) fn named(kind: f32, which: f32) -> f32 {
    kind + 0.02 + 0.94 * which.clamp(0.0, 1.0)
}

/// How wide a blade is along itself, of its whole width.
const EDGE: &Curve = &[(0.0, 0.62), (0.18, 0.92), (0.40, 1.0), (0.66, 0.80), (0.86, 0.42), (1.0, 0.0)];

/// How much of the sky is open to what is `z` high among plants that reach up
/// to `canopy`.
pub(super) fn open(z: f32, canopy: f32) -> f32 {
    let t = (z / canopy).clamp(0.0, 1.0);
    0.10 + 0.90 * t * (0.45 + 0.55 * t)
}

/// One blade of grass.
#[derive(Clone, Copy)]
pub(super) struct Blade {
    pub(super) kind: f32,
    pub(super) high: f32,
    pub(super) wide: f32,
    /// How far from upright it starts, and how far it bends over from there.
    pub(super) lean: f32,
    pub(super) bend: f32,
    pub(super) steps: usize,
    pub(super) which: f32,
    /// How high all around it reach.
    pub(super) canopy: f32,
}

pub(super) fn blade(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32, b: Blade) {
    let yaw = dice.about(0.9);
    let twist = dice.about(1.3);
    // Where it is folded over by its own weight, if it is.
    let crease = if dice.roll() < 0.16 { dice.between(0.45, 0.80) } else { 2.0 };
    let steps = b.steps.max(1);
    let (mut p, mut last) = (at, [0_u32; 2]);
    let fine = 4;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let along = |t: f32| b.lean + b.bend * t.powf(1.6) + if t > crease { 0.9 * ((t - crease) / 0.12).min(1.0) } else { 0.0 };
        if i > 0 {
            for k in 0..fine {
                let t = (i as f32 - 1.0 + (k as f32 + 0.5) / fine as f32) / steps as f32;
                let (a, way) = (along(t), turn + yaw * t);
                p = add(p, times([way.cos() * a.sin(), way.sin() * a.sin(), a.cos()], b.high / (steps * fine) as f32));
            }
        }
        let (a, way) = (along(t), turn + yaw * t);
        let ahead = [way.cos() * a.sin(), way.sin() * a.sin(), a.cos()];
        let flat = [-way.sin(), way.cos(), 0.0];
        let above = cross(ahead, flat);
        let (s, c) = (twist * t).sin_cos();
        let side = add(times(flat, c), times(above, s));
        let n = cross(side, ahead);
        p[2] = p[2].max(at[2] + 0.004);
        let seen = open(p[2], b.canopy);
        let tint = |v: f32| [named(b.kind, b.which), v, seen, t];
        if i == steps {
            let tip = shape.point(p, n, tint(0.0));
            shape.face(last[0], last[1], tip);
            break;
        }
        let half = 0.5 * b.wide * on(EDGE, t);
        // It is folded along its rib, which the light shows.
        let row = [-1.0, 1.0].map(|v: f32| shape.point(add(p, times(side, v * half)), unit(add(n, times(side, 0.55 * v))), tint(v)));
        if i > 0 {
            shape.quad(last[0], last[1], row[1], row[0]);
        }
        last = row;
    }
}

/// How a tuft has grown.
#[derive(Clone, Copy)]
pub(super) struct Tuft {
    pub(super) blades: usize,
    pub(super) steps: usize,
    pub(super) round: f32,
    pub(super) high: (f32, f32),
    pub(super) wide: (f32, f32),
    pub(super) bend: f32,
    /// How many of them have gone dry.
    pub(super) dry: f32,
    pub(super) canopy: f32,
}

pub(super) fn tuft(seed: u32, t: Tuft) -> Shape {
    let (mut shape, mut dice) = (Shape::default(), Dice::new(seed));
    for n in 0..t.blades {
        let r = t.round * ((n as f32 + dice.roll()) / t.blades as f32).sqrt();
        let a = n as f32 * 2.399_96 + dice.about(0.5);
        // Outward, but by no means all of them.
        let turn = if dice.roll() < 0.62 { a + dice.about(1.0) } else { dice.roll() * TAU };
        let dead = dice.roll() < t.dry;
        let short = dice.roll();
        let high = mix(t.high.0, t.high.1, short * short.sqrt()) * if dead { 0.85 } else { 1.0 };
        let lean = if dice.roll() < 0.10 { dice.between(0.7, 1.2) } else { 0.10 + dice.about(0.28).abs() };
        let one = Blade {
            kind: BLADE,
            high,
            wide: dice.between(t.wide.0, t.wide.1),
            lean,
            bend: t.bend * dice.between(0.35, 1.5),
            steps: t.steps,
            which: if dead { dice.between(0.93, 1.0) } else { dice.roll() * 0.90 },
            canopy: t.canopy,
        };
        blade(&mut shape, &mut dice, [r * a.cos(), r * a.sin(), -0.02], turn, one);
    }
    shape
}

/// Old blades that lie on the ground under the others.
pub(super) fn thatch(seed: u32, blades: usize, round: f32) -> Shape {
    let (mut shape, mut dice) = (Shape::default(), Dice::new(seed));
    for _ in 0..blades {
        let (r, a) = (round * dice.roll().sqrt(), dice.roll() * TAU);
        let one = Blade { kind: BLADE, high: dice.between(0.08, 0.22), wide: dice.between(0.003, 0.005), lean: dice.between(1.15, 1.5), bend: dice.between(0.0, 0.3), steps: 3, which: dice.between(0.92, 1.0), canopy: 0.35 };
        let (z, turn) = (dice.between(0.004, 0.03), dice.roll() * TAU);
        blade(&mut shape, &mut dice, [r * a.cos(), r * a.sin(), z], turn, one);
    }
    shape
}

/// Where a stalk is, `t` of the way up it, and which way it goes there.
pub(super) fn bow(foot: V3, turn: f32, high: f32, lean: f32, t: f32) -> (V3, V3) {
    let a = lean * t;
    let out = high * t * 0.5 * a;
    let at = [foot[0] + turn.cos() * out, foot[1] + turn.sin() * out, foot[2] + high * t * (1.0 - a * a / 6.0)];
    (at, [turn.cos() * a.sin(), turn.sin() * a.sin(), a.cos()])
}

/// A stalk along that bow.
pub(super) fn stalk(shape: &mut Shape, (foot, turn, high, lean): (V3, f32, f32, f32), (thick, thin): (f32, f32), (steps, sides): (usize, usize), kind: f32, which: f32, canopy: f32) {
    let path: Vec<V3> = (0..=steps).map(|i| bow(foot, turn, high, lean, i as f32 / steps as f32).0).collect();
    let radii: Vec<f32> = (0..=steps).map(|i| mix(thick, thin, i as f32 / steps as f32)).collect();
    shape.tube(&path, &radii, sides, |t| [named(kind, which), 0.3, open(foot[2] + high * t, canopy), t]);
}

/// A husk with what is in it: thick in the middle, pointed, `long` along
/// `way`.
fn husk(shape: &mut Shape, at: V3, way: V3, long: f32, wide: f32, which: f32, fine: bool) {
    let side = unit(cross(way, [0.31, 0.22, 0.92]));
    let other = cross(way, side);
    let sides = if fine { 4 } else { 2 };
    let foot = shape.point(at, times(way, -1.0), [named(SEED, which), 0.0, 1.0, 0.0]);
    let tip = add(at, times(way, long));
    let ring: Vec<u32> = (0..sides)
        .map(|k| {
            let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
            let out = add(times(side, c), times(other, 0.6 * s));
            shape.point(add(add(at, times(way, 0.42 * long)), times(out, 0.5 * wide)), unit(out), [named(SEED, which), c, 1.0, 0.45])
        })
        .collect();
    let end = shape.point(tip, way, [named(SEED, which), 0.0, 1.0, 1.0]);
    if !fine {
        shape.quad(foot, ring[0], end, ring[1]);
        return;
    }
    for k in 0..sides {
        shape.face(foot, ring[(k + 1) % sides], ring[k]);
        shape.face(ring[k], ring[(k + 1) % sides], end);
    }
}

/// A thread too fine for a tube: a strip that shows the same from any side as
/// well as it can.
fn thread(shape: &mut Shape, from: V3, to: V3, wide: f32, kind: f32, which: f32) {
    let way = unit([to[0] - from[0], to[1] - from[1], to[2] - from[2]]);
    let side = times(unit(cross(way, [0.52, -0.80, 0.3])), 0.5 * wide);
    let n = unit(cross(side, way));
    let tint = |t: f32| [named(kind, which), 0.0, 1.0, t];
    let a = shape.point(add(from, times(side, -1.0)), n, tint(0.0));
    let b = shape.point(add(from, side), n, tint(0.0));
    let c = shape.point(to, n, tint(1.0));
    shape.face(a, b, c);
}

/// What a grass carries on its stalk.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Head {
    /// Airy, in whorls of fine branches.
    Panicle,
    /// Dense and round, as timothy has it.
    Spike,
    /// Large husks with bristles, hanging to one side.
    Oat,
    /// Little hearts that tremble on threads.
    Quaking,
    /// Soft and rosy, half shut.
    Fog,
}

/// Some stalks from one foot with heads on them.
pub(super) fn heads(seed: u32, head: Head, stalks: usize, fine: bool) -> Shape {
    let (mut shape, mut dice) = (Shape::default(), Dice::new(seed));
    for n in 0..stalks {
        let foot = [dice.about(0.05), dice.about(0.05), -0.02];
        let tall = match head {
            Head::Panicle => 0.66,
            Head::Spike => 0.62,
            Head::Oat => 0.80,
            Head::Quaking => 0.46,
            Head::Fog => 0.60,
        };
        let high = tall * dice.between(0.78, 1.12);
        let (turn, lean, which) = (dice.roll() * TAU, dice.between(0.12, 0.42), dice.roll());
        let line = (foot, turn, high, lean);
        stalk(&mut shape, line, (0.0011, 0.0005), if fine { (6, 3) } else { (3, 3) }, STRAW, which, 0.40);
        let at = |t: f32| bow(foot, turn, high, lean, t);
        let own = |dice: &mut Dice| (which + dice.about(0.16)).clamp(0.0, 1.0);
        match head {
            Head::Spike => {
                let (from, rings, round) = (1.0 - 0.075 / high, if fine { 17 } else { 7 }, if fine { 9 } else { 4 });
                for i in 0..rings {
                    let t = i as f32 / (rings - 1) as f32;
                    let (mid, way) = at(mix(from, 1.0, t));
                    let r = 0.0034 * (PI * (0.10 + 0.80 * t)).sin().max(0.25);
                    let side = unit(cross(way, [0.31, 0.22, 0.92]));
                    let other = cross(way, side);
                    for k in 0..round {
                        let (s, c) = (TAU * (k as f32 + 0.5 * (i % 2) as f32) / round as f32 + dice.about(0.2)).sin_cos();
                        let out = add(times(side, c), times(other, s));
                        let w = own(&mut dice);
                        husk(&mut shape, add(mid, times(out, 0.4 * r)), unit(add(times(way, 0.9), out)), 0.0062, if fine { 0.0022 } else { 0.0055 }, w, false);
                    }
                }
            }
            _ => {
                let (from, whorls, reach, droop) = match head {
                    Head::Panicle => (0.70, 9, 0.052, 0.10),
                    Head::Oat => (0.66, 8, 0.050, 0.85),
                    Head::Quaking => (0.66, 6, 0.048, 0.75),
                    _ => (0.80, 12, 0.020, 0.15),
                };
                for i in 0..whorls {
                    let t = i as f32 / (whorls - 1) as f32;
                    let (mid, way) = at(mix(from, 0.995, t));
                    let round = match (head, fine) {
                        (Head::Panicle | Head::Fog, true) => 5,
                        (Head::Panicle | Head::Fog, false) => 3,
                        _ => 2,
                    };
                    for k in 0..round {
                        let a = 2.4 * i as f32 + TAU * k as f32 / round as f32 + dice.about(0.4);
                        let long = reach * mix(1.0, 0.28, t.powf(1.3)) * dice.between(0.6, 1.15);
                        let end = add(mid, [long * a.cos() * 0.9, long * a.sin() * 0.9, long * (0.55 - droop) * dice.between(0.6, 1.3)]);
                        thread(&mut shape, mid, end, if fine { 0.0006 } else { 0.0016 }, STRAW, which);
                        let w = own(&mut dice);
                        match head {
                            Head::Oat | Head::Quaking => {
                                let hang = unit([0.35 * a.cos(), 0.35 * a.sin(), -0.9]);
                                let (long, wide) = if head == Head::Oat { (0.021, 0.0052) } else { (0.0085, 0.0085) };
                                husk(&mut shape, end, hang, long, wide, w, fine);
                                if head == Head::Oat && fine {
                                    let tip = add(end, times(hang, 0.7 * long));
                                    thread(&mut shape, tip, add(tip, [0.020 * a.cos(), 0.020 * a.sin(), -0.012]), 0.0004, STRAW, 0.2);
                                }
                            }
                            _ => {
                                // Along the outer half of each branch.
                                let many = if fine { 5 } else { 2 };
                                for m in 0..many {
                                    let s = mix(0.45, 1.0, m as f32 / (many - 1) as f32);
                                    let p: V3 = std::array::from_fn(|c| mix(mid[c], end[c], s));
                                    let to = unit([way[0] + 0.8 * a.cos() + dice.about(0.4), way[1] + 0.8 * a.sin() + dice.about(0.4), way[2]]);
                                    husk(&mut shape, p, to, if head == Head::Fog { 0.0052 } else { 0.0046 }, if fine { 0.0017 } else { 0.0042 }, w, false);
                                }
                            }
                        }
                    }
                }
            }
        }
        // A blade or two on the stalk itself.
        for k in 0..if fine { 2 } else { 1 } {
            let (from, _) = at(0.22 + 0.24 * k as f32);
            let one = Blade { kind: BLADE, high: dice.between(0.12, 0.22), wide: 0.0040, lean: 0.35, bend: 1.1, steps: if fine { 5 } else { 2 }, which: mix(0.4, 0.9, dice.roll()), canopy: 0.40 };
            blade(&mut shape, &mut dice, from, turn + 2.4 * (n + k) as f32, one);
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::super::shape::POINT;
    use super::*;

    #[test]
    fn grass_is_whole_and_no_two_blades_are_alike() {
        let lush = Tuft { blades: 40, steps: 5, round: 0.10, high: (0.12, 0.40), wide: (0.003, 0.005), bend: 0.8, dry: 0.1, canopy: 0.35 };
        let all = [tuft(1, lush), thatch(2, 20, 0.1), heads(3, Head::Panicle, 2, true), heads(4, Head::Spike, 2, false), heads(5, Head::Oat, 1, true), heads(6, Head::Quaking, 2, true), heads(7, Head::Fog, 2, true)];
        for (n, shape) in all.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()) && p[2] < 1.2 && p[0].hypot(p[1]) < 0.6, "{n}: {p:?}");
                assert!((p[3] * p[3] + p[4] * p[4] + p[5] * p[5] - 1.0).abs() < 1e-2, "{n}: {p:?}");
            }
        }
        let highs: Vec<i32> = all[0].points.as_chunks::<POINT>().0.iter().filter(|p| p[9] == 1.0).map(|p| (p[2] * 1000.0) as i32).collect();
        let mut apart = highs.clone();
        apart.sort_unstable();
        apart.dedup();
        assert!(apart.len() * 10 > highs.len() * 8);
    }
}
