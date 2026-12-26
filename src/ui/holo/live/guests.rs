//! Who lives in the reef: small fish, eels, crabs and octopuses that are
//! always there, and visitors that come out of the blue, pass, and are gone,
//! never the same two times over.

use std::f32::consts::TAU;

use super::crabs::{self, Crabs};
use super::chain::Fours;
use super::ground::Ground;
use super::morays::{self, Morays};
use super::octopus::{self, Octopuses};
use super::reef::bed;
use super::shape::{add, mix, sub, times, Dice, V3};
use super::shoal::{Home, Shoals};
use super::squids::School;

/// The kinds there are, in the order they are drawn; the shader has them too.
pub(super) const CLOWN: usize = 0;
pub(super) const TANG: usize = 1;
pub(super) const SAIL: usize = 2;
pub(super) const BUTTERFLY: usize = 3;
pub(super) const IDOL: usize = 4;
pub(super) const ANGEL: usize = 5;
pub(super) const ANTHIAS: usize = 6;
pub(super) const CHROMIS: usize = 7;
pub(super) const FUSILIER: usize = 8;
pub(super) const PARROT: usize = 9;
pub(super) const GROUPER: usize = 10;
pub(super) const SHARK: usize = 11;
pub(super) const TURTLE: usize = 12;
pub(super) const MANTA: usize = 13;
pub(super) const SQUID: usize = 14;
pub(super) const OCTOPUS: usize = 15;
pub(super) const MORAY: usize = 16;
pub(super) const GARDEN: usize = 17;
pub(super) const CRAB: usize = 18;
/// One sees through them, so they come last.
pub(super) const JELLY: usize = 19;
pub(super) const SHAPES: usize = 20;

/// How many there may be of all, and in a row of the table that says where.
pub(super) const ROW: usize = 2048;
/// At the end of a row are the arms of the octopuses, before them the morays,
/// and before those the crabs.
const SOFT: usize = ROW - octopus::MANY * octopus::SPAN;
const HARD: usize = SOFT - morays::MANY * morays::SPAN;
const LAST: usize = HARD - crabs::MANY * crabs::SPAN;

/// Where the garden eels stand in the sand, how many, and how far they
/// spread.
const GARDENS: [([f32; 2], usize, f32); 1] = [([0.4, 11.5], 15, 0.95)];

pub(super) const HOMES: [Home; 14] = [
    // By the anemones, and nowhere else.
    Home { shape: CLOWN, size: 0.27, at: [4.24, 6.95, -8.43], room: [0.32, 0.22, 0.14], many: 5 },
    Home { shape: CLOWN, size: 0.25, at: [-2.88, 6.15, -8.21], room: [0.32, 0.20, 0.14], many: 4 },
    Home { shape: ANTHIAS, size: 0.21, at: [-3.0, 4.6, -5.9], room: [1.3, 1.2, 0.8], many: 44 },
    Home { shape: ANTHIAS, size: 0.20, at: [5.0, 8.4, -5.3], room: [2.0, 2.0, 0.9], many: 52 },
    Home { shape: CHROMIS, size: 0.18, at: [3.5, 5.2, -5.7], room: [1.4, 1.3, 0.8], many: 42 },
    Home { shape: CHROMIS, size: 0.18, at: [-5.2, 8.6, -5.0], room: [1.9, 1.8, 0.8], many: 48 },
    Home { shape: SAIL, size: 0.34, at: [2.7, 4.1, -7.0], room: [0.8, 0.9, 0.5], many: 5 },
    Home { shape: SAIL, size: 0.33, at: [4.6, 7.4, -6.2], room: [1.6, 1.6, 0.6], many: 8 },
    Home { shape: TANG, size: 0.36, at: [-3.9, 6.6, -6.2], room: [1.6, 1.4, 0.7], many: 9 },
    Home { shape: BUTTERFLY, size: 0.33, at: [-2.6, 4.0, -7.2], room: [0.7, 0.7, 0.4], many: 2 },
    Home { shape: BUTTERFLY, size: 0.33, at: [3.3, 5.0, -6.6], room: [0.8, 0.8, 0.4], many: 2 },
    Home { shape: IDOL, size: 0.40, at: [-3.3, 5.2, -6.7], room: [0.9, 0.8, 0.4], many: 3 },
    Home { shape: GROUPER, size: 0.62, at: [3.4, 5.6, -7.5], room: [0.8, 0.6, 0.2], many: 1 },
    Home { shape: ANGEL, size: 0.56, at: [-3.1, 4.9, -6.4], room: [1.0, 0.7, 0.4], many: 1 },
];

