//! The plants near the eye, each after a real one. Those farther off are the
//! ones Medium has, from leaves.rs.

use std::f32::consts::TAU;

use super::super::leaves::LANCE;
use super::super::shape::{add, sub, times, unit, Dice, Shape, V3};
use super::leaf::{crozier, eased, frond, leaf, named, stalk, Cut, Frond, Leaf, BANANA, BARK, CREEPER, EAR, HEART, LITTER, OAR, PAINTED, PLAIN, SHRUB, SLIT, STALK, STRIPED};
use super::wood::{climb, limb};

/// An elephant's ear: hearts on long stalks, tips to the ground.
pub(super) fn ear(seed: u32, leaves: usize, tall: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.4);
        let young = i as f32 / leaves as f32;
        let long = tall * (0.55 + 0.50 * young) * dice.between(0.8, 1.15);
        let lean = 0.78 - 0.5 * young + dice.about(0.1);
        let end = stalk(&mut shape, &mut dice, [0.0, 0.0, -0.05], turn, (long, lean, 0.021 * tall));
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
            ripple: (0.026, 4.5),
            sway: 0.35,
            cells: (76, 50),
            veins: (8.0, 0.34, 0.0125),
            cut: Cut::Eaten,
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    shape
}

/// Swiss cheese plant.
pub(super) fn slit(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.5);
        let (long, lean) = (dice.between(0.45, 1.20), dice.between(0.30, 0.90));
        let end = stalk(&mut shape, &mut dice, [0.0, 0.0, -0.05], turn, (long, lean, 0.014));
        let size = dice.between(0.36, 0.70);
        let l = Leaf {
            kind: SLIT,
            long: size,
            wide: size * dice.between(0.82, 0.98),
            edge: HEART,
            up: 0.10 + dice.about(0.35),
            droop: dice.between(0.7, 1.2),
            hang: dice.between(0.05, 0.30),
            lobes: 0.24,
            ripple: (0.014, 5.0),
            sway: 0.35,
            cells: (100, 76),
            veins: (7.0, 0.32, 0.010),
            cut: Cut::Slits,
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    shape
}

/// A banana: long blades that arch out of a stem of old sheaths, torn by the
/// wind, the oldest hanging down dead.
pub(super) fn banana(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    // The sheaths lie about each other, each with a dry edge.
    let stem = Shape::sheet(91, 60, |s, t| {
        let (a, z) = (s * TAU, -0.1 + 1.55 * t);
        let wrap = ((a * 0.5 / std::f32::consts::PI * 3.0 + z * 1.3).fract() * 5.0).min(1.0);
        let r = (0.150 - 0.075 * t) * (0.92 + 0.10 * wrap) * (1.0 + 0.03 * (a * 9.0 + z * 4.0).sin());
        ([r * a.cos() + 0.02 * (z * 3.0).sin(), r * a.sin(), z], [0.0, 0.0, 1.0], [named(STALK, 0.95), 0.45 + 0.55 * wrap, 0.1, t])
    });
    shape.put(&stem, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    for i in 0..leaves {
        let young = i as f32 / leaves as f32;
        let turn = i as f32 * 2.52 + dice.about(0.35);
        let (s, c) = turn.sin_cos();
        let from = [0.05 * c, 0.05 * s, 1.0 + 0.4 * young];
        let up = 0.62 + 0.75 * young + dice.about(0.14);
        let end = add(from, [c * up.cos() * 0.5, s * up.cos() * 0.5, up.sin() * 0.5]);
        shape.tube(&eased(&[from, times(add(from, end), 0.5), end], 6), &[0.046, 0.042, 0.038, 0.035, 0.032, 0.029, 0.026], 12, |t| [named(STALK, 0.35), 1.0, 0.04, t]);
        let size = dice.between(1.5, 2.5);
        let l = Leaf {
            kind: BANANA,
            long: size,
            wide: size * dice.between(0.22, 0.29),
            edge: OAR,
            up,
            droop: 1.45 + dice.about(0.45),
            hang: -0.30 + 0.45 * (1.0 - young) * dice.roll(),
            ripple: (0.020, 6.5),
            sway: 0.28,
            cells: (120, 28),
            veins: (1.0, 0.0, 0.0),
            cut: Cut::Torn(if young > 0.8 { 1 } else { 4 + (dice.roll() * 11.0) as usize }),
            lobes: 0.0,
        };
        leaf(&mut shape, &mut dice, end, turn, l);
    }
    for i in 0..3 {
        let turn = i as f32 * 2.2 + dice.roll();
        let l = Leaf { kind: LITTER, long: 1.05, wide: 0.20, edge: OAR, up: -0.9, droop: 0.65, hang: 1.3, ripple: (0.10, 5.0), sway: 0.6, cells: (60, 16), veins: (1.0, 0.0, 0.0), cut: Cut::Torn(7), lobes: 0.0 };
        leaf(&mut shape, &mut dice, [0.05 * turn.cos(), 0.05 * turn.sin(), 1.02], turn, l);
    }
    shape
}

/// Low plants of many leaves on short stalks: striped ones, or painted
/// hearts.
pub(super) fn tuft(seed: u32, leaves: usize, painted: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.5);
        let young = i as f32 / leaves as f32;
        let long = dice.between(0.22, 0.55);
        let end = stalk(&mut shape, &mut dice, [0.03 * turn.cos(), 0.03 * turn.sin(), -0.03], turn, (long, 0.85 - 0.6 * young, 0.0075));
        let size = dice.between(0.24, 0.40);
        let l = if painted {
            Leaf { kind: PAINTED, long: size * 0.80, wide: size * 0.62, edge: HEART, up: dice.about(0.4), droop: 0.9, hang: 0.18, lobes: 0.36, ripple: (0.020, 3.0), veins: (6.0, 0.30, 0.006), ..PLAIN }
        } else {
            Leaf { kind: STRIPED, long: size, wide: size * 0.46, up: 0.55 * young + dice.about(0.3), droop: 1.0, hang: 0.12, ripple: (0.030, 4.0), sway: 0.35, veins: (13.0, 0.22, 0.004), ..PLAIN }
        };
        leaf(&mut shape, &mut dice, end, turn, Leaf { cells: (52, 28), cut: Cut::Eaten, ..l });
    }
    shape
}

