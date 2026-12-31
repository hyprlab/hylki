//! What the birds do: sit, look about, feed on the snow, and fly from one
//! place to the next. Where they go is drawn by lot from all the places the
//! wood has for them, another way each time. The owl is seldom there, and
//! keeps to the boles. All of it follows from the time alone.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use super::birds::{frame, luck, Kind};
use super::gait::{bearing, Others, Track, ROOM};
use super::hopper;
use super::joints::{joined, swings, turned, Held, Pose, AT, FEET, FOLDS, HOLDS, REACH, TAILS, WINGS, YAW};
use super::lawn::Lawn;
use super::perches::{across, far, flown, is_clear, length, perches, Bend, On, Spot, Wood};
use super::shape::{add, mix, step, sub, times, Dice, V3};
use super::stroll;
use super::watcher;
use super::wings::{NUMBERS, SHUT};

/// How long, in seconds, it is settled what they do; then all go back to
/// where they began.
const ROUND: f32 = 900.0;

/// A stay at a place, and the flight there from the one before.
#[derive(Clone)]
struct Stay {
    /// When it sets out, and when it has arrived.
    sets_out: f32,
    there: f32,
    spot: Spot,
    /// Where it is when it leaves again.
    leaves: Spot,
    bend: Bend,
    /// What it does there, if that is on the snow or it is the owl.
    about: Option<Arc<Track<HOLDS>>>,
}

#[derive(Clone)]
pub(super) struct Bird {
    pub(super) kind: Kind,
    stays: Vec<Stay>,
    own: f32,
    /// How long all of it takes before it starts over, the same for each.
    round: f32,
}

/// How a kind flies: how fast in meters a second, how often it beats its
/// wings, how fast it still is as its feet take hold, and how long before
/// that it starts to brake.
struct Flight {
    speed: f32,
    beats: f32,
    arrives: f32,
    brakes: f32,
}

fn flight(kind: Kind) -> Flight {
    match kind {
        Kind::Cardinal | Kind::Hen => Flight { speed: 5.0, beats: 8.5, arrives: 0.95, brakes: 0.34 },
        Kind::Dove => Flight { speed: 6.2, beats: 6.5, arrives: 1.05, brakes: 0.42 },
        Kind::Owl => Flight { speed: 4.6, beats: 2.7, arrives: 1.25, brakes: 0.85 },
    }
}

/// How quickly what a landing set moving comes to rest, for each number of how
/// a bird holds itself. Its muscles take all of it up: it goes down on its
/// legs once and comes up again, and nothing swings past where it belongs.
fn settles(kind: Kind, n: usize) -> (f32, f32) {
    let quick = match kind {
        Kind::Owl => 4.4,
        Kind::Dove => 8.5,
        _ => 11.0,
    };
    let quick = match n {
        // The head is held stiller than the body, and the feet have hold.
        REACH..FEET => quick * 1.5,
        FEET..TAILS => 40.0,
        WINGS..=FOLDS => quick * 1.6,
        _ => quick,
    };
    (quick, 1.0)
}

/// How high its middle is over a place.
fn high(kind: Kind, on: On) -> f32 {
    let f = frame(kind);
    if on == On::Snow { f.stands } else { f.high }
}

/// Where its feet are when it sits at a place.
fn feet(kind: Kind, spot: &Spot) -> [V3; 2] {
    let (apart, side) = (frame(kind).apart, across(spot));
    [1.0, -1.0].map(|s| add(spot.at, add(times(side, s * apart), [0.0, 0.0, if kind == Kind::Owl { 0.008 } else { 0.001 }])))
}

/// A number that is another one each time the scene is made.
pub(super) fn any() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.subsec_nanos() ^ t.as_secs() as u32)
}

/// Who is there, all of them, and what each of them does.
pub(super) fn gather(wood: &Wood, lawn: &Lawn, seed: u32) -> Vec<Bird> {
    let mut dice = Dice::new(seed);
    let spots = perches(wood, lawn, &mut dice);
    let kinds = [Kind::Cardinal, Kind::Cardinal, Kind::Hen, Kind::Dove, Kind::Dove, Kind::Dove, Kind::Owl];
    let mut plan = Plan { wood, lawn, spots, dice, birds: Vec::new(), ends: Vec::new() };
    for (n, kind) in kinds.into_iter().enumerate() {
        plan.starts(kind, n as f32 + 1.0);
    }
    // Whoever is first ready to leave says next where it goes.
    while let Some(n) = (0..kinds.len()).filter(|n| plan.ends[*n] < ROUND - 60.0).min_by(|a, b| plan.ends[*a].total_cmp(&plan.ends[*b])) {
        plan.goes_on(n);
    }
    for n in 0..kinds.len() {
        plan.goes_home(n);
    }
    let round = plan.birds.iter().zip(&plan.ends).map(|(b, ends)| ends - b.stays[0].sets_out).fold(0.0, f32::max);
    plan.birds.iter_mut().for_each(|b| b.round = round);
    plan.birds
}

/// The birds as far as it is settled what they do.
struct Plan<'a> {
    wood: &'a Wood<'a>,
    lawn: &'a Lawn,
    spots: Vec<Spot>,
    dice: Dice,
    birds: Vec<Bird>,
    /// When each leaves the place it has.
    ends: Vec<f32>,
}

const STRAIGHT: Bend = Bend { aside: 0.0, up: 0.0, below: 0.0, leaves: [0.0; 3], comes: [0.0; 3] };

