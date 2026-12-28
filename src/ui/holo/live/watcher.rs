//! How the owl sits on its bough. It hardly moves but for its head, and that
//! it turns farther and faster than any other bird: quickly round to what it
//! has heard, and then not at all for a long while. What it wants to know the
//! distance of it looks at from here and from there, with its head going round
//! and its eyes on it. All of it is worked out moment by moment.

use std::f32::consts::TAU;

use super::gait::{Eased, Foot, Track, D};
use super::joints::{turned, Held, HOLDS};
use super::perches::Spot;
use super::shape::{add, mix, noise, step, times, Dice, V3};
use super::wings::SHUT;

/// How upright it sits.
pub(super) const PITCH: f32 = 1.10;
/// How far it turns its head at most.
const ROUND: f32 = 2.25;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Watches,
    /// Something down there: where it is from its head, and which way round
    /// its head goes to see how far off.
    Minds(f32, f32),
    Dozes,
    /// On which side, and whether behind its wing or on its breast.
    Preens(f32, bool),
    /// All its feathers go up, are shaken, and lie down again.
    Rouses,
    /// One foot is let go and set down again.
    Treads(usize),
    /// It is about to leave.
    Ends,
}

struct Owl {
    dice: Dice,
    seed: u32,
    t: f32,
    does: Does,
    /// Since when, and until when.
    since: f32,
    until: f32,
    next: f32,
    looks: [Eased; 3],
    looks_to: V3,
    quick: f32,
    reach: [Eased; 3],
    reach_to: V3,
    /// How far it leans ahead, on which foot it stands, how far its body
    /// follows its head, how far its feathers are up and its tail is spread.
    lean: Eased,
    sway: Eased,
    yaw: Eased,
    fluff: Eased,
    tail: Eased,
    /// How far its eyes are shut, and when it blinks next.
    lids: Eased,
    blinks: f32,
    feet: [Foot; 2],
}

impl Owl {
    fn starts(&mut self, does: Does, long: f32) {
        (self.does, self.since, self.until, self.next) = (does, self.t, self.t + long, self.t);
        (self.reach_to, self.quick) = ([0.0; 3], 9.0);
        match does {
            Does::Watches => self.turns(),
            Does::Dozes => {
                self.looks_to = [0.25 * self.looks_to[0].clamp(-1.0, 1.0), -0.10, self.dice.about(0.06)];
                self.quick = 1.6;
            }
            Does::Minds(way, _) => {
                self.looks_to = [way, self.dice.between(-0.55, -0.25), 0.0];
                self.quick = 13.0;
            }
            Does::Preens(side, wing) => {
                (self.looks_to, self.reach_to) = if wing { ([1.72 * side, -0.66, 0.20 * side], [-0.016, 0.026 * side, -0.016]) } else { ([0.42 * side, -1.02, 0.10 * side], [0.012, 0.010 * side, -0.030]) };
                self.quick = 4.2;
            }
            Does::Rouses | Does::Ends => {
                self.looks_to = [0.35 * self.looks_to[0], -0.04, 0.0];
                self.quick = 4.0;
            }
            Does::Treads(foot) => {
                let side = if foot == 0 { 1.0 } else { -1.0 };
                self.looks_to = [0.5 * side, -0.60, 0.0];
                self.quick = 7.0;
            }
        }
    }

