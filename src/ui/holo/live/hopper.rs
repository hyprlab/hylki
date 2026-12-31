//! How a cardinal goes about on the snow. It is worked out moment by moment:
//! its legs bend and throw it off, it flies as anything thrown does, and what
//! speed is left when it comes down goes into its legs again, or into the
//! next hop. No two hops are alike, its feet are never quite in step, and its
//! head is carried more evenly than the rest.

use std::f32::consts::PI;

use super::birds::{frame, Kind};
use super::gait::{bearing, Eased, Foot, Others, Track, D, ROOM};
use super::joints::{turned, Held, HOLDS};
use super::lawn::Lawn;
use super::perches::Spot;
use super::shape::{mix, noise, step, sub, Dice, V3};
use super::wings::{NUMBERS, SHUT};

/// How many moments are worked out for each that is kept: a leg throws it off
/// in little more than a twentieth of a second.
const FINE: usize = 2;
const FALLS: f32 = 9.81;

/// Its head over its feet as it looks about, as it goes, as it looks for
/// seeds and as it works on one: ahead and up.
const ALERT: [f32; 2] = [0.038, 0.102];
const GOES: [f32; 2] = [0.043, 0.099];
const SEEKS: [f32; 2] = [0.054, 0.060];
const HUSKS: [f32; 2] = [0.043, 0.091];
/// How upright it is as it does those.
const PITCH: f32 = 0.40;
const FEEDS: f32 = -0.16;
/// Where the tip of its bill is from the middle of its head.
const BILL: [f32; 2] = [0.0250, -0.0073];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Looks,
    /// It has seen or heard something, and stands tall.
    Minds,
    Goes([f32; 2]),
    Feeds,
}

/// What it is at with the seed before it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seed {
    Seeks,
    Pecks,
    Husks,
}

/// One hop: which way, how fast it is off, ahead and up, how far it turns and
/// how much its front goes up with it.
#[derive(Clone, Copy, Debug)]
struct Hop {
    way: f32,
    speed: f32,
    rises: f32,
    turn: f32,
    tips: f32,
}

/// Where in a hop it is.
#[derive(Clone, Copy, Debug)]
enum Leg {
    Stands,
    /// It goes down for it, until then.
    Bends(f32, Hop),
    /// Its legs throw it off: since when, for how long, and from where and
    /// how fast to where and how fast.
    Throws(f32, f32, [[f32; 4]; 3], Hop),
    /// Until when.
    Flies(f32, Hop),
}

/// A cardinal while all it does is worked out.
struct Cardinal<'a> {
    kind: Kind,
    lawn: &'a Lawn,
    others: &'a Others,
    dice: Dice,
    seed: u32,
    home: [f32; 2],
    t: f32,
    /// What it does, and until when.
    does: Does,
    /// Where it goes on to, if that is only a corner on its way: the last
    /// place first.
    then: Vec<[f32; 2]>,
    until: f32,
    /// From when on it makes room for others.
    yields: f32,
    /// How lively it is just now.
    mood: f32,
    leg: Leg,
    /// When it came down last.
    down: f32,
    /// The middle of its body, that over the snow, and where it stands.
    at: [Eased; 2],
    up: Eased,
    stands: [f32; 2],
    facing: f32,
    yaw: Eased,
    pitch: Eased,
    roll: Eased,
    lift: f32,
    feet: [Foot; 2],
    limp: Eased,
    /// Its head from the middle of its body, ahead, aside and over the snow,
    /// where that should be, and how soon.
    head: [Eased; 3],
    head_to: V3,
    looks: [Eased; 3],
    looks_to: V3,
    quick: f32,
    /// When it does the next thing, and how many are left.
    next: f32,
    many: u32,
    bit: Seed,
    tail: Eased,
    crest: Eased,
    /// Until when it flicks its tail or its wings, and how much.
    flicks: [(f32, f32); 2],
    folds: Eased,
}