/// The visitors: shape, coat, how large, how many together and how far they
/// spread, how fast, how deep, and how far off they pass.
struct Sort {
    shape: usize,
    size: (f32, f32),
    many: (usize, usize),
    room: V3,
    speed: f32,
    deep: (f32, f32),
    off: (f32, f32),
}

const SORTS: [Sort; 15] = [
    Sort { shape: TURTLE, size: (1.15, 1.4), many: (1, 1), room: [0.0; 3], speed: 0.50, deep: (-6.2, -3.9), off: (4.6, 8.0) },
    Sort { shape: MANTA, size: (2.6, 3.4), many: (1, 2), room: [3.0, 2.5, 1.2], speed: 0.95, deep: (-4.4, -2.6), off: (8.5, 14.0) },
    Sort { shape: SHARK, size: (2.1, 2.7), many: (1, 1), room: [0.0; 3], speed: 1.0, deep: (-7.2, -4.8), off: (8.5, 15.0) },
    Sort { shape: FUSILIER, size: (0.42, 0.52), many: (55, 95), room: [2.6, 1.7, 1.1], speed: 1.25, deep: (-5.0, -3.2), off: (6.5, 12.0) },
    Sort { shape: TANG, size: (0.36, 0.42), many: (12, 24), room: [1.6, 1.1, 0.7], speed: 0.80, deep: (-6.4, -4.4), off: (4.8, 9.0) },
    Sort { shape: SAIL, size: (0.32, 0.38), many: (8, 18), room: [1.4, 1.0, 0.6], speed: 0.70, deep: (-6.6, -4.8), off: (4.4, 8.0) },
    Sort { shape: BUTTERFLY, size: (0.32, 0.38), many: (2, 5), room: [0.9, 0.7, 0.4], speed: 0.45, deep: (-7.2, -5.2), off: (3.8, 6.5) },
    Sort { shape: IDOL, size: (0.38, 0.46), many: (2, 7), room: [1.1, 0.8, 0.5], speed: 0.50, deep: (-7.0, -5.0), off: (3.8, 6.5) },
    Sort { shape: ANGEL, size: (0.52, 0.66), many: (1, 2), room: [0.8, 0.6, 0.3], speed: 0.45, deep: (-7.0, -5.0), off: (3.8, 6.0) },
    Sort { shape: PARROT, size: (0.70, 0.92), many: (1, 4), room: [1.3, 0.9, 0.5], speed: 0.70, deep: (-6.8, -4.8), off: (4.2, 8.0) },
    Sort { shape: GROUPER, size: (0.66, 0.84), many: (1, 1), room: [0.0; 3], speed: 0.40, deep: (-7.6, -6.0), off: (4.2, 6.5) },
    Sort { shape: CHROMIS, size: (0.20, 0.25), many: (40, 80), room: [2.2, 1.4, 0.8], speed: 0.95, deep: (-6.0, -3.6), off: (5.0, 10.0) },
    Sort { shape: ANTHIAS, size: (0.22, 0.27), many: (30, 60), room: [2.0, 1.2, 0.8], speed: 0.85, deep: (-6.4, -4.0), off: (5.0, 9.0) },
    Sort { shape: JELLY, size: (0.60, 1.05), many: (2, 5), room: [2.7, 2.6, 1.3], speed: 0.16, deep: (-7.4, -6.4), off: (4.2, 7.5) },
    Sort { shape: SQUID, size: (0.62, 0.80), many: (4, 9), room: [1.5, 1.3, 0.35], speed: 0.48, deep: (-6.6, -4.8), off: (4.6, 7.5) },
];