impl Plan<'_> {
    /// How much a kind likes a place.
    fn likes(kind: Kind, on: On) -> f32 {
        match (kind, on) {
            (Kind::Owl, On::Bough) => 1.0,
            (Kind::Owl, _) | (_, On::Away) => 0.0,
            (Kind::Dove, On::Snow) => 1.6,
            (Kind::Dove, On::Limb) => 0.35,
            (Kind::Dove, On::Bough) => 0.25,
            (Kind::Dove, On::Flat) => 0.9,
            (_, On::Snow) => 0.75,
            (_, On::Limb) => 1.5,
            (_, On::Bough) => 0.35,
            (_, On::Flat) => 0.9,
        }
    }

    fn stays_for(&mut self, kind: Kind, on: On) -> f32 {
        let (short, long) = match (kind, on) {
            (Kind::Owl, On::Away) => (70.0, 170.0),
            (Kind::Owl, _) => (55.0, 110.0),
            (Kind::Dove, On::Snow) => (20.0, 48.0),
            (Kind::Dove, _) => (16.0, 52.0),
            (_, On::Snow) => (11.0, 30.0),
            _ => (8.0, 34.0),
        };
        self.dice.between(short, long)
    }

    /// Whether nobody else is near there, in that time.
    fn is_free(&self, n: usize, at: V3, (from, to): (f32, f32)) -> bool {
        self.birds.iter().enumerate().filter(|(k, _)| *k != n).all(|(_, b)| {
            // Late in the round each of them goes back to where it began.
            let goes_home = to > ROUND - 60.0 && b.stays[0].spot.on != On::Away;
            let far = match (b.kind, self.birds.get(n).map(|b| b.kind)) {
                (Kind::Owl, _) | (_, Some(Kind::Owl)) => 1.1,
                _ => 0.24,
            };
            (!goes_home || length(sub(at, b.stays[0].spot.at)) > if b.stays[0].spot.on == On::Snow { far + 0.45 } else { far }) && (0..b.stays.len()).all(|k| {
                let stay = &b.stays[k];
                let left = b.stays.get(k + 1).map_or(f32::MAX, |s| s.sets_out);
                let apart = left < from - 0.5 || stay.sets_out > to + 0.5;
                // On the snow they go about.
                let room = if stay.spot.on == On::Snow { far + 0.45 } else { far };
                apart || length(sub(at, stay.spot.at)) > room && length(sub(at, stay.leaves.at)) > room
            })
        })
    }

    /// What all the others do on the snow, as one sees it that comes down then.
    fn others(&self, n: usize, there: f32) -> Others {
        let all = self.birds.iter().zip(&self.ends).enumerate().filter(|(k, _)| *k != n).flat_map(|(_, (b, ends))| {
            // What it does last it does until then, as far as is settled yet.
            b.stays.iter().enumerate().filter(|(_, s)| s.spot.on == On::Snow).filter_map(move |(k, s)| Some((s.there - there, b.stays.get(k + 1).map_or(*ends, |s| s.sets_out) - there, s.about.clone()?)))
        });
        Others(all.filter(|(_, leaves, _)| *leaves > 0.0).collect())
    }

    /// How a flight has to bend, if there is a way at all.
    fn way(&mut self, kind: Kind, from: &Spot, to: &Spot) -> Option<Bend> {
        let (a, b) = (add(from.at, [0.0, 0.0, high(kind, from.on)]), add(to.at, [0.0, 0.0, high(kind, to.on)]));
        let far = length(sub(b, a));
        // It swings up to a perch from below, and drops to the snow from above.
        let share = step(0.6, 4.0, far);
        let below = match (kind, to.on) {
            (_, On::Snow | On::Away) => -0.10,
            (Kind::Owl, _) => 0.42,
            _ => 0.17,
        } * share;
        let half = 0.10 + 0.62 * frame(kind).span;
        let bends = [(0.0, 0.05), (0.5, 0.2), (-0.5, 0.2), (0.0, 0.5), (1.0, 0.3), (-1.0, 0.3), (1.8, 0.6), (-1.8, 0.6), (0.0, 1.1), (2.8, 0.9), (-2.8, 0.9), (0.0, 1.9)];
        // A dove goes off the way it faces, and comes round to how it will
        // sit, and so does the owl in wider bows.
        let bows = match kind {
            Kind::Dove => 0.85 * far.min(2.2),
            Kind::Owl => 0.85 * far.min(3.6),
            _ => 0.0,
        };
        let goes = |s: &Spot| if s.on == On::Away { [0.0; 3] } else { times([s.yaw.cos(), s.yaw.sin(), 0.0], bows) };
        let (leaves, comes) = (goes(from), goes(to));
        let first = (self.dice.roll() * 3.0) as usize;
        (0..bends.len()).map(|n| bends[(n + first) % bends.len()]).map(|(aside, up)| Bend { aside, up: up * (0.35 + 0.65 * share), below, leaves, comes }).find(|bend| is_clear(a, b, *bend, self.wood.ground, self.wood.trees, half))
    }

    /// A place that is free and that it can fly to, from where it is.
    fn finds(&mut self, n: usize, long: f32) -> Option<(Spot, Bend)> {
        let (kind, now) = (self.birds[n].kind, self.ends[n]);
        let from = self.birds[n].stays.last()?.leaves;
        // Doves keep together.
        let others: Vec<V3> = if kind == Kind::Dove { self.birds.iter().enumerate().filter(|(k, b)| *k != n && b.kind == kind).filter_map(|(_, b)| b.stays.last()).map(|s| s.spot.at).collect() } else { Vec::new() };
        let joins = self.dice.roll() < 0.6;
        let lately: Vec<V3> = self.birds[n].stays.iter().rev().take(6).map(|s| s.spot.at).collect();
        let mut picks: Vec<(f32, Spot)> = Vec::new();
        for spot in self.spots.clone() {
            let far = length(sub(spot.at, from.at));
            let mut like = Self::likes(kind, spot.on);
            if like == 0.0 || far < 0.9 || lately.iter().any(|p| length(sub(*p, spot.at)) < 0.35) {
                continue;
            }
            if joins && others.iter().any(|p| length(sub(*p, spot.at)) < 1.2) {
                like *= 14.0;
            }
            // By lot, but the likelier the more it is liked.
            picks.push((self.dice.roll().max(1e-6).powf(1.0 / like), spot));
        }
        picks.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, mut spot) in picks.into_iter().take(40) {
            if spot.on == On::Snow {
                // As it comes, not as somebody once laid it down.
                spot.yaw = (spot.at[1] - from.at[1]).atan2(spot.at[0] - from.at[0]) + self.dice.about(0.5);
            } else if matches!(kind, Kind::Dove | Kind::Owl) {
                // Here too: across a limb the way it comes, and anyhow on
                // what is flat.
                let comes = (spot.at[1] - from.at[1]).atan2(spot.at[0] - from.at[0]);
                if spot.on == On::Flat {
                    spot.yaw = comes + self.dice.about(0.9);
                    spot.lies = [-spot.yaw.sin(), spot.yaw.cos(), 0.0];
                } else if bearing(spot.yaw, comes).abs() > 0.5 * PI {
                    (spot.yaw, spot.lies) = (spot.yaw + PI, times(spot.lies, -1.0));
                }
            }
            if !self.is_free(n, spot.at, (now, now + long + 8.0)) {
                continue;
            }
            if spot.on == On::Snow && self.others(n, now).come_near([spot.at[0], spot.at[1]], 1.6 * ROOM, (0.0, 6.0)) {
                continue;
            }
            if let Some(bend) = self.way(kind, &from, &spot) {
                return Some((spot, bend));
            }
        }
        None
    }

    fn stay(&mut self, n: usize, sets_out: f32, takes: f32, (spot, bend): (Spot, Bend), long: f32) {
        let kind = self.birds[n].kind;
        let there = sets_out + takes;
        let (about, leaves, long) = if spot.on == On::Snow {
            let seed = (self.dice.roll() * 1e6) as u32 + 1;
            let others = self.others(n, there);
            let (track, leaves) = if kind == Kind::Dove { stroll::about(&spot, long, seed, self.lawn, &others) } else { hopper::about(kind, &spot, long, seed, self.lawn, &others) };
            let long = (track.all.len() - 2) as f32 / track.rate;
            (Some(Arc::new(track)), leaves, long)
        } else if kind == Kind::Owl && spot.on == On::Bough {
            let seed = (self.dice.roll() * 1e6) as u32 + 1;
            (Some(Arc::new(watcher::about(&spot, feet(kind, &spot), high(kind, spot.on), long, seed))), spot, long)
        } else {
            (None, spot, long)
        };
        self.birds[n].stays.push(Stay { sets_out, there, spot, leaves, bend, about });
        self.ends[n] = there + long;
    }

    fn starts(&mut self, kind: Kind, own: f32) {
        let n = self.birds.len();
        self.birds.push(Bird { kind, stays: Vec::new(), own, round: ROUND });
        // They are not all ready to leave at once.
        let mut picks: Vec<Spot> = self.spots.iter().copied().filter(|s| Self::likes(kind, s.on) >= if kind == Kind::Dove { 0.9 } else { 0.7 }).collect();
        for k in (1..picks.len()).rev() {
            picks.swap(k, (self.dice.roll() * (k + 1) as f32) as usize);
        }
        let on = picks.first().map_or(On::Limb, |s| s.on);
        let long = self.stays_for(kind, on) * self.dice.between(0.25, 1.0);
        self.ends.push(0.0);
        let spot = picks.into_iter().find(|s| self.is_free(n, s.at, (0.0, 60.0))).unwrap_or(Spot { at: [0.0, 8.0, 3.0], yaw: 0.0, on: On::Flat, lies: [0.0; 3] });
        self.stay(n, 0.0, 0.0, (spot, STRAIGHT), long);
    }

    fn takes(&self, n: usize, to: &Spot, bend: Bend) -> f32 {
        let bird = &self.birds[n];
        let up = |s: &Spot| add(s.at, [0.0, 0.0, high(bird.kind, s.on)]);
        let far = bird.stays.last().map_or(1.0, |s| far(up(&s.leaves), up(to), bend).0);
        far / flight(bird.kind).speed + if bird.kind == Kind::Owl { 1.0 } else { 0.42 }
    }

    fn goes_on(&mut self, n: usize) {
        let (kind, now) = (self.birds[n].kind, self.ends[n]);
        let here = self.birds[n].stays.last().map_or(On::Limb, |s| s.spot.on);
        if kind == Kind::Owl && here != On::Away {
            // Off between the trees, behind which it is not seen.
            let side = if self.dice.roll() < 0.5 { -1.0 } else { 1.0 };
            let spot = Spot { at: [side * self.dice.between(24.0, 28.0), self.dice.between(22.0, 30.0), self.dice.between(7.0, 9.0)], yaw: 0.0, on: On::Away, lies: [0.0; 3] };
            let from = self.birds[n].stays[self.birds[n].stays.len() - 1].leaves;
            let bend = self.way(kind, &from, &spot).unwrap_or(Bend { up: 1.5, ..STRAIGHT });
            let long = self.stays_for(kind, On::Away);
            let takes = self.takes(n, &spot, bend);
            return self.stay(n, now, takes, (spot, bend), long);
        }
        let long = self.stays_for(kind, On::Limb);
        match self.finds(n, long) {
            Some((spot, bend)) => {
                let long = if spot.on == On::Snow { self.stays_for(kind, On::Snow) } else { long };
                let takes = self.takes(n, &spot, bend);
                self.stay(n, now, takes, (spot, bend), long);
            }
            // No way is free: high over all of it, then.
            None => {
                let some: Vec<Spot> = (0..200).map(|_| self.spots[(self.dice.roll() * self.spots.len() as f32) as usize % self.spots.len()]).collect();
                let spot = some.into_iter().find(|s| Self::likes(kind, s.on) > 0.0 && s.on != On::Snow && self.is_free(n, s.at, (now, now + long + 8.0)));
                let spot = spot.unwrap_or(self.birds[n].stays[0].spot);
                let bend = Bend { up: 2.5, ..STRAIGHT };
                let takes = self.takes(n, &spot, bend);
                self.stay(n, now, takes, (spot, bend), long);
            }
        }
    }

    /// Back to where it was at the start.
    fn goes_home(&mut self, n: usize) {
        let home = self.birds[n].stays[0].spot;
        let kind = self.birds[n].kind;
        for tried in 0..12 {
            let last = &self.birds[n].stays[self.birds[n].stays.len() - 1];
            let (from, waits) = (last.leaves, last.spot.on != On::Snow);
            let far = length(sub(from.at, home.at)) > 0.5;
            // What sits may do so until all are ready, what goes about not.
            if let Some(bend) = self.way(kind, &from, &home).filter(|_| waits && far).or((tried == 11).then_some(Bend { up: 2.5, ..STRAIGHT })) {
                let takes = self.takes(n, &home, bend);
                let first = &mut self.birds[n].stays[0];
                (first.sets_out, first.bend) = (-takes, bend);
                return;
            }
            self.goes_on(n);
        }
    }
}