impl Cardinal<'_> {
    fn is_up(&self) -> bool {
        !matches!(self.leg, Leg::Stands)
    }

    /// Where something is that is so far off, that way.
    fn off(&self, way: f32, far: f32) -> [f32; 2] {
        [self.stands[0] + far * way.cos(), self.stands[1] + far * way.sin()]
    }

    fn is_crowded(&self) -> bool {
        self.others.come_near(self.stands, ROOM, (self.t, self.t + 0.8))
    }

    /// How it gets somewhere near by, rather ahead of it.
    fn somewhere(&mut self) -> Option<Vec<[f32; 2]>> {
        (0..26).find_map(|n| {
            let wide = if n < 12 { 1.1 } else { PI };
            let (way, far) = (self.facing + self.dice.about(wide), self.dice.between(0.10, 0.70));
            let to = self.off(way, far);
            let keeps = (to[0] - self.home[0]).hypot(to[1] - self.home[1]) < 0.75;
            (keeps && !self.others.come_near(to, 1.3 * ROOM, (self.t, self.t + 6.0))).then(|| self.lawn.way(self.stands, to, 0.05)).flatten()
        })
    }

    /// What it does next.
    fn chooses(&mut self, ends: f32) {
        let luck = self.dice.roll();
        // It seldom does the same again, and mostly feeds where it went to.
        let (goes, feeds) = match self.does {
            Does::Looks => (0.52, 0.36),
            Does::Minds => (0.55, 0.10),
            Does::Goes(_) => (0.10, 0.52),
            Does::Feeds => (0.50, 0.0),
        };
        // It makes room for one that comes near, or waits for that.
        self.yields = self.t + 1.0;
        let goes = if self.is_crowded() { 1.0 } else { goes };
        self.until = self.t + self.dice.between(0.9, 3.6);
        self.next = self.t + self.dice.between(0.03, 0.30);
        self.mood = (0.55 * self.mood + 0.45 * self.dice.roll()).clamp(0.0, 1.0);
        if self.t >= ends {
            (self.does, self.until) = (Does::Looks, f32::MAX);
        } else if luck < goes {
            self.does = Does::Looks;
            self.then = self.somewhere().unwrap_or_default();
            if let Some(to) = self.then.pop() {
                (self.does, self.until, self.many) = (Does::Goes(to), f32::MAX, 14);
                self.mood = (0.4 * self.mood + 0.75 * self.dice.roll()).min(1.0);
                self.next = self.t + self.dice.between(0.0, 0.25);
            }
        } else if luck < goes + feeds {
            (self.does, self.until, self.bit) = (Does::Feeds, f32::MAX, Seed::Seeks);
            self.many = 2 + (self.dice.roll() * 6.0) as u32;
            self.seeks();
            self.next = self.t + self.dice.between(0.25, 0.50);
        } else if luck > 0.93 {
            (self.does, self.until) = (Does::Minds, self.t + self.dice.between(0.8, 2.2));
        } else {
            self.does = Does::Looks;
        }
    }

    /// Bent down, with an eye on the snow before it.
    fn seeks(&mut self) {
        let aside = self.dice.about(0.018);
        self.bit = Seed::Seeks;
        self.head_to = [SEEKS[0] + self.dice.about(0.007), aside, SEEKS[1] + self.dice.between(-0.004, 0.014)];
        self.looks_to = [self.facing + 9.0 * aside + self.dice.about(0.30), -0.50 + self.dice.about(0.14), self.dice.about(0.22)];
        self.quick = self.dice.between(15.0, 21.0);
    }

    /// Off with it: so far, that way, and turned by so much as it goes.
    /// Whether there is room for that: it does not leap over what it could not
    /// walk through, but goes around.
    fn hops(&mut self, way: f32, long: f32, turn: f32) -> bool {
        if !self.lawn.is_open(self.stands, self.off(way, long), 0.045) {
            return false;
        }
        // The farther the longer it is in the air, but now flat and now high.
        let air = (0.066 + 0.68 * long + 0.018 * turn.abs()) * self.dice.between(0.80, 1.28);
        let air = air.min(0.185);
        let hop = Hop { way, speed: long / (air + 0.050), rises: 0.5 * FALLS * air, turn, tips: self.dice.about(0.13) };
        // Out of the last one it goes right on into this one.
        let bends = if self.t - self.down < 0.12 { 0.0 } else { self.dice.between(0.045, 0.105) };
        self.leg = Leg::Bends(self.t + bends, hop);
        true
    }

    /// The next hop on its way there, if there is one.
    fn goes_on(&mut self, to: [f32; 2], ends: f32) {
        let far = |to: [f32; 2]| (to[0] - self.stands[0]).hypot(to[1] - self.stands[1]);
        // Round a corner, and on.
        let on = (far(to) < 0.05).then(|| self.then.pop()).flatten();
        let to = on.unwrap_or(to);
        self.does = Does::Goes(to);
        let left = far(to);
        if left < 0.045 || self.many == 0 || self.t > ends {
            self.until = self.t;
            return;
        }
        self.many -= 1;
        let off = bearing(self.facing, (to[1] - self.stands[1]).atan2(to[0] - self.stands[0]));
        // It does not go for it like a string, nor quite the way it faces.
        let most = self.dice.between(0.40, 1.05);
        let turn = (off * self.dice.between(0.65, 1.0) + self.dice.about(0.34) * step(0.06, 0.25, left)).clamp(-most, most);
        let way = self.facing + turn + self.dice.about(0.24) + 0.3 * (off - turn);
        // Now and then a mere skip comes between.
        let skips = if self.dice.roll() < 0.18 { 0.45 } else { 1.0 };
        let long = skips * mix(0.055, 0.145, self.mood) * self.dice.between(0.60, 1.40) * (1.0 - 0.50 * step(0.3, 0.9, turn.abs()));
        let long = if left < 1.5 * long { left } else { long }.clamp(0.024, 0.185);
        let shies = |by: f32| self.facing + off + by;
        let ways = [(way, long), (way, 0.5 * long), (shies(0.0), 0.7 * long), (shies(0.5), 0.6 * long), (shies(-0.5), 0.6 * long)];
        if !ways.into_iter().any(|(way, long)| self.hops(way, long, turn)) {
            self.until = self.t;
            return;
        }
        // It looks where it goes, or over there.
        let glance = if self.dice.roll() < 0.2 { self.dice.about(0.8) } else { self.dice.about(0.15) };
        self.looks_to = [self.facing + turn + 0.35 * (off - turn) + glance, self.dice.about(0.08) - 0.04, self.dice.about(0.10)];
        self.quick = self.dice.between(17.0, 26.0);
        self.head_to = [GOES[0], 0.0, GOES[1] + self.dice.about(0.004)];
    }

    /// What it does while it stands, one thing after the other.
    fn acts(&mut self, ends: f32) {
        if self.t < self.next {
            return;
        }
        match self.does {
            Does::Goes(to) => self.goes_on(to, ends),
            Does::Looks | Does::Minds => {
                let tall = f32::from(self.does == Does::Minds);
                // Mostly a little on from where it looked, now and then far.
                let was = bearing(self.facing, self.looks_to[0]);
                let wide = if self.dice.roll() < 0.28 { 1.45 } else { 0.50 };
                let to = (0.55 * was + self.dice.about(wide)).clamp(-1.6, 1.6);
                self.looks_to = [self.facing + to, self.dice.about(0.20) - 0.02 + 0.06 * tall, 0.12 * to + self.dice.about(0.20)];
                self.quick = (34.0 - 9.0 * (to - was).abs()).max(17.0) * self.dice.between(0.8, 1.1);
                self.head_to = [ALERT[0] - 0.005 * to.abs() - 0.003 * tall, 0.007 * to, ALERT[1] + self.dice.about(0.006) + 0.005 * tall];
                self.lift = self.dice.between(-0.004, 0.003) + 0.004 * tall;
                self.next = self.t + if self.dice.roll() < 0.42 { self.dice.between(0.13, 0.42) } else { self.dice.between(0.5, 1.9) };
                if self.dice.roll() < 0.16 + 0.25 * tall {
                    self.flicks[0] = (self.t + self.dice.between(0.05, 0.10), self.dice.between(0.12, 0.42));
                }
                if self.dice.roll() < 0.05 + 0.10 * tall {
                    self.flicks[1] = (self.t + self.dice.between(0.04, 0.07), self.dice.between(0.10, 0.18));
                }
                // What it wants to see better it hops round to.
                if self.t > 0.9 && self.t < ends && (to.abs() > 0.95 && self.dice.roll() < 0.55 || self.dice.roll() < 0.05) {
                    let turn = to * self.dice.between(0.45, 0.85);
                    let way = self.facing + turn + self.dice.about(0.9);
                    let long = self.dice.between(0.010, 0.045);
                    self.hops(way, long, turn);
                }
            }
            Does::Feeds => self.eats(ends),
        }
    }

    fn eats(&mut self, ends: f32) {
        match self.bit {
            Seed::Seeks if self.many == 0 || self.t > ends => self.until = self.t,
            Seed::Seeks => {
                self.bit = Seed::Pecks;
                let (far, tilt) = (0.078 + self.dice.about(0.012), -1.24 + self.dice.about(0.12));
                let aside = 0.8 * self.head_to[1] + self.dice.about(0.010);
                // Down until the tip of its bill is in the snow.
                let (s, c) = tilt.sin_cos();
                self.head_to = [far - BILL[0] * c + BILL[1] * s, aside, -BILL[0] * s - BILL[1] * c - 0.002];
                self.looks_to = [self.facing + aside / far, tilt, self.dice.about(0.14)];
                self.quick = self.dice.between(27.0, 36.0);
                self.next = self.t + self.dice.between(0.11, 0.17);
            }
            Seed::Pecks if self.dice.roll() < 0.48 => {
                // Not that one: a little aside of it.
                self.seeks();
                self.next = self.t + self.dice.between(0.10, 0.34);
            }
            Seed::Pecks => {
                // It has one, and holds its head up to work on the husk.
                self.bit = Seed::Husks;
                self.many -= 1;
                let turn = self.dice.about(0.8);
                self.head_to = [HUSKS[0], 0.005 * turn, HUSKS[1] + self.dice.about(0.008)];
                self.looks_to = [self.facing + turn, -0.08 + self.dice.about(0.12), self.dice.about(0.16)];
                self.quick = self.dice.between(13.0, 19.0);
                self.next = self.t + self.dice.between(0.45, 1.7);
            }
            Seed::Husks => {
                self.seeks();
                self.next = self.t + self.dice.between(0.18, 0.55);
                // On to where the next one may be: with a small hop, or its
                // feet one after the other.
                let luck = self.dice.roll();
                let turn = self.dice.about(0.75);
                let way = self.facing + 0.8 * turn + self.dice.about(0.5);
                if luck < 0.42 {
                    let long = self.dice.between(0.018, 0.062);
                    self.hops(way, long, turn);
                } else if luck < 0.75 {
                    let far = self.dice.between(0.012, 0.026);
                    let to = self.off(way, far);
                    if self.lawn.has_room(to, 0.05) {
                        self.stands = to;
                        self.facing += 0.4 * turn;
                    }
                }
            }
        }
    }

    /// Its body, as its legs have it or as it flies.
    fn moves(&mut self) {
        let f = frame(self.kind);
        match self.leg {
            Leg::Stands => {
                // What it came down with is soon taken up, the rest is slow.
                let since = self.t - self.down;
                let quick = mix(24.0, 9.0, step(0.10, 0.40, since));
                let rocks = 0.0022 * (noise(self.t * 0.8, 1.7, self.seed) - 0.5);
                let s = turned([0.0, 2.0 * rocks, 0.0], self.facing);
                self.at[0].to(self.stands[0] + s[0], quick);
                self.at[1].to(self.stands[1] + s[1], quick);
                let low = match (self.does, self.bit) {
                    (Does::Feeds, Seed::Husks) => -0.004,
                    // Its breast stays off the snow as it bends down.
                    (Does::Feeds, Seed::Pecks) => -0.003,
                    (Does::Feeds, _) => -0.008,
                    (Does::Goes(_), _) => -0.003,
                    _ => self.lift,
                };
                self.up.to(low, quick);
                self.treads();
            }
            Leg::Bends(until, hop) => {
                // It leans the way it will go as it goes down.
                let deep = 0.006 + 0.009 * (hop.rises / 0.9).min(1.0);
                let lean = [hop.way.cos(), hop.way.sin()].map(|v| 0.005 * v);
                self.at[0].to(self.stands[0] + lean[0], 20.0);
                self.at[1].to(self.stands[1] + lean[1], 20.0);
                self.up.to(-deep, 26.0);
                // And right on if it comes down and its legs are bent.
                if self.t >= until && (self.up.rate > -0.06 || self.up.is < -0.016) {
                    let high = 0.007;
                    let takes = (2.0 * (high - self.up.is) / (hop.rises + self.up.rate)).clamp(0.042, 0.100);
                    let on = |k: &Eased, v: f32| [k.is, k.rate, k.is + 0.5 * (k.rate + v) * takes, v];
                    let ways = [on(&self.at[0], hop.speed * hop.way.cos()), on(&self.at[1], hop.speed * hop.way.sin()), [self.up.is, self.up.rate, high, hop.rises]];
                    self.leg = Leg::Throws(self.t, takes, ways, hop);
                    self.facing += hop.turn;
                    self.roll.rate -= 0.9 * hop.turn;
                }
            }
            Leg::Throws(from, takes, ways, hop) => {
                let u = ((self.t + D - from) / takes).min(1.0);
                for (k, [a, va, b, vb]) in self.at.iter_mut().chain([&mut self.up]).zip(ways) {
                    let (va, vb, u2, u3) = (va * takes, vb * takes, u * u, u * u * u);
                    k.is = a * (2.0 * u3 - 3.0 * u2 + 1.0) + va * (u3 - 2.0 * u2 + u) + b * (3.0 * u2 - 2.0 * u3) + vb * (u3 - u2);
                    k.rate = (a * 6.0 * (u2 - u) + va * (3.0 * u2 - 4.0 * u + 1.0) + b * 6.0 * (u - u2) + vb * (3.0 * u2 - 2.0 * u)) / takes;
                }
                if u >= 1.0 {
                    self.leaves(hop, f.apart);
                }
            }
            Leg::Flies(until, hop) => {
                for k in &mut self.at {
                    k.is += k.rate * D;
                }
                self.up.is += (self.up.rate - 0.5 * FALLS * D) * D;
                self.up.rate -= FALLS * D;
                if self.t >= until {
                    self.comes_down(hop);
                }
            }
        }
    }

    /// Its feet let go, first the one and then the other, and are thrown to
    /// where it will come down.
    fn leaves(&mut self, hop: Hop, apart: f32) {
        const LOW: f32 = 0.003;
        let air = (self.up.rate + (self.up.rate.powi(2) + 2.0 * FALLS * (self.up.is - LOW)).sqrt()) / FALLS;
        // They are ahead of it then, to take up its speed.
        let ahead = air + (1.0 / 26.0_f32).min(0.022 / hop.speed.max(0.01));
        let mid = [0, 1].map(|c| self.at[c].is + self.at[c].rate * ahead);
        let first = usize::from(self.dice.roll() < 0.5);
        let early = self.dice.between(0.002, 0.013);
        let odd = self.dice.between(-0.004, 0.011);
        let high = 0.004 + 0.72 * hop.rises.powi(2) / (2.0 * FALLS);
        for side in 0..2 {
            let s = if side == 0 { 1.0 } else { -1.0 };
            let leads = if side == first { 1.0 } else { -1.0 };
            let v = turned([0.5 * leads * odd, s * apart + self.dice.about(0.0020), 0.0], self.facing);
            let foot = &mut self.feet[side];
            *foot = Foot { from: foot.at(self.t).0, to: [mid[0] + v[0], mid[1] + v[1]], lifts: self.t - 0.5 * leads * early, lands: self.t + air - leads * early, high };
        }
        self.stands = mid;
        self.leg = Leg::Flies(self.t + air, hop);
    }

    fn comes_down(&mut self, hop: Hop) {
        self.leg = Leg::Stands;
        self.down = self.t;
        let hard = hop.rises / 0.8;
        // It tips over its feet, and its head goes on a little.
        self.pitch.rate -= 2.6 * hard * (0.4 + hop.speed);
        self.roll.rate += self.dice.about(1.1) * hard;
        self.head[0].rate += 0.40 * hop.speed;
        self.head[2].rate -= 0.10 * hop.rises;
        if self.dice.roll() < 0.35 + 0.4 * hard {
            self.flicks[0] = (self.t + self.dice.between(0.02, 0.07), 0.30 * hard * self.dice.between(0.3, 1.2));
        }
        if hop.speed > 0.45 && self.dice.roll() < 0.16 {
            self.flicks[1] = (self.t + 0.03, self.dice.between(0.08, 0.15));
        }
        if let Does::Goes(_) = self.does {
            // Mostly right on; now and then it stops for a look.
            let luck = self.dice.roll();
            let flows = 0.38 + 0.40 * self.mood;
            self.next = self.t
                + if luck < flows {
                    self.dice.between(0.005, 0.150)
                } else if luck < flows + 0.6 * (1.0 - flows) {
                    self.dice.between(0.10, 0.32)
                } else {
                    let to = self.dice.about(1.1);
                    self.looks_to = [self.facing + to, self.dice.about(0.12), self.dice.about(0.16)];
                    self.head_to = [ALERT[0], 0.006 * to, ALERT[1] + self.dice.about(0.006)];
                    self.dice.between(0.35, 1.1)
                };
        } else {
            self.next = self.next.max(self.t + self.dice.between(0.12, 0.40));
        }
    }

    /// At rest its feet come to stand below it, one after the other.
    fn treads(&mut self) {
        if self.t - self.down < 0.16 || self.feet.iter().any(|k| k.lands + 0.03 > self.t) {
            return;
        }
        let apart = frame(self.kind).apart;
        let own = [1.0, -1.0].map(|s| {
            let v = turned([0.0, s * apart, 0.0], self.facing);
            [self.stands[0] + v[0], self.stands[1] + v[1]]
        });
        let off = [0, 1].map(|n: usize| (self.feet[n].to[0] - own[n][0]).hypot(self.feet[n].to[1] - own[n][1]));
        let side = usize::from(off[1] > off[0]);
        if off[side] > 0.0095 {
            let far = 0.0028;
            let to = own[side].map(|v| v + self.dice.about(far));
            let takes = self.dice.between(0.075, 0.115);
            self.feet[side] = Foot { from: self.feet[side].to, to, lifts: self.t, lands: self.t + takes, high: 0.007 };
        }
    }

    /// One moment on.
    fn lives(&mut self, ends: f32) {
        if !self.is_up() {
            // What it is at is done with when it is time to leave.
            let leaves = self.t >= ends && self.until < f32::MAX;
            if self.t >= self.until || leaves || !matches!(self.does, Does::Goes(_)) && self.t > self.yields && self.t < ends && self.is_crowded() {
                self.chooses(ends);
            }
            self.acts(ends);
        }
        self.moves();
        let feeds = self.does == Does::Feeds;
        let stays = match (self.does, self.bit) {
            (Does::Feeds, Seed::Seeks) => FEEDS,
            (Does::Feeds, Seed::Pecks) => FEEDS - 0.10,
            (Does::Feeds, Seed::Husks) => 0.20,
            (Does::Minds, _) => PITCH + 0.17,
            (Does::Goes(_), _) => PITCH - 0.05,
            _ => PITCH + 9.0 * self.lift,
        };
        // It leans into a hop, is thrown up by it, and comes down feet first.
        let part = if feeds { 0.5 } else { 1.0 };
        let (pitch, quick, limp) = match self.leg {
            Leg::Stands => (stays, if self.t - self.down < 0.3 { 15.0 } else { 10.0 }, 0.0),
            Leg::Bends(_, h) => (stays - part * (0.08 + 0.22 * h.speed), 20.0, 0.0),
            Leg::Throws(_, _, _, h) => (stays + part * (h.tips + 0.22 * h.rises), 24.0, 0.25),
            Leg::Flies(until, h) if until - self.t > 0.055 => (stays + part * (h.tips - 0.10 * h.speed), 16.0, 0.95),
            Leg::Flies(_, h) => (stays + part * (0.06 + 0.22 * h.speed), 24.0, -0.20),
        };
        self.pitch.to(pitch, quick);
        self.limp.to(limp, 42.0);
        self.roll.to(0.10 * (noise(self.t * 0.9, 6.1, self.seed) - 0.5), 12.0);
        self.yaw.to(self.facing, if self.is_up() { 27.0 } else { 14.0 });
        let thrust = match self.leg {
            Leg::Bends(..) => 0.004,
            Leg::Throws(..) => 0.007,
            _ => 0.0,
        };
        let quick = if self.is_up() { 20.0 } else { self.quick };
        for (n, k) in self.head.iter_mut().enumerate() {
            k.to(self.head_to[n] + if n == 0 { thrust } else { 0.0 }, quick);
        }
        let look = bearing(self.facing, self.looks_to[0]).clamp(-1.7, 1.7);
        for (k, to) in self.looks.iter_mut().zip([self.facing + look, self.looks_to[1], self.looks_to[2]]) {
            k.to(to, self.quick);
        }
        let flick = |(until, much): (f32, f32)| if self.t < until { much } else { 0.0 };
        self.tail.to(-0.10 + flick(self.flicks[0]) + 0.10 * f32::from(self.is_up()), 26.0);
        self.folds.to(1.0 - flick(self.flicks[1]) * 1.9, 34.0);
        let crest = match self.does {
            Does::Minds => 0.0,
            Does::Looks => 0.30 + 0.5 * (noise(self.t * 0.35, 9.4, self.seed) - 0.5),
            Does::Goes(_) => 0.55,
            Does::Feeds => 0.78,
        };
        self.crest.to(crest, 7.0);
        self.t += D;
    }

    fn held(&self) -> Held {
        let f = frame(self.kind);
        let [x, y] = self.at.map(|k| k.is);
        let ground = self.lawn.high(x, y);
        let breath = 0.0005 * (self.t * 6.5).sin();
        let mut wings: [f32; NUMBERS] = SHUT;
        wings[NUMBERS - 1] = self.folds.is.clamp(0.0, 1.0);
        let mut h = Held {
            at: [x, y, ground + f.stands + self.up.is + breath],
            yaw: self.yaw.is,
            pitch: self.pitch.is,
            roll: self.roll.is,
            limp: self.limp.is,
            tail: [self.tail.is, 1.0 + 0.8 * (self.tail.is + 0.10).max(0.0)],
            wings,
            crest: self.crest.is.clamp(0.0, 1.0),
            ..Held::default()
        };
        // Its neck takes up a part of what its legs do.
        let v = turned([self.head[0].is, self.head[1].is, 0.0], h.yaw);
        // Bent down it goes by the snow below its bill, not below its feet,
        // as far as its neck can follow a slope down.
        let slope = (self.lawn.high(x + 1.2 * v[0], y + 1.2 * v[1]) - ground).max(-0.008) * step(0.090, 0.055, self.head[2].is);
        let head = [x + v[0], y + v[1], ground + slope + self.head[2].is + 0.72 * self.up.is];
        h.reach = turned(sub(head, h.body().place(f.neck)), -h.yaw);
        // It bites on the husk.
        let bites = if self.does == Does::Feeds && self.bit == Seed::Husks { 0.035 * (self.t * 38.0).sin() * step(0.3, 0.7, noise(self.t * 2.4, 4.4, self.seed)) } else { 0.0 };
        h.looks = [self.looks[0].is - h.yaw, self.looks[1].is + bites, self.looks[2].is];
        h.feet = self.feet.map(|k| {
            let (at, up) = k.at(self.t);
            [at[0], at[1], self.lawn.high(at[0], at[1]) + 0.001 + up]
        });
        h
    }
}