/// A visitor on its way: it comes from `from`, turns by `by` and leaves
/// toward `to`.
struct Guest {
    sort: usize,
    many: usize,
    size: f32,
    seed: u32,
    way: [V3; 3],
    since: f32,
    takes: f32,
    /// Squid each swim for themselves.
    squid: Option<School>,
}

pub(super) struct Guests {
    dice: Dice,
    shoals: Shoals,
    octopuses: Octopuses,
    morays: Morays,
    crabs: Crabs,
    /// Those that stay where they are: which they are, their place and turn,
    /// and their size and number.
    stay: Vec<(usize, [f32; 4], [f32; 2])>,
    here: Vec<Guest>,
    /// Until somebody comes again.
    next: f32,
}

/// The widest a window sees, a side, at a distance of 1.
const WIDE: f32 = 1.32;

/// A curve from the first point to the last that leans toward the middle
/// one: where one is on it, and which way it goes there.
fn along(way: &[V3; 3], t: f32) -> (V3, V3) {
    let [a, b, c] = *way;
    let (ab, bc) = (sub(b, a), sub(c, b));
    let at = add(add(a, times(ab, 2.0 * t)), times(sub(bc, ab), t * t));
    (at, add(ab, times(sub(bc, ab), t)))
}

impl Guests {
    pub(super) fn new(ground: Ground) -> Self {
        let mut stay = Vec::new();
        let mut dice = Dice::new(77);
        for ([x, y], many, wide) in GARDENS {
            for _ in 0..many {
                let (x, y) = (x + dice.about(wide), y + dice.about(wide));
                stay.push((GARDEN, [x, y, bed(x, y), 2.7 + dice.about(0.35)], [dice.between(0.62, 0.95), dice.roll() * 0.98]));
            }
        }
        let mut all = Self { dice: Dice::new(20), shoals: Shoals::new(&HOMES), morays: Morays::new(&ground), octopuses: Octopuses::new(ground), crabs: Crabs::new(), stay, here: Vec::new(), next: 5.0 };
        // Some are there from the start: at the sides, where they show.
        for (sort, way, since) in [
            (0, [[-14.0, 8.5, -3.8], [-3.0, 5.0, -2.6], [15.0, 14.0, -2.8]], 0.39),
            (3, [[13.0, 12.0, -4.6], [6.0, 9.5, -3.4], [-9.0, 30.0, -4.0]], 0.24),
            (1, [[-22.0, 16.0, -3.4], [0.0, 12.5, -2.5], [21.0, 19.0, -3.8]], 0.42),
            (13, [[9.0, 7.0, -7.4], [2.6, 5.6, -7.0], [0.4, 6.6, 1.2]], 0.16),
            (14, [[-11.0, 8.0, -5.2], [-2.0, 5.6, -5.0], [14.0, 9.0, -5.6]], 0.36),
        ] {
            let mut guest = all.guest(sort);
            guest.way = way;
            guest.takes = long(&way) / SORTS[sort].speed;
            guest.since = guest.takes * since;
            if sort == 14 {
                guest.squid = Some(School::new(&all.octopuses.ground, guest.seed, guest.many, guest.size, along(&way, since)));
            }
            if sort == 1 {
                guest.many = 1;
            }
            all.here.push(guest);
        }
        all
    }

