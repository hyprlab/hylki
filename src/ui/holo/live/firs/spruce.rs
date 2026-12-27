//! Spruces and pines as they stand after a week of snow: boughs that hang
//! under what lies on them, with a fringe of twigs below it. The twigs are
//! cut out of the sheets of twigs.rs; rays, which cannot look through a
//! sheet, get a few slivers in their place.

use std::f32::consts::TAU;

use super::super::conifers::Habit;
use super::super::limbs::{along, aside, path_long, ridge, Both};
use super::super::shape::{add, cross, mix, noise, rough, step, times, unit, Dice, Shape, V3};
use super::super::glade::kinds::{what, PINE, SNOW, SPRAY, SPRUCE};
use super::twigs::{reaches, HALF, LONG, TUFT};

/// How finely a tree is made, by how near it is to stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seen {
    Near,
    Mid,
    Far,
}

/// The way a bough goes: out and up or down from the trunk, bent by what
/// lies on it, with its tip turned up again.
fn bend(at: V3, turn: f32, rise: f32, sag: f32, long: f32, points: usize, dice: &mut Dice) -> Vec<V3> {
    let mut path = vec![at];
    let (mut turn, lean) = (turn, dice.about(0.25));
    for i in 0..points {
        let s = (i as f32 + 0.5) / points as f32;
        let up = rise - sag * (s * 1.5).min(1.0) + 0.80 * sag * s * s * s;
        turn += lean / points as f32;
        let way = [turn.cos() * up.cos(), turn.sin() * up.cos(), up.sin()];
        path.push(add(path[i], times(way, long / points as f32)));
    }
    path
}

/// A twig off the sheets, from `at` for `long` meters: the outer end of the
/// one there, so that needles are as long on a short one. `slivers` is how
/// many of its side twigs a ray may meet.
struct Twig {
    at: V3,
    way: V3,
    /// Which side of it is up.
    up: V3,
    long: f32,
    falls: f32,
    open: f32,
    kind: f32,
    /// How much larger than life.
    size: f32,
}

fn twig(into: &mut Both, dice: &mut Dice, t: &Twig, (rows, slivers): (usize, usize)) {
    let whole = LONG * t.size;
    let long = t.long.min(whole);
    let from = 1.0 - long / whole;
    let wide = reaches(from);
    let luck = dice.roll();
    let side = unit(cross(t.way, t.up));
    let up = cross(side, t.way);
    let fold = dice.between(0.10, 0.45);
    let point = |s: f32, v: f32| {
        let out = v * HALF * t.size;
        add(t.at, add(add(times(t.way, long * s), times(side, out)), add([0.0, 0.0, -t.falls * long * s * s], times(up, -fold * out.abs()))))
    };
    let first = into.drawn.len() as u32;
    for j in 0..=rows {
        let s = j as f32 / rows as f32;
        for v in [-wide, 0.0, wide] {
            let n = unit(add(up, times(side, fold * v.signum() * f32::from(v != 0.0))));
            into.drawn.point(point(s, v), n, [what(SPRAY, t.open * mix(0.70, 1.0, s)), v, t.kind + 0.9 * luck, mix(from, 1.0, s)]);
        }
    }
    for j in 0..rows as u32 {
        for k in 0..2 {
            let a = first + j * 3 + k;
            into.drawn.quad(a, a + 1, a + 4, a + 3);
        }
    }
    let met = &mut into.met;
    let tint = |s: f32| [what(SPRAY, t.open * mix(0.70, 1.0, s)), 0.5, luck, s];
    let mut sliver = |a: V3, b: V3, half: f32, s: f32| {
        let across = times(unit(cross(add(b, times(a, -1.0)), up)), half);
        let i = met.point(add(a, across), up, tint(s));
        met.point(add(a, times(across, -1.0)), up, tint(s));
        met.point(b, up, tint(s));
        met.face(i, i + 1, i + 2);
    };
    let thick = 0.013 * t.size;
    sliver(point(0.0, 0.0), point(1.0, 0.0), thick, 0.5);
    for k in 0..slivers {
        let s = (k as f32 + 0.5) / slivers as f32 * 0.85;
        let v = reaches(mix(from, 1.0, s)) * if k % 2 == 0 { 0.92 } else { -0.92 };
        let ahead = v.abs() * HALF * t.size * 0.9 / long;
        sliver(point(s, 0.0), point((s + ahead).min(1.0), v), thick * 1.25, s);
    }
}

/// How far a bough's twigs reach to each side of it.
fn fan(long: f32, s: f32) -> f32 {
    (long * 0.44 * (1.0 - s).powf(0.68) * ((s + 0.04) / 0.30).min(1.0) + 0.05).min(0.62)
}

