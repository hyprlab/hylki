//! Leaves as they are close by: every slit and hole is cut out of them, their
//! skin is arched up between the veins, and no edge is straight.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use super::super::shape::{add, cross, mix, on, rough, step, times, unit, Curve, Dice, Shape, POINT, V3};

/// What a thing is, for the shaders: jungle.glsl has the same numbers.
pub(super) const BARK: f32 = 0.0;
pub(super) const ROCK: f32 = 1.0;
/// The ground itself.
pub(super) const SOIL: f32 = 2.0;
pub(super) const STALK: f32 = 3.0;
pub(super) const FUNGUS: f32 = 4.0;
pub(super) const MOSS: f32 = 5.0;
pub(super) const LITTER: f32 = 6.0;
pub(super) const PEBBLE: f32 = 7.0;
pub(super) const PETAL: f32 = 8.0;
pub(super) const CLAW: f32 = 9.0;
pub(super) const EAR: f32 = 10.0;
pub(super) const BANANA: f32 = 11.0;
pub(super) const SLIT: f32 = 12.0;
pub(super) const FERN: f32 = 13.0;
pub(super) const SHRUB: f32 = 14.0;
pub(super) const PALM: f32 = 15.0;
pub(super) const FAN: f32 = 16.0;
pub(super) const STRIPED: f32 = 17.0;
pub(super) const PAINTED: f32 = 18.0;
pub(super) const GINGER: f32 = 19.0;
pub(super) const NEST: f32 = 20.0;
pub(super) const GRASS: f32 = 21.0;
pub(super) const CREEPER: f32 = 22.0;
pub(super) const STRAP: f32 = 23.0;
/// How many there are.
pub(super) const KINDS: usize = 24;

/// Which of the like a thing is goes behind the point of what it is.
pub(super) fn named(kind: f32, which: f32) -> f32 {
    kind + 0.02 + 0.94 * which.clamp(0.0, 1.0)
}

/// Outlines: how wide a leaf is along itself, of its whole width.
pub(super) const HEART: &Curve = &[(0.0, 0.62), (0.05, 0.82), (0.12, 0.95), (0.20, 1.0), (0.32, 0.97), (0.46, 0.86), (0.60, 0.68), (0.74, 0.45), (0.86, 0.22), (0.94, 0.08), (1.0, 0.0)];
pub(super) const OAR: &Curve = &[(0.0, 0.0), (0.02, 0.26), (0.06, 0.56), (0.13, 0.78), (0.28, 0.97), (0.50, 1.0), (0.72, 0.88), (0.86, 0.63), (0.94, 0.36), (0.98, 0.16), (1.0, 0.0)];
pub(super) const OVAL: &Curve = &[(0.0, 0.0), (0.05, 0.38), (0.20, 0.82), (0.42, 1.0), (0.65, 0.84), (0.82, 0.48), (0.92, 0.20), (0.97, 0.07), (1.0, 0.0)];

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
    /// How much its sides hang, or stand up, and how far they reach back past
    /// its stalk.
    pub(super) hang: f32,
    pub(super) lobes: f32,
    /// How much its edge ripples, and how often.
    pub(super) ripple: (f32, f32),
    /// How far it may turn aside and about itself.
    pub(super) sway: f32,
    /// Its cells, along it and across.
    pub(super) cells: (usize, usize),
    /// Its side veins: how many, how far they run ahead toward the edge, and
    /// how high the skin is arched between them, of its length.
    pub(super) veins: (f32, f32, f32),
    pub(super) cut: Cut,
}

/// What is missing of a leaf.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Cut {
    Whole,
    /// Some of it eaten by whoever lives there.
    Eaten,
    /// Slits between the veins, and holes.
    Slits,
    /// Torn to its rib by the wind, so often on a side.
    Torn(usize),
}

pub(super) const PLAIN: Leaf = Leaf {
    kind: SHRUB,
    long: 1.0,
    wide: 0.3,
    edge: OVAL,
    up: 0.2,
    droop: 0.8,
    hang: 0.2,
    lobes: 0.0,
    ripple: (0.0, 0.0),
    sway: 0.3,
    cells: (12, 6),
    veins: (9.0, 0.26, 0.0),
    cut: Cut::Whole,
};