    fn guest(&mut self, sort: usize) -> Guest {
        let s = &SORTS[sort];
        let dice = &mut self.dice;
        let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
        let off = dice.between(s.off.0, s.off.1);
        let size = dice.between(s.size.0, s.size.1);
        // Out of sight at a side, or so far off that the water hides it.
        let spread = s.room[0] + size * 1.5;
        // Not both: it would have to turn round amid the way.
        let afar = dice.roll();
        let mut out = |side: f32, afar: bool| {
            let deep = dice.between(s.deep.0, s.deep.1);
            if afar {
                [side * dice.between(0.0, 12.0), dice.between(38.0, 46.0), deep]
            } else {
                let y = off + dice.between(-1.5, 4.0);
                [side * (y * WIDE + spread + 0.5), y, deep]
            }
        };
        let (from, to) = (out(side, afar < 0.25), out(-side, afar > 0.75));
        let mut mid = [dice.about(3.5), off, dice.between(s.deep.0, s.deep.1)];
        let mut way = [from, mid, to];
        if s.shape == JELLY {
            // They only drift, so they are not sent across: in from a side
            // and up, until they are out of sight above.
            mid = [side * dice.between(0.30, 0.75) * off, off, dice.between(-7.0, -6.0)];
            way = [[side * ((off + 1.0) * WIDE + spread + 0.5), off + 1.0, from[2]], mid, [mid[0] * dice.between(0.1, 0.8), off + 1.0, 1.2]];
        }
        let many = (s.many.0 + (dice.roll() * (s.many.1 - s.many.0 + 1) as f32) as usize).min(s.many.1);
        let seed = (dice.roll() * 1e6) as u32;
        let squid = (s.shape == SQUID).then(|| School::new(&self.octopuses.ground, seed, many, size, along(&way, 0.0)));
        Guest { sort, many, size, seed, way, since: 0.0, takes: long(&way) / s.speed, squid }
    }

    pub(super) fn go_on(&mut self, secs: f32) {
        self.shoals.go_on(&HOMES, secs);
        self.octopuses.go_on(secs);
        self.morays.go_on(&self.octopuses.ground, secs);
        self.crabs.go_on(&self.octopuses.ground, secs);
        for guest in &mut self.here {
            let Some(school) = &mut guest.squid else {
                guest.since += secs;
                continue;
            };
            // They stop and go, and so does where they are on their way.
            let (way, takes) = (guest.way, guest.takes);
            school.go_on(&self.octopuses.ground, secs, &mut guest.since, |since| along(&way, since / takes));
        }
        self.here.retain(|g| g.since < g.takes);
        self.next -= secs;
        if self.next <= 0.0 {
            self.next = self.dice.between(5.0, 15.0);
            let sort = (self.dice.roll() * SORTS.len() as f32) as usize % SORTS.len();
            // One of a sort at a time, and never a crowd.
            if self.here.len() < 5 && self.here.iter().all(|g| g.sort != sort) {
                let guest = self.guest(sort);
                self.here.push(guest);
            }
        }
    }