/// A fern; `lobes` on a side of each leaflet make it finer or coarser.
pub(super) fn fern(seed: u32, fronds: usize, (many, lobes): (usize, usize)) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..fronds {
        let turn = i as f32 * 2.399_96 + dice.about(0.35);
        let old = 1.0 - i as f32 / fronds as f32;
        let f = Frond {
            long: dice.between(0.75, 1.30),
            up: 1.25 - 0.75 * old + dice.about(0.15),
            droop: 1.30 + 0.50 * old + dice.about(0.25),
            many,
            reach: 0.22,
            sweep: 0.18,
            fall: 0.24,
            lobes,
            slim: 0.115 * (34.0 / many as f32).sqrt(),
            thick: 0.0080,
        };
        frond(&mut shape, &mut dice, [0.0, 0.0, 0.0], turn, f);
    }
    for i in 0..4 {
        let high = dice.between(0.22, 0.42);
        crozier(&mut shape, &mut dice, [0.0, 0.0, 0.0], i as f32 * 2.1 + 0.4, high);
    }
    shape
}

/// A fern as high as a tree: a dark trunk of old roots with the stubs of old
/// fronds on it, and a crown.
pub(super) fn tree_fern(seed: u32, high: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let (lean, about) = (dice.between(0.05, 0.16), dice.roll() * TAU);
    let path: Vec<V3> = (0..=60)
        .map(|i| {
            let t = i as f32 / 60.0;
            [high * lean * t * t * about.cos(), high * lean * t * t * about.sin(), high * t - 0.15 * (1.0 - t)]
        })
        .collect();
    limb(&mut shape, &path, |t| 0.078 + 0.09 * (-t * 9.0).exp() + 0.018 * t, 26, seed, 0.9);
    for i in 0..90 {
        let t = 0.12 + 0.88 * (i as f32 + dice.roll()) / 90.0;
        let (s, c) = (2.399_96 * i as f32).sin_cos();
        let at = add(path[(t * 60.0) as usize], [0.075 * c, 0.075 * s, 0.0]);
        let end = add(at, [0.05 * c, 0.05 * s, 0.06 + 0.05 * dice.roll()]);
        shape.tube(&[at, end], &[0.014, 0.008], 6, |t| [named(BARK, 0.9), 0.5 + 0.5 * t, 0.0, 0.1]);
    }
    let top = path[60];
    for i in 0..17 {
        let old = 1.0 - i as f32 / 17.0;
        let f = Frond {
            long: dice.between(1.45, 2.05),
            up: 0.95 - 0.95 * old + dice.about(0.10),
            droop: 1.05 + 0.35 * old + dice.about(0.15),
            many: 32,
            reach: 0.235,
            sweep: 0.22,
            fall: 0.35,
            lobes: 13,
            slim: 0.115,
            thick: 0.016,
        };
        frond(&mut shape, &mut dice, top, i as f32 * 2.399_96, f);
    }
    for i in 0..4 {
        crozier(&mut shape, &mut dice, top, i as f32 * 1.7, 0.38);
    }
    shape
}