impl Bird {
    /// What it is at, how long since that began, and how long it has left.
    fn now(&self, secs: f32) -> (usize, f32) {
        let mut t = secs.rem_euclid(self.round);
        if t >= self.round + self.stays[0].sets_out {
            t -= self.round;
        }
        (self.stays.iter().rposition(|s| s.sets_out <= t).unwrap_or(0), t)
    }

    /// The place it had before that stay.
    fn before(&self, k: usize) -> &Spot {
        &self.stays[(k + self.stays.len() - 1) % self.stays.len()].leaves
    }

    /// And when it leaves that stay's.
    fn until(&self, k: usize) -> f32 {
        self.stays.get(k + 1).map_or(self.round + self.stays[0].sets_out, |s| s.sets_out)
    }

    /// How long all of it takes before it starts over.
    pub(super) fn round(&self) -> f32 {
        self.round
    }

    /// Its stays on the snow: when it comes down there, when it leaves, and
    /// what it does.
    pub(super) fn walks(&self) -> impl Iterator<Item = (f32, f32, &Track<HOLDS>)> {
        self.stays.iter().enumerate().filter(|(_, s)| s.spot.on == On::Snow).filter_map(|(k, s)| Some((s.there, self.until(k), s.about.as_deref()?)))
    }

    /// How it is at a moment.
    pub(super) fn pose(&self, secs: f32) -> Pose {
        let (k, t) = self.now(secs);
        let stay = &self.stays[k];
        if t >= stay.there && stay.spot.on == On::Away {
            return Pose { parts: std::array::from_fn(|_| None), skin: None, mid: stay.spot.at, wide: 0.0 };
        }
        joined(self.kind, &self.held(k, t))
    }