    /// Where all of them are at `secs`, two rows of fours: the place and the
    /// turn, then the size, a beat of its own, how steeply it goes and a
    /// number of its own below 1, to which a whole one adds how it is bent. Also which of the places are which shape's.
    pub(super) fn places(&self, secs: f32, into: &mut Vec<f32>) -> [(i32, i32); SHAPES] {
        into.clear();
        into.resize(ROW * 2 * 4, 0.0);
        let mut table = Fours { values: into, row: ROW };
        let octopuses: Vec<_> = (0..octopus::MANY).map(|n| self.octopuses.put(n, &mut table, ROW - (n + 1) * octopus::SPAN)).collect();
        let morays: Vec<_> = (0..morays::MANY).map(|n| self.morays.put(n, &mut table, SOFT - (n + 1) * morays::SPAN)).collect();
        let crabs: Vec<_> = (0..crabs::MANY).map(|n| self.crabs.put(n, &mut table, HARD - (n + 1) * crabs::SPAN)).collect();
        let mut count = 0;
        let mut put = |at: V3, turn: f32, size: f32, beat: f32, steep: f32, own: f32| {
            if count < LAST {
                into[4 * count..4 * count + 4].copy_from_slice(&[at[0], at[1], at[2], turn]);
                into[4 * (ROW + count)..4 * (ROW + count) + 4].copy_from_slice(&[size, beat, steep, own]);
                count += 1;
            }
            count as i32
        };
        let mut runs = [(0, 0); SHAPES];
        let mut last = 0;
        for (shape, run) in runs.iter_mut().enumerate() {
            let first = last;
            for fish in self.shoals.fish.iter().filter(|f| HOMES[f.home].shape == shape) {
                let (at, turn) = self.shoals.now(fish);
                // The bend shares a number with one that stays below 1.
                let own = fish.own[1].min(0.99) + (fish.bend() * 100.0).round();
                last = put(at, turn, fish.size, fish.own[0] * TAU, fish.steep, own);
            }
            for (_, at, how) in self.stay.iter().filter(|s| s.0 == shape) {
                last = put([at[0], at[1], at[2]], at[3], how[0], 9.0 * how[1] + 0.7 * at[0], 0.0, how[1]);
            }
            let long = match shape {
                OCTOPUS => &octopuses[..],
                MORAY => &morays,
                CRAB => &crabs,
                _ => &[],
            };
            for [at, how] in long {
                last = put([at[0], at[1], at[2]], at[3], how[0], how[1], how[2], how[3]);
            }
            for guest in self.here.iter().filter(|g| SORTS[g.sort].shape == shape) {
                let sort = &SORTS[guest.sort];
                if let Some(school) = &guest.squid {
                    school.places(|at, turn, size, beat, steep, own| last = put(at, turn, size, beat, steep, own));
                    continue;
                }
                let mut dice = Dice::new(guest.seed);
                for k in 0..guest.many {
                    let own = dice.roll() * TAU;
                    let (lag, lead) = (dice.about(1.0), if k == 0 { 0.0 } else { 1.0 });
                    let t = (guest.since / guest.takes).clamp(0.0, 1.0);
                    let (at, way) = along(&guest.way, t);
                    let far = (way[0] * way[0] + way[1] * way[1]).sqrt().max(1e-3);
                    let turn = way[1].atan2(way[0]);
                    let ahead = [way[0] / far, way[1] / far];
                    // A school breathes, and each in it has its place.
                    let wide = 1.0 + 0.16 * (secs * 0.45 + own * 0.2).sin();
                    let (x, y) = (lag * sort.room[0] * lead, dice.about(1.0) * sort.room[1] * wide * lead);
                    let z = dice.about(1.0) * sort.room[2] * wide * lead + 0.10 * (secs * 0.8 + own).sin() * lead;
                    let place = [at[0] + ahead[0] * x - ahead[1] * y, at[1] + ahead[1] * x + ahead[0] * y, at[2] + z];
                    let turn = turn + 0.12 * (secs * 0.6 + own).sin() * lead;
                    let size = guest.size * mix(1.0, dice.between(0.8, 1.15), lead);
                    let steep = if shape == JELLY {
                        // It swims with its top ahead, and rather up than on.
                        0.12 * (secs * 0.2 + own).sin() - 0.6 * far.atan2(way[2].max(0.05))
                    } else {
                        way[2].atan2(far)
                    };
                    let mark = (own * 7.0).fract();
                    // Of the jellyfish every other one is white, and those
                    // between are pink.
                    let mark = if shape == JELLY { 0.36 * mark + 0.62 * (k % 2) as f32 } else { mark };
                    last = put(place, turn, size, own, steep, mark);
                }
            }
            *run = (first, last - first);
        }
        runs
    }