    /// Its head goes round to something else. Mostly that is quick, and now
    /// and then it follows what moves there.
    fn turns(&mut self) {
        let was = self.looks_to[0];
        let to = if self.dice.roll() < 0.36 {
            // Far round, and rather to the other side.
            self.dice.between(0.9, ROUND) * if self.dice.roll() < 0.72 { 1.0 } else { -1.0 } * if was < 0.0 { 1.0 } else { -1.0 }
        } else {
            (0.62 * was + self.dice.about(0.85)).clamp(-ROUND, ROUND)
        };
        self.looks_to = [to, self.dice.between(-0.42, 0.10) * if self.dice.roll() < 0.6 { 1.0 } else { 0.4 }, 0.10 * self.dice.about(1.0)];
        let far = (to - was).abs();
        self.quick = if self.dice.roll() < 0.16 { self.dice.between(1.8, 3.2) } else { mix(19.0, 10.5, step(0.2, 2.4, far)) * self.dice.between(0.85, 1.1) };
        // As it goes round it draws its head in a little.
        self.reach_to = [-0.004 * to.abs(), 0.005 * to, self.dice.between(-0.004, 0.006)];
        // It has a good look round where it has just come down.
        self.next = self.t + if self.t < 5.0 || self.dice.roll() < 0.30 { self.dice.between(0.6, 1.5) } else { self.dice.between(1.8, 7.5) };
        // It often shuts its eyes while all goes by.
        if far > 0.7 && self.dice.roll() < 0.6 {
            self.blinks = self.t + 0.03;
        }
    }

    /// What it does next.
    fn chooses(&mut self, ends: f32) {
        let left = ends - self.t;
        let luck = self.dice.roll();
        let calm = matches!(self.does, Does::Watches);
        let side = if self.dice.roll() < 0.5 { 1.0 } else { -1.0 };
        let (does, long) = match luck {
            _ if !calm => (Does::Watches, self.dice.between(5.0, 15.0)),
            v if v < 0.34 => (Does::Minds(self.dice.about(1.5), side), self.dice.between(3.8, 6.2)),
            v if v < 0.52 => (Does::Dozes, self.dice.between(7.0, 15.0)),
            v if v < 0.70 => (Does::Preens(side, self.dice.roll() < 0.6), self.dice.between(3.5, 6.5)),
            v if v < 0.84 => (Does::Treads(usize::from(side > 0.0)), 2.6),
            _ => (Does::Rouses, 3.4),
        };
        if self.t >= ends {
            self.starts(Does::Ends, f32::MAX);
        } else {
            self.starts(does, long.min(left.max(0.2)));
        }
    }

    fn moves(&mut self) {
        let since = self.t - self.since;
        let left = self.until - self.t;
        let (mut looks, mut reach, mut quick) = (self.looks_to, self.reach_to, 7.0);
        let (mut lean, mut sway, mut fluff, mut tail, mut lids) = (0.0, 0.25 * (noise(self.t * 0.11, 0.5, self.seed) - 0.5), 0.0, 0.0, 0.0);
        match self.does {
            Does::Watches => {
                if self.t >= self.next {
                    self.turns();
                    looks = self.looks_to;
                }
            }
            Does::Minds(way, round) => {
                // It leans out to it, and its head goes round once or twice
                // while its eyes stay where they are.
                let much = step(0.5, 0.9, since) * step(0.3, 1.0, left);
                let turn = round * TAU * (since - 0.5) / 1.35;
                let circle = [0.0, 0.030 * turn.sin(), 0.017 * (1.0 - turn.cos())];
                reach = add([0.014, 0.0, 0.004], times(circle, much));
                reach = turned(reach, way);
                looks[2] = -1.6 * 0.030 * turn.sin() * much;
                (lean, quick) = (0.16, 14.0);
            }
            Does::Dozes => {
                // Its head sinks between its shoulders, and its eyes shut bit
                // by bit until something wakes it.
                let deep = step(0.5, 4.0, since) * step(0.0, 0.25, left);
                lids = deep * (0.62 + 0.36 * step(-0.2, 0.5, (0.9 * since).sin()));
                reach = [-0.004, 0.0, -0.010 * deep];
                fluff = 0.40 * deep;
                quick = 2.0;
            }
            Does::Preens(..) => {
                let busy = step(0.8, 1.2, since) * step(0.5, 0.9, left);
                let nibbles = busy * step(-0.3, 0.3, (2.1 * since).sin());
                looks[1] += 0.055 * nibbles * (TAU * 5.5 * since).sin();
                looks[0] += 0.10 * busy * (1.3 * since).sin();
                reach[2] -= 0.006 * busy * (0.5 + 0.5 * (1.7 * since).sin());
                (fluff, lids, quick) = (0.45 * busy, 0.55 * busy, 5.0);
                if left < 0.7 {
                    (looks, reach) = ([0.4 * looks[0], -0.10, 0.0], [0.0; 3]);
                }
            }
            Does::Rouses => {
                fluff = step(0.0, 0.4, since) * step(2.0, 1.5, since);
                lids = 0.8 * step(0.4, 0.6, since) * step(1.7, 1.5, since);
                tail = fluff;
            }
            Does::Treads(foot) => {
                let side = if foot == 0 { 1.0 } else { -1.0 };
                sway = -1.1 * side * step(0.1, 0.5, since) * step(1.9, 1.4, since);
                lean = 0.05;
            }
            Does::Ends => {}
        }
        for (k, to) in self.looks.iter_mut().zip(looks) {
            k.to(to, self.quick.max(if matches!(self.does, Does::Preens(..)) && since > 1.2 { 26.0 } else { 0.0 }));
        }
        self.reach.iter_mut().zip(reach).for_each(|(k, to)| k.to(to, quick));
        self.lean.to(lean, 2.6);
        self.sway.to(sway, 5.0);
        // Its body goes a little way with its head, and later.
        self.yaw.to(0.07 * looks[0], 2.4);
        self.fluff.to(fluff, if fluff > self.fluff.is { 6.0 } else { 2.4 });
        self.tail.to(tail, 5.0);
        if self.t >= self.blinks + 0.10 {
            self.blinks = self.t + self.dice.between(2.5, 8.5);
        }
        let shut = f32::from(self.t >= self.blinks);
        self.lids.to(if shut > 0.0 { 1.12 } else { lids }, if shut > 0.0 { 45.0 } else if self.does == Does::Dozes && left > 0.25 { 5.0 } else { 24.0 });
    }