/// The snow on a bough: one cushion over all its twigs, thick in the middle,
/// in lumps, with fingers out along the twigs.
#[derive(Clone, Copy)]
struct Cushion {
    long: f32,
    load: f32,
    open: f32,
    /// Where along the bough it lies.
    from: f32,
    to: f32,
}

fn cushion(shape: &mut Shape, seed: u32, path: &[V3], c: &Cushion, (rows, columns): (usize, usize)) {
    let (first, start) = (shape.len(), shape.order.len());
    let k = seed as f32 * 3.7;
    let luck = (seed as f32 * 0.618).fract();
    let deep = c.load * (0.030 + 0.062 * c.long.min(1.5));
    for j in 0..rows {
        let t = j as f32 / (rows - 1) as f32;
        let s = mix(c.from, c.to, t);
        let (at, way) = along(path, s);
        let side = aside(way);
        let up = unit(add(cross(side, way), [0.0, 0.0, 0.9]));
        let ends = ((t * 7.0).min(1.0) * ((1.0 - t) * 6.0).min(1.0)).sqrt();
        let w = fan(c.long, s);
        let m = s * c.long;
        for i in 0..columns {
            let a = i as f32 / (columns - 1) as f32 * 2.0 - 1.0;
            let hand = if a < 0.0 { 11.0 } else { 0.0 };
            // It ends where the twigs do, in fingers, and in places it fell.
            let finger = noise(m * 11.0 + k, hand, seed);
            let gap = step(0.10, 0.42, noise(m * 4.3 + k, hand + 5.0, seed + 3));
            let edge = (0.34 + 0.52 * finger) * (0.45 + 0.55 * gap) * ends * c.load.min(1.0);
            let v = a * edge;
            let lumps = 0.62 + 0.76 * noise(m * 13.0 + k, v * w * 13.0 + 40.0, seed + 7) - 0.24 * noise(m * 31.0, v * w * 31.0 + 9.0, seed + 9);
            let (sin, cos) = (a * 1.85).sin_cos();
            let high = deep * lumps * ends * (0.55 + 0.45 * gap);
            // The rim is rolled in under it.
            let out = w * edge * (0.10 * sin + 0.90 * a * (1.0 - 0.10 * a * a));
            let lies = -0.42 * w * v * v;
            let p = add(at, add(times(side, out), add([0.0, 0.0, lies + 0.006], times(up, high * (cos + 0.10)))));
            shape.point(p, [0.0, 0.0, 1.0], [what(SNOW, c.open * (0.66 + 0.34 * cos.max(0.0))), a, luck, high.max(0.001)]);
        }
    }
    let n = columns as u32;
    for j in 0..rows as u32 - 1 {
        for i in 0..n - 1 {
            let a = first as u32 + j * n + i;
            shape.quad(a, a + 1, a + n + 1, a + n);
        }
    }
    shape.smooth_from(first, start);
}