/// All it does on the snow from when it has come down until it leaves, `secs`
/// later, and where it is then.
pub(super) fn about(kind: Kind, spot: &Spot, secs: f32, seed: u32, lawn: &Lawn, others: &Others) -> (Track<HOLDS>, Spot) {
    let at = [spot.at[0], spot.at[1]];
    let foot = |side: f32| {
        let v = turned([0.0, side * frame(kind).apart, 0.0], spot.yaw);
        let to = [at[0] + v[0], at[1] + v[1]];
        Foot { from: to, to, lifts: -2.0, lands: -1.0, high: 0.0 }
    };
    let mut me = Cardinal {
        kind,
        lawn,
        others,
        dice: Dice::new(seed),
        seed,
        home: at,
        t: 0.0,
        does: Does::Looks,
        then: Vec::new(),
        until: 0.0,
        yields: 0.9,
        mood: 0.5,
        leg: Leg::Stands,
        down: -9.0,
        at: at.map(Eased::new),
        up: Eased::new(0.0),
        stands: at,
        facing: spot.yaw,
        yaw: Eased::new(spot.yaw),
        pitch: Eased::new(PITCH),
        roll: Eased::new(0.0),
        lift: 0.0,
        feet: [foot(1.0), foot(-1.0)],
        limp: Eased::new(0.0),
        head: [ALERT[0], 0.0, ALERT[1]].map(Eased::new),
        head_to: [ALERT[0], 0.0, ALERT[1]],
        looks: [spot.yaw, 0.0, 0.0].map(Eased::new),
        looks_to: [spot.yaw, 0.0, 0.0],
        quick: 20.0,
        next: 0.55,
        many: 0,
        bit: Seed::Seeks,
        tail: Eased::new(-0.10),
        crest: Eased::new(0.2),
        flicks: [(0.0, 0.0); 2],
        folds: Eased::new(1.0),
    };
    // It stands for a while and looks where it has come to.
    me.until = me.dice.between(0.9, 2.4);
    let rate = 1.0 / (D * FINE as f32);
    let many = (secs * rate).ceil() as usize + 2;
    let all = (0..many)
        .map(|_| {
            let now = me.held().all();
            (0..FINE).for_each(|_| me.lives(secs - 1.6));
            now
        })
        .collect();
    let end = Spot { at: [me.stands[0], me.stands[1], lawn.high(me.stands[0], me.stands[1])], yaw: me.facing, ..*spot };
    (Track { rate, all }, end)
}