/// Whether there is something of a leaf at `t` along it and `v` across: less
/// than 0 where not, and 0 at the edge of that.
type Inside = Box<dyn Fn(f32, f32) -> f32>;

fn inside(dice: &mut Dice, l: &Leaf, own: f32) -> Option<Inside> {
    // Bites and holes: where, and how large.
    let eaten = |dice: &mut Dice, most: f32| -> Vec<[f32; 4]> {
        let many = (dice.roll().powi(3) * most) as usize;
        (0..many)
            .map(|_| {
                let at_edge = dice.roll() > 0.45;
                let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
                let v = if at_edge { side * dice.between(0.86, 1.06) } else { side * dice.between(0.18, 0.80) };
                [dice.between(0.12, 0.90), v, if at_edge { dice.between(0.018, 0.060) } else { dice.between(0.006, 0.026) }, dice.roll() * TAU]
            })
            .collect()
    };
    let ratio = 0.5 * l.wide / l.long;
    let bitten = move |holes: &[[f32; 4]], t: f32, v: f32| {
        holes.iter().fold(1.0_f32, |least, [ht, hv, r, turn]| {
            let (x, y) = (t - ht, (v - hv) * ratio);
            let a = y.atan2(x);
            let ragged = 1.0 + 0.22 * (3.0 * a + turn).sin() + 0.13 * (7.0 * a + 2.0 * turn).sin();
            least.min((x.hypot(y) - r * ragged) * 30.0)
        })
    };
    match l.cut {
        Cut::Whole | Cut::Torn(_) => None,
        Cut::Eaten => {
            let holes = eaten(dice, 15.0);
            (!holes.is_empty()).then(|| Box::new(move |t: f32, v: f32| bitten(&holes, t, v)) as Inside)
        }
        Cut::Slits => {
            let holes = eaten(dice, 5.0);
            let (many, lean, _) = l.veins;
            let each: Vec<[f32; 3]> = (0..2 * (many as usize + 3)).map(|_| [dice.roll(), dice.roll(), dice.roll()]).collect();
            Some(Box::new(move |t, v| {
                let out = v.abs();
                let s = (t - lean * out * (1.0 - 0.25 * out)) * many + 0.10 * (t * 19.0 + own * 9.0).sin() + if v > 0.0 { 0.0 } else { 0.37 };
                // The slits lie between two veins, and those are at the whole
                // numbers.
                let cell = s.floor();
                let [one, two, three] = each[(2 * (cell.max(-2.0) + 2.0) as usize + usize::from(v > 0.0)).min(each.len() - 1)];
                let off = (s - cell - 0.5).abs();
                // From the edge toward the rib, round at the inner end.
                let from = 0.30 + 0.30 * one;
                let deep = (out - from) / (1.0 - from);
                let half = (0.030 + 0.115 * deep.max(0.0).powf(0.75)) * (0.75 + 0.5 * two);
                let slit = if deep > 0.0 { off - half * step(0.0, 0.10, deep) } else { off.hypot(deep * 0.7) };
                let slit = if three > 0.12 && (0.05..0.90).contains(&t) { slit } else { 1.0 };
                // And small holes along the rib, one a cell.
                let at = 0.16 + 0.05 * two;
                let hole = off.hypot((out - at) * 1.9) - (0.055 + 0.085 * three);
                let hole = if one > 0.25 && (0.14..0.78).contains(&t) { hole } else { 1.0 };
                slit.min(hole).min(bitten(&holes, t, v))
            }))
        }
    }
}

