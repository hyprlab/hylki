//! Winter Woods as a place: where the ground lies and what stands where on it.
//! Each quality plants it with what it has, so that it is the same wood in all
//! of them.

pub(super) mod feet;
pub(super) mod kinds;
pub(super) mod land;

use std::f32::consts::TAU;

use super::conifers::Habit;
use super::eye::Eye;
use super::limbs::Limb;
use super::perches::{rests, Tree, Wood};
use super::shape::{Dice, V3};
use super::stand::{Crowd, Place};
use feet::Foot;
use land::{ashore, creek, ground, half, trail, SUN};

/// Where something stands: x, y, how it is turned and how large it is.
type Spot = (f32, f32, f32, f32);

/// How `stand` is told that a thing is not tilted.
const UPRIGHT: f32 = 500.5;

/// What there is of it: the same kind may be made the lighter the farther off
/// it stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Grows {
    Slender,
    Broad,
    Young,
    Little,
    Pine,
    Birch,
    ThinBirch,
    MidSlender,
    MidBroad,
    MidYoung,
    MidPine,
    MidBirch,
    FarTall,
    FarBroad,
    RowTall,
    RowSlender,
    FarPine,
    Bush,
    LowBush,
    Berries,
    Beech,
    LowBeech,
    Straw,
    Tuft,
    Boulder,
    Stone,
    Log,
    Stump,
    /// One of `LIMBS`.
    Limb(usize),
    /// Two stones the creek goes around, and the gravel in it.
    Rock,
    Islet,
    Pebble,
}

/// Spruces: a slender old one, a broad one, one that is still young and a
/// little one the snow has nearly covered.
pub(super) const SLENDER: Habit = Habit { high: 10.5, wide: 1.75, first: 0.65, whorls: 30, each: 6, hangs: 0.85, load: 1.05 };
pub(super) const BROAD: Habit = Habit { high: 8.0, wide: 2.15, first: 0.28, whorls: 22, each: 7, hangs: 0.62, load: 1.1 };
pub(super) const YOUNG: Habit = Habit { high: 3.2, wide: 1.10, first: 0.12, whorls: 13, each: 6, hangs: 0.45, load: 1.0 };
pub(super) const LITTLE: Habit = Habit { high: 1.30, wide: 0.55, first: 0.05, whorls: 8, each: 5, hangs: 0.35, load: 1.1 };
pub(super) const TALL: Habit = Habit { high: 15.0, wide: 2.3, first: 0.6, whorls: 28, each: 6, hangs: 0.85, load: 1.1 };