/// A bough: its wood, the twigs to both sides and those that hang beneath,
/// and the snow.
fn bough(into: &mut Both, dice: &mut Dice, path: &[V3], long: f32, load: f32, open: f32, seen: Seen) {
    let laden = load * dice.between(0.55, 1.30);
    let seed = (dice.roll() * 60_000.0) as u32 + 7;
    let r = 0.005 + 0.008 * long;
    let sides = |n: usize, s: f32, dice: &mut Dice, out: f32| {
        let (at, way) = along(path, s);
        let side = times(aside(way), if n.is_multiple_of(2) { 1.0 } else { -1.0 });
        let way = unit(add(add(times(way, dice.between(0.55, 0.95)), times(side, 0.85 * out)), [0.0, 0.0, dice.about(0.10) - 0.08]));
        (at, way)
    };
    let end = |dice: &mut Dice, size: f32, long: f32| {
        let (at, way) = along(path, 1.0 - (long * 0.8 / path_long(path)).min(0.9));
        Twig { at, way, up: [0.0, 0.0, 1.0], long, falls: dice.between(-0.05, 0.12), open, kind: 0.0, size }
    };
    match seen {
        Seen::Near => {
            into.tube(path, &(0..path.len()).map(|i| r * (1.05 - i as f32 / path.len() as f32)).collect::<Vec<_>>(), 5, |_| [what(SPRUCE, open * 0.4), 0.0, 0.5, 0.0]);
            let last = end(dice, 1.0, (0.12 + 0.24 * long).min(LONG));
            twig(into, dice, &last, (4, 6));
            let many = ((long / 0.070) as usize).clamp(5, 30);
            for n in 0..many {
                let s = 0.07 + 0.88 * (n as f32 + 0.6 * dice.roll()) / many as f32;
                let (at, way) = sides(n, s, dice, 1.0);
                let l = (fan(long, s) * dice.between(0.95, 1.30) + 0.05).clamp(0.09, LONG);
                let deep = open * mix(0.45, 1.0, s);
                let falls = dice.between(0.15, 0.50);
                twig(into, dice, &Twig { at, way, up: [0.0, 0.0, 1.0], long: l, falls, open: deep, kind: (n % 2) as f32, size: 1.0 }, (3, 6));
                // What hangs under it, in its shade.
                if n % 2 == 0 {
                    let (at, way) = along(path, s);
                    let (hang, flat) = (dice.about(0.55), dice.roll() * TAU);
                    let way = unit(add(add(times(aside(way), hang), times(way, 0.45)), [0.0, 0.0, -0.85]));
                    twig(into, dice, &Twig { at, way, up: unit([flat.cos(), flat.sin(), 0.4]), long: l * 0.80, falls: 0.10, open: deep * 0.60, kind: 1.0, size: 1.0 }, (2, 3));
                }
                // A crumb on the twig itself.
                if dice.roll() < 0.75 * laden && l > 0.12 {
                    let spine: Vec<V3> = (0..5).map(|i| i as f32 / 4.0 * 0.78 + 0.08).map(|t| add(at, add(times(way, l * t), [0.0, 0.0, -0.30 * l * t * t + 0.003]))).collect();
                    let c = Cushion { long: l, load: laden.min(1.0) * 0.85, open: deep, from: 0.0, to: 1.0 };
                    cushion(&mut into.drawn, seed + n as u32, &spine, &c, (9, 6));
                    cushion(&mut into.met, seed + n as u32, &spine, &c, (4, 3));
                }
            }
            let c = Cushion { long, load: laden, open, from: 0.05, to: 0.97 };
            cushion(&mut into.drawn, seed, path, &c, (((long / 0.030) as usize).clamp(12, 48), 13));
            cushion(&mut into.met, seed, path, &c, (((long / 0.10) as usize).clamp(5, 14), 6));
        }
        Seen::Mid => {
            let size = (long * 0.95 / LONG).max(0.6);
            let (at, way) = along(path, 0.02);
            twig(into, dice, &Twig { at: add(at, [0.0, 0.0, -0.01]), way: unit(add(times(way, 0.6), times(along(path, 0.5).1, 0.6))), up: [0.0, 0.0, 1.0], long: size * LONG, falls: 0.06, open, kind: 0.0, size }, (4, 5));
            let many = ((long / 0.16) as usize).clamp(3, 9);
            for n in 0..many {
                let s = 0.10 + 0.80 * (n as f32 + 0.6 * dice.roll()) / many as f32;
                let (at, way) = sides(n, s, dice, 1.0);
                let l = fan(long, s) * dice.between(1.0, 1.35) + 0.08;
                let falls = dice.between(0.25, 0.65);
                twig(into, dice, &Twig { at, way, up: [0.0, 0.0, 1.0], long: l, falls, open: open * mix(0.45, 1.0, s), kind: (n % 2) as f32, size: 1.5 }, (2, 2));
            }
            let c = Cushion { long, load: laden * 1.05, open, from: 0.05, to: 0.97 };
            cushion(&mut into.drawn, seed, path, &c, (((long / 0.075) as usize).clamp(7, 20), 7));
            cushion(&mut into.met, seed, path, &c, (((long / 0.20) as usize).clamp(4, 7), 4));
        }
        Seen::Far => {
            let size = long / LONG;
            for (kind, falls) in [(0.0, 0.10), (1.0, 0.55)] {
                let (at, way) = along(path, 0.02);
                let turn = dice.about(0.35);
                let way = unit(add(add(times(way, 0.5), times(along(path, 0.6).1, 0.6)), times(aside(way), turn)));
                twig(into, dice, &Twig { at: add(at, [0.0, 0.0, -0.02]), way, up: [0.0, 0.0, 1.0], long: size * LONG, falls, open: open * (1.0 - 0.4 * kind), kind, size }, (2, 2));
            }
            let c = Cushion { long, load: laden * 1.15, open, from: 0.04, to: 0.98 };
            cushion(&mut into.drawn, seed, path, &c, (7, 5));
            cushion(&mut into.met, seed, path, &c, (4, 3));
        }
    }
}