/// A sheet of `along` by `across` cells, each point where `place` puts it, but
/// only where there is something `inside`: what is cut off ends in a clean
/// line.
fn sheet(shape: &mut Shape, (along, across): (usize, usize), place: impl Fn(f32, f32) -> V3, tint: impl Fn(f32, f32) -> [f32; 4], inside: Option<&Inside>) {
    let (first, from) = (shape.len(), shape.order.len());
    let at = |i: usize, k: usize| (i as f32 / along as f32, k as f32 / across as f32 * 2.0 - 1.0);
    let row = across + 1;
    let Some(inside) = inside else {
        for i in 0..=along {
            for k in 0..=across {
                let (t, v) = at(i, k);
                shape.point(place(t, v), [0.0, 0.0, 1.0], tint(t, v));
            }
        }
        let w = row as u32;
        for i in 0..along as u32 {
            for k in 0..across as u32 {
                let a = first as u32 + i * w + k;
                shape.quad(a, a + w, a + w + 1, a + 1);
            }
        }
        shape.smooth_from(first, from);
        return;
    };
    let values: Vec<f32> = (0..(along + 1) * row).map(|n| at(n / row, n % row)).map(|(t, v)| inside(t, v)).collect();
    let mut known: HashMap<(usize, usize), u32> = HashMap::new();
    // A point of the grid, or where the edge crosses between two of them.
    let mut corner = |shape: &mut Shape, a: usize, b: usize| {
        *known.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let ((ta, va), (tb, vb)) = (at(a / row, a % row), at(b / row, b % row));
            let part = if a == b { 0.0 } else { values[a] / (values[a] - values[b]) };
            let (t, v) = (mix(ta, tb, part), mix(va, vb, part));
            shape.point(place(t, v), [0.0, 0.0, 1.0], tint(t, v))
        })
    };
    for i in 0..along {
        for k in 0..across {
            let a = i * row + k;
            for three in [[a, a + row, a + row + 1], [a, a + row + 1, a + 1]] {
                let mut ring = [0_u32; 4];
                let mut n = 0;
                for c in 0..3 {
                    let (p, q) = (three[c], three[(c + 1) % 3]);
                    if values[p] >= 0.0 {
                        ring[n] = corner(shape, p, p);
                        n += 1;
                    }
                    if (values[p] >= 0.0) != (values[q] >= 0.0) {
                        ring[n] = corner(shape, p, q);
                        n += 1;
                    }
                }
                for c in 2..n {
                    shape.face(ring[0], ring[c - 1], ring[c]);
                }
            }
        }
    }
    shape.smooth_from(first, from);
}

/// A leaf from `at` on, toward `turn`.
pub(super) fn leaf(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32, l: Leaf) {
    const STEPS: usize = 40;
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
    let (wave, seed) = (dice.roll() * TAU, (dice.roll() * 900.0) as u32);
    // coat.frag has its veins where these are, by this same number.
    let own = which;
    let (many, lean, arch) = l.veins;
    let place = |t: f32, v: f32, fall: f32| {
        let x = t.clamp(0.0, 1.0) * STEPS as f32;
        let i = (x as usize).min(STEPS - 1);
        let part = x - i as f32;
        let at = |n: usize| add(times(rib[i][n], 1.0 - part), times(rib[i + 1][n], part));
        let (mid, ahead, side, above) = (at(0), at(1), at(2), at(3));
        // No leaf is cut out with a stencil.
        let uneven = 1.0 + 0.035 * rough(t * 9.0, v.signum() * 3.0, seed, 3, 0.6);
        let half = l.wide * 0.5 * on(l.edge, t) * uneven;
        let out = v.abs();
        // Its edge runs in waves that die out toward the rib, no two alike.
        let phase = ((t + 0.09 * rough(t * 4.0, v.signum() * 2.0, seed + 3, 2, 0.6)) * l.ripple.1 + 0.6 * v.signum()) * TAU + wave;
        let wavy = l.ripple.0 * (0.55 + 1.1 * rough(t * 2.3, v.signum() * 5.0, seed + 5, 2, 0.5).abs()) * l.wide * out * out * (phase.sin() + 0.55 * (2.3 * phase + 1.0).sin()) * (1.0 - t).min(0.25) * 3.4;
        // It is not flat between either.
        let dents = 0.050 * l.wide * out * rough(t * 3.0 + v, v * 1.7, seed + 7, 2, 0.5);
        let low = (l.hang + fall) * v * v * half - wavy - dents;
        // What has fallen that far is not as far out any more.
        let near = 1.0 - 0.16 * ((l.hang + fall).abs() * out).min(1.2).powi(2);
        let back = l.lobes * l.long * out.powf(1.5) * (1.0 - t).powi(5);
        // The skin rises from the rib and between the veins.
        let s = (t - lean * out * (1.0 - 0.25 * out)) * many + 0.10 * (t * 19.0 + own * 9.0).sin() + if v > 0.0 { 0.0 } else { 0.37 };
        let d = (s - s.round()).abs() * 2.0;
        let arched = if arch > 0.0 { arch * l.long * ((1.0 - (1.0 - d).powi(3)) * step(0.0, 0.16, out) * (1.0 - 0.5 * out) - 0.8 * (1.0 - step(0.0, 0.10, out))) } else { 0.0 };
        add(add(mid, times(side, v * half * near)), add(times(above, arched - low), times(ahead, -back)))
    };
    let name = named(l.kind, which);
    let cut = inside(dice, &l, which);
    let Cut::Torn(tears) = l.cut else {
        sheet(shape, l.cells, |t, v| place(t, v, 0.0), |t, v| [name, v, l.long, t], cut.as_ref());
        return;
    };
    for side in [-1.0_f32, 1.0] {
        let mut cuts: Vec<f32> = (0..tears).map(|_| dice.between(0.06, 0.95)).collect();
        cuts.extend([0.0, 1.0]);
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < 0.018);
        for strip in cuts.windows(2) {
            // Each hangs as it likes, has dried up a little, and frays.
            let (gap, fall, twist) = (dice.between(0.02, 0.13), dice.about(0.26) + 0.10, dice.about(0.35));
            let (t0, t1) = (strip[0], strip[1]);
            let along = ((l.cells.0 as f32 * (t1 - t0)).ceil() as usize).max(3);
            let mid = (t0 + t1) * 0.5;
            let deep = if tears == 0 { 1.0 } else { dice.between(0.70, 1.0) };
            let to = |s: f32, out: f32| {
                let torn = step(1.0 - deep, 1.0, out);
                mid + (mix(t0, t1, s) - mid) * (1.0 - gap * torn.powf(1.3))
            };
            let across = l.cells.1 / 2;
            sheet(
                shape,
                (along, across),
                |s, u| {
                    let out = u * 0.5 + 0.5;
                    let t = to(s, out);
                    place(t, side * out, fall + twist * (s - 0.5) * out)
                },
                |s, u| [name, side * (u * 0.5 + 0.5), l.long, to(s, u * 0.5 + 0.5)],
                None,
            );
        }
    }
}