    /// What rays meet in place of the octopuses and the morays: pipes that
    /// are of the one or the other, and balls, which have the last number.
    pub(super) fn stand_ins(&self, mut put: impl FnMut(usize, [f32; 12])) {
        self.octopuses.stand_ins(|ball, stands| put(if ball { SHAPES } else { OCTOPUS }, stands));
        self.morays.stand_ins(|stands| put(MORAY, stands));
    }
}

fn long(way: &[V3; 3]) -> f32 {
    let mut sum = 0.0;
    let mut was = way[0];
    for i in 1..=20 {
        let (at, _) = along(way, i as f32 / 20.0);
        let d = sub(at, was);
        sum += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        was = at;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::super::shoal::nimble;
    use super::*;

    fn bare() -> Guests {
        Guests::new(Ground::new(bed, std::iter::empty()))
    }

    #[test]
    fn visitors_come_and_go() {
        let mut guests = bare();
        let mut seen = [false; SORTS.len()];
        let mut fours = Vec::new();
        let mut crowds = Vec::new();
        for n in 0..40_000 {
            guests.go_on(0.1);
            guests.here.iter().for_each(|g| seen[g.sort] = true);
            if n % 100 == 0 {
                let runs = guests.places(n as f32 * 0.1, &mut fours);
                let all: i32 = runs.iter().map(|r| r.1).sum();
                assert!((all as usize) < LAST, "{all}");
                assert!(fours.iter().all(|v| v.is_finite()));
                // None gets out of the water.
                assert!((0..all as usize).all(|k| fours[4 * k + 2] < 3.5));
                crowds.push(guests.here.len());
            }
        }
        assert!(seen.iter().all(|s| *s), "{seen:?}");
        assert!(crowds.contains(&1) && crowds.iter().any(|c| *c >= 3));
    }

    #[test]
    fn nobody_turns_up_in_plain_sight() {
        let mut guests = bare();
        for n in 0..300 {
            let guest = guests.guest(n % SORTS.len());
            for end in [guest.way[0], guest.way[2]] {
                let hidden = end[0].abs() > end[1] * WIDE || end[1] > 37.0 || !(-10.5..0.5).contains(&end[2]);
                assert!(hidden, "{end:?}");
            }
        }
    }
    /// The way from one direction to another, whichever is the shorter.
    fn between(a: f32, b: f32) -> f32 {
        let d = (b - a).rem_euclid(TAU);
        d.min(TAU - d)
    }

    #[test]
    fn who_lives_there_swims_round_and_stays_at_home() {
        let mut shoals = Shoals::new(&HOMES);
        let by = 1.0 / 60.0;
        for _ in 0..60 * 200 {
            let was: Vec<_> = shoals.fish.iter().map(|f| shoals.now(f)).collect();
            shoals.go_on(&HOMES, by);
            for (fish, (at, turn)) in shoals.fish.iter().zip(was) {
                let (home, (to, now)) = (&HOMES[fish.home], shoals.now(fish));
                assert!(between(turn, now) / by < 1.4 * nimble(fish.size), "{} {turn} {now}", fish.home);
                assert!(sub(to, at).iter().all(|d| d.abs() / by < 1.2), "{} {at:?} {to:?}", fish.home);
                assert!((0..3).all(|c| (to[c] - home.at[c]).abs() < 1.35 * home.room[c] + 0.12), "{} {to:?}", fish.home);
            }
        }
    }

    #[test]
    fn a_visitor_takes_its_time_to_turn() {
        let mut guests = bare();
        for n in 0..600 {
            let guest = guests.guest(n % SORTS.len());
            let turns = |t: f32| along(&guest.way, t).1;
            let by = guest.takes / 400.0;
            for k in 0..400 {
                let (a, b) = (turns(k as f32 / 400.0), turns((k + 1) as f32 / 400.0));
                let quick = between(a[1].atan2(a[0]), b[1].atan2(b[0])) / by;
                assert!(quick < 0.6, "{} {quick} {:?}", guest.sort, guest.way);
            }
        }
    }
}