/// Twigs with leaves by turns on them, from `at` toward `way`.
fn twig(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, (long, r): (f32, f32), (leaves, l): (usize, Leaf)) -> Vec<V3> {
    let (mut path, mut way) = (vec![at], way);
    for _ in 0..7 {
        way = unit(add(way, [dice.about(0.20), dice.about(0.20), dice.about(0.12) - 0.05]));
        path.push(add(path[path.len() - 1], times(way, long / 7.0)));
    }
    let seed = (dice.roll() * 999.0) as u32;
    limb(shape, &eased(&path, if r > 0.012 { 40 } else { 14 }), |t| r * (1.0 - 0.72 * t), if r > 0.012 { 14 } else { 6 }, seed, 0.62);
    for k in 0..leaves {
        let t = 0.18 + 0.82 * (k as f32 + 0.5) / leaves as f32;
        let x = t * 7.0;
        let (n, part) = ((x as usize).min(6), x - (x as usize).min(6) as f32);
        let from = add(times(path[n], 1.0 - part), times(path[n + 1], part));
        let ahead = sub(path[n + 1], path[n]);
        let side = if k % 2 == 0 { 0.95 } else { -0.95 };
        let turn = ahead[1].atan2(ahead[0]) + side + dice.about(0.4);
        let size = dice.between(0.70, 1.20) * (1.0 - 0.3 * t);
        // Each on a stalk of its own.
        let foot = add(from, times([turn.cos(), turn.sin(), 0.25], 0.10 * l.long * size));
        shape.tube(&[from, foot], &[0.0032, 0.0024], 5, |t| [named(STALK, 0.45), 1.0, 0.003, t]);
        let l = Leaf { long: l.long * size, wide: l.wide * size, up: l.up + dice.about(0.35), droop: l.droop + dice.about(0.3), ..l };
        leaf(shape, dice, foot, turn, l);
    }
    path
}

/// A shrub of small leaves, or one of long ones.
pub(super) fn shrub(seed: u32, long_leaves: bool) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let l = if long_leaves {
        Leaf { long: 0.34, wide: 0.085, edge: LANCE, up: 0.35, droop: 1.2, ripple: (0.05, 3.0), cells: (12, 6), veins: (12.0, 0.30, 0.0), ..PLAIN }
    } else {
        Leaf { long: 0.17, wide: 0.085, up: 0.30, droop: 0.8, cells: (9, 6), veins: (7.0, 0.28, 0.0), ..PLAIN }
    };
    for i in 0..12 {
        let a = i as f32 * 2.399_96;
        let out = 0.25 + 0.65 * (i as f32 / 12.0);
        let way = unit([a.cos() * out, a.sin() * out, 1.0]);
        let size = (dice.between(0.8, 1.35), 0.013);
        let path = twig(&mut shape, &mut dice, [0.0, 0.0, -0.05], way, size, (10, l));
        for k in [3, 5] {
            let turn = a + dice.about(1.5);
            let way = unit([turn.cos(), turn.sin(), 0.45]);
            let size = (dice.between(0.35, 0.65), 0.007);
            twig(&mut shape, &mut dice, path[k], way, size, (9, l));
        }
    }
    shape
}

/// A bough from a tree out of sight, toward +x and down.
pub(super) fn bough(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let l = Leaf { kind: SHRUB, long: 0.21, wide: 0.095, up: -0.15, droop: 0.9, hang: 0.25, ripple: (0.03, 2.5), cells: (30, 18), veins: (8.0, 0.28, 0.008), cut: Cut::Eaten, ..PLAIN };
    let path = twig(&mut shape, &mut dice, [0.0, 0.0, 0.0], unit([1.0, 0.0, 0.12]), (2.4, 0.030), (12, l));
    for k in 1..8 {
        for side in [-1.0_f32, 1.0] {
            let way = unit([0.75, side * dice.between(0.5, 1.0), -0.15 + dice.about(0.2)]);
            let size = (dice.between(0.55, 1.05), 0.009);
            twig(&mut shape, &mut dice, path[k], way, size, (11, l));
        }
    }
    shape
}