/// A curve through `path`, `many` places on it.
pub(super) fn eased(path: &[V3], many: usize) -> Vec<V3> {
    let last = path.len() - 1;
    let at = |i: isize| path[i.clamp(0, last as isize) as usize];
    (0..=many)
        .map(|n| {
            let t = n as f32 / many as f32 * last as f32;
            let i = (t.floor() as isize).min(last as isize - 1);
            let u = t - i as f32;
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            std::array::from_fn(|k| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * u + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * u * u + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * u * u * u))
        })
        .collect()
}

/// A stalk that bends over: where it ends.
pub(super) fn stalk(shape: &mut Shape, dice: &mut Dice, foot: V3, turn: f32, (long, lean, thick): (f32, f32, f32)) -> V3 {
    let (s, c) = turn.sin_cos();
    let (which, off) = (dice.roll(), dice.about(0.10));
    let path: Vec<V3> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            let (r, by) = (long * lean * t * (0.40 + 0.60 * t), long * off * (t * PI).sin());
            add(foot, [r * c - by * s, r * s + by * c, long * t * (1.0 - 0.28 * lean * t)])
        })
        .collect();
    // It holds the ground with a sheath, and the leaf with a knee.
    let radii: Vec<f32> = (0..=14).map(|i| i as f32 / 14.0).map(|t| thick * (1.10 - 0.55 * t + 0.9 * (-t * 14.0).exp() + 0.30 * step(0.90, 1.0, t))).collect();
    shape.tube(&path, &radii, 11, |t| [named(STALK, 0.66 * which), 1.0, thick, t]);
    path[14]
}

/// How a feathered leaf is made, a fern's.
#[derive(Clone, Copy)]
pub(super) struct Frond {
    pub(super) long: f32,
    pub(super) up: f32,
    pub(super) droop: f32,
    /// Leaflets on one side, how long the longest is next to the whole, and
    /// how far they sweep ahead and hang.
    pub(super) many: usize,
    pub(super) reach: f32,
    pub(super) sweep: f32,
    pub(super) fall: f32,
    /// Lobes on one side of a leaflet, and how wide those are next to it.
    pub(super) lobes: usize,
    pub(super) slim: f32,
    pub(super) thick: f32,
}

