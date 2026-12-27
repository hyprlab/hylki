//! What stands in the fine winter wood and where: the trees and all that is
//! low between them, stones in the creek, and the limbs the birds come to.

use std::f32::consts::TAU;

use super::super::bare::{beech, birch, boulder, bush, fallen, straw, STONE};
use super::super::birds::Kind;
use super::super::conifers::Habit;
use super::super::flock::{away, Haunts, Plan};
use super::super::limbs::{limb, Both, Limb};
use super::super::plants::ball;
use super::super::shape::{add, noise, rough, Dice, Shape, POINT, V3};
use super::super::stand::{Crowd, Place};
use super::kinds::{what, BERRY, SNOW, SPRUCE};
use super::land::{ashore, ground, trail, SUN};
use super::spruce::{bole_of, pine, spruce, Seen};

/// Where something stands: x, y, how it is turned and how large it is.
type Spot = (f32, f32, f32, f32);

/// Spruces: a slender old one, a broad one, one that is still young and a
/// little one the snow has nearly covered.
const SLENDER: Habit = Habit { high: 10.5, wide: 1.75, first: 0.65, whorls: 30, each: 6, hangs: 0.85, load: 1.05 };
const BROAD: Habit = Habit { high: 8.0, wide: 2.15, first: 0.28, whorls: 22, each: 7, hangs: 0.62, load: 1.1 };
const YOUNG: Habit = Habit { high: 3.2, wide: 1.10, first: 0.12, whorls: 13, each: 6, hangs: 0.45, load: 1.0 };
const LITTLE: Habit = Habit { high: 1.30, wide: 0.55, first: 0.05, whorls: 8, each: 5, hangs: 0.35, load: 1.1 };
const TALL: Habit = Habit { high: 15.0, wide: 2.3, first: 0.6, whorls: 28, each: 6, hangs: 0.85, load: 1.1 };

const LIMBS: [Limb; 6] = [
    // In from the left, close by.
    Limb { way: &[[-2.62, 2.48, 2.83], [-2.13, 2.52, 2.92], [-1.65, 2.59, 2.93], [-1.25, 2.70, 2.85], [-0.95, 2.79, 2.74]], r: 0.021, bare: &[0.56, 0.80] },
    // Off the pine on the right.
    Limb { way: &[[5.00, 7.55, 3.05], [4.35, 7.20, 3.34], [3.62, 6.90, 3.42], [2.95, 6.75, 3.30], [2.45, 6.70, 3.12]], r: 0.030, bare: &[0.40, 0.72] },
    // Off the birch over the creek.
    Limb { way: &[[-3.38, 9.40, 3.55], [-2.70, 9.10, 3.98], [-1.95, 8.90, 4.12], [-1.25, 8.80, 4.02]], r: 0.024, bare: &[0.45, 0.78] },
    // The owl's, close to the bole.
    Limb { way: &[[-4.95, 8.95, 5.15], [-4.35, 8.62, 5.33], [-3.72, 8.45, 5.37], [-3.15, 8.38, 5.25]], r: 0.055, bare: &[0.30] },
    Limb { way: &[[6.75, 16.5, 5.90], [5.75, 16.1, 6.20], [4.90, 15.9, 6.25], [4.20, 15.8, 6.10]], r: 0.065, bare: &[0.42] },
    // A dead one low over the snow, on the right.
    Limb { way: &[[5.75, 5.95, 1.10], [4.95, 5.60, 1.62], [4.20, 5.42, 1.86], [3.50, 5.35, 1.90], [2.98, 5.38, 1.80]], r: 0.022, bare: &[0.46, 0.64, 0.82] },
];

/// A bush whose berries are still on it, each with a crumb of snow.
fn berried(seed: u32, high: f32) -> Both {
    let bare = bush(seed, high, 12, true);
    let mut dice = Dice::new(seed + 60);
    let mut into = Both::same(bare.clone());
    let points = bare.points.as_chunks::<POINT>().0;
    for _ in 0..190 {
        let p = &points[(dice.roll() * (points.len() - 1) as f32) as usize];
        if p[2] < 0.38 * high || p[6] < 1.0 {
            continue;
        }
        let at = [p[0], p[1], p[2] - 0.008];
        let (r, luck) = (dice.between(0.0040, 0.0062), dice.roll());
        ball(&mut into.drawn, at, r, (9, 7), |_, _| 1.0, |t| [what(BERRY, 0.4 + 0.6 * t), t, luck, 0.0]);
        ball(&mut into.met, at, r, (4, 3), |_, _| 1.0, |t| [what(BERRY, 0.9), t, luck, 0.0]);
        if dice.roll() < 0.55 {
            ball(&mut into.drawn, add(at, [0.0, 0.0, r * 0.75]), r * 0.95, (8, 5), |v, _| 1.0 - 0.3 * v[2].abs(), |_| [what(SNOW, 1.0), 0.0, luck, 0.01]);
        }
    }
    into
}

