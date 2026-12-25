//! What grows in the rainforest, each kind modeled after a real one: broad
//! leaves on stalks, palms, ferns, canes and what flowers among them.

use std::f32::consts::{PI, TAU};

use super::shape::{add, cross, mix, on, sub, times, unit, Curve, Dice, Shape, V3};

/// What a thing is, for the shader: forest.kinds.glsl has the same numbers.
pub(super) const BARK: f32 = 0.0;
pub(super) const ROCK: f32 = 1.0;
pub(super) const FUNGUS: f32 = 2.0;
pub(super) const STALK: f32 = 3.0;
pub(super) const EAR: f32 = 4.0;
const BANANA: f32 = 5.0;
const SLIT: f32 = 6.0;
const FERN: f32 = 7.0;
pub(super) const SHRUB: f32 = 8.0;
pub(super) const PALM: f32 = 9.0;
const FAN: f32 = 10.0;
const STRIPED: f32 = 11.0;
const PAINTED: f32 = 12.0;
const GINGER: f32 = 13.0;
const NEST: f32 = 14.0;
pub(super) const GRASS: f32 = 15.0;
pub(super) const CREEPER: f32 = 16.0;
const STRAP: f32 = 17.0;
/// What is not green: the bracts of a heliconia, and petals.
const CLAW: f32 = 18.0;
pub(super) const PETAL: f32 = 19.0;

/// Outlines: how wide a leaf is along itself, of its whole width.
pub(super) const HEART: &Curve = &[(0.0, 0.62), (0.08, 0.88), (0.20, 1.0), (0.38, 0.93), (0.60, 0.66), (0.80, 0.33), (0.93, 0.10), (1.0, 0.0)];
const OAR: &Curve = &[(0.0, 0.0), (0.03, 0.34), (0.12, 0.74), (0.30, 0.97), (0.52, 1.0), (0.74, 0.86), (0.90, 0.50), (0.97, 0.22), (1.0, 0.0)];
const OVAL: &Curve = &[(0.0, 0.0), (0.05, 0.38), (0.20, 0.82), (0.42, 1.0), (0.65, 0.84), (0.85, 0.42), (0.95, 0.13), (1.0, 0.0)];
pub(super) const LANCE: &Curve = &[(0.0, 0.0), (0.08, 0.40), (0.28, 0.92), (0.45, 1.0), (0.68, 0.70), (0.88, 0.26), (1.0, 0.0)];
const BAND: &Curve = &[(0.0, 0.55), (0.15, 0.72), (0.50, 1.0), (0.75, 0.92), (0.90, 0.55), (1.0, 0.0)];
pub(super) const BLADE: &Curve = &[(0.0, 0.80), (0.25, 1.0), (0.60, 0.72), (0.85, 0.32), (1.0, 0.0)];

/// How a leaf is made.
#[derive(Clone, Copy)]
pub(super) struct Leaf {
    pub(super) kind: f32,
    pub(super) long: f32,
    pub(super) wide: f32,
    pub(super) edge: &'static Curve,
    /// How steeply it leaves its stalk, and how far it bends down.
    pub(super) up: f32,
    pub(super) droop: f32,
    /// How much its sides hang, or stand up.
    pub(super) hang: f32,
    /// How far it reaches back past its stalk.
    pub(super) lobes: f32,
    /// How much its edge ripples, and how often.
    pub(super) ripple: (f32, f32),
    /// How far it may turn aside and about itself.
    pub(super) sway: f32,
    /// How often the wind has torn it to its rib.
    pub(super) tears: usize,
    /// Its cells, along it and across.
    pub(super) cells: (usize, usize),
}

pub(super) const PLAIN: Leaf = Leaf { kind: SHRUB, long: 1.0, wide: 0.3, edge: OVAL, up: 0.2, droop: 0.8, hang: 0.2, lobes: 0.0, ripple: (0.0, 0.0), sway: 0.3, tears: 0, cells: (6, 2) };