    /// The limb or the bough it left last, and how long ago: that sheds some
    /// of its snow.
    pub(super) fn shook(&self, secs: f32) -> Option<(V3, f32)> {
        let (k, t) = self.now(secs);
        let from = self.before(k);
        (from.on != On::Snow && from.on != On::Away).then(|| (from.at, t - self.stays[k].sets_out))
    }

    /// How it holds itself. Where one thing it does ends and the next begins
    /// nothing may start or stop at once: what was still moving goes on for
    /// a while as a spring would have it.
    fn held(&self, k: usize, t: f32) -> Held {
        const D: f32 = 1.0 / 240.0;
        let stay = &self.stays[k];
        let turn = |a: f32, b: f32| bearing(b, a);
        let left_over = |was: [Held; 2], is: [Held; 2]| -> ([f32; HOLDS], [f32; HOLDS]) {
            let ([a0, a1], [b0, b1]) = (was.map(|h| h.all()), is.map(|h| h.all()));
            let apart = |a: f32, b: f32, n: usize| if n == YAW { turn(a, b) } else { a - b };
            (std::array::from_fn(|n| apart(a1[n], b0[n], n)), std::array::from_fn(|n| (apart(a1[n], a0[n], n) - apart(b1[n], b0[n], n)) / D))
        };
        if t < stay.there {
            let since = t - stay.sets_out;
            let mut v = self.flies(k, t).all();
            let quick = if self.kind == Kind::Owl { 7.0 } else { 12.0 };
            if since < 7.0 / quick && self.before(k).on != On::Away {
                let was = (k + self.stays.len() - 1) % self.stays.len();
                let end = self.until(was);
                let (off, rate) = left_over([self.sits(was, end - D), self.sits(was, end)], [self.flies(k, stay.sets_out), self.flies(k, stay.sets_out + D)]);
                for n in 0..HOLDS {
                    // It pushes off with its legs, not with its place.
                    v[n] += swings(off[n], if n < YAW { rate[n] } else { 0.5 * rate[n] }, (quick, 1.0), since);
                }
            }
            return Held::of(&v);
        }
        let since = t - stay.there;
        let mut v = self.sits(k, t).all();
        if since < 4.5 && stay.sets_out < stay.there {
            let (mut off, mut rate) = left_over([self.flies(k, stay.there - D), self.flies(k, stay.there)], [self.sits(k, stay.there), self.sits(k, stay.there + D)]);
            // Its height goes with how upright it is.
            let taller = self.taller(stay.spot.on);
            off[AT + 2] -= taller * off[YAW + 1];
            rate[AT + 2] -= taller * rate[YAW + 1];
            // Its weight comes down on its legs.
            rate[AT + 2] -= if self.kind == Kind::Owl { 0.28 } else { 0.40 } * flight(self.kind).arrives;
            let mut by: [f32; HOLDS] = std::array::from_fn(|n| swings(off[n], rate[n], settles(self.kind, n), since));
            let high = high(self.kind, stay.spot.on);
            // Its legs only bend so far, and give way less and less.
            let gives = |v: f32, most: f32| most * (v / most).tanh();
            // Where its body goes over its feet, it tips over them as well,
            // and is caught again. Its head does as little of that as it can.
            let (s, c) = stay.spot.yaw.sin_cos();
            let over = gives(by[AT] * c + by[AT + 1] * s, 0.8 * high);
            let down = by[AT + 2] - 0.5 * over * over / high;
            by[AT + 2] = gives(down, high * if down > 0.0 { 0.60 } else if stay.spot.on == On::Snow { 0.15 } else { 0.38 }) + taller * by[YAW + 1];
            for n in 0..HOLDS {
                v[n] += by[n];
            }
            v[YAW + 1] -= 0.55 * over / high;
            let still = turned([by[AT], by[AT + 1], by[AT + 2]], -stay.spot.yaw);
            for (n, by) in still.into_iter().enumerate() {
                v[REACH + n] -= gives(0.55 * by, 0.22 * high);
            }
        }
        Held::of(&v)
    }