    /// How it holds itself then.
    fn held(&self, spot: &Spot, high: f32) -> Held {
        let [looks, reach] = [&self.looks, &self.reach].map(|k| k.map(|v| v.is));
        // It shakes itself while its feathers are up.
        let since = self.t - self.since;
        let shakes = if self.does == Does::Rouses { step(0.55, 0.75, since) * step(1.6, 1.2, since) * (TAU * 7.0 * since).sin() } else { 0.0 };
        let breath = (self.t * 2.1).sin();
        let sway = self.sway.is;
        let lies = [spot.lies[0], spot.lies[1], 0.0];
        let at = add(add(spot.at, [0.0, 0.0, high + 0.0010 * breath - 0.004 * sway * sway]), times(lies, 0.017 * sway));
        // Leaning ahead it keeps over its feet.
        let at = add(at, turned([-0.020 * self.lean.is, 0.0, 0.0], spot.yaw));
        let feet = self.feet.map(|f| {
            let ([x, y], up) = f.at(self.t);
            [x, y, spot.at[2] + 0.008 + up]
        });
        Held {
            at,
            yaw: spot.yaw + self.yaw.is,
            pitch: PITCH - self.lean.is - 0.02 * looks[0].abs(),
            roll: 0.045 * sway + 0.040 * shakes,
            reach: add(reach, [0.0, 0.0, 0.0008 * breath]),
            looks: [looks[0] - self.yaw.is, looks[1], looks[2] + 0.13 * shakes],
            feet,
            tail: [0.05 + 0.04 * self.tail.is, 1.0 + 0.16 * self.tail.is + 0.05 * shakes],
            wings: SHUT,
            fluff: self.fluff.is + 0.03 * breath,
            crest: self.lids.is.clamp(0.0, 1.0),
            ..Held::default()
        }
    }
}