/// A leaf from `at` on, toward `turn`. Points know how far along and across
/// it they are, and which leaf they are of.
pub(super) fn leaf(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32, l: Leaf) {
    const STEPS: usize = 24;
    let which = dice.roll();
    let (aside, about) = (dice.about(l.sway), dice.about(l.sway));
    // Its rib, and at each step of that which way is ahead, aside and up.
    let mut rib: Vec<[V3; 4]> = Vec::with_capacity(STEPS + 1);
    let mut p = at;
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let (a, yaw) = (l.up - l.droop * t.powf(1.25), turn + aside * t * t);
        let (s, c) = yaw.sin_cos();
        let ahead = [c * a.cos(), s * a.cos(), a.sin()];
        let flat = [-s, c, 0.0];
        let above = cross(ahead, flat);
        let (rs, rc) = (about * t).sin_cos();
        let side = add(times(flat, rc), times(above, rs));
        rib.push([p, ahead, side, cross(ahead, side)]);
        p = add(p, times(ahead, l.long / STEPS as f32));
    }
    let wave = dice.roll() * TAU;
    let place = |t: f32, v: f32, fall: f32| {
        let x = t.clamp(0.0, 1.0) * STEPS as f32;
        let (i, part) = ((x as usize).min(STEPS - 1), x - (x as usize).min(STEPS - 1) as f32);
        let at = |n: usize| add(times(rib[i][n], 1.0 - part), times(rib[i + 1][n], part));
        let (mid, ahead, side, above) = (at(0), at(1), at(2), at(3));
        let half = l.wide * 0.5 * on(l.edge, t);
        let out = v.abs();
        // Its edge runs in waves that die out toward the rib.
        let wavy = l.ripple.0 * l.wide * out * out * ((t * l.ripple.1 + 0.6 * v.signum()) * TAU + wave).sin() * (1.0 - t).min(0.25) * 4.0;
        let low = (l.hang + fall) * v * v * half - wavy;
        // What has fallen that far is not as far out any more.
        let near = 1.0 - 0.32 * ((l.hang + fall).abs() * out).min(1.2).powi(2) * 0.5;
        let back = l.lobes * l.long * out.powf(1.5) * (1.0 - t).powi(5);
        add(add(mid, times(side, v * half * near)), add(times(above, -low), times(ahead, -back)))
    };
    let mut sheet = |(v0, v1): (f32, f32), (t0, t1): (f32, f32), across: usize, gap: f32, fall: f32| {
        let along = ((l.cells.0 as f32 * (t1 - t0)).ceil() as usize).max(2);
        let (first, from) = (shape.len(), shape.order.len());
        let mid = (t0 + t1) * 0.5;
        for i in 0..=along {
            for k in 0..=across {
                let v = mix(v0, v1, k as f32 / across as f32);
                let t = mid + (mix(t0, t1, i as f32 / along as f32) - mid) * (1.0 - gap * v.abs().powf(1.3));
                shape.point(place(t, v, fall), [0.0, 0.0, 1.0], [l.kind, v, which, t]);
            }
        }
        let w = across as u32 + 1;
        for i in 0..along as u32 {
            for k in 0..across as u32 {
                let a = first as u32 + i * w + k;
                shape.quad(a, a + w, a + w + 1, a + 1);
            }
        }
        shape.smooth_from(first, from);
    };
    if l.tears == 0 {
        sheet((-1.0, 1.0), (0.0, 1.0), l.cells.1, 0.0, 0.0);
        return;
    }
    for sides in [(-1.0, 0.0), (0.0, 1.0)] {
        let mut cuts: Vec<f32> = (0..l.tears).map(|_| dice.between(0.08, 0.94)).collect();
        cuts.extend([0.0, 1.0]);
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < 0.025);
        for strip in cuts.windows(2) {
            // Each hangs as it likes, and has dried up a little.
            let (gap, fall) = (dice.between(0.03, 0.16), dice.about(0.22) + 0.10);
            sheet(sides, (strip[0], strip[1]), l.cells.1 / 2, gap, fall);
        }
    }
}

/// A stalk that bends over: where it ends, and how it is turned there.
fn stalk(shape: &mut Shape, dice: &mut Dice, foot: V3, turn: f32, (long, lean, thick): (f32, f32, f32)) -> V3 {
    let (s, c) = turn.sin_cos();
    let (which, off) = (dice.roll(), dice.about(0.10));
    let path: Vec<V3> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            let (r, by) = (long * lean * t * (0.40 + 0.60 * t), long * off * (t * PI).sin());
            add(foot, [r * c - by * s, r * s + by * c, long * t * (1.0 - 0.28 * lean * t)])
        })
        .collect();
    let radii: Vec<f32> = (0..=8).map(|i| thick * (1.25 - 0.085 * i as f32)).collect();
    shape.tube(&path, &radii, 7, |t| [STALK, 0.0, which, 0.25 * t]);
    path[8]
}

/// How finely a plant is built: close to the eye, or far off.
#[derive(Clone, Copy)]
pub(super) struct Fine(pub(super) bool);

impl Fine {
    fn cells(self, near: (usize, usize), far: (usize, usize)) -> (usize, usize) {
        if self.0 { near } else { far }
    }
}

/// An elephant's ear: hearts on long stalks, tips to the ground.
pub(super) fn ear(seed: u32, leaves: usize, tall: f32, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.4);
        let young = i as f32 / leaves as f32;
        let long = tall * (0.55 + 0.50 * young) * dice.between(0.8, 1.15);
        let grows = (long, 0.78 - 0.5 * young + dice.about(0.1), 0.017 * tall);
        let end = stalk(&mut shape, &mut dice, [0.0, 0.0, -0.05], turn, grows);
        let size = tall * dice.between(0.40, 0.70);
        let l = Leaf {
            kind: EAR,
            long: size,
            wide: size * dice.between(0.70, 0.84),
            edge: HEART,
            up: -0.10 + 0.35 * young + dice.about(0.22),
            droop: dice.between(0.70, 1.25),
            hang: dice.between(0.10, 0.42),
            lobes: 0.34,
            ripple: (0.030, 4.5),
            sway: 0.35,
            cells: fine.cells((22, 14), (9, 6)),
            ..PLAIN
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    shape
}