    fn flies(&self, k: usize, t: f32) -> Held {
        let (stay, from, how) = (&self.stays[k], self.before(k), flight(self.kind));
        let owl = self.kind == Kind::Owl;
        let up = |s: &Spot| add(s.at, [0.0, 0.0, high(self.kind, s.on)]);
        let (a, b) = (up(from), up(&stay.spot));
        let takes = stay.there - stay.sets_out;
        let (_, first, last) = far(a, b, stay.bend);
        let (since, left) = (t - stay.sets_out, stay.there - t);
        // Off with a jump, and there with some speed left, which its legs and
        // its body have to take up.
        let (off, on) = ((if owl { 1.5 } else { 1.9 } * takes / first).min(2.4), (how.arrives * takes / last).min(1.6));
        let way_at = |t: f32| {
            let u = (t / takes).clamp(-0.05, 1.05);
            let (u2, u3) = (u * u, u * u * u);
            (u3 - 2.0 * u2 + u) * off + (3.0 * u2 - 2.0 * u3) + (u3 - u2) * on
        };
        let at = |t: f32| flown(a, b, stay.bend, way_at(t));
        let d = 0.02;
        let (way, was) = (sub(at(since + d), at(since - d)), sub(at(since - 2.0 * d), at(since - 4.0 * d)));
        let ahead = |v: V3| v[1].atan2(v[0]);
        let yaw = ahead(way);
        // Out of how it sat, and into how it will sit.
        let gone = step(0.0, f32::min(match self.kind { Kind::Owl => 0.9, Kind::Dove => 0.52, _ => 0.24 }, 0.35 * takes), since);
        let brakes = how.brakes.min(0.45 * takes);
        let in_ = 1.0 - step(0.0, brakes, left);
        let comes = 1.0 - step(0.0, 1.25 * brakes, left);
        let yaw = from.yaw + bearing(from.yaw, yaw) * gone;
        let yaw = yaw + bearing(yaw, stay.spot.yaw) * comes;
        let bank = (bearing(ahead(was), ahead(way)) * -5.0).clamp(-0.75, 0.75) * gone * (1.0 - comes);
        let climbs = way[2].atan2(way[0].hypot(way[1])).clamp(-0.9, 0.9);
        let (wings, phase) = self.strokes(k, t);
        // It stands up on its tail to brake, wings and tail against the air.
        let rises = match self.kind {
            Kind::Dove => 0.98,
            Kind::Owl => 1.02,
            _ => 1.10,
        };
        let pitch = mix(mix(self.leans(from.on), 0.16 + 0.55 * climbs, gone), rises, in_);
        let mut p = at(since);
        p[2] += if owl { 0.022 } else { 0.012 } * -(phase - 0.5).sin() * gone * (1.0 - in_);
        p[2] += self.taller(stay.spot.on) * (rises - self.leans(stay.spot.on)) * in_;
        let mut reach = self.rests(pitch);
        // Its neck is stretched as it flies, and its crest is laid back.
        let flies = gone * (1.0 - in_);
        match self.kind {
            Kind::Owl => {}
            Kind::Dove => reach = add(reach, [0.012 * flies, 0.0, -0.020 * flies]),
            _ => reach = add(reach, [0.005 * flies, 0.0, -0.008 * flies]),
        }
        let mut h = Held { at: p, yaw, pitch, roll: bank, reach, looks: [0.0, 0.25 * climbs * (1.0 - in_), -0.5 * bank], crest: mix(0.30, 0.90, flies), ..Held::default() };
        h.tail = [mix(-0.05, 0.62, in_), if owl { mix(1.25, 2.3, in_) } else { mix(1.6, 3.6, in_.max(1.0 - gone)) }];
        h.crest = if owl { 0.0 } else { h.crest };
        h.wings = wings;
        // The feet let go last, trail under the tail, and are thrown forward
        // for what they are to take hold of.
        let body = h.body();
        let holds = 1.0 - step(if owl { 0.10 } else { 0.03 }, if owl { 0.42 } else { 0.14 }, since);
        let grasps = 1.0 - step(0.0, 0.42 * brakes, left);
        let f = frame(self.kind);
        let (was, next) = (feet(self.kind, from), feet(self.kind, &stay.spot));
        for (n, side) in [1.0, -1.0].into_iter().enumerate() {
            let long = f.thigh + f.shank;
            let trails = body.place([f.hip[0] - 0.62 * long, side * f.apart, f.hip[2] - 0.12 * long]);
            let thrown = add(body.place([f.hip[0], side * f.hip[1], f.hip[2]]), turned([0.72 * long, side * 0.15 * long, -0.50 * long], yaw));
            let free: V3 = std::array::from_fn(|c| mix(trails[c], thrown[c], in_));
            h.feet[n] = std::array::from_fn(|c| mix(mix(free[c], was[n][c], holds), next[n][c], grasps));
        }
        h.limp = mix(1.25, -0.35, in_) * (1.0 - holds) * (1.0 - grasps);
        h
    }

