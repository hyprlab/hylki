//! Spruces and pines in deep winter, bough by bough: twigs with their
//! needles, and the snow that lies on each of them.

use std::f32::consts::TAU;

use super::boles::Bole;
use super::shape::{add, cross, mix, step, times, unit, Dice, Shape, V3};

/// What a thing in the woods is, as winter.kinds.glsl numbers them. How open
/// it lies goes into the same number, behind the point.
pub(super) const SNOW: f32 = 0.0;
pub(super) const NEEDLE: f32 = 1.0;
/// A whole bough's needles on one sheet, for trees further off.
pub(super) const SPRAY: f32 = 2.0;
pub(super) const SPRUCE: f32 = 3.0;
pub(super) const PINE: f32 = 4.0;

pub(super) fn what(kind: f32, open: f32) -> f32 {
    kind + 0.9 * open.clamp(0.0, 1.0)
}

/// How finely a tree is made, by how near it is to stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seen {
    Near,
    Mid,
    Far,
    /// No more than one of a row of them.
    Row,
}

/// Which way is aside and which is up along a path, at one of its points.
fn frame(path: &[V3], i: usize) -> (V3, V3) {
    let last = path.len() - 1;
    let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(last)]);
    let ahead = unit([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
    let aside = unit(cross(ahead, [0.013, 0.021, 1.0]));
    (aside, cross(aside, ahead))
}

/// Snow that lies along `path`, `wide` to each side and `high` at its
/// middle: domed, uneven, and rolled in a little at its rims.
pub(super) fn pillow(shape: &mut Shape, dice: &mut Dice, path: &[V3], size: impl Fn(f32) -> (f32, f32), columns: usize, open: f32) {
    let (first, from, last) = (shape.len(), shape.order.len(), path.len() - 1);
    let luck = dice.roll();
    for (i, at) in path.iter().enumerate() {
        let t = i as f32 / last as f32;
        let (wide, high) = size(t);
        let (aside, up) = frame(path, i);
        // Snow lies on top, however steep what bears it.
        let up = unit(add(up, [0.0, 0.0, 0.6]));
        for k in 0..columns {
            let a = k as f32 / (columns - 1) as f32 * 2.0 - 1.0;
            let (s, c) = (a * 1.95).sin_cos();
            let (w, h) = (wide * dice.between(0.80, 1.20), high * dice.between(0.82, 1.18));
            let p = add(*at, add(times(aside, w * s), times(up, h * (c + 0.12))));
            shape.point(p, [0.0, 0.0, 1.0], [what(SNOW, open * (0.62 + 0.38 * c.max(0.0))), a, luck, high]);
        }
    }
    let n = columns as u32;
    for i in 0..last as u32 {
        for k in 0..n - 1 {
            let a = first as u32 + i * n + k;
            shape.quad(a, a + 1, a + n + 1, a + n);
        }
    }
    shape.smooth_from(first, from);
}

/// A twig's needles: a band folded along the twig, whose shader cuts the
/// needles out. `both` puts a second one across it.
fn needles(shape: &mut Shape, dice: &mut Dice, path: &[V3], half: f32, both: bool, open: f32) {
    let luck = dice.roll();
    let last = path.len() - 1;
    for turn in 0..=usize::from(both) {
        let first = shape.len() as u32;
        let mut along = dice.roll() * 0.3;
        for (i, at) in path.iter().enumerate() {
            let (aside, up) = frame(path, i);
            let (aside, up) = if turn == 0 { (aside, up) } else { (up, times(aside, -1.0)) };
            if i > 0 {
                let d: V3 = std::array::from_fn(|c| at[c] - path[i - 1][c]);
                along += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            }
            let t = i as f32 / last as f32;
            let w = half * (1.0 - 0.45 * t * t);
            for v in [-1.0_f32, 0.0, 1.0] {
                let p = add(*at, add(times(aside, v * w), times(up, 0.30 * w * v.abs())));
                let n = unit(add(up, times(aside, 0.55 * v)));
                shape.point(p, n, [what(NEEDLE, open), v, luck, along]);
            }
        }
        for i in 0..last as u32 {
            for k in 0..2 {
                let a = first + i * 3 + k;
                shape.quad(a, a + 1, a + 4, a + 3);
            }
        }
    }
}

/// What a spruce is like.
#[derive(Clone, Copy)]
pub(super) struct Habit {
    pub(super) high: f32,
    /// How far its longest boughs reach.
    pub(super) wide: f32,
    /// Where the lowest of them start.
    pub(super) first: f32,
    /// How many times boughs leave the trunk, and how many each time.
    pub(super) whorls: usize,
    pub(super) each: usize,
    /// How much they hang, and how much snow lies on them.
    pub(super) hangs: f32,
    pub(super) load: f32,
}

/// The way a bough goes: out and up or down from the trunk, bent by what
/// lies on it, with its tip turned up again.
fn bend(at: V3, turn: f32, rise: f32, sag: f32, long: f32, points: usize, dice: &mut Dice) -> Vec<V3> {
    let mut path = vec![at];
    let (mut turn, lean) = (turn, dice.about(0.22));
    for i in 0..points {
        let s = (i as f32 + 0.5) / points as f32;
        let up = rise - sag * (s * 1.5).min(1.0) + 0.75 * sag * s * s * s;
        turn += lean / points as f32;
        let way = [turn.cos() * up.cos(), turn.sin() * up.cos(), up.sin()];
        path.push(add(path[i], times(way, long / points as f32)));
    }
    path
}

fn along(path: &[V3], t: f32) -> (V3, V3) {
    let at = t.clamp(0.0, 0.9999) * (path.len() - 1) as f32;
    let (i, part) = (at as usize, at.fract());
    let way: V3 = std::array::from_fn(|c| path[i + 1][c] - path[i][c]);
    (add(path[i], times(way, part)), unit(way))
}

/// One bough: its wood, the twigs that leave it to both sides, their needles
/// and the snow.
fn bough(shape: &mut Shape, dice: &mut Dice, path: &[V3], long: f32, load: f32, open: f32, seen: Seen) {
    let laden = load * dice.between(0.65, 1.25);
    match seen {
        Seen::Near => {
            let r = 0.006 + 0.008 * long;
            shape.tube(path, &(0..path.len()).map(|i| r * (1.05 - i as f32 / path.len() as f32)).collect::<Vec<_>>(), 4, |_| [what(SPRUCE, open * 0.4), 0.0, 0.5, 0.0]);
            needles(shape, dice, &path[path.len() / 2..], 0.028, true, open);
            // What hangs beneath, in its shade.
            let under: Vec<V3> = path.iter().map(|p| add(*p, [0.0, 0.0, -0.035 - 0.03 * long])).collect();
            brush(shape, dice, &under, long * 0.96, open * 0.55, (6, 5));
            let many = ((long / 0.075) as usize).clamp(6, 34);
            for n in 0..many {
                let s = 0.10 + 0.88 * (n as f32 + 0.6 * dice.roll()) / many as f32;
                let (at, way) = along(path, s);
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let l = (long * 0.46 * (1.0 - s).powf(0.72) * (s / 0.30).min(1.0) + 0.07).min(0.62) * dice.between(0.72, 1.15);
                twig(shape, dice, at, way, side, l, laden, open * mix(0.50, 1.0, s));
            }
            let (beat, own) = (dice.between(9.0, 17.0) * long.max(0.6), dice.roll() * TAU);
            let heavy = move |t: f32| {
                let uneven = 0.78 + 0.30 * (t * beat + own).sin() + 0.12 * (t * beat * 2.3 + own).sin();
                let body = (t * 5.0).min(1.0) * ((1.0 - t) * 3.2).min(1.0).powf(0.6) * uneven;
                (laden * (0.028 + 0.062 * long.min(1.4)) * body + 0.004, laden * (0.028 + 0.050 * long.min(1.4)) * body + 0.003)
            };
            let fine: Vec<V3> = (0..=15).map(|i| along(path, 0.10 + 0.86 * i as f32 / 15.0).0).collect();
            pillow(shape, dice, &fine, heavy, 7, open);
        }
        Seen::Mid | Seen::Far | Seen::Row => {
            let (rows, columns) = match seen { Seen::Row => (3, 3), Seen::Far => (4, 3), _ => (6, 5) };
            brush(shape, dice, path, long, open, (rows, columns));
            if seen == Seen::Mid {
                // Fingers of snow on the larger twigs.
                for n in 0..((long / 0.17) as usize).clamp(3, 7) {
                    let s = 0.16 + 0.70 * (n as f32 + dice.roll()) / (long / 0.17).max(3.0);
                    let (at, way) = along(path, s);
                    let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                    let l = (long * 0.46 * (1.0 - s).powf(0.65)).min(0.55) * dice.between(0.6, 0.95);
                    let way = hang(way, side, dice);
                    let spine: Vec<V3> = (0..4).map(|i| add(at, add(times(way, l * i as f32 / 3.0), [0.0, 0.0, -0.30 * l * (i as f32 / 3.0).powi(2) + 0.004]))).collect();
                    pillow(shape, dice, &spine, |t| (laden * 0.050 * (1.0 - t * t) + 0.004, laden * 0.048 * (1.0 - t * t) + 0.003), 4, open);
                }
            }
            let spine: Vec<V3> = (0..rows).map(|j| add(along(path, 0.08 + 0.88 * j as f32 / (rows - 1) as f32).0, [0.0, 0.0, 0.005])).collect();
            let wide = if seen == Seen::Mid { 0.105 } else { 0.19 };
            pillow(shape, dice, &spine, |t| {
                let body = (t * 4.0 + 0.2).min(1.0) * ((1.0 - t) * 2.6 + 0.05).min(1.0) * (0.85 + 0.25 * (t * 14.0 + long * 40.0).sin());
                (laden * (0.03 + wide * long.min(1.5)) * body, laden * (0.035 + 0.060 * long.min(1.5)) * body)
            }, columns, open);
        }
    }
}

/// A bough's needles as one sheet that hangs to both sides.
fn brush(shape: &mut Shape, dice: &mut Dice, path: &[V3], long: f32, open: f32, (rows, columns): (usize, usize)) {
    let (first, luck) = (shape.len() as u32, dice.roll());
    for j in 0..rows {
        let s = j as f32 / (rows - 1) as f32;
        let (at, way) = along(path, s);
        let aside = unit(cross(way, [0.013, 0.021, 1.0]));
        let w = (long * 0.46 * (1.0 - s).powf(0.65) * ((s + 0.08) / 0.30).min(1.0) + 0.06).min(0.60);
        for k in 0..columns {
            let v = k as f32 / (columns - 1) as f32 * 2.0 - 1.0;
            let p = add(add(at, times(aside, v * w)), [0.0, 0.0, -0.42 * w * v * v - 0.01]);
            shape.point(p, unit([aside[0] * v * 0.7, aside[1] * v * 0.7, 1.0]), [what(SPRAY, open * mix(0.45, 1.0, s)), v, luck, s * long]);
        }
    }
    let n = columns as u32;
    for j in 0..rows as u32 - 1 {
        for k in 0..n - 1 {
            let a = first + j * n + k;
            shape.quad(a, a + 1, a + n + 1, a + n);
        }
    }
}

/// Which way a twig leaves its bough.
fn hang(way: V3, side: f32, dice: &mut Dice) -> V3 {
    let aside = times(unit(cross(way, [0.013, 0.021, 1.0])), side);
    unit(add(add(times(way, dice.between(0.50, 0.85)), times(aside, 0.85)), [0.0, 0.0, dice.about(0.10) - 0.10]))
}

fn twig(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, side: f32, long: f32, laden: f32, open: f32) {
    let out = hang(way, side, dice);
    let falls = dice.between(0.22, 0.55);
    let path: Vec<V3> = (0..4)
        .map(|i| {
            let t = i as f32 / 3.0;
            add(at, add(times(out, long * t), [0.0, 0.0, -falls * long * t * t]))
        })
        .collect();
    needles(shape, dice, &path, 0.027, long > 0.2, open);
    // Smaller ones leave it in turn.
    let some = ((long / 0.065) as usize).min(7);
    for n in 0..some {
        let t = 0.18 + 0.75 * (n as f32 + dice.roll()) / some as f32;
        let (from, ahead) = along(&path, t);
        let way = hang(ahead, if n % 2 == 0 { 1.0 } else { -1.0 }, dice);
        let l = (long * 0.46 * (1.05 - t)).max(0.045);
        let end = [way[0] * l, way[1] * l, way[2] * l - 0.25 * l];
        needles(shape, dice, &[from, add(from, end)], 0.025, false, open);
    }
    if dice.roll() < 0.18 {
        return;
    }
    let most = dice.between(0.62, 0.92);
    let spine: Vec<V3> = (0..6).map(|i| add(along(&path, most * i as f32 / 5.0).0, [0.0, 0.0, 0.004])).collect();
    // Never the same all along: it breaks off in places.
    let (beat, own) = (dice.between(9.0, 22.0), dice.roll() * TAU);
    pillow(shape, dice, &spine, |t| {
        let body = (1.0 - t).powf(0.55) * (0.80 + 0.28 * (t * beat + own).sin());
        (laden * (0.016 + 0.052 * long.min(0.5)) * body + 0.003, laden * (0.018 + 0.056 * long.min(0.5)) * body + 0.002)
    }, 5, open);
}

pub(super) fn spruce(seed: u32, h: Habit, seen: Seen) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let bent = move |z: f32| [0.012 * h.high * (z / h.high * 2.6 + seed as f32).sin() * (z / h.high), 0.0, z];
    let bole: Vec<V3> = (0..=12).map(|i| bent(h.high * (i as f32 / 12.0 * 1.03 - 0.03))).collect();
    let thick: Vec<f32> = (0..=12).map(|i| 0.0125 * h.high * (1.0 - i as f32 / 12.0).powf(0.8) + 0.006).collect();
    let sides = match seen { Seen::Near => 12, Seen::Mid => 7, Seen::Far | Seen::Row => 4 };
    shape.tube(&bole, &thick, sides, |t| [what(SPRUCE, 0.25 + 0.3 * step(0.12, 0.0, t)), 0.0, 0.5, t * h.high]);
    let mut turn = 0.0;
    for k in 0..h.whorls {
        let t = (k as f32 / h.whorls as f32).powf(0.92);
        for _ in 0..h.each {
            turn += TAU / h.each as f32 * dice.between(0.80, 1.20);
            // They leave it in rounds, but not all from one height.
            let z = h.first + (h.high * 0.965 - h.first) * (t + dice.about(0.55) / h.whorls as f32).clamp(0.0, 0.99);
            let t = (z - h.first) / (h.high - h.first);
            let full = (1.0 - t).powf(0.82) * (0.72 + 0.28 * step(0.0, 0.16, t));
            let long = (h.wide * full * dice.between(0.62, 1.16)).max(0.10 + 0.02 * h.high);
            // A few broke off, or never grew.
            if dice.roll() < 0.05 {
                continue;
            }
            let rise = mix(0.10 - 0.55 * h.hangs, 0.95, t.powf(1.7)) + dice.about(0.12);
            let sag = h.hangs * mix(1.0, 0.45, t) * dice.between(0.8, 1.3);
            let points = match seen { Seen::Near => 8, Seen::Mid => 5, Seen::Far | Seen::Row => 3 };
            let path = bend(bent(z), turn + 0.7 * k as f32, rise, sag, long, points, &mut dice);
            let open = 0.42 + 0.58 * t.max(long / (h.wide * full).max(0.1) - 0.45).clamp(0.0, 1.0);
            bough(&mut shape, &mut dice, &path, long, h.load * mix(1.0, 0.72, t), open, seen);
        }
    }
    // The leader, and what sits on it.
    let top = bent(h.high * 0.93);
    let tip = add(top, [0.0, 0.0, h.high * 0.075 + 0.05]);
    needles(&mut shape, &mut dice, &[top, times(add(top, tip), 0.5), tip], 0.022, true, 1.0);
    pillow(&mut shape, &mut dice, &[add(top, [-0.02, 0.0, 0.02]), add(top, [0.015, 0.0, 0.10]), add(tip, [0.0, 0.0, -0.03])], |t| (0.045 * (1.1 - t), 0.03), 5, 1.0);
    if seen != Seen::Near {
        // Its heart: so many twigs that nothing is seen through them.
        let first = shape.len() as u32;
        for (z, r) in [(-0.1, 0.07), (h.first + 0.10 * h.high, 0.15), (h.high * 0.72, 0.07), (h.high * 0.93, 0.01)] {
            for i in 0..7 {
                let (s, c) = (TAU * i as f32 / 7.0).sin_cos();
                shape.point([r * h.wide * c, r * h.wide * s, z], [c, s, 0.0], [what(SPRUCE, 0.03), 0.0, 0.0, 0.0]);
            }
        }
        for j in 0..3 {
            for i in 0..7 {
                let (a, b) = (first + j * 7 + i, first + j * 7 + (i + 1) % 7);
                shape.quad(a, b, b + 7, a + 7);
            }
        }
    }
    shape
}