/// A banana: long blades that arch out of a stem of old sheaths, torn by
/// the wind, the oldest hanging down dead.
pub(super) fn banana(seed: u32, leaves: usize, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    shape.tube(&[[0.0, 0.0, -0.1], [0.015, 0.0, 0.3], [0.02, 0.0, 0.8], [0.0, 0.03, 1.35]], &[0.14, 0.12, 0.10, 0.06], 12, |t| [STALK, 0.9, 0.4, 0.2 * t]);
    for i in 0..leaves {
        let young = i as f32 / leaves as f32;
        let turn = i as f32 * 2.52 + dice.about(0.35);
        let (s, c) = turn.sin_cos();
        let from = [0.05 * c, 0.05 * s, 1.0 + 0.4 * young];
        let up = 0.62 + 0.75 * young + dice.about(0.14);
        let end = add(from, [c * up.cos() * 0.5, s * up.cos() * 0.5, up.sin() * 0.5]);
        shape.tube(&[from, end], &[0.040, 0.024], 7, |_| [STALK, 0.0, 0.4, 0.0]);
        let size = dice.between(1.5, 2.5);
        let l = Leaf {
            kind: BANANA,
            long: size,
            wide: size * dice.between(0.22, 0.29),
            edge: OAR,
            up,
            droop: 1.45 + dice.about(0.45),
            hang: -0.30 + 0.45 * (1.0 - young) * dice.roll(),
            ripple: (0.022, 6.5),
            sway: 0.28,
            tears: if young > 0.8 { 1 } else { 3 + (dice.roll() * 9.0) as usize },
            cells: fine.cells((44, 12), (18, 6)),
            ..PLAIN
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    for i in 0..2 {
        let turn = i as f32 * 2.9 + dice.roll();
        let l = Leaf { kind: BANANA, long: 1.05, wide: 0.17, edge: OAR, up: -0.9, droop: 0.65, hang: 1.3, ripple: (0.09, 5.0), sway: 0.6, tears: 5, cells: fine.cells((26, 8), (12, 4)), lobes: 0.0 };
        let first = shape.len();
        leaf(&mut shape, &mut dice, [0.05 * turn.cos(), 0.05 * turn.sin(), 1.02], turn, l);
        // Which leaf it is tells the shader that this one is dead.
        for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
            p[8] = 1.0;
        }
    }
    shape
}

/// Swiss cheese plant; the shader cuts its slits and holes.
pub(super) fn slit(seed: u32, leaves: usize, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.5);
        let grows = (dice.between(0.45, 1.20), dice.between(0.30, 0.90), 0.012);
        let end = stalk(&mut shape, &mut dice, [0.0, 0.0, -0.05], turn, grows);
        let size = dice.between(0.34, 0.68);
        let l = Leaf {
            kind: SLIT,
            long: size,
            wide: size * dice.between(0.82, 0.98),
            edge: HEART,
            up: 0.10 + dice.about(0.35),
            droop: dice.between(0.7, 1.2),
            hang: dice.between(0.05, 0.30),
            lobes: 0.24,
            ripple: (0.016, 5.0),
            sway: 0.35,
            cells: fine.cells((20, 14), (9, 6)),
            ..PLAIN
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    shape
}

/// How a feathered leaf is made: a fern's or a palm's.
#[derive(Clone, Copy)]
struct Feather {
    kind: f32,
    long: f32,
    up: f32,
    droop: f32,
    /// Leaflets on one side, how long the longest is next to the whole, how
    /// wide next to its length, and how far they sweep ahead and hang.
    many: usize,
    reach: f32,
    slim: f32,
    sweep: f32,
    fall: f32,
    /// How long they are along the rib.
    edge: &'static Curve,
    pieces: usize,
    thick: f32,
}

fn feather(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32, f: Feather) {
    let which = dice.roll();
    let aside = dice.about(0.45);
    let steps = 14;
    let (mut path, mut ways) = (vec![at], Vec::new());
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let (a, yaw) = (f.up - f.droop * t.powf(1.5), turn + aside * t);
        let way = [yaw.cos() * a.cos(), yaw.sin() * a.cos(), a.sin()];
        ways.push(way);
        path.push(add(path[i], times(way, f.long / steps as f32)));
    }
    let radii: Vec<f32> = (0..=steps).map(|i| f.thick * mix(1.0, 0.18, i as f32 / steps as f32)).collect();
    shape.tube(&path[..=steps], &radii, if f.pieces > 3 { 5 } else { 3 }, |_| [STALK, 0.0, which, 0.0]);
    for i in 0..f.many {
        let t = 0.10 + 0.90 * (i as f32 + 0.5) / f.many as f32;
        let x = t * steps as f32;
        let (n, part) = ((x as usize).min(steps - 1), x - (x as usize).min(steps - 1) as f32);
        let mid = add(times(path[n], 1.0 - part), times(path[n + 1], part));
        let ahead = unit(add(times(ways[n], 1.0 - part), times(ways[n + 1], part)));
        let flat = unit(cross([0.0, 0.0, 1.0], ahead));
        let above = cross(ahead, flat);
        for side in [-1.0_f32, 1.0] {
            let tall = f.long * f.reach * on(f.edge, t) * dice.between(0.86, 1.10);
            if tall < 0.004 || dice.roll() < 0.02 {
                continue;
            }
            let (fall, sweep) = (f.fall + dice.about(0.14), f.sweep + 0.35 * t + dice.about(0.08));
            let way = unit(add(add(times(ahead, sweep), times(flat, side)), times(above, 0.12)));
            let (first, from) = (shape.len(), shape.order.len());
            let across = unit(cross(above, way));
            for k in 0..=f.pieces {
                let u = k as f32 / f.pieces as f32;
                let mid = add(add(mid, times(way, tall * u * (1.0 - 0.18 * fall * u))), [0.0, 0.0, -tall * fall * 0.62 * u * u]);
                let half = tall * f.slim * 0.5 * on(LANCE, 0.10 + 0.90 * u).max(0.03);
                for v in [-1.0_f32, 0.0, 1.0] {
                    // A shallow fold along its own rib.
                    let p = add(add(mid, times(across, v * half)), times(above, v.abs() * half * 0.25));
                    shape.point(p, above, [f.kind, v, which, u]);
                }
            }
            for k in 0..f.pieces as u32 {
                for v in 0..2 {
                    let a = first as u32 + k * 3 + v;
                    shape.quad(a, a + 3, a + 4, a + 1);
                }
            }
            shape.smooth_from(first, from);
        }
    }
}