/// A branch of a tree farther off, toward +x, 2 across: what counts of it is
/// the way its leaves lie in layers against the light, so they have no stalks
/// and the wood is hardly round.
pub(super) fn crown(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    fn arm(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, (long, r): (f32, f32), leaves: usize) -> Vec<V3> {
        let (mut path, mut way) = (vec![at], way);
        for _ in 0..7 {
            way = unit(add(way, [dice.about(0.20), dice.about(0.20), dice.about(0.12) - 0.05]));
            path.push(add(path[path.len() - 1], times(way, long / 7.0)));
        }
        shape.tube(&path, &std::array::from_fn::<f32, 8, _>(|n| r * (1.0 - 0.1 * n as f32)), 4, |t| [named(BARK, 0.6), 0.6, 0.0, 0.1 * t]);
        for k in 0..leaves {
            let x = (0.15 + 0.85 * (k as f32 + 0.5) / leaves as f32) * 7.0;
            let n = (x as usize).min(6);
            let ahead = sub(path[n + 1], path[n]);
            let from = add(path[n], times(ahead, x - n as f32));
            let turn = ahead[1].atan2(ahead[0]) + if k % 2 == 0 { 0.95 } else { -0.95 } + dice.about(0.4);
            let size = dice.between(0.70, 1.20);
            let l = Leaf { long: 0.155 * size, wide: 0.068 * size, up: dice.about(0.35) - 0.05, droop: 0.8, hang: 0.3, cells: (2, 2), veins: (7.0, 0.28, 0.0), ..PLAIN };
            leaf(shape, dice, from, turn, l);
        }
        path
    }
    let path = arm(&mut shape, &mut dice, [0.0, 0.0, 0.0], unit([1.0, 0.0, 0.25]), (2.0, 0.034), 6);
    for k in 1..8 {
        for side in [-1.0_f32, 0.15, 1.0] {
            let way = unit([dice.between(0.3, 0.9), side * dice.between(0.6, 1.1), 0.12 + dice.about(0.35)]);
            let long = dice.between(0.50, 1.10);
            let out = arm(&mut shape, &mut dice, path[k], way, (long, 0.010), 13);
            for n in [2, 4, 6] {
                let turn = way[1].atan2(way[0]) + dice.about(1.3);
                let way = unit([turn.cos(), turn.sin(), dice.about(0.35)]);
                let size = (dice.between(0.25, 0.55), 0.005);
                arm(&mut shape, &mut dice, out[n], way, size, 9);
            }
        }
    }
    shape
}

/// A vine that hangs from high up, with `leaves` of the places on it taken.
pub(super) fn vine(seed: u32, long: f32, leaves: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let bend = dice.between(0.15, 0.45);
    let path: Vec<V3> = (0..=90)
        .map(|i| {
            let t = i as f32 / 90.0;
            [bend * (t * 5.0).sin() * (1.0 - t * 0.3), bend * 0.6 * (t * 3.7 + 1.0).cos(), -long * t]
        })
        .collect();
    limb(&mut shape, &path, |t| 0.014 * (1.0 - 0.4 * t), 9, seed, 0.62);
    // Two around each other, as they climb.
    let second: Vec<V3> = path.iter().enumerate().map(|(i, p)| add(*p, [0.022 * (i as f32 * 0.5).cos(), 0.022 * (i as f32 * 0.5).sin(), 0.0])).collect();
    shape.tube(&second[..78], &[0.007; 78], 6, |t| [named(STALK, 0.80), 1.0, 0.007, t]);
    let turn = std::cell::Cell::new(0.0_f32);
    for _ in 0..2 {
        climb(&mut shape, &mut dice, &path, (leaves * 0.72, 0.08, 0.20), (14, 10), |_| {
            turn.set(turn.get() + 2.4);
            turn.get()
        });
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
        let l = Leaf { kind: CREEPER, long, wide: long * 0.88, up: dice.between(-0.1, 0.6), droop: 0.6, hang: 0.15, lobes: 0.12, ripple: (0.05, 2.0), sway: 0.4, cells: (7, 6), veins: (4.0, 0.30, 0.010), ..PLAIN };
        let turn = a + dice.about(1.2);
        leaf(&mut shape, &mut dice, at, turn, l);
    }
    shape
}