pub(super) fn spruce(seed: u32, h: Habit, seen: Seen) -> Both {
    let (mut dice, mut into) = (Dice::new(seed), Both::default());
    let bent = move |z: f32| [0.012 * h.high * (z / h.high * 2.6 + seed as f32).sin() * (z / h.high), 0.0, z];
    let bole: Vec<V3> = (0..=12).map(|i| bent(h.high * (i as f32 / 12.0 * 1.03 - 0.03))).collect();
    let thick: Vec<f32> = (0..=12).map(|i| 0.0125 * h.high * (1.0 - i as f32 / 12.0).powf(0.8) + 0.006).collect();
    let around = match seen { Seen::Near => 14, Seen::Mid => 8, Seen::Far => 4 };
    into.tube(&bole, &thick, around, |t| [what(SPRUCE, 0.25 + 0.3 * step(0.12, 0.0, t)), 0.0, 0.5, t * h.high]);
    let mut turn = 0.0;
    for k in 0..h.whorls {
        let t = (k as f32 / h.whorls as f32).powf(0.92);
        for _ in 0..h.each {
            turn += TAU / h.each as f32 * dice.between(0.75, 1.25);
            // They leave it in rounds, but not all from one height.
            let z = h.first + (h.high * 0.965 - h.first) * (t + dice.about(0.65) / h.whorls as f32).clamp(0.0, 0.99);
            let t = (z - h.first) / (h.high - h.first);
            let full = (1.0 - t).powf(0.80) * (0.74 + 0.26 * step(0.0, 0.14, t));
            let long = (h.wide * full * dice.between(0.58, 1.20)).max(0.09 + 0.018 * h.high);
            // A few broke off, or never grew.
            if dice.roll() < 0.04 {
                continue;
            }
            let rise = mix(0.12 - 0.60 * h.hangs, 0.95, t.powf(1.8)) + dice.about(0.14);
            let sag = h.hangs * mix(1.05, 0.45, t) * dice.between(0.7, 1.35);
            let points = match seen { Seen::Near => 9, Seen::Mid => 5, Seen::Far => 3 };
            let path = bend(bent(z), turn + 0.7 * k as f32, rise, sag, long, points, &mut dice);
            let open = 0.40 + 0.60 * t.max(long / (h.wide * full).max(0.1) - 0.45).clamp(0.0, 1.0);
            bough(&mut into, &mut dice, &path, long, h.load * mix(1.0, 0.74, t), open, seen);
        }
    }
    // The leader, and what sits on it.
    let top = bent(h.high * 0.92);
    for k in 0..3 {
        let (s, c) = (TAU / 3.0 * k as f32 + 0.4).sin_cos();
        let long = (h.high * 0.085 + 0.06).min(LONG);
        twig(&mut into, &mut dice, &Twig { at: top, way: unit([0.05 * c, 0.05 * s, 1.0]), up: [c, s, 0.0], long, falls: 0.0, open: 1.0, kind: 1.0, size: 1.0 }, (3, 3));
    }
    let tip: Vec<V3> = (0..4).map(|i| add(top, [0.02 * (i as f32 * 1.9).sin(), 0.01, h.high * 0.018 * i as f32])).collect();
    cushion(&mut into.drawn, seed, &tip, &Cushion { long: 0.20, load: 0.9, open: 1.0, from: 0.0, to: 1.0 }, (8, 7));
    if seen != Seen::Near {
        // Its heart: so many twigs that nothing is seen through them.
        let mut heart = Shape::default();
        let n = 7;
        for (z, r) in [(-0.1, 0.07), (h.first + 0.10 * h.high, 0.17), (h.high * 0.72, 0.075), (h.high * 0.93, 0.01)] {
            for i in 0..n {
                let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
                heart.point([r * h.wide * c, r * h.wide * s, z], [c, s, 0.0], [what(SPRUCE, 0.03), 0.0, 0.0, 0.0]);
            }
        }
        for j in 0..3 {
            for i in 0..n {
                let (a, b) = (j * n + i, j * n + (i + 1) % n);
                heart.quad(a, b, b + n, a + n);
            }
        }
        for on in [&mut into.drawn, &mut into.met] {
            on.put(&heart, [0.0; 3], 0.0, 1.0);
        }
    }
    into
}

/// Where a pine's bole is off its foot at a height.
pub(super) fn bole_of(seed: u32, z: f32) -> f32 {
    0.16 * (z * 0.21 + seed as f32).sin() * (z * 0.12).clamp(0.0, 1.0)
}