const FROND: &Curve = &[(0.0, 0.25), (0.15, 0.62), (0.38, 1.0), (0.60, 0.86), (0.82, 0.46), (0.95, 0.15), (1.0, 0.03)];
const PLUME: &Curve = &[(0.0, 0.45), (0.15, 0.80), (0.42, 1.0), (0.72, 0.82), (0.92, 0.48), (1.0, 0.30)];

/// A young fern leaf, still rolled up.
fn crozier(shape: &mut Shape, dice: &mut Dice, foot: V3, turn: f32, high: f32) {
    let (s, c) = turn.sin_cos();
    let mut path = Vec::new();
    for i in 0..=8 {
        let t = i as f32 / 8.0;
        path.push(add(foot, [0.10 * high * t * t * c, 0.10 * high * t * t * s, high * t]));
    }
    let (r, top) = (0.16 * high, path[8]);
    for i in 1..=18 {
        let a = i as f32 * 0.52;
        let r = r * (1.0 - i as f32 / 22.0);
        let (x, z) = (0.16 * high - r * a.cos(), r * a.sin());
        path.push(add(top, [x * c, x * s, z]));
    }
    let radii: Vec<f32> = (0..path.len()).map(|i| high * mix(0.026, 0.012, i as f32 / path.len() as f32)).collect();
    let which = dice.roll();
    shape.tube(&path, &radii, 6, |t| [STALK, 0.0, which, 0.2 * t]);
}

pub(super) fn fern(seed: u32, fronds: usize, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..fronds {
        let turn = i as f32 * 2.399_96 + dice.about(0.35);
        let old = 1.0 - i as f32 / fronds as f32;
        let f = Feather {
            kind: FERN,
            long: dice.between(0.75, 1.30),
            up: 1.25 - 0.75 * old + dice.about(0.15),
            droop: 1.30 + 0.50 * old + dice.about(0.25),
            many: if fine.0 { 30 } else { 13 },
            reach: 0.24,
            slim: if fine.0 { 0.24 } else { 0.48 },
            sweep: 0.18,
            fall: 0.22,
            edge: FROND,
            pieces: if fine.0 { 6 } else { 2 },
            thick: 0.0075,
        };
        feather(&mut shape, &mut dice, [0.0, 0.0, 0.0], turn, f);
    }
    for i in 0..3 {
        let high = dice.between(0.22, 0.42);
        crozier(&mut shape, &mut dice, [0.0, 0.0, 0.0], i as f32 * 2.1 + 0.4, high);
    }
    shape
}