/// A tall pine: a bare bole with scales of bark, limbs that died long ago,
/// and its crown far up, of bare boughs: the few needles there is room for
/// would hang on their ends like flags.
pub(super) fn pine(is: Bole, seen: Seen) -> Shape {
    let Bole { seed, high, r, .. } = is;
    let bent = move |z: f32| is.mid(z)[0];
    let (around, up) = match seen { Seen::Near => (49, 120), Seen::Mid => (17, 26), Seen::Far | Seen::Row => (7, 8) };
    let bole = Shape::sheet(around, up, |s, t| {
        let (a, z) = (s * TAU, -0.3 + (high + 0.3) * t.powf(1.4));
        let w = is.wide(a, z);
        ([w * a.cos() + bent(z), w * a.sin(), z], [0.0, 0.0, 1.0], [what(PINE, 0.85), s, 0.5, z])
    });
    let mut shape = Shape::default();
    shape.put(&bole, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let mut dice = Dice::new(seed + 9);
    for _ in 0..if seen == Seen::Far { 3 } else { 11 } {
        let z = dice.between(2.3, high * 0.62);
        let (a, long) = (dice.roll() * TAU, dice.between(0.35, 1.5));
        let path = bend([bent(z) + 0.6 * r * a.cos(), 0.6 * r * a.sin(), z], a, dice.between(-0.1, 0.35), 0.5, long + r * 0.5, 5, &mut dice);
        let thick = 0.010 + 0.012 * long;
        shape.tube(&path, &[thick * 1.4, thick, thick * 0.85, thick * 0.7, thick * 0.5, thick * 0.25], 5, |_| [what(SPRUCE, 0.7), 0.0, 0.5, 0.0]);
        pillow(&mut shape, &mut dice, &path[1..], |t| (thick * (1.15 - 0.7 * t), 0.012 + thick * (1.2 - 0.8 * t)), 4, 0.9);
    }
    let boughs = if seen == Seen::Far { 12 } else { 20 };
    for n in 0..boughs {
        let t = n as f32 / boughs as f32;
        let z = high * mix(0.60, 0.985, t);
        let long = mix(3.0, 0.7, t * t) * dice.between(0.6, 1.1) * high / 18.0;
        let path = bend([bent(z), 0.0, z], n as f32 * 2.4 + dice.roll(), mix(0.05, 0.9, t), 0.55, long, 5, &mut dice);
        let wood = [what(SPRUCE, 0.5), 0.0, 0.5, 0.0];
        shape.tube(&path, &[0.045, 0.036, 0.028, 0.021, 0.015, 0.008], 4, |_| wood);
        // On the farthest it would be a point wide.
        if seen != Seen::Far {
            pillow(&mut shape, &mut dice, &path[1..], |t| (0.034 * (1.1 - 0.8 * t), 0.034 * (1.1 - 0.7 * t)), 4, 0.9);
        }
        let twigs = if seen == Seen::Far { 4 } else { 8 };
        for i in 0..twigs {
            // To one side and the other, and shorter toward the end.
            let t = (0.24 + 0.70 * (i as f32 + dice.roll()) / twigs as f32).min(0.95);
            let (at, ahead) = along(&path, t);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let turn = ahead[1].atan2(ahead[0]) + side * dice.between(0.45, 1.05);
            let l = long * mix(0.46, 0.17, t) * dice.between(0.6, 1.2);
            let little = bend(at, turn, dice.between(0.05, 0.55), 0.35, l, 3, &mut dice);
            shape.tube(&little, &[0.017, 0.013, 0.009, 0.005], 3, |_| wood);
            if seen != Seen::Far {
                let (at, _) = along(&little, dice.between(0.35, 0.7));
                let end = bend(at, turn - side * dice.between(0.5, 1.0), dice.between(0.1, 0.6), 0.3, 0.5 * l, 2, &mut dice);
                shape.tube(&end, &[0.010, 0.008, 0.004], 3, |_| wood);
            }
            // From farther off that is less than a point.
            if seen == Seen::Near && dice.roll() < 0.6 {
                pillow(&mut shape, &mut dice, &little[..3], |t| (0.016 * (1.1 - 0.6 * t), 0.018 * (1.1 - 0.7 * t)), 3, 0.9);
            }
        }
    }
    shape
}