    /// How it holds its wings at a moment from when it leaves the last place
    /// until they are shut at the next, and how far on it is in its beat. That
    /// goes on past when its feet take hold: the last stroke down is the one
    /// they are folded in.
    fn strokes(&self, k: usize, t: f32) -> ([f32; NUMBERS], f32) {
        let (stay, how) = (&self.stays[k], flight(self.kind));
        let owl = self.kind == Kind::Owl;
        let takes = stay.there - stay.sets_out;
        let (since, left) = (t - stay.sets_out, stay.there - t);
        let brakes = how.brakes.min(0.45 * takes);
        let in_ = 1.0 - step(0.0, 1.3 * brakes, left);
        // From below when it jumps off to all the way up as it comes down. The
        // owl has its wings up before it does.
        let early = if owl { 0.5 } else { 0.0 };
        let many = (takes * how.beats - 0.5).round().max(1.0) + 0.5 - early;
        let own = luck(self.own, k as f32 + 3.0);
        let u = (since / takes).clamp(0.0, 1.0);
        // It beats a little faster at first, and slower as it brakes.
        let done = early + many * (u + 0.05 * (TAU * u).sin() / TAU) + 1.3 * (1.0 - (-(-left).max(0.0) * how.beats / 1.3).exp());
        let phase = TAU * (done - 0.25);
        let (up, rate) = phase.sin_cos();
        // Small ones beat and shut their wings by turns, large ones beat and
        // glide.
        let rest = match self.kind {
            Kind::Owl => step(0.35, 0.65, (since * 0.42 + 0.1).sin() * 0.5 + 0.5),
            Kind::Dove => 0.12 * step(0.6, 0.9, (since * 2.0).sin()),
            _ => 0.80 * step(0.40, 0.85, (since * 7.5 + own).sin()),
        } * (1.0 - in_) * step(0.0, 0.3, since);
        // How long after its feet have hold its wings are shut.
        let shuts = match self.kind {
            Kind::Owl => 1.05,
            Kind::Dove => 0.66,
            _ => 0.50,
        } * (0.88 + 0.24 * own);
        let after = (-left).max(0.0);
        let strong = mix(mix(0.92, 1.12, in_), 0.10, rest) * mix(0.93, 1.07, mix(luck(own * 9.0, done.floor()), luck(own * 9.0, done.floor() + 1.0), done.rem_euclid(1.0))) * (1.0 - 0.75 * step(0.0, 0.9 * shuts, after));
        // On the way up the hand hangs and trails, and the wing is drawn in;
        // on the way down it is spread, and its end is bent up by the air.
        let rises = step(-0.15, 1.0, rate);
        let lift = mix(0.14, 0.34, in_) + 0.86 * strong * up + 0.08 * strong * (2.0 * phase).cos();
        let hand = -0.12 - 0.58 * strong * (phase + 0.35).cos();
        let sweep = mix(0.12, -0.10, in_) + 0.30 * rises * strong + 0.16 * in_ * rate.min(0.0) * strong;
        let twist = -0.34 * strong * (phase + 0.2).cos() + 0.10 * in_;
        let mut folds = match self.kind {
            Kind::Owl => 0.24,
            Kind::Dove => 0.40,
            _ => 0.46,
        } * rises * strong.min(1.0);
        folds = mix(folds, 0.78, rest * f32::from(!owl));
        // They come out as it jumps, and are drawn in in two goes: nearly
        // shut, and then laid in place.
        let opens = if owl { 1.0 - step(-0.42, 0.10, since) } else { 1.0 - step(0.0, 0.11, since) };
        let shut = 0.92 * step(-0.10 * shuts, shuts, after) + 0.08 * step(0.75 * shuts, 1.35 * shuts, after) - 0.92 * step(-0.10 * shuts, shuts, 0.0);
        folds = mix(mix(folds, 1.0, opens), 1.0, shut);
        let uneven = 0.05 * (t * 2.3 + self.own).sin() + 0.16 * (own - 0.5) * step(0.0, 0.3 * shuts, after);
        ([lift, hand, sweep, twist, uneven, folds], phase)
    }

    /// How much higher its middle is over its feet the more upright it is, or
    /// it would sit down on its tail.
    fn taller(&self, on: On) -> f32 {
        high(self.kind, on)
            * match self.kind {
                Kind::Owl => 0.10,
                Kind::Dove => 0.55,
                _ => 0.30,
            }
    }

    /// How upright it sits.
    fn leans(&self, on: On) -> f32 {
        match (self.kind, on) {
            (Kind::Owl, _) => watcher::PITCH,
            (Kind::Dove, On::Limb | On::Bough) => 0.62,
            (Kind::Dove, On::Snow) => 0.20,
            (Kind::Dove, _) => 0.36,
            (_, On::Snow) => 0.40,
            _ => 0.72,
        }
    }

    /// Where its head is from the end of its neck when it is at ease and its
    /// body so upright.
    fn rests(&self, pitch: f32) -> V3 {
        match self.kind {
            Kind::Owl => {
                // It is drawn in as it flies, in one line with the back.
                let flat = step(0.80, 0.25, pitch);
                [0.010 * flat, 0.0, -0.030 * flat]
            }
            kind => {
                // Its head does not go back as far as its breast goes up.
                let [ahead, _, up] = frame(kind).neck;
                let at = |p: f32| [ahead * p.cos() - up * p.sin(), 0.0, ahead * p.sin() + up * p.cos()];
                let raised = if kind == Kind::Dove { 0.0 } else { 0.0035 };
                add(sub(at(mix(0.42, pitch, 0.5)), at(pitch)), [0.0, 0.0, raised])
            }
        }
    }

    /// Sitting at a place, or about on the snow, as if it had always been.
    fn sits(&self, k: usize, t: f32) -> Held {
        let stay = &self.stays[k];
        let (spot, since, left) = (&stay.spot, t - stay.there, self.until(k) - t);
        let next = &self.stays[(k + 1) % self.stays.len()].spot;
        let owl = self.kind == Kind::Owl;
        let mut h = match &stay.about {
            Some(track) => Held::of(&track.at(since)),
            None => self.perched(spot, t, since, k),
        };
        h.wings = if stay.sets_out < stay.there && since < 3.0 {
            self.strokes(k, t).0
        } else if owl && left < 0.45 {
            // It raises them before it pushes off.
            let next = (k + 1) % self.stays.len();
            self.strokes(next, self.stays[next].sets_out - left).0
        } else {
            SHUT
        };
        // It looks where it will go, bends its legs and leans that way.
        // That is found from how it stands as it leaves: what lies right behind
        // it would be now on its left and now on its right.
        let last = &stay.leaves;
        let to = bearing(last.yaw, (next.at[1] - last.at[1]).atan2(next.at[0] - last.at[0])) + bearing(h.yaw, last.yaw);
        let (thinks, bends) = if owl { (step(2.4, 1.0, left), step(0.75, 0.10, left)) } else { (step(0.85, 0.45, left), step(0.24, 0.03, left)) };
        h.looks[0] = mix(h.looks[0], to.clamp(-1.7, 1.7), thinks);
        if self.kind == Kind::Dove {
            // And its body turns after its head, as far as its feet let it.
            let by = 0.54 * (to / 1.2).tanh() * step(0.95, 0.0, left);
            h.yaw += by;
            h.looks[0] -= by;
        }
        h.looks[1] = mix(h.looks[1], 0.08, thinks);
        let high = high(self.kind, spot.on);
        h.at[2] -= 0.26 * high * bends;
        h.pitch -= if owl { 0.62 } else { 0.32 } * bends;
        let lean = turned([0.16 * high * bends, 0.0, 0.0], h.yaw);
        h.at = add(h.at, lean);
        h
    }