/// A fern as high as a tree: a dark trunk of old roots, and a crown.
pub(super) fn tree_fern(seed: u32, high: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (lean, about) = (dice.between(0.05, 0.16), dice.roll() * TAU);
    let path: Vec<V3> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            [high * lean * t * t * about.cos(), high * lean * t * t * about.sin(), high * t - 0.15 * (1.0 - t)]
        })
        .collect();
    let radii: Vec<f32> = (0..=14).map(|i| 0.075 + 0.07 * (-(i as f32) * 0.5).exp() + 0.012 * (i % 2) as f32).collect();
    shape.tube(&path, &radii, 11, |t| [BARK, t * 0.3, 0.95, high * t / 15.0]);
    let top = path[14];
    for i in 0..15 {
        let old = 1.0 - i as f32 / 15.0;
        let f = Feather {
            kind: FERN,
            long: dice.between(1.45, 2.05),
            up: 0.95 - 0.95 * old + dice.about(0.10),
            droop: 1.05 + 0.35 * old + dice.about(0.15),
            many: 27,
            reach: 0.235,
            slim: 0.20,
            sweep: 0.22,
            fall: 0.35,
            edge: FROND,
            pieces: 3,
            thick: 0.015,
        };
        feather(&mut shape, &mut dice, top, i as f32 * 2.399_96, f);
    }
    for i in 0..3 {
        crozier(&mut shape, &mut dice, top, i as f32 * 2.2, 0.38);
    }
    shape
}

/// A palm of the undergrowth: many slim stems, each with feathers.
pub(super) fn palm(seed: u32, stems: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..stems {
        let turn = i as f32 * 2.399_96;
        let foot = [0.16 * turn.cos(), 0.16 * turn.sin(), -0.05];
        let grows = (dice.between(0.5, 1.3), 0.22, 0.020);
        let end = stalk(&mut shape, &mut dice, foot, turn, grows);
        for k in 0..5 {
            let f = Feather {
                kind: PALM,
                long: dice.between(0.95, 1.45),
                up: 1.30 - 0.20 * k as f32,
                droop: 1.35 + dice.about(0.25),
                many: 17,
                reach: 0.36,
                slim: 0.095,
                sweep: 0.55,
                fall: 0.55,
                edge: PLUME,
                pieces: 4,
                thick: 0.010,
            };
            feather(&mut shape, &mut dice, end, turn + k as f32 * 2.399_96, f);
        }
    }
    shape
}

/// A fan palm: round leaves in pleats, cut off straight at the edge.
pub(super) fn fan(seed: u32, leaves: usize) -> Shape {
    const FOLDS: usize = 22;
    const RINGS: usize = 6;
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.3);
        let young = i as f32 / leaves as f32;
        let grows = (dice.between(0.7, 1.35), 0.95 - 0.6 * young, 0.011);
        let end = stalk(&mut shape, &mut dice, [0.0, 0.0, -0.05], turn, grows);
        let (which, size) = (dice.roll(), dice.between(0.34, 0.52));
        let tilt = 0.55 - 0.45 * young + dice.about(0.2);
        let (s, c) = turn.sin_cos();
        // The leaf's own right, ahead and up.
        let (ahead, side) = ([c * tilt.cos(), s * tilt.cos(), -tilt.sin()], [-s, c, 0.0]);
        let above = cross(ahead, side);
        let (first, from) = (shape.len(), shape.order.len());
        for k in 0..=FOLDS * 2 {
            let u = k as f32 / (FOLDS * 2) as f32;
            let a = (u * 2.0 - 1.0) * 2.75;
            let fold = if k % 2 == 0 { -1.0 } else { 1.0 };
            let long = size * (1.0 + 0.05 * (k as f32 * 2.3).sin()) * (1.0 - 0.10 * (a.abs() / 2.75).powi(3));
            for r in 0..=RINGS {
                let t = r as f32 / RINGS as f32;
                let d = long * (0.03 + 0.97 * t);
                let up = fold * 0.030 * size * (0.4 + t) - 0.26 * size * t * t * (0.5 + 0.5 * (a * 0.5).sin().abs());
                let p = add(end, add(add(times(ahead, d * a.cos()), times(side, d * a.sin())), times(above, up)));
                shape.point(p, above, [FAN, if fold > 0.0 { 1.0 } else { -1.0 }, which, t]);
            }
        }
        let w = RINGS as u32 + 1;
        for k in 0..FOLDS as u32 * 2 {
            for r in 0..RINGS as u32 {
                // The outermost part is split between every other fold.
                if r + 1 == RINGS as u32 && k % 4 == 3 {
                    continue;
                }
                let a = first as u32 + k * w + r;
                shape.quad(a, a + 1, a + w + 1, a + w);
            }
        }
        shape.smooth_from(first, from);
    }
    shape
}