/// A tall pine: a bare bole in plates of bark, limbs that died long ago, and
/// a crown of tufts far up, each with its cap.
pub(super) fn pine(seed: u32, high: f32, r: f32, seen: Seen) -> Both {
    let k = seed as f32;
    let bent = move |z: f32| bole_of(seed, z);
    let wide = move |a: f32, z: f32| {
        let low = z.max(0.0);
        let roots = (0.5 + 0.5 * (a * 5.0 + k).cos()).powi(3);
        let scales = rough(a.cos() * 3.0 + k, a.sin() * 3.0 + z * 1.1, seed, 4, 0.6);
        // Long plates with furrows between, where it is old.
        let q = a / TAU * 13.0 + 0.55 * noise(z * 1.1, a * 1.3, seed + 5) + 0.3 * (z * 1.7 + a * 3.0).sin();
        let furrow = 1.0 - ((q - q.floor()) * 2.0 - 1.0).abs();
        r * (1.0 - 0.72 * low / high) * (1.0 + (0.30 + 0.45 * roots) * (-low / 0.35).exp() + 0.045 * scales - 0.065 * step(0.30, 0.02, furrow) * step(9.0, 4.0, z))
    };
    let skin = |around: usize, up: usize| {
        Shape::sheet(around, up, |s, t| {
            let (a, z) = (s * TAU, -0.3 + (high + 0.3) * t.powf(1.4));
            let w = wide(a, z);
            ([w * a.cos() + bent(z), w * a.sin(), z], [0.0, 0.0, 1.0], [what(PINE, 0.85), s, 0.5, z])
        })
    };
    let (around, up) = match seen { Seen::Near => (157, 260), Seen::Mid => (33, 60), Seen::Far => (7, 9) };
    let mut into = Both { drawn: skin(around, up), met: skin(around.min(21), up.min(40)) };
    into.drawn.smooth_from(0, 0);
    into.met.smooth_from(0, 0);
    let mut dice = Dice::new(seed + 9);
    for _ in 0..if seen == Seen::Far { 3 } else { 12 } {
        let z = dice.between(2.3, high * 0.62);
        let (a, long) = (dice.roll() * TAU, dice.between(0.35, 1.5));
        let path = bend([bent(z) + 0.6 * r * a.cos(), 0.6 * r * a.sin(), z], a, dice.between(-0.1, 0.35), 0.5, long + r * 0.5, 6, &mut dice);
        let thick = 0.010 + 0.012 * long;
        into.tube(&path, &[thick * 1.4, thick, thick * 0.85, thick * 0.7, thick * 0.55, thick * 0.4, thick * 0.2], 6, |_| [what(SPRUCE, 0.7), 0.0, 0.5, 0.0]);
        ridge(&mut into, seed_of(&mut dice), &path[1..], thick, 0.9);
    }
    let boughs = if seen == Seen::Far { 17 } else { 22 };
    for n in 0..boughs {
        let t = n as f32 / boughs as f32;
        let z = high * mix(0.58, 0.985, t);
        let long = mix(2.7, 0.6, t * t) * dice.between(0.6, 1.1) * high / 18.0;
        let path = bend([bent(z), 0.0, z], n as f32 * 2.4 + dice.roll(), mix(0.05, 0.9, t), 0.55, long, 5, &mut dice);
        into.tube(&path, &[0.050, 0.040, 0.030, 0.022, 0.015, 0.008], 4, |_| [what(SPRUCE, 0.5), 0.0, 0.5, 0.0]);
        for i in 0..if seen == Seen::Far { 5 } else { 8 } {
            let (at, _) = along(&path, 0.35 + 0.64 * dice.roll().max(i as f32 / 8.0));
            let turn = dice.roll() * TAU;
            let little = bend(at, turn, dice.between(0.0, 0.5), 0.4, dice.between(0.35, 0.70), 3, &mut dice);
            for j in 0..if seen == Seen::Far { 4 } else { 6 } {
                let (at, way) = along(&little, 0.35 + 0.60 * j as f32 / 6.0);
                let spread = [dice.about(1.0), dice.about(1.0), dice.between(-0.1, 0.8)];
                let way = unit(add(times(way, 0.6), spread));
                let flat = dice.roll() * TAU;
                twig(&mut into, &mut dice, &Twig { at, way, up: unit([flat.cos(), flat.sin(), 0.7]), long: LONG, falls: 0.05, open: 0.9, kind: TUFT, size: 1.0 }, (1, 3));
            }
            let c = Cushion { long: 0.62, load: dice.between(0.7, 1.4), open: 0.95, from: 0.15, to: 1.0 };
            let seed = seed_of(&mut dice);
            cushion(&mut into.drawn, seed, &little, &c, (7, 5));
            cushion(&mut into.met, seed, &little, &c, (4, 3));
        }
    }
    into
}

fn seed_of(dice: &mut Dice) -> u32 {
    (dice.roll() * 60_000.0) as u32 + 11
}