    fn perched(&self, spot: &Spot, t: f32, since: f32, k: usize) -> Held {
        let own = self.own + 0.37 * k as f32;
        let time = t + self.own * 13.0;
        let (a, b) = glances(own, time, 1.15, 0.10);
        let mut looks = match self.kind {
            Kind::Dove => {
                // It minds one side for a while, and there looks a little this
                // way and a little that way; and its body follows slowly.
                let ((far, up), (near, tilt)) = (glances(own + 17.0, time, 5.3, 0.30), glances(own, time, 1.45, 0.17));
                [(far - 0.5) * 1.9 + (near - 0.5) * 0.75, (up - 0.5) * 0.24 + (tilt - 0.5) * 0.30, (far - 0.5) * 0.22 + (tilt - 0.5) * 0.24]
            }
            _ => [(a - 0.5) * 2.5, (b - 0.45) * 0.80, (b - 0.5) * 0.45],
        };
        let follows = if self.kind == Kind::Dove { 0.55 * (glances(own + 17.0, time - 0.35, 5.3, 1.6).0 - 0.5) } else { 0.05 * looks[0] };
        let high = high(self.kind, spot.on);
        let pitch = self.leans(spot.on) + 0.02 * (time * 0.37).sin() - 0.03 * looks[0].abs();
        let mut reach = self.rests(pitch);
        let small = |v: f32| v * high;
        // The neck goes with a look: a little to the side, and drawn in or out.
        reach[1] += small(0.10) * looks[0];
        reach[0] -= small(0.10) * looks[0].abs();
        reach[2] += small(0.16) * (b - 0.4);
        // Its weight is now more on the one foot and now more on the other.
        let sways = (time * 0.43).sin() + 0.6 * (time * 0.71 + self.own).sin();
        let breath = (time * 6.5).sin();
        let mut p = add(spot.at, [0.0, 0.0, high + small(0.010) * breath]);
        p = add(p, turned([small(0.015) * (time * 0.57).sin(), small(0.030) * sways, 0.0], spot.yaw));
        let mut h = Held { at: p, yaw: spot.yaw + follows, pitch, roll: 0.03 * sways, feet: feet(self.kind, spot), ..Held::default() };
        // Now and then it sees to its feathers: it turns its head back to the
        // wing, or down to the breast, and nibbles there.
        let beat = t / 17.0 + 0.7 * luck(self.own, 3.0);
        let (turn, part) = (beat.floor(), beat.fract() * 17.0);
        let preens = step(0.0, 0.5, part) * step(5.2, 4.7, part) * f32::from(luck(own + 41.0, turn) > 0.52) * step(3.0, 4.0, since);
        if preens > 0.0 {
            let side = if luck(own + 43.0, turn) > 0.5 { 1.0 } else { -1.0 };
            let nibble = (t * 34.0).sin() * step(0.2, 0.8, (t * 2.3).sin());
            let f = frame(self.kind);
            let size = f.neck[0];
            let (to, from): (V3, V3) = if luck(own + 47.0, turn) > 0.45 {
                // Over its shoulder.
                ([side * 1.75, -0.62 + 0.05 * nibble, side * 0.25], [-0.30 * size, side * 0.42 * size, -0.10 * size])
            } else {
                ([side * 0.45, -1.15 + 0.06 * nibble, 0.0], [0.22 * size, side * 0.10 * size, -0.30 * size])
            };
            for c in 0..3 {
                looks[c] = mix(looks[c], to[c], preens);
                reach[c] = mix(reach[c], from[c], preens);
            }
            h.fluff = 0.7 * preens;
        }
        // Once it has sat for a moment it raises its feathers and lays them
        // into place. Its body stays where it is.
        let shakes = step(1.7, 2.1, since) * step(3.4, 2.7, since) * f32::from(luck(own + 51.0, 1.0) > 0.45);
        h.fluff = h.fluff.max(shakes);
        // A flick of the tail now and then.
        let beat = time * 0.37 + luck(self.own, 8.0);
        let flick = (-((beat.fract() - 0.1) / 0.022).powi(2)).exp();
        h.tail = [-0.10 + 0.30 * flick, 1.0 + 0.8 * flick + 0.7 * shakes];
        // Its crest goes up and down as things take its mind.
        h.crest = (0.12 + 0.75 * glances(own + 29.0, time, 3.7, 0.5).0).max(0.6 * h.fluff);
        (h.looks, h.reach) = (looks, reach);
        h
    }
}

/// Looks one way and then another: which, by the turn of a clock that has no
/// beat.
fn glances(own: f32, time: f32, each: f32, quick: f32) -> (f32, f32) {
    let beat = time / each + 0.35 * (time * 0.61 + own).sin();
    let (turn, since) = (beat.floor(), beat.fract());
    let go = step(0.0, quick / each, since);
    (mix(luck(own + 3.0, turn - 1.0), luck(own + 3.0, turn), go), mix(luck(own + 9.0, turn - 1.0), luck(own + 9.0, turn), go))
}

#[cfg(test)]
mod tests {
    use super::super::{firs, winter};
    use super::*;

    /// The birds of each wood.
    fn woods() -> Vec<Vec<Bird>> {
        vec![firs::flock(5), winter::flock(5), firs::flock(977)]
    }

    #[test]
    fn nothing_starts_or_stops_at_once() {
        const STEP: f32 = 1.0 / 60.0;
        for bird in woods().iter().flatten() {
            let mut last: Option<(V3, V3, V3)> = None;
            let limit = if bird.kind == Kind::Owl { 0.55 } else { 1.20 };
            for n in 0..(bird.round / STEP) as usize + 200 {
                let t = n as f32 * STEP;
                let pose = bird.pose(t);
                assert!(pose.parts.iter().flatten().all(|s| s.is_upright() && s.rows().iter().all(|v| v.is_finite())), "{:?} at {t}", bird.kind);
                if pose.wide == 0.0 {
                    last = None;
                    continue;
                }
                let head = pose.parts[super::super::birds::EYES].map_or(pose.mid, |s| s.at);
                if let Some((mid, was, head_was)) = last {
                    let goes = sub(pose.mid, mid);
                    assert!(length(goes) < 0.25 && length(sub(head, head_was)) < 0.27, "{:?} jumped at {t}", bird.kind);
                    // How much faster it got from one picture to the next, in
                    // meters a second.
                    let changes = length(sub(goes, was)) / STEP;
                    assert!(changes < limit || length(was) == 0.0, "{:?} changed its speed by {changes} at {t}", bird.kind);
                    last = Some((pose.mid, goes, head));
                } else {
                    last = Some((pose.mid, [0.0; 3], head));
                }
            }
        }
    }