const FROND: &Curve = &[(0.0, 0.25), (0.15, 0.62), (0.38, 1.0), (0.60, 0.86), (0.82, 0.46), (0.95, 0.15), (1.0, 0.03)];
const SLIM: &Curve = &[(0.0, 0.80), (0.12, 1.0), (0.40, 0.92), (0.72, 0.58), (0.92, 0.22), (1.0, 0.05)];

/// A frond: leaflets on both sides of a stem, each of those cut to its rib
/// into lobes that are a little rolled in.
pub(super) fn frond(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32, f: Frond) {
    let which = dice.roll();
    let (aside, name) = (dice.about(0.45), named(FERN, which));
    let steps = 22;
    let (mut path, mut ways) = (vec![at], Vec::new());
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let (a, yaw) = (f.up - f.droop * t.powf(1.5), turn + aside * t);
        let way = [yaw.cos() * a.cos(), yaw.sin() * a.cos(), a.sin()];
        ways.push(way);
        path.push(add(path[i], times(way, f.long / steps as f32)));
    }
    let radii: Vec<f32> = (0..=steps).map(|i| f.thick * mix(1.0, 0.16, i as f32 / steps as f32)).collect();
    shape.tube(&path[..=steps], &radii, 6, |t| [named(STALK, 0.35 + 0.3 * which), 1.0, f.thick, t]);
    for i in 0..f.many {
        let t = 0.08 + 0.92 * (i as f32 + 0.5) / f.many as f32;
        let x = t * steps as f32;
        let n = (x as usize).min(steps - 1);
        let part = x - n as f32;
        let mid = add(times(path[n], 1.0 - part), times(path[n + 1], part));
        let ahead = unit(add(times(ways[n], 1.0 - part), times(ways[n + 1], part)));
        let flat = unit(cross([0.0, 0.0, 1.0], ahead));
        let above = cross(ahead, flat);
        for side in [-1.0_f32, 1.0] {
            let tall = f.long * f.reach * on(FROND, t) * dice.between(0.86, 1.10);
            if tall < 0.004 || dice.roll() < 0.02 {
                continue;
            }
            let (fall, sweep) = (f.fall + dice.about(0.16), f.sweep + 0.35 * t + dice.about(0.09));
            let way = unit(add(add(times(ahead, sweep), times(flat, side)), times(above, 0.12 + dice.about(0.10))));
            let across = unit(cross(above, way));
            // Along its own rib, which bends ahead and down at the end.
            let rib = |u: f32| add(add(mid, times(way, tall * u * (1.0 - 0.18 * fall * u))), add(times(ahead, tall * 0.10 * u * u), [0.0, 0.0, -tall * fall * 0.62 * u * u]));
            for k in 0..f.lobes {
                let (u0, u1) = (k as f32 / f.lobes as f32, (k as f32 + 1.0) / f.lobes as f32);
                let (foot, next) = (rib(u0), rib(u1));
                let along = unit(add(next, times(foot, -1.0)));
                let own = 0.5 * (u0 + u1);
                let wide = tall * f.slim * on(SLIM, own) * dice.between(0.92, 1.08);
                let deep = tall / f.lobes as f32;
                for half in [-1.0_f32, 1.0] {
                    let out = times(across, half);
                    // Its edge is rolled down, its middle stands up.
                    let curl = wide * (0.16 + 0.10 * dice.roll());
                    let first = shape.len() as u32;
                    for (a, b, down, v) in [(0.02, 0.0, 0.0, -1.0), (0.98, 0.0, 0.0, 1.0), (0.06, 0.52, 0.35, -1.0), (0.52, 0.55, -0.25, 0.0), (1.02, 0.52, 0.35, 1.0), (0.26, 0.86, 0.75, -0.7), (0.94, 0.84, 0.75, 0.7), (0.66, 1.0, 1.0, 0.0)] {
                        let p = add(add(foot, times(along, deep * (a + 0.35 * b))), add(times(out, wide * b), times(above, -curl * down)));
                        shape.point(p, unit(add(above, add(times(out, 0.35 * b), times(along, 0.35 * v)))), [name, v, tall, 0.12 + 0.88 * b * mix(1.0, own, 0.25)]);
                    }
                    for [a, b, c] in [[0, 2, 3], [0, 3, 1], [1, 3, 4], [2, 5, 3], [3, 6, 4], [3, 5, 7], [3, 7, 6]] {
                        shape.face(first + a, first + b, first + c);
                    }
                }
            }
        }
    }
}