/// Low plants of many leaves on short stalks: striped ones, or painted
/// hearts.
pub(super) fn tuft(seed: u32, leaves: usize, painted: bool, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.5);
        let young = i as f32 / leaves as f32;
        let grows = (dice.between(0.22, 0.55), 0.85 - 0.6 * young, 0.006);
        let end = stalk(&mut shape, &mut dice, [0.03 * turn.cos(), 0.03 * turn.sin(), -0.03], turn, grows);
        let size = dice.between(0.24, 0.40);
        let l = if painted {
            Leaf { kind: PAINTED, long: size * 0.80, wide: size * 0.62, edge: HEART, up: dice.about(0.4), droop: 0.9, hang: 0.18, lobes: 0.36, ripple: (0.020, 3.0), sway: 0.3, ..PLAIN }
        } else {
            Leaf { kind: STRIPED, long: size, wide: size * 0.46, up: 0.55 * young + dice.about(0.3), droop: 1.0, hang: 0.12, ripple: (0.030, 4.0), sway: 0.35, ..PLAIN }
        };
        leaf(&mut shape, &mut dice, end, turn, Leaf { cells: fine.cells((14, 8), (6, 4)), ..l });
    }
    shape
}

/// Canes that arch over, with leaves by turns to both sides, and at the end
/// of some a red cone.
pub(super) fn ginger(seed: u32, canes: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..canes {
        let turn = i as f32 * 2.399_96 + dice.about(0.4);
        let (long, lean) = (dice.between(1.0, 2.0), dice.between(0.25, 0.75));
        let foot = [0.14 * turn.cos() * dice.roll(), 0.14 * turn.sin() * dice.roll(), -0.05];
        let (s, c) = turn.sin_cos();
        let point = |t: f32| add(foot, [long * lean * t * t * c, long * lean * t * t * s, long * t * (1.0 - 0.35 * lean * t)]);
        let path: Vec<V3> = (0..=10).map(|k| point(k as f32 / 10.0)).collect();
        let radii: Vec<f32> = (0..=10).map(|k| 0.013 - 0.0008 * k as f32).collect();
        shape.tube(&path, &radii, 6, |_| [STALK, 0.0, 0.3, 0.1]);
        for k in 0..13 {
            let t = 0.20 + 0.80 * k as f32 / 13.0;
            let side = if k % 2 == 0 { 1.25 } else { -1.25 };
            let size = dice.between(0.30, 0.46) * (1.0 - 0.35 * (t - 0.6).abs());
            let l = Leaf { kind: GINGER, long: size, wide: size * 0.21, edge: LANCE, up: 0.35 + dice.about(0.2), droop: 1.15 + dice.about(0.3), hang: -0.25, ripple: (0.03, 3.0), sway: 0.3, cells: (9, 4), ..PLAIN };
            let turn = turn + side + dice.about(0.2);
            leaf(&mut shape, &mut dice, point(t), turn, l);
        }
        if i % 5 == 0 {
            cone(&mut shape, &mut dice, path[10], 0.062);
        }
    }
    shape
}

/// A cone of bracts that lie over one another.
fn cone(shape: &mut Shape, dice: &mut Dice, at: V3, size: f32) {
    for k in 0..26 {
        let t = k as f32 / 26.0;
        let l = Leaf { kind: CLAW, long: size * (1.0 - 0.45 * t), wide: size * 0.62, up: 0.55 + 0.75 * t, droop: -0.55, hang: 0.9, sway: 0.1, cells: (4, 2), ..PLAIN };
        leaf(shape, dice, add(at, [0.0, 0.0, size * 2.1 * t]), k as f32 * 2.399_96, l);
    }
}

/// A heliconia: leaves like a small banana's, and flowers that hang down in
/// a row of red claws.
pub(super) fn heliconia(seed: u32, fine: Fine) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..9 {
        let turn = i as f32 * 2.399_96 + dice.about(0.3);
        let grows = (dice.between(0.8, 1.5), dice.between(0.15, 0.45), 0.017);
        let end = stalk(&mut shape, &mut dice, [0.10 * turn.cos(), 0.10 * turn.sin(), -0.05], turn, grows);
        let size = dice.between(0.75, 1.15);
        let l = Leaf {
            kind: BANANA,
            long: size,
            wide: size * 0.27,
            edge: OAR,
            up: 0.95 + dice.about(0.25),
            droop: 1.35 + dice.about(0.3),
            hang: -0.15,
            ripple: (0.025, 5.0),
            sway: 0.3,
            tears: (dice.roll() * 4.0) as usize,
            cells: fine.cells((26, 10), (12, 4)),
            ..PLAIN
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    for i in 0..3 {
        let turn = 0.8 + i as f32 * 2.1;
        let (s, c) = turn.sin_cos();
        let mut at = [0.0, 0.0, 0.1];
        let mut path = vec![at];
        for k in 0..18 {
            // Up, over, and down again.
            let a = 1.45 - (k as f32 / 17.0).powf(1.8) * 2.95;
            at = add(at, times([c * a.cos(), s * a.cos(), a.sin()], if k < 9 { 0.15 } else { 0.075 }));
            path.push(at);
        }
        shape.tube(&path, &[0.009; 19], 6, |t| [if t > 0.55 { CLAW } else { STALK }, 0.0, 0.3, 0.1]);
        for k in 0..8 {
            let side = if k % 2 == 0 { 0.0 } else { PI };
            let l = Leaf { kind: CLAW, long: 0.155 - 0.010 * k as f32, wide: 0.075, edge: LANCE, up: 0.25, droop: -0.75, hang: -1.9, sway: 0.08, cells: (7, 4), ..PLAIN };
            leaf(&mut shape, &mut dice, path[10 + k], turn + side, l);
        }
    }
    shape
}

/// A nest of long bands with wavy edges.
pub(super) fn nest(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let young = i as f32 / leaves as f32;
        let size = dice.between(0.62, 1.0) * (1.0 - 0.45 * young * young);
        let l = Leaf {
            kind: NEST,
            long: size,
            wide: 0.115 * dice.between(0.8, 1.2),
            edge: BAND,
            up: 0.45 + 0.95 * young + dice.about(0.1),
            droop: 1.30 - 0.60 * young + dice.about(0.2),
            hang: -0.35,
            ripple: (0.11, 7.0),
            sway: 0.35,
            cells: (22, 6),
            ..PLAIN
        };
        leaf(&mut shape, &mut dice, [0.0, 0.0, 0.0], i as f32 * 2.399_96, l);
    }
    shape
}