pub(super) const LIMBS: [Limb; 6] = [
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

/// How long a fallen tree is, and how thick where it broke.
pub(super) const LOG: (f32, f32) = (4.6, 0.20);

/// Boughs that now and then let go of their snow, on the side of their trees
/// that is seen.
const LADEN: [V3; 5] = [[-5.6, 9.6, 5.2], [6.3, 8.6, 4.8], [-4.2, 6.3, 3.2], [5.3, 11.5, 4.4], [-6.3, 9.4, 4.0]];

/// All that stands in the wood, kind by kind.
pub(super) struct Laid {
    pub(super) runs: Vec<(Grows, Vec<Place>)>,
    /// What the light has to get past to the ground: x, y, how wide.
    pub(super) crowns: Vec<(f32, f32, f32)>,
    /// What the snow is banked up against.
    pub(super) feet: Vec<Foot>,
}

/// The same while it is laid out, and where it is taken already.
struct Grove {
    dice: Dice,
    runs: Vec<(Grows, Vec<Place>)>,
    crowns: Vec<(f32, f32, f32)>,
    taken: Vec<(f32, f32, f32)>,
}

impl Grove {
    /// Some of a kind where they are put, `wide` and with a shade as wide.
    fn put(&mut self, kind: Grows, spots: &[Spot], wide: f32, gives: f32) {
        for s in spots {
            self.taken.push((s.0, s.1, wide * s.3));
            if wide > 0.5 {
                self.crowns.push((s.0, s.1, wide * s.3));
            }
        }
        let run = spots.iter().map(|&(x, y, turn, size)| [[x, y, ground(x, y) - 0.05, turn], [size, self.dice.roll() * 9.0, UPRIGHT, gives]]).collect();
        self.runs.push((kind, run));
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

pub(super) fn laid() -> Laid {
    let mut g = Grove { dice: Dice::new(77), runs: Vec::new(), crowns: Vec::new(), taken: Vec::new() };
    // Those that frame it all.
    g.put(Grows::Slender, &[(-7.0, 10.6, 0.4, 1.0)], 1.6, 1.0);
    g.put(Grows::Broad, &[(7.2, 9.8, 4.0, 0.88)], 2.0, 1.0);
    g.put(Grows::Young, &[(-4.75, 6.9, 0.0, 0.92), (5.9, 12.4, 2.2, 1.1)], 1.05, 1.0);
    g.put(Grows::Little, &[(-3.35, 5.25, 0.0, 0.85), (3.40, 6.35, 1.0, 0.78), (4.75, 5.0, 2.0, 0.6), (-5.6, 5.7, 3.0, 1.0)], 0.5, 1.0);
    g.put(Grows::Pine, &[(-5.0, 9.0, 2.6, 1.0), (5.05, 7.6, 1.0, 0.92), (-10.4, 15.2, 2.0, 1.1), (6.8, 16.5, 0.5, 0.95)], 0.4, 0.0);
    g.put(Grows::Birch, &[(-3.42, 9.4, 1.9, 1.0), (8.8, 12.9, 3.0, 1.0)], 0.3, 0.6);
    g.put(Grows::ThinBirch, &[(-3.05, 10.3, 2.0, 1.0), (8.2, 13.4, 1.0, 1.05), (3.7, 10.9, 5.0, 0.9)], 0.3, 0.6);
    let set: [(Grows, &[Spot], usize, f32); 3] = [(Grows::MidSlender, &[(11.0, 14.6, 2.0, 1.1)], 9, 1.6), (Grows::MidBroad, &[(-9.6, 12.9, 1.0, 1.1)], 6, 2.0), (Grows::MidYoung, &[(-5.6, 13.0, 4.0, 1.0)], 10, 1.05)];
    for (kind, near, count, wide) in set {
        let mut spots = near.to_vec();
        g.taken.extend(near.iter().map(|s| (s.0, s.1, wide * s.3)));
        spots.extend(g.find(count, (14.0, 25.0), 1.7, wide, (0.75, 1.3), wide > 1.2));
        g.put(kind, &spots, wide, 1.0);
    }
    for (kind, count, wide) in [(Grows::MidPine, 12, 0.4), (Grows::MidBirch, 9, 0.3)] {
        let spots = g.find(count, (13.0, 34.0), 1.6, wide, (0.8, 1.2), true);
        g.put(kind, &spots, wide, 0.3);
    }
    for (kind, count, from, to) in [(Grows::FarTall, 34, 23.0, 50.0), (Grows::FarBroad, 30, 23.0, 50.0), (Grows::RowTall, 170, 44.0, 118.0), (Grows::RowSlender, 120, 40.0, 100.0)] {
        let spots = g.find(count, (from, to), 1.5, 1.45, (0.7, 1.30), true);
        g.put(kind, &spots, 1.45, 0.0);
    }
    let spots = g.find(26, (30.0, 85.0), 1.6, 0.8, (0.85, 1.15), true);
    g.put(Grows::FarPine, &spots, 0.8, 0.0);
    // What stays low.
    let mut low = |kind, near: &[Spot], count, (from, to), wide, sizes| {
        let mut spots = near.to_vec();
        spots.extend(g.find(count, (from, to), 0.7, wide, sizes, false));
        g.put(kind, &spots, wide, 0.5);
    };
    low(Grows::Bush, &[(4.75, 6.75, 0.0, 0.9), (-6.3, 7.7, 0.0, 1.1)], 14, (9.0, 26.0), 0.45, (0.8, 1.3));
    low(Grows::LowBush, &[(-3.0, 4.35, 0.0, 0.8), (3.05, 4.75, 1.0, 0.75)], 22, (7.0, 26.0), 0.3, (0.7, 1.4));
    low(Grows::Berries, &[(3.95, 6.1, 0.8, 1.0), (-4.05, 7.9, 2.0, 1.0)], 5, (10.0, 22.0), 0.4, (0.8, 1.2));
    low(Grows::Beech, &[(4.2, 8.1, 0.0, 1.0), (-7.0, 8.4, 1.0, 0.9)], 7, (10.0, 24.0), 0.45, (0.8, 1.3));
    low(Grows::LowBeech, &[(-4.05, 5.0, 2.0, 0.85), (6.3, 7.7, 2.0, 1.1)], 9, (8.0, 24.0), 0.4, (0.8, 1.3));
    low(Grows::Straw, &[(2.55, 4.05, 0.0, 0.85), (-2.98, 3.80, 1.0, 0.8), (3.55, 4.9, 2.0, 1.0), (-4.3, 5.8, 3.0, 1.0)], 26, (5.0, 20.0), 0.12, (0.7, 1.25));
    low(Grows::Tuft, &[(2.45, 4.35, 0.5, 0.9), (-2.95, 3.65, 1.5, 0.8), (-3.0, 4.8, 0.0, 1.0), (2.75, 5.35, 0.0, 0.9)], 40, (5.0, 20.0), 0.10, (0.7, 1.25));
    low(Grows::Boulder, &[(-5.3, 5.9, 0.4, 0.95), (6.2, 10.6, 1.9, 1.5)], 5, (12.0, 30.0), 0.5, (0.7, 1.9));
    low(Grows::Stone, &[(4.95, 8.9, 0.2, 1.0)], 5, (12.0, 30.0), 0.5, (0.7, 1.9));
    low(Grows::Log, &[(2.95, 8.5, 0.32, 1.0), (-7.6, 15.4, 0.10, 1.2)], 0, (16.0, 26.0), 0.5, (0.9, 1.2));
    low(Grows::Stump, &[(2.95, 7.35, 0.0, 1.0), (-4.1, 8.75, 1.0, 0.9)], 4, (12.0, 26.0), 0.3, (0.9, 1.2));
    for n in 0..LIMBS.len() {
        g.runs.push((Grows::Limb(n), vec![[[0.0; 4], [1.0, 4.0, UPRIGHT, 0.0]]]));
    }
    in_the_creek(&mut g);
    Laid { feet: feet::of(&g.runs), runs: g.runs, crowns: g.crowns }
}

/// Stones the water goes around, each under a cap, and gravel on the bed.
fn in_the_creek(g: &mut Grove) {
    let mut dice = Dice::new(88);
    let mut large: Vec<Place> = [(3.55, 0.35, 0.52), (4.75, -0.62, 0.62), (5.30, 0.55, 0.40), (6.60, 0.10, 0.85), (7.05, -0.60, 0.48), (8.60, 0.62, 0.95), (9.20, -0.30, 0.45), (11.4, 0.2, 1.0), (13.0, -0.5, 0.8), (15.5, 0.4, 1.1), (18.0, -0.2, 1.0)]
        .iter()
        .map(|&(y, off, size): &(f32, f32, f32)| [[creek(y) + off * half(y) * 1.25, y, -0.22 * size, dice.roll() * TAU], [size * 0.80, dice.roll() * 9.0, UPRIGHT, 0.0]])
        .collect();
    let other = large.split_off(6);
    g.runs.push((Grows::Rock, large));
    g.runs.push((Grows::Islet, other));
    let pebbles = (0..620)
        .map(|_| {
            let y = 2.2 + 14.0 * dice.roll().powf(1.5);
            let x = creek(y) + dice.about(1.0) * (half(y) + 0.10);
            [[x, y, ground(x, y) - 0.004, dice.roll() * TAU], [dice.between(0.018, 0.075), dice.roll() * 9.0, UPRIGHT, 0.0]]
        })
        .filter(|p| ashore(p[0][0], p[0][1]) < 0.02)
        .collect();
    g.runs.push((Grows::Pebble, pebbles));
}

/// Every kind of it as `one` makes them, each on a thread of its own: the near
/// ones are of a hundred thousand faces and more.
pub(super) fn built<T: Send>(laid: &Laid, one: fn(Grows) -> T) -> Vec<T> {
    std::thread::scope(|s| {
        let all: Vec<_> = laid.runs.iter().map(|(kind, _)| s.spawn(|| one(*kind))).collect();
        all.into_iter().map(|one| one.join().expect("what grows")).collect()
    })
}

/// Where the snow is banked up: the middle, and how far around.
pub(super) type Bank = (f32, f32, f32);

pub(super) fn banked(feet: &[Foot]) -> Vec<Bank> {
    feet.iter().map(Foot::around).collect()
}

/// What the animals know of it.
pub(super) fn wood<'a>(crowd: &'a Crowd, banks: Vec<Bank>, turned: fn(&Place) -> [f32; 12]) -> Wood<'a> {
    Wood { crowd, turned, ground, dry: |x, y| ashore(x, y) > 0.42, limbs: &LIMBS, owls: &[3, 4], trees: &TREES, flats: &FLATS, banks }
}

/// Where the snow comes from that boughs let go of.
pub(super) fn laden(wood: &Wood) -> Vec<V3> {
    rests(wood, &LADEN).into_iter().zip(LADEN).map(|(z, [x, y, _])| [x, y, z]).collect()
}

/// Where it is seen from.
pub(super) fn eye(room: f32) -> Eye {
    Eye::new([0.0, 0.0, 1.75 + ground(0.0, 0.0)], 0.0, 5.5_f32.to_radians(), 47.0_f32.to_radians(), room)
}

/// The trees something in flight has to keep clear of, of those that stand
/// near enough: spruces, then the boles of the others.
const TREES: [Tree; 14] = [
    Tree { at: [-7.0, 10.6], wide: 1.6, high: 10.5 },
    Tree { at: [7.2, 9.8], wide: 1.9, high: 7.0 },
    Tree { at: [-4.75, 6.9], wide: 0.98, high: 2.95 },
    Tree { at: [5.9, 12.4], wide: 1.18, high: 3.5 },
    Tree { at: [-3.35, 5.25], wide: 0.46, high: 1.1 },
    Tree { at: [3.40, 6.35], wide: 0.42, high: 1.0 },
    Tree { at: [4.75, 5.0], wide: 0.33, high: 0.78 },
    Tree { at: [-5.6, 5.7], wide: 0.54, high: 1.3 },
    Tree { at: [-5.02, 9.02], wide: 0.32, high: 0.0 },
    Tree { at: [5.06, 7.63], wide: 0.30, high: 0.0 },
    Tree { at: [-3.42, 9.4], wide: 0.12, high: 0.0 },
    Tree { at: [-3.05, 10.3], wide: 0.10, high: 0.0 },
    Tree { at: [3.7, 10.9], wide: 0.10, high: 0.0 },
    Tree { at: [6.8, 16.5], wide: 0.30, high: 0.0 },
];

/// The log and the stumps, and stones in the creek and beside it.
const FLATS: [(f32, f32, f32, f32); 6] = [(3.5, 8.68, 1.5, 0.32), (2.95, 7.35, 0.10, 0.0), (-4.1, 8.75, 0.08, 0.0), (6.2, 10.6, 0.4, 0.0), (4.95, 8.9, 0.25, 0.0), (-5.3, 5.9, 0.25, 0.0)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trail_the_creek_and_the_eye_are_free() {
        let of_its_own = |kind: &Grows| matches!(kind, Grows::Limb(_) | Grows::Rock | Grows::Islet | Grows::Pebble);
        for [at, _] in laid().runs.iter().filter(|(kind, _)| !of_its_own(kind)).flat_map(|(_, run)| run) {
            assert!((at[0] - trail(at[1])).abs() > 0.6, "on the trail: {at:?}");
            assert!(ashore(at[0], at[1]) > 0.25, "in the creek: {at:?}");
            assert!(at[1] > 2.4, "before the eye: {at:?}");
        }
    }
}