/// A young fern leaf, still rolled up.
pub(super) fn crozier(shape: &mut Shape, dice: &mut Dice, foot: V3, turn: f32, high: f32) {
    let (s, c) = turn.sin_cos();
    let mut path: Vec<V3> = (0..=10).map(|i| i as f32 / 10.0).map(|t| add(foot, [0.10 * high * t * t * c, 0.10 * high * t * t * s, high * t])).collect();
    let (r, top) = (0.16 * high, path[10]);
    for i in 1..=34 {
        let a = i as f32 * 0.30;
        let near = r * (1.0 - i as f32 / 40.0);
        let (x, z) = (r - near * a.cos(), near * a.sin());
        path.push(add(top, [x * c, x * s, z]));
    }
    let last = path.len() as f32;
    let radii: Vec<f32> = (0..path.len()).map(|i| high * mix(0.030, 0.012, i as f32 / last)).collect();
    let which = dice.roll();
    shape.tube(&path, &radii, 9, |t| [named(STALK, 0.35 + 0.3 * which), 1.0, high * 0.03, t]);
}

/// How long a leaf of each kind is that was made without telling, in meters.
const LONG: [f32; KINDS] = [1.0, 1.0, 1.0, 0.02, 0.1, 0.02, 0.15, 0.1, 0.04, 0.12, 0.35, 1.0, 0.5, 0.2, 0.2, 0.4, 0.45, 0.3, 0.25, 0.38, 0.8, 0.45, 0.05, 0.5];

/// The same of what leaves.rs and woods.rs make, for what is farther off: its
/// numbers for the kinds are others.
pub(super) fn known(mut shape: Shape) -> Shape {
    const NOW: [f32; 20] = [BARK, ROCK, FUNGUS, STALK, EAR, BANANA, SLIT, FERN, SHRUB, PALM, FAN, STRIPED, PAINTED, GINGER, NEST, GRASS, CREEPER, STRAP, CLAW, PETAL];
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        let (kind, v, which, t) = (NOW[p[6] as usize], p[7], p[8], p[9]);
        let (kind, which) = if kind == BANANA && which == 1.0 { (LITTER, 0.5) } else { (kind, which) };
        let four = match kind {
            // How open it lies, then round it, as below.
            BARK => [named(BARK, which), 0.8, v, t],
            ROCK | FUNGUS => [named(kind, which), if kind == FUNGUS { 1.0 - v } else { 0.8 }, 0.1, t],
            STALK => [named(STALK, which), 1.0, 0.02, t],
            _ => [named(kind, which), v, LONG[kind as usize], t],
        };
        p[6..].copy_from_slice(&four);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a shape.
    fn area(shape: &Shape) -> f32 {
        let p = shape.points.as_chunks::<POINT>().0;
        let at = |i: u32| -> V3 { std::array::from_fn(|c| p[i as usize][c]) };
        shape
            .order
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[a, b, c]| {
                let n = cross(add(at(*b), times(at(*a), -1.0)), add(at(*c), times(at(*a), -1.0)));
                0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
            })
            .sum()
    }

    #[test]
    fn slits_take_some_of_a_leaf_and_leave_most() {
        let make = |cut| {
            let mut shape = Shape::default();
            leaf(&mut shape, &mut Dice::new(5), [0.0; 3], 0.0, Leaf { wide: 0.9, edge: HEART, cells: (90, 70), veins: (7.0, 0.32, 0.0), cut, ..PLAIN });
            area(&shape)
        };
        let part = make(Cut::Slits) / make(Cut::Whole);
        assert!((0.60..0.95).contains(&part), "{part}");
    }

    #[test]
    fn what_was_made_elsewhere_gets_the_numbers_from_here() {
        let shape = known(super::super::super::leaves::tuft(3, 4, true, super::super::super::leaves::Fine(false)));
        assert!(shape.points.as_chunks::<POINT>().0.iter().all(|p| [PAINTED, STALK].contains(&p[6].floor())));
        assert!(named(3.0, 1.0) < 4.0 && named(3.0, 0.0) > 3.0);
    }
}