/// What it does at a place from when it has come down until it leaves.
pub(super) fn about(spot: &Spot, feet: [V3; 2], high: f32, long: f32, seed: u32) -> Track<HOLDS> {
    const EVERY: usize = 2;
    let here = |p: V3| Foot { from: [p[0], p[1]], to: [p[0], p[1]], lifts: 0.0, lands: 1e-3, high: 0.0 };
    let still = Eased::new(0.0);
    let mut dice = Dice::new(seed);
    let blinks = dice.between(0.5, 1.2);
    let mut owl = Owl {
        dice,
        seed,
        t: 0.0,
        does: Does::Watches,
        since: 0.0,
        until: 5.0,
        next: 1.1,
        looks: [still, Eased::new(-0.05), still],
        looks_to: [0.0, -0.05, 0.0],
        quick: 8.0,
        reach: [still; 3],
        reach_to: [0.0; 3],
        lean: still,
        sway: still,
        yaw: still,
        fluff: still,
        tail: still,
        lids: still,
        blinks,
        feet: feet.map(here),
    };
    // It has done with everything before it leaves.
    let ends = (long - 3.6).max(0.0);
    let mut all = Vec::with_capacity((long / D) as usize / EVERY + 3);
    let mut roused = false;
    for n in 0..=(long / D) as usize + 2 * EVERY {
        owl.t = n as f32 * D;
        if owl.t >= owl.until && owl.does != Does::Ends || owl.t >= ends && owl.does == Does::Watches {
            if !roused && owl.t < ends - 4.0 {
                // First of all it puts its feathers in order.
                roused = true;
                owl.starts(Does::Rouses, 3.4);
            } else {
                owl.chooses(ends);
            }
            if let Does::Treads(foot) = owl.does {
                let by = owl.dice.about(0.007);
                let home = add(feet[foot], times(spot.lies, by));
                let was = owl.feet[foot].at(owl.t).0;
                owl.feet[foot] = Foot { from: was, to: [home[0], home[1]], lifts: owl.t + 0.55, lands: owl.t + 1.25, high: 0.020 };
            }
        }
        owl.moves();
        if n % EVERY == 0 {
            all.push(owl.held(spot, high).all());
        }
    }
    Track { rate: 1.0 / (D * EVERY as f32), all }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::super::perches::On;
    use super::*;

    fn sat() -> Vec<Vec<Held>> {
        let spot = Spot { at: [1.0, 6.0, 5.0], yaw: 0.7, on: On::Bough, lies: [-0.64, 0.76, 0.0] };
        (1..9).map(|seed| about(&spot, [[1.0, 6.0, 5.0], [1.05, 5.95, 5.0]], 0.128, 80.0, seed * 77).all.iter().map(Held::of).collect()).collect()
    }

    #[test]
    fn its_head_turns_fast_and_far_and_then_holds_still() {
        for all in sat() {
            let rates: Vec<f32> = all.windows(2).map(|w| ((w[1].yaw + w[1].looks[0]) - (w[0].yaw + w[0].looks[0])).abs() * 60.0).collect();
            let still = rates.iter().filter(|r| **r < 0.05).count() as f32 / rates.len() as f32;
            assert!(rates.iter().all(|r| *r < 16.0) && rates.iter().any(|r| *r > 3.0), "{:?}", rates.iter().copied().fold(0.0, f32::max));
            assert!(still > 0.45, "still {still}");
            let far = all.iter().map(|h| h.looks[0].abs()).fold(0.0, f32::max);
            assert!((1.0..PI * 0.80).contains(&far), "{far}");
        }
    }

    #[test]
    fn it_blinks_and_is_awake_as_it_leaves() {
        for all in sat() {
            let shut = all.windows(2).filter(|w| w[0].crest < 0.9 && w[1].crest >= 0.9).count();
            assert!((6..45).contains(&shut), "{shut}");
            let last = all[all.len() - 1];
            assert!(last.fluff < 0.12 && last.looks[2].abs() < 0.1 && last.reach.iter().all(|v| v.abs() < 0.004), "{last:?}");
        }
    }

    #[test]
    fn its_feet_have_hold_but_for_a_step() {
        for all in sat() {
            for w in all.windows(2) {
                let went = [0, 1].map(|n| (0..3).map(|c| (w[1].feet[n][c] - w[0].feet[n][c]).abs()).sum::<f32>());
                assert!(went[0].min(went[1]) == 0.0 && went[0].max(went[1]) < 0.004, "{went:?}");
            }
        }
    }
}