/// A bromeliad: stiff straps round a heart of another color.
pub(super) fn strap(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let young = i as f32 / leaves as f32;
        let long = (0.60 - 0.34 * young) * dice.between(0.88, 1.1);
        let l = Leaf { kind: STRAP, long, wide: 0.066, edge: BLADE, up: 0.40 + 0.95 * young, droop: 1.15 - 0.55 * young, hang: -0.7, sway: 0.18, cells: (12, 4), ..PLAIN };
        let first = shape.len();
        leaf(&mut shape, &mut dice, [0.0, 0.0, 0.02], i as f32 * 2.399_96, l);
        // How far within it stands is what colors it.
        for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
            p[8] = 0.98 * young;
        }
    }
    shape
}

pub(super) fn grass(seed: u32, blades: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..blades {
        let turn = dice.roll() * TAU;
        let off = 0.09 * dice.roll();
        let l = Leaf { kind: GRASS, long: dice.between(0.25, 0.70), wide: dice.between(0.007, 0.015), edge: BLADE, up: dice.between(0.85, 1.45), droop: dice.between(0.8, 2.0), hang: -0.5, sway: 0.5, cells: (7, 2), ..PLAIN };
        leaf(&mut shape, &mut dice, [off * turn.cos(), off * turn.sin(), -0.02], turn, l);
    }
    shape
}

/// A patch of small round leaves close to the ground.
pub(super) fn creeper(seed: u32, leaves: usize, size: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..leaves {
        let (r, a) = (0.42 * dice.roll().sqrt(), dice.roll() * TAU);
        let long = size * dice.between(0.6, 1.3);
        let at = [r * a.cos(), r * a.sin(), 0.015 + 0.10 * dice.roll() * (1.0 - r * 1.8)];
        let l = Leaf { kind: CREEPER, long, wide: long * 0.88, up: dice.between(-0.1, 0.6), droop: 0.6, hang: 0.15, lobes: 0.12, ripple: (0.05, 2.0), sway: 0.4, cells: (3, 2), ..PLAIN };
        leaf(&mut shape, &mut dice, at, outward(a, r), l);
    }
    shape
}

/// Outward, the more so the farther out.
fn outward(a: f32, r: f32) -> f32 {
    a + (r * 91.7).sin() * 1.3
}

/// Twigs with leaves by turns on them, from `at` toward `way`.
pub(super) fn twig(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, (long, r): (f32, f32), (leaves, l): (usize, Leaf)) -> Vec<V3> {
    let (mut path, mut way) = (vec![at], way);
    for _ in 0..7 {
        way = unit(add(way, [dice.about(0.20), dice.about(0.20), dice.about(0.12) - 0.05]));
        path.push(add(path[path.len() - 1], times(way, long / 7.0)));
    }
    let radii: Vec<f32> = (0..=7).map(|i| r * (1.0 - 0.10 * i as f32)).collect();
    shape.tube(&path, &radii, if r > 0.008 { 5 } else { 3 }, |t| [STALK, 0.0, 0.75, 0.2 * t]);
    for k in 0..leaves {
        let t = 0.18 + 0.82 * (k as f32 + 0.5) / leaves as f32;
        let x = t * 7.0;
        let (n, part) = ((x as usize).min(6), x - (x as usize).min(6) as f32);
        let from = add(times(path[n], 1.0 - part), times(path[n + 1], part));
        let ahead = sub(path[n + 1], path[n]);
        let side = if k % 2 == 0 { 0.95 } else { -0.95 };
        let turn = ahead[1].atan2(ahead[0]) + side + dice.about(0.4);
        let size = dice.between(0.70, 1.20) * (1.0 - 0.3 * t);
        let l = Leaf { long: l.long * size, wide: l.wide * size, up: l.up + dice.about(0.35), droop: l.droop + dice.about(0.3), ..l };
        leaf(shape, dice, from, turn, l);
    }
    path
}