/// What stands in the wood, and where it is taken already.
struct Grove {
    dice: Dice,
    drawn: Crowd,
    met: Crowd,
    /// What the light has to get past to the ground: x, y, how wide.
    crowns: Vec<(f32, f32, f32)>,
    taken: Vec<(f32, f32, f32)>,
}

impl Grove {
    fn add(&mut self, kind: Both, run: Vec<Place>) {
        self.drawn.add(kind.drawn, run.clone());
        self.met.add(kind.met, run);
    }

    /// Some of a kind where they are put, `wide` and with a shade as wide.
    fn put(&mut self, kind: Both, spots: &[Spot], wide: f32, gives: f32) {
        for s in spots {
            self.taken.push((s.0, s.1, wide * s.3));
            if wide > 0.5 {
                self.crowns.push((s.0, s.1, wide * s.3));
            }
        }
        let run = spots.iter().map(|&(x, y, turn, size)| [[x, y, ground(x, y) - 0.05, turn], [size, self.dice.roll() * 9.0, 500.5, gives]]).collect();
        self.add(kind, run);
    }

    /// Free places from so far to so far off, `clear` of the trail, with
    /// `wide` around each. Where the sun looks in nothing `tall` is put.
    fn find(&mut self, count: usize, (from, to): (f32, f32), clear: f32, wide: f32, (small, large): (f32, f32), tall: bool) -> Vec<Spot> {
        let mut spots = Vec::new();
        for _ in 0..count * 16 {
            if spots.len() == count {
                break;
            }
            let y = (from * from + (to * to - from * from) * self.dice.roll()).sqrt();
            let x = (self.dice.roll() * 2.0 - 1.0) * (0.92 * y + 4.0);
            let size = self.dice.between(small, large);
            let sunward = (x / y - SUN[0] / SUN[1]).abs() < 0.060 + 0.9 / y;
            if (x - trail(y)).abs() < clear + wide * size * 0.8 || ashore(x, y) < 0.35 + 0.45 * wide || tall && sunward && y < 62.0 {
                continue;
            }
            if self.taken.iter().any(|(a, b, r)| (x - a).hypot(y - b) < (r + wide * size) * 0.74) {
                continue;
            }
            self.taken.push((x, y, wide * size));
            if wide > 0.5 && y < 30.0 {
                self.crowns.push((x, y, wide * size));
            }
            spots.push((x, y, self.dice.roll() * TAU, size));
        }
        spots
    }
}