    /// How often something turns back by more than `least`.
    fn turns_back(all: &[f32], least: f32) -> usize {
        let (mut low, mut high, mut way, mut turns) = (all[0], all[0], 0, 0);
        for v in all {
            (low, high) = (low.min(*v), high.max(*v));
            if way >= 0 && *v < high - least {
                turns += usize::from(way > 0);
                (way, low) = (-1, *v);
            } else if way <= 0 && *v > low + least {
                turns += usize::from(way < 0);
                (way, high) = (1, *v);
            }
        }
        turns
    }

    #[test]
    fn it_comes_down_once_and_does_not_wobble() {
        for bird in woods().iter().flatten() {
            let f = frame(bird.kind);
            for (k, stay) in bird.stays.iter().enumerate() {
                if stay.sets_out >= stay.there || stay.spot.on == On::Away {
                    continue;
                }
                // On the snow it soon walks off.
                let long = if stay.spot.on == On::Snow { 0.7 } else if bird.kind == Kind::Owl { 4.5 } else { 3.4 };
                let held: Vec<Held> = (0..(long * 60.0) as usize).map(|n| bird.held(k, stay.there + n as f32 / 60.0)).collect();
                let (s, c) = stay.spot.yaw.sin_cos();
                // Down on its legs and up again, forward and back.
                let ways: [(&str, f32, usize, Box<dyn Fn(&Held) -> f32>); 5] = [
                    ("down", 0.03 * f.high, 2, Box::new(|h| h.at[2])),
                    ("ahead", 0.05 * f.high, 2, Box::new(move |h| h.at[0] * c + h.at[1] * s)),
                    ("aside", 0.05 * f.high, 2, Box::new(move |h| h.at[1] * c - h.at[0] * s)),
                    ("pitch", 0.05, 2, Box::new(|h| h.pitch)),
                    ("roll", 0.03, 1, Box::new(|h| h.roll)),
                ];
                for (name, least, most, of) in ways {
                    let turns = turns_back(&held.iter().map(of).collect::<Vec<_>>(), least);
                    assert!(turns <= most, "{:?} goes {turns} times back and forth ({name}) at {}", bird.kind, stay.there);
                }
            }
        }
    }

    #[test]
    fn a_foot_on_the_snow_stays_where_it_is() {
        for bird in woods().iter().flatten().filter(|b| b.kind != Kind::Owl) {
            let (mut slid, mut all) = (0, 0);
            for (k, stay) in bird.stays.iter().enumerate().filter(|(_, s)| s.spot.on == On::Snow && s.sets_out < s.there) {
                let mut last: Option<[V3; 2]> = None;
                for n in 0..((bird.until(k) - stay.there) * 60.0) as usize {
                    let feet = bird.held(k, stay.there + n as f32 / 60.0).feet;
                    if let Some(was) = last {
                        let went = [0, 1].map(|i| length(sub(feet[i], was[i])));
                        // One of them moves, or both in a hop; but then fast.
                        all += 1;
                        slid += usize::from(went.iter().any(|v| (0.0004..0.0011).contains(v)));
                    }
                    last = Some(feet);
                }
            }
            assert!(all == 0 || slid as f32 / (all as f32) < 0.07, "{:?} slides {slid} of {all}", bird.kind);
        }
    }

    #[test]
    fn a_dove_walks_in_bows() {
        for bird in woods().iter().flatten().filter(|b| b.kind == Kind::Dove) {
            let neck = frame(Kind::Dove).neck;
            for (k, stay) in bird.stays.iter().enumerate().filter(|(_, s)| s.spot.on == On::Snow && s.sets_out < s.there) {
                let mut last: Option<(f32, f32)> = None;
                for n in 60..((bird.until(k) - stay.there) * 60.0) as usize {
                    let h = bird.held(k, stay.there + n as f32 / 60.0);
                    assert!(length(h.reach) < 0.115, "its neck is {} long after {n}", length(sub(add(h.reach, neck), [0.0; 3])));
                    if let Some((yaw, rate)) = last {
                        // It neither spins round nor starts to turn at once.
                        let now = bearing(yaw, h.yaw) * 60.0;
                        assert!(now.abs() < 2.5 && (now - rate).abs() * 60.0 < 20.0, "turns {now} after {rate}, {n} of {}", ((bird.until(k) - stay.there) * 60.0) as usize);
                        last = Some((h.yaw, now));
                    } else {
                        last = Some((h.yaw, 0.0));
                    }
                }
            }
        }
    }

    #[test]
    fn they_come_down_in_many_places() {
        for flock in woods() {
            for bird in flock.iter().filter(|b| b.kind != Kind::Owl) {
                let mut places: Vec<V3> = Vec::new();
                for s in &bird.stays {
                    if places.iter().all(|p| length(sub(*p, s.spot.at)) > 0.3) {
                        places.push(s.spot.at);
                    }
                }
                assert!(places.len() > 10, "{:?} knows {} places of {}", bird.kind, places.len(), bird.stays.len());
            }
        }
    }

    #[test]
    fn no_two_sit_in_one_place() {
        for flock in woods() {
            for n in 0..(flock[0].round / 2.0) as usize {
                let all: Vec<V3> = flock.iter().filter_map(|b| {
                    let (k, t) = b.now(n as f32 * 2.0);
                    (t >= b.stays[k].there && b.stays[k].spot.on != On::Away).then(|| b.pose(n as f32 * 2.0).mid)
                }).collect();
                for (i, a) in all.iter().enumerate() {
                    assert!(all[i + 1..].iter().all(|b| length(sub(*a, *b)) > 0.12), "at {}: {all:.2?}", n * 2);
                }
            }
        }
    }

    #[test]
    fn the_owl_is_seldom_there_and_the_others_always() {
        for bird in woods().iter().flatten() {
            let part = (0..900).filter(|n| bird.pose(*n as f32).wide > 0.0).count() as f32 / 900.0;
            assert!(if bird.kind == Kind::Owl { (0.20..0.65).contains(&part) } else { part == 1.0 }, "{:?}: {part}", bird.kind);
        }
    }
}