/// A shrub of small leaves, or one of long ones.
pub(super) fn shrub(seed: u32, long_leaves: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let l = if long_leaves {
        Leaf { long: 0.34, wide: 0.085, edge: LANCE, up: 0.35, droop: 1.2, ripple: (0.05, 3.0), cells: (4, 2), ..PLAIN }
    } else {
        Leaf { long: 0.17, wide: 0.085, up: 0.30, droop: 0.8, cells: (3, 2), ..PLAIN }
    };
    for i in 0..11 {
        let a = i as f32 * 2.399_96;
        let out = 0.25 + 0.65 * (i as f32 / 11.0);
        let way = unit([a.cos() * out, a.sin() * out, 1.0]);
        let size = (dice.between(0.8, 1.35), 0.013);
        let path = twig(&mut shape, &mut dice, [0.0, 0.0, -0.05], way, size, (9, l));
        for k in [3, 5] {
            let turn = a + dice.about(1.5);
            let way = unit([turn.cos(), turn.sin(), 0.45]);
            let size = (dice.between(0.35, 0.65), 0.007);
            twig(&mut shape, &mut dice, path[k], way, size, (8, l));
        }
    }
    shape
}

/// A bough from a tree out of sight, toward +x and down.
pub(super) fn bough(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let l = Leaf { long: 0.21, wide: 0.095, up: -0.15, droop: 0.9, hang: 0.25, ripple: (0.03, 2.5), cells: (7, 4), ..PLAIN };
    let path = twig(&mut shape, &mut dice, [0.0, 0.0, 0.0], unit([1.0, 0.0, 0.12]), (2.4, 0.026), (12, l));
    for k in 1..8 {
        for side in [-1.0_f32, 1.0] {
            let way = unit([0.75, side * dice.between(0.5, 1.0), -0.15 + dice.about(0.2)]);
            let size = (dice.between(0.55, 1.05), 0.009);
            twig(&mut shape, &mut dice, path[k], way, size, (10, l));
        }
    }
    shape
}

/// Orchids: sprays that hang over, a row of flowers on each.
pub(super) fn orchid(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..5 {
        let l = Leaf { kind: EAR, long: 0.24, wide: 0.055, up: 0.5, droop: 1.1, cells: (8, 4), ..PLAIN };
        leaf(&mut shape, &mut dice, [0.0; 3], i as f32 * 1.26, l);
    }
    for i in 0..3 {
        let turn = -1.57 + dice.about(0.9) + 0.5 * i as f32;
        let end: Vec<V3> = (0..=12)
            .map(|k| {
                let t = k as f32 / 12.0;
                let r = 0.62 * t;
                [r * turn.cos(), r * turn.sin(), 0.42 * t - 0.62 * t * t]
            })
            .collect();
        shape.tube(&end, &[0.0035; 13], 5, |_| [STALK, 0.0, 0.3, 0.1]);
        for k in 4..=12 {
            let at = add(end[k], [0.0, 0.0, 0.004]);
            for petal in 0..5 {
                let wide = if petal % 2 == 0 { 0.021 } else { 0.036 };
                let l = Leaf { kind: PETAL, long: 0.040, wide, up: 0.25, droop: 0.5, hang: 0.1, sway: 0.1, cells: (4, 2), ..PLAIN };
                // Each flower looks out of the spray, toward the eye.
                let first = shape.len();
                leaf(&mut shape, &mut dice, [0.0; 3], petal as f32 * TAU / 5.0, l);
                for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
                    let (x, y, z) = (p[0], p[1], p[2]);
                    (p[0], p[1], p[2]) = (at[0] + x, at[1] - z, at[2] + y);
                    let (x, y, z) = (p[3], p[4], p[5]);
                    (p[3], p[4], p[5]) = (x, -z, y);
                }
            }
        }
    }
    shape
}

/// Leaves of a climber for `path`, which it holds on to.
pub(super) fn climb(shape: &mut Shape, dice: &mut Dice, path: &[V3], (often, small, large): (f32, f32, f32), out: impl Fn(V3) -> f32) {
    for p in path {
        if dice.roll() < often {
            let size = dice.between(small, large);
            let l = Leaf { kind: EAR, long: size, wide: size * 0.72, edge: HEART, up: 0.15 + dice.about(0.4), droop: 1.3, hang: 0.25, lobes: 0.26, ripple: (0.03, 2.5), sway: 0.35, cells: (8, 6), ..PLAIN };
            let turn = out(*p) + dice.about(0.9);
            leaf(shape, dice, *p, turn, l);
        }
    }
}