/// What is left of a felled tree, under what the winter has piled on it.
fn capped(seed: u32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32;
    let round = move |a: f32, z: f32| {
        let roots = (0.5 + 0.5 * (a * 4.0 + k).cos()).powi(2);
        0.185 * (1.0 + (-z.max(0.0) / 0.11).exp() * (0.15 + 0.85 * roots) + 0.10 * rough(a.cos() * 2.0 + k, a.sin() * 2.0 + z, seed, 4, 0.55))
    };
    let bole = Shape::sheet(97, 40, |s, t| {
        let (a, z) = (s * TAU, -0.15 + 0.53 * t);
        ([round(a, z) * a.cos(), round(a, z) * a.sin(), z], [0.0, 0.0, 1.0], [what(SPRUCE, 0.75), s, 1.0, z])
    });
    shape.put(&bole, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    let (first, from) = (shape.len(), shape.order.len());
    let cap = Shape::sheet(65, 30, |s, t| {
        // The other way around, so that it faces out.
        let a = -s * TAU;
        // Flat on top, round at its rim, and rolled in under that.
        let turn = 2.05 * t;
        let (out, up) = (turn.sin().powf(0.62), turn.cos());
        let (x, y) = (out * a.cos(), out * a.sin());
        let lumps = rough(x * 1.3 + k, y * 1.3, seed + 3, 3, 0.5);
        let r = 0.215 * (1.0 + 0.10 * (a + k).sin() + 0.10 * lumps * out) * if turn > 1.57 { 1.0 - 0.25 * (turn - 1.57) } else { 1.0 };
        let high = 0.385 + 0.125 * (1.0 + 0.30 * lumps * out + 0.20 * x) * up.signum() * up.abs().powf(0.75);
        ([r * x, r * y, high.max(0.345)], [0.0, 0.0, 1.0], [what(SNOW, 1.0), t, 0.5, 0.2])
    });
    shape.put(&cap, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(first, from);
    shape
}

/// Everything that is built of a kind, each on a thread of its own: the
/// near ones are of a hundred thousand faces and more.
fn build(kinds: &[&(dyn Fn() -> Both + Sync)]) -> Vec<Both> {
    std::thread::scope(|s| {
        let all: Vec<_> = kinds.iter().map(|kind| s.spawn(kind)).collect();
        all.into_iter().map(|one| one.join().expect("what grows")).collect()
    })
}

/// The wood as it is planted.
pub(super) struct Planted {
    pub(super) drawn: Crowd,
    pub(super) met: Crowd,
    pub(super) crowns: Vec<(f32, f32, f32)>,
}

pub(super) fn plant() -> Planted {
    use Seen::{Far, Mid, Near};
    let mut g = Grove { dice: Dice::new(77), drawn: Crowd::default(), met: Crowd::default(), crowns: Vec::new(), taken: Vec::new() };
    let mut made = build(&[
        &|| spruce(1, SLENDER, Near),
        &|| spruce(2, BROAD, Near),
        &|| spruce(3, YOUNG, Near),
        &|| spruce(4, LITTLE, Near),
        &|| spruce(5, SLENDER, Mid),
        &|| spruce(6, BROAD, Mid),
        &|| spruce(7, YOUNG, Mid),
        &|| spruce(8, TALL, Far),
        &|| spruce(9, Habit { whorls: 19, ..BROAD }, Far),
        &|| spruce(10, Habit { high: 17.0, whorls: 22, each: 5, ..TALL }, Far),
        &|| spruce(27, Habit { whorls: 17, each: 5, ..SLENDER }, Far),
        &|| pine(11, 21.0, 0.27, Near),
        &|| pine(12, 20.0, 0.21, Mid),
        &|| pine(13, 19.0, 0.20, Far),
        &|| Both::same(birch(14, 11.0, 0.095, (true, true))),
        &|| Both::same(birch(15, 9.0, 0.070, (true, true))),
        &|| Both::same(birch(16, 10.0, 0.080, (false, true))),
        &|| Both::same(bush(17, 1.35, 13, true)),
        &|| Both::same(bush(18, 0.8, 9, true)),
        &|| berried(29, 1.25),
        &|| Both::same(beech(19, 1.9, true)),
        &|| Both::same(beech(20, 1.3, true)),
        &|| Both::same(straw(21, 26)),
        &|| Both::same(straw(22, 14)),
        &|| Both::same(boulder(23)),
        &|| Both::same(boulder(24)),
        &|| Both::same(fallen(25, 4.6, 0.20)),
        &|| Both::same(capped(26)),
        &|| limb(0, &LIMBS[0]),
        &|| limb(1, &LIMBS[1]),
        &|| limb(2, &LIMBS[2]),
        &|| limb(3, &LIMBS[3]),
        &|| limb(4, &LIMBS[4]),
        &|| limb(5, &LIMBS[5]),
    ])
    .into_iter();
    let mut next = move || made.next().expect("one for each");
    // Those that frame it all.
    g.put(next(), &[(-7.0, 10.6, 0.4, 1.0)], 1.6, 1.0);
    g.put(next(), &[(7.2, 9.8, 4.0, 0.88)], 2.0, 1.0);
    g.put(next(), &[(-4.75, 6.9, 0.0, 0.92), (5.9, 12.4, 2.2, 1.1)], 1.05, 1.0);
    g.put(next(), &[(-3.35, 5.25, 0.0, 0.85), (3.40, 6.35, 1.0, 0.78), (4.75, 5.0, 2.0, 0.6), (-5.6, 5.7, 3.0, 1.0)], 0.5, 1.0);
    let mids = [next(), next(), next()];
    let fars = [next(), next(), next(), next()];
    let pines = [next(), next(), next()];
    let birches = [next(), next(), next()];
    let [pine_a, pine_b, pine_c] = pines;
    g.put(pine_a, &[(-5.0, 9.0, 2.6, 1.0), (5.05, 7.6, 1.0, 0.92), (-10.4, 15.2, 2.0, 1.1), (6.8, 16.5, 0.5, 0.95)], 0.4, 0.0);
    let [birch_a, birch_b, birch_c] = birches;
    g.put(birch_a, &[(-3.42, 9.4, 1.9, 1.0), (8.8, 12.9, 3.0, 1.0)], 0.3, 0.6);
    g.put(birch_b, &[(-3.05, 10.3, 2.0, 1.0), (8.2, 13.4, 1.0, 1.05), (3.7, 10.9, 5.0, 0.9)], 0.3, 0.6);
    let set: [(&[Spot], usize, f32); 3] = [(&[(11.0, 14.6, 2.0, 1.1)], 9, 1.6), (&[(-9.6, 12.9, 1.0, 1.1)], 6, 2.0), (&[(-5.6, 13.0, 4.0, 1.0)], 10, 1.05)];
    for (kind, (near, count, wide)) in mids.into_iter().zip(set) {
        let mut spots = near.to_vec();
        g.taken.extend(near.iter().map(|s| (s.0, s.1, wide * s.3)));
        spots.extend(g.find(count, (14.0, 25.0), 1.7, wide, (0.75, 1.3), wide > 1.2));
        g.put(kind, &spots, wide, 1.0);
    }
    for (kind, count, wide) in [(pine_b, 12, 0.4), (birch_c, 9, 0.3)] {
        let spots = g.find(count, (13.0, 34.0), 1.6, wide, (0.8, 1.2), true);
        g.put(kind, &spots, wide, 0.3);
    }
    for (kind, (count, from, to)) in fars.into_iter().zip([(34, 23.0, 50.0), (30, 23.0, 50.0), (170, 44.0, 118.0), (120, 40.0, 100.0)]) {
        let spots = g.find(count, (from, to), 1.5, 1.45, (0.7, 1.30), true);
        g.put(kind, &spots, 1.45, 0.0);
    }
    let spots = g.find(26, (30.0, 85.0), 1.6, 0.8, (0.85, 1.15), true);
    g.put(pine_c, &spots, 0.8, 0.0);
    // What stays low.
    let (bush_a, bush_b, berries, beech_a, beech_b) = (next(), next(), next(), next(), next());
    let mut low = |kind, near: &[Spot], count, (from, to), wide, sizes| {
        let mut spots = near.to_vec();
        spots.extend(g.find(count, (from, to), 0.7, wide, sizes, false));
        g.put(kind, &spots, wide, 0.5);
    };
    low(bush_a, &[(4.75, 6.75, 0.0, 0.9), (-6.3, 7.7, 0.0, 1.1)], 14, (9.0, 26.0), 0.45, (0.8, 1.3));
    low(bush_b, &[(-3.0, 4.35, 0.0, 0.8), (3.05, 4.75, 1.0, 0.75)], 22, (7.0, 26.0), 0.3, (0.7, 1.4));
    low(berries, &[(3.95, 6.1, 0.8, 1.0), (-4.05, 7.9, 2.0, 1.0)], 5, (10.0, 22.0), 0.4, (0.8, 1.2));
    low(beech_a, &[(4.2, 8.1, 0.0, 1.0), (-7.0, 8.4, 1.0, 0.9)], 7, (10.0, 24.0), 0.45, (0.8, 1.3));
    low(beech_b, &[(-4.05, 5.0, 2.0, 0.85), (6.3, 7.7, 2.0, 1.1)], 9, (8.0, 24.0), 0.4, (0.8, 1.3));
    low(next(), &[(2.55, 4.05, 0.0, 0.85), (-2.98, 3.80, 1.0, 0.8), (3.55, 4.9, 2.0, 1.0), (-4.3, 5.8, 3.0, 1.0)], 26, (5.0, 20.0), 0.12, (0.7, 1.25));
    low(next(), &[(2.45, 4.35, 0.5, 0.9), (-2.95, 3.65, 1.5, 0.8), (-3.0, 4.8, 0.0, 1.0), (2.75, 5.35, 0.0, 0.9)], 40, (5.0, 20.0), 0.10, (0.7, 1.25));
    low(next(), &[(-5.3, 5.9, 0.4, 0.95), (6.2, 10.6, 1.9, 1.5)], 5, (12.0, 30.0), 0.5, (0.7, 1.9));
    low(next(), &[(4.95, 8.9, 0.2, 1.0)], 5, (12.0, 30.0), 0.5, (0.7, 1.9));
    low(next(), &[(2.95, 8.5, 0.32, 1.0), (-7.6, 15.4, 0.10, 1.2)], 0, (16.0, 26.0), 0.5, (0.9, 1.2));
    low(next(), &[(2.95, 7.35, 0.0, 1.0), (-4.1, 8.75, 1.0, 0.9)], 4, (12.0, 26.0), 0.3, (0.9, 1.2));
    let here = vec![[[0.0; 4], [1.0, 4.0, 500.5, 0.0]]];
    for _ in 0..LIMBS.len() {
        let kind = next();
        g.add(kind, here.clone());
    }
    in_the_creek(&mut g);
    Planted { drawn: g.drawn, met: g.met, crowns: g.crowns }
}

/// Stones the water goes around, each under a cap, and gravel on the bed.
fn in_the_creek(g: &mut Grove) {
    use super::land::{creek, half};
    let mut dice = Dice::new(88);
    let mut large: Vec<Place> = [(3.55, 0.35, 0.52), (4.75, -0.62, 0.62), (5.30, 0.55, 0.40), (6.60, 0.10, 0.85), (7.05, -0.60, 0.48), (8.60, 0.62, 0.95), (9.20, -0.30, 0.45), (11.4, 0.2, 1.0), (13.0, -0.5, 0.8), (15.5, 0.4, 1.1), (18.0, -0.2, 1.0)]
        .iter()
        .map(|&(y, off, size): &(f32, f32, f32)| [[creek(y) + off * half(y) * 1.25, y, -0.22 * size, dice.roll() * TAU], [size * 0.80, dice.roll() * 9.0, 500.5, 0.0]])
        .collect();
    let other = large.split_off(6);
    g.add(Both::same(boulder(31)), large);
    g.add(Both::same(boulder(32)), other);
    let pebbles = (0..620)
        .map(|_| {
            let y = 2.2 + 14.0 * dice.roll().powf(1.5);
            let x = creek(y) + dice.about(1.0) * (half(y) + 0.10);
            [[x, y, super::land::ground(x, y) - 0.004, dice.roll() * TAU], [dice.between(0.018, 0.075), dice.roll() * 9.0, 500.5, 0.0]]
        })
        .filter(|p| ashore(p[0][0], p[0][1]) < 0.02)
        .collect();
    let mut one = Shape::default();
    ball(&mut one, [0.0, 0.0, 0.25], 1.0, (12, 8), |v, _| (1.0 + 0.30 * (noise(v[0] * 1.4 + 3.0, v[1] * 1.4 + v[2], 33) - 0.5)) * (1.0 - 0.38 * v[2].abs()), |t| [what(STONE, 0.4 + 0.6 * t), 1.0, 0.5, t]);
    g.add(Both::same(one), pebbles);
}

/// What each of the birds does here. `rests` tells how high a place lies.
pub(super) fn haunts(rests: &dyn Fn(V3) -> f32) -> Vec<Plan> {
    let h = Haunts { limbs: &LIMBS, ground, rests };
    vec![
        Plan { kind: Kind::Cardinal, stays: vec![(h.limb(0, 0, true), 38.0), (h.limb(5, 0, false), 31.0), (h.snow(2.75, 5.00, 2.6), 24.0), (h.limb(1, 1, false), 27.0), (h.limb(0, 0, false), 44.0), (h.flat(2.95, 7.35, 3.0, 3.4), 22.0)] },
        Plan { kind: Kind::Cardinal, stays: vec![(h.limb(1, 0, false), 34.0), (h.limb(2, 0, true), 41.0), (h.snow(-0.25, 6.60, 0.4), 26.0), (h.limb(5, 1, true), 29.0), (h.limb(2, 0, false), 33.0)] },
        Plan { kind: Kind::Hen, stays: vec![(h.limb(5, 2, false), 29.0), (h.limb(0, 1, true), 36.0), (h.snow(0.10, 7.20, 5.2), 23.0), (h.limb(2, 1, true), 31.0), (h.limb(0, 1, false), 28.0)] },
        // A pair on the log, that now and then comes down to feed.
        Plan { kind: Kind::Dove, stays: vec![(h.flat(3.45, 8.66, 3.0, 4.4), 95.0), (h.snow(0.45, 5.75, 3.4), 48.0), (h.flat(3.45, 8.66, 3.0, 3.6), 80.0), (h.snow(-0.55, 8.10, 5.6), 40.0)] },
        Plan { kind: Kind::Dove, stays: vec![(h.flat(3.66, 8.73, 3.0, 4.9), 97.0), (h.snow(0.72, 6.35, 0.3), 45.0), (h.flat(3.66, 8.73, 3.0, 4.3), 79.0), (h.snow(0.05, 8.60, 4.4), 42.0)] },
        Plan { kind: Kind::Dove, stays: vec![(h.snow(-0.35, 5.35, 0.8), 57.0), (h.flat(-4.10, 8.75, 3.0, 5.4), 71.0), (h.snow(0.35, 6.95, 2.2), 52.0), (h.flat(-4.10, 8.75, 3.0, 4.6), 64.0)] },
        // The owl: a while by the one bole, long gone, a while by the other.
        Plan { kind: Kind::Owl, stays: vec![(h.limb(3, 0, false), 105.0), (away(-26.0, 24.0, 7.5), 95.0), (h.limb(4, 0, false), 88.0), (away(27.0, 27.0, 8.0), 130.0)] },
    ]
}

/// The boles something in flight has to keep clear of: x, y and how thick,
/// of those that stand near enough.
pub(super) fn boles() -> Vec<(V3, f32)> {
    let lean = |seed, x: f32, y: f32, turn: f32, size: f32| {
        let off = bole_of(seed, 3.0) * size;
        [x + off * turn.cos(), y + off * turn.sin(), 0.0]
    };
    vec![(lean(11, -5.0, 9.0, 2.6, 1.0), 0.30), (lean(11, 5.05, 7.6, 1.0, 0.92), 0.28), ([-3.42, 9.4, 0.0], 0.12), ([-3.05, 10.3, 0.0], 0.10), ([3.7, 10.9, 0.0], 0.10), (lean(11, 6.8, 16.5, 0.5, 0.95), 0.28)]
}

#[cfg(test)]
mod tests {
    use super::super::super::limbs::{lands_on, on_limb};
    use super::super::super::stand::stands;
    use super::*;

    #[test]
    fn all_that_stands_in_the_woods_is_whole() {
        let p = plant();
        assert_eq!(p.drawn.kinds.len(), p.met.kinds.len());
        assert_eq!(p.drawn.places.runs, p.met.places.runs);
        for crowd in [&p.drawn, &p.met] {
            for (n, shape) in crowd.kinds.iter().enumerate() {
                assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
                for p in shape.points.as_chunks::<POINT>().0 {
                    assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                    // What it is, and behind the point how open it lies.
                    assert!((0.0..13.0).contains(&p[6]) && p[6].fract() < 0.91, "{n}: {p:?}");
                }
            }
        }
        // What a card has to draw of it, and to trace.
        let faces = |c: &Crowd| -> usize { c.kinds.iter().zip(&c.places.runs).map(|(k, r)| k.order.len() / 3 * r.1 as usize).sum() };
        let (drawn, met) = (faces(&p.drawn), faces(&p.met));
        println!("{drawn} faces drawn, {met} met");
        assert!((2_000_000..9_000_000).contains(&drawn) && met < 5_000_000, "{drawn} {met}");
    }

    #[test]
    fn the_trail_the_creek_and_the_eye_are_free() {
        let p = plant();
        let stands = p.drawn.kinds.len() - LIMBS.len() - 3;
        for (first, count) in &p.drawn.places.runs[..stands] {
            for [at, _] in &p.drawn.places.all[*first as usize..(first + count) as usize] {
                assert!((at[0] - trail(at[1])).abs() > 0.6, "on the trail: {at:?}");
                assert!(ashore(at[0], at[1]) > 0.25, "in the creek: {at:?}");
            }
        }
    }

    #[test]
    fn a_limb_bears_a_bird() {
        let p = plant();
        for n in 0..LIMBS.len() {
            for which in 0..LIMBS[n].bare.len() {
                let (at, way) = on_limb(&LIMBS[n], which);
                let z = lands_on(&p.drawn, stands, ground, [at[0], at[1], at[2] + 0.15]);
                assert!((z - at[2]).abs() < 0.12 && way[2].abs() < 0.6, "{n} {which}: {z} {at:?}");
            }
        }
    }
}
