//! What the rabbits do: feed with their heads down, shuffle on a little, sit
//! up and listen, wash, and now and then bound off to another place. All of
//! it is laid out once for the round the birds have too, so that neither gets
//! in the way of the other, and follows from the time alone.

use std::f32::consts::{PI, TAU};

use super::flock::Bird;
use super::gait::{blurred, foot, Print, Track};
use super::joints::{turned, Pose};
use super::perches::{length, Lawn};
use super::rabbits::{joined, Crouched, HOLDS};
use super::shape::{mix, sub, Dice, V3};

/// How many moments a second are kept of it.
const RATE: f32 = 30.0;
/// How many of them there are, and how much room each has to have about it.
const MANY: usize = 3;
const ROOM: f32 = 0.15;

pub(super) struct Rabbit {
    track: Track<HOLDS>,
    round: f32,
}

impl Rabbit {
    pub(super) fn pose(&self, secs: f32) -> Pose {
        joined(&self.held(secs))
    }

    fn held(&self, secs: f32) -> Crouched {
        Crouched::of(&self.track.at(secs.rem_euclid(self.round)))
    }
}

/// A number that goes straight from one value to the next at the times it is
/// told, and is smoothed afterward.
struct Line(Vec<(f32, f32)>);

impl Line {
    fn from(v: f32) -> Self {
        Self(vec![(-10.0, v)])
    }

    fn at(&self, t: f32) -> f32 {
        let k = self.0.partition_point(|p| p.0 <= t);
        match (k.checked_sub(1).map(|k| self.0[k]), self.0.get(k)) {
            (Some((a, v)), Some((b, w))) => mix(v, *w, (t - a) / (b - a).max(1e-6)),
            (Some((_, v)), None) | (None, Some(&(_, v))) => v,
            (None, None) => 0.0,
        }
    }

    /// From what it is at `from` to `v` at `till`; what was laid for later is
    /// not meant any more.
    fn goes(&mut self, from: f32, till: f32, v: f32) {
        let was = self.at(from);
        self.0.retain(|p| p.0 < from);
        self.0.push((from, was));
        self.0.push((till.max(from + 1e-3), v));
    }

    fn smooth(&self, many: usize, soft: f32) -> Vec<f32> {
        let mut k = 0;
        let raw = (0..many)
            .map(|i| {
                let t = i as f32 / RATE;
                while self.0.get(k + 1).is_some_and(|p| p.0 <= t) {
                    k += 1;
                }
                let (a, v) = self.0[k];
                self.0.get(k + 1).map_or(v, |(b, w)| mix(v, *w, ((t - a) / (b - a)).clamp(0.0, 1.0)))
            })
            .collect();
        blurred(raw, soft * RATE)
    }
}

/// Who is where at which time, twice a second.
struct Traffic(Vec<Vec<V3>>);

impl Traffic {
    /// How near anybody comes to a place between two times.
    fn near(&self, at: V3, (from, to): (f32, f32)) -> f32 {
        let (a, b) = ((from.max(0.0) * 2.0) as usize, (to.max(0.0) * 2.0).ceil() as usize);
        self.0.iter().flat_map(|one| one.iter().take(b + 1).skip(a)).map(|p| length(sub(*p, at))).fold(f32::MAX, f32::min)
    }
}

/// The open snow as a rabbit sees it: where there is room for it, in squares
/// of two of the lawn's.
struct Field<'a> {
    lawn: &'a Lawn,
    free: Vec<bool>,
}

const CELL: f32 = 0.10;
const FROM: [f32; 2] = [-4.2, 4.6];
const SIZE: (usize, usize) = (84, 80);

impl<'a> Field<'a> {
    fn new(lawn: &'a Lawn) -> Self {
        // Not out at the side, where nobody would see it.
        let free = (0..SIZE.0 * SIZE.1).map(|n| Self::middle(n)).map(|p| p[0].abs() < 0.60 * p[1] && lawn.has_room(p, ROOM)).collect();
        Self { lawn, free }
    }

    fn middle(n: usize) -> [f32; 2] {
        [FROM[0] + (n % SIZE.0) as f32 * CELL, FROM[1] + (n / SIZE.0) as f32 * CELL]
    }

    fn cell(p: [f32; 2]) -> usize {
        let at = |c: usize, most: usize| ((p[c] - FROM[c]) / CELL).round().clamp(0.0, most as f32 - 1.0) as usize;
        at(1, SIZE.1) * SIZE.0 + at(0, SIZE.0)
    }

    /// From which square one comes to each on the shortest way from `at`, and
    /// how many squares that is. None for what is out of reach.
    fn ways(&self, at: [f32; 2]) -> Vec<Option<(usize, u32)>> {
        let first = Self::cell(at);
        let mut from = vec![None; self.free.len()];
        from[first] = Some((first, 0));
        let mut next = std::collections::VecDeque::from([first]);
        while let Some(n) = next.pop_front() {
            let (x, y, far) = (n % SIZE.0, n / SIZE.0, from[n].map_or(0, |f: (usize, u32)| f.1));
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (x, y) = (x as i32 + a, y as i32 + b);
                if x < 0 || y < 0 || x as usize >= SIZE.0 || y as usize >= SIZE.1 {
                    continue;
                }
                let k = y as usize * SIZE.0 + x as usize;
                if self.free[k] && from[k].is_none() {
                    from[k] = Some((n, far + 1));
                    next.push_back(k);
                }
            }
        }
        from
    }

    /// The corners on the way to a square, straight wherever that is open.
    fn path(&self, at: [f32; 2], ways: &[Option<(usize, u32)>], to: usize) -> Vec<[f32; 2]> {
        let mut all = vec![to];
        while let Some((before, _)) = ways[all[all.len() - 1]].filter(|w| w.0 != all[all.len() - 1]) {
            all.push(before);
        }
        all.reverse();
        let mut path = Vec::new();
        let (mut here, mut k) = (at, 0);
        while k + 1 < all.len() {
            let seen = (k + 1..all.len()).rev().find(|n| self.lawn.is_open(here, Self::middle(all[*n]), ROOM * 0.9)).unwrap_or(k + 1);
            here = Self::middle(all[seen]);
            path.push(here);
            k = seen;
        }
        path
    }
}

/// How it holds itself when it does nothing: its hindquarters' height, how
/// far its front is raised, its chest and its head from there, and how its
/// ears are.
#[derive(Clone, Copy)]
struct How {
    up: f32,
    pitch: f32,
    chest: [f32; 2],
    leans: f32,
    head: [f32; 2],
    nods: f32,
    ears: f32,
}

const CROUCHED: How = How { up: 0.071, pitch: 0.12, chest: [0.095, 0.070], leans: 0.06, head: [0.158, 0.124], nods: -0.08, ears: 0.55 };
const FEEDS: How = How { up: 0.076, pitch: 0.00, chest: [0.108, 0.064], leans: -0.20, head: [0.190, 0.064], nods: -0.92, ears: 0.62 };
const ALERT: How = How { up: 0.080, pitch: 0.42, chest: [0.086, 0.112], leans: 0.62, head: [0.130, 0.184], nods: 0.02, ears: 1.0 };
const UPRIGHT: How = How { up: 0.094, pitch: 0.86, chest: [0.052, 0.170], leans: 1.10, head: [0.074, 0.248], nods: 0.04, ears: 1.0 };
const WASHES: How = How { up: 0.080, pitch: 0.46, chest: [0.082, 0.114], leans: 0.66, head: [0.126, 0.176], nods: -0.55, ears: 0.45 };

/// Where its toes and its paws are when it sits, ahead of its hindquarters'
/// middle and to the side.
const TOES: [f32; 2] = [0.042, 0.046];
const PAWS: [f32; 2] = [0.136, 0.022];

/// A rabbit while its round is laid out.
struct Goer<'a> {
    lawn: &'a Lawn,
    dice: Dice,
    t: f32,
    at: [f32; 2],
    facing: f32,
    soles: [Vec<Print>; 2],
    paws: [Vec<Print>; 2],
    /// How high a foot is lifted on its way there.
    lifts: Vec<(f32, f32, f32)>,
    base: [Line; 2],
    yaw: Line,
    up: Line,
    pitch: Line,
    chest: [Line; 3],
    leans: Line,
    head: [Line; 3],
    looks: [Line; 3],
    ears: [[Line; 2]; 2],
    heels: Line,
    hangs: Line,
    washes: Line,
    /// When it nibbles, and when it rubs its face.
    nibbles: Line,
    rubs: Line,
}

impl Goer<'_> {
    fn ahead(&self, at: [f32; 2], [far, aside]: [f32; 2]) -> [f32; 2] {
        let v = turned([far, aside, 0.0], self.facing);
        [at[0] + v[0], at[1] + v[1]]
    }

    /// Into that posture within `takes` seconds.
    fn is(&mut self, how: How, takes: f32) {
        let (from, till) = (self.t, self.t + takes);
        let set = |line: &mut Line, v: f32| line.goes(from, till, v);
        set(&mut self.up, how.up);
        set(&mut self.pitch, how.pitch);
        set(&mut self.leans, how.leans);
        set(&mut self.heels, 0.0);
        for (line, v) in self.chest.iter_mut().zip([how.chest[0], 0.0, how.chest[1]]) {
            set(line, v);
        }
        for (line, v) in self.head.iter_mut().zip([how.head[0], 0.0, how.head[1]]) {
            set(line, v);
        }
        for (line, v) in self.looks.iter_mut().zip([0.0, how.nods, 0.0]) {
            set(line, v);
        }
        for ear in &mut self.ears {
            set(&mut ear[0], how.ears);
        }
    }

    /// An ear, or both, to another side.
    fn hears(&mut self, at: f32) {
        for n in 0..2 {
            if self.dice.roll() < 0.65 {
                let to = self.dice.between(-0.2, 1.7);
                self.ears[n][1].goes(at + 0.05 * n as f32, at + 0.22, to);
            }
        }
    }

    fn sets(&mut self, hind: bool, side: usize, (lifts, lands): (f32, f32), ahead: f32) {
        let [far, apart] = if hind { TOES } else { PAWS };
        let at = self.ahead(self.at, [far + ahead, if side == 0 { apart } else { -apart }]);
        let prints = if hind { &mut self.soles } else { &mut self.paws };
        prints[side].push(Print { lifts, lands, at });
    }

    /// Sitting, with its head up, as still as it can be.
    fn crouches(&mut self, secs: f32) {
        self.is(CROUCHED, 0.35);
        let till = self.t + secs;
        while self.t < till {
            self.t += self.dice.between(0.9, 3.2).min((till - self.t).max(0.05) + 0.01);
            let turn = self.dice.about(0.35);
            self.looks[0].goes(self.t, self.t + 0.25, turn);
            let at = self.t;
            self.hears(at);
        }
    }

    /// Up to listen: on its forepaws, or quite on its hind legs.
    fn listens(&mut self, upright: bool) {
        let takes = if upright { 0.42 } else { 0.30 };
        self.is(if upright { UPRIGHT } else { ALERT }, takes);
        self.hangs.goes(self.t + 0.05, self.t + takes, f32::from(upright));
        self.t += takes + 0.1;
        for _ in 0..2 + (self.dice.roll() * 3.0) as usize {
            let turn = self.dice.about(0.95);
            let nods = self.dice.about(0.08);
            self.looks[0].goes(self.t, self.t + 0.16, turn);
            self.looks[1].goes(self.t, self.t + 0.16, nods);
            self.head[1].goes(self.t, self.t + 0.18, 0.010 * turn);
            let at = self.t + 0.3;
            self.hears(at);
            // Then it does not move a hair.
            self.t += self.dice.between(0.8, 2.6);
        }
        self.is(CROUCHED, 0.34);
        self.hangs.goes(self.t, self.t + 0.26, 0.0);
        self.t += 0.45;
    }

    /// Its nose in the snow, for what is under it.
    fn feeds(&mut self, secs: f32) {
        self.is(FEEDS, 0.40);
        let till = self.t + secs;
        self.t += 0.35;
        while self.t < till {
            self.nibbles.goes(self.t, self.t + 0.12, 1.0);
            let turn = self.dice.about(0.45);
            let far = FEEDS.head[0] + self.dice.about(0.010);
            self.looks[0].goes(self.t, self.t + 0.35, turn);
            self.head[1].goes(self.t, self.t + 0.35, 0.030 * turn);
            self.head[0].goes(self.t, self.t + 0.35, far);
            let long = self.dice.between(0.7, 2.0);
            self.nibbles.goes(self.t + long * 0.75, self.t + long * 0.75 + 0.12, 0.0);
            if self.dice.roll() < 0.35 {
                let at = self.t + 0.5;
                self.hears(at);
            }
            self.t += long;
            if self.dice.roll() < 0.22 {
                // Its head up for a moment, still chewing.
                self.head[2].goes(self.t, self.t + 0.22, 0.120);
                self.looks[1].goes(self.t, self.t + 0.22, -0.12);
                self.nibbles.goes(self.t + 0.2, self.t + 0.3, 0.8);
                self.t += self.dice.between(0.9, 2.2);
                self.nibbles.goes(self.t, self.t + 0.1, 0.0);
                self.head[2].goes(self.t, self.t + 0.30, FEEDS.head[1]);
                self.looks[1].goes(self.t, self.t + 0.30, FEEDS.nods);
                self.t += 0.35;
            }
        }
    }

    /// A little way on as it feeds: one paw, the other, and both hind feet
    /// after them.
    fn shuffles(&mut self, long: f32) {
        let turn = self.dice.about(0.40);
        self.facing += turn;
        let from = self.at;
        self.at = self.ahead(from, [long, 0.0]);
        if !self.lawn.is_open(from, self.at, ROOM) {
            (self.at, self.facing) = (from, self.facing - turn);
            return;
        }
        let t = self.t;
        self.sets(false, 0, (t, t + 0.18), 0.0);
        self.sets(false, 1, (t + 0.20, t + 0.38), 0.0);
        self.lifts.push((t, t + 0.40, 0.020));
        // Its back gets long, and then short again.
        let far = self.chest[0].at(t);
        self.chest[0].goes(t, t + 0.36, far + 0.75 * long);
        self.head[0].goes(t, t + 0.36, FEEDS.head[0] + 0.75 * long);
        let hop = (t + 0.46, t + 0.68);
        self.sets(true, 0, hop, 0.0);
        self.sets(true, 1, (hop.0, hop.1 + 0.02), 0.0);
        self.lifts.push((hop.0, hop.1 + 0.02, 0.026));
        let up = self.up.at(t);
        self.up.goes(hop.0, hop.0 + 0.10, up + 0.020);
        self.up.goes(hop.0 + 0.10, hop.1 + 0.04, up);
        self.heels.goes(hop.0 - 0.06, hop.0 + 0.04, 0.8);
        self.heels.goes(hop.0 + 0.10, hop.1, 0.0);
        self.chest[0].goes(hop.0, hop.1, far);
        self.head[0].goes(hop.0, hop.1, FEEDS.head[0]);
        for c in 0..2 {
            self.base[c].goes(hop.0 - 0.02, hop.1, self.at[c]);
        }
        self.yaw.goes(t + 0.1, hop.1, self.facing);
        self.t = hop.1 + self.dice.between(0.10, 0.50);
    }

    /// Up on its haunches, and its paws over its face.
    fn washes(&mut self) {
        self.is(WASHES, 0.35);
        self.washes.goes(self.t + 0.10, self.t + 0.42, 1.0);
        self.t += 0.45;
        for _ in 0..2 + (self.dice.roll() * 3.0) as usize {
            let long = self.dice.between(0.7, 1.7);
            self.rubs.goes(self.t, self.t + 0.10, 1.0);
            let turn = self.dice.about(0.30);
            self.looks[2].goes(self.t, self.t + 0.25, turn);
            self.rubs.goes(self.t + long, self.t + long + 0.12, 0.0);
            self.t += long + self.dice.between(0.15, 0.6);
        }
        self.washes.goes(self.t, self.t + 0.30, 0.0);
        self.t += 0.20;
        self.is(CROUCHED, 0.40);
        self.t += 0.5;
    }

    /// Bound after bound along a way. Its hind feet throw it forward, it
    /// comes down on its paws, and its hind feet reach past them again.
    fn bounds(&mut self, way: &[[f32; 2]], haste: f32) {
        self.is(CROUCHED, 0.20);
        self.nibbles.goes(self.t, self.t + 0.05, 0.0);
        self.t += 0.22;
        // It gathers itself first.
        self.up.goes(self.t, self.t + 0.14, CROUCHED.up - 0.010);
        self.chest[0].goes(self.t, self.t + 0.14, 0.092);
        self.t += 0.15;
        let whole: f32 = way.iter().scan(self.at, |a, p| { let d = (p[0] - a[0]).hypot(p[1] - a[1]); *a = *p; Some(d) }).sum();
        let (mut done, mut first, mut corner) = (0.0, true, 0);
        for _ in 0..60 {
            while corner < way.len() && (way[corner][0] - self.at[0]).hypot(way[corner][1] - self.at[1]) < 0.10 {
                corner += 1;
            }
            let Some(to) = way.get(corner) else { break };
            let left = (to[0] - self.at[0]).hypot(to[1] - self.at[1]);
            let turn = ((to[1] - self.at[1]).atan2(to[0] - self.at[0]) - self.facing + 3.0 * PI).rem_euclid(TAU) - PI;
            let bends = turn.clamp(-0.75, 0.75);
            let straight = 1.0 - 0.75 * (turn.abs() / 1.4).min(1.0);
            // It is off slowly, and comes to a stop the same way.
            let eases = f32::min(done + 0.22, whole - done + 0.10) / 0.7;
            let eases = eases.clamp(0.35, 1.0);
            let long = (haste * self.dice.between(0.88, 1.10) * eases * straight).min(left).max(0.05);
            let last = corner + 1 == way.len() && left - long < 0.10;
            self.bound(long, bends, (first, last));
            done += long;
            first = false;
        }
        // Its feet where they are when it sits.
        let t = self.t;
        self.is(CROUCHED, 0.24);
        self.up.goes(t, t + 0.10, CROUCHED.up - 0.008);
        self.up.goes(t + 0.10, t + 0.30, CROUCHED.up);
        self.t += self.dice.between(0.3, 0.6);
    }

    fn bound(&mut self, long: f32, turn: f32, (first, last): (bool, bool)) {
        let t = self.t;
        let takes = 0.27 + 0.20 * long;
        let on = |f: f32| t + f * takes;
        let s = (long / 0.5).clamp(0.12, 1.25);
        let from = self.at;
        self.facing += turn;
        self.yaw.goes(on(0.05), on(0.75), self.facing);
        self.chest[1].goes(on(0.0), on(0.35), 0.035 * turn);
        self.chest[1].goes(on(0.55), on(1.0), 0.0);
        let to = self.ahead(from, [long, 0.0]);
        for c in 0..2 {
            self.base[c].goes(t, t + takes, to[c]);
        }
        // Its paws, the one a little before the other. They leave the snow
        // while its hind feet are still on their way.
        let lead = usize::from(self.dice.roll() < 0.5);
        self.at = self.ahead(from, [0.55 * long, 0.0]);
        let lifts = if first { on(-0.10) } else { on(-0.30) };
        self.sets(false, lead, (lifts, on(0.42)), 0.0);
        self.sets(false, 1 - lead, (lifts + 0.02, on(0.50)), 0.018);
        self.lifts.push((lifts, on(0.50), 0.022 + 0.035 * s));
        // Its hind feet, side by side past where the paws were.
        self.at = self.ahead(from, [if last { long } else { 0.96 * long }, 0.0]);
        self.sets(true, 0, (on(0.14), on(0.80)), 0.0);
        self.sets(true, 1, (on(0.15), on(0.82)), 0.0);
        self.lifts.push((on(0.14), on(0.82), 0.030 + 0.045 * s));
        self.at = to;
        if last {
            self.sets(false, lead, (on(0.72), on(1.08)), 0.0);
            self.sets(false, 1 - lead, (on(0.76), on(1.16)), 0.0);
            self.lifts.push((on(0.72), on(1.16), 0.030));
        }
        let lays = |line: &mut Line, all: &[(f32, f32)]| {
            for pair in all.windows(2) {
                line.goes(on(pair[0].0), on(pair[1].0), pair[1].1);
            }
        };
        let up = CROUCHED.up;
        lays(&mut self.up, &[(0.0, 0.0), (0.16, up + 0.014 * s), (0.46, up + 0.060 * s), (0.66, up + 0.050 * s), (0.86, up - 0.004), (1.0, up - 0.006)]);
        lays(&mut self.chest[2], &[(0.0, 0.0), (0.20, 0.076 + 0.070 * s), (0.44, 0.078 + 0.018 * s), (0.60, 0.066), (0.82, 0.074 + 0.012 * s), (1.0, 0.074 + 0.026 * s)]);
        lays(&mut self.chest[0], &[(0.0, 0.0), (0.18, 0.108 + 0.036 * s), (0.44, 0.108 + 0.026 * s), (0.76, 0.104 - 0.020 * s), (1.0, 0.104)]);
        // Its back is round when it is short, and nearly straight when it is
        // long.
        lays(&mut self.pitch, &[(0.0, 0.0), (0.18, 0.10 + 0.26 * s), (0.46, 0.05 - 0.26 * s), (0.70, 0.04 - 0.06 * s), (1.0, 0.12 + 0.16 * s)]);
        lays(&mut self.leans, &[(0.0, 0.0), (0.18, 0.08 + 0.26 * s), (0.46, 0.02 - 0.34 * s), (0.72, 0.00 - 0.30 * s), (1.0, 0.10 + 0.06 * s)]);
        lays(&mut self.head[2], &[(0.0, 0.0), (0.24, 0.132 + 0.040 * s), (0.56, 0.124 + 0.004 * s), (1.0, 0.128 + 0.012 * s)]);
        lays(&mut self.head[0], &[(0.0, 0.0), (0.24, 0.172 + 0.032 * s), (0.75, 0.168), (1.0, 0.170)]);
        lays(&mut self.heels, &[(0.0, 0.0), (0.13, 1.25), (0.46, 0.75), (0.78, 0.10), (0.92, 0.0)]);
        for ear in &mut self.ears {
            lays(&mut ear[0], &[(0.0, 0.0), (0.30, 0.55 - 0.28 * s), (0.62, 0.55 + 0.12 * s), (1.0, 0.52)]);
        }
        self.t = on(1.0);
    }
}

/// One that starts at `at`, with all the others where `traffic` has them.
fn one(field: &Field, at: [f32; 2], round: f32, seed: u32, traffic: &Traffic) -> Rabbit {
    let lawn = field.lawn;
    let mut dice = Dice::new(seed);
    let facing = dice.roll() * TAU;
    let none = || Line::from(0.0);
    let ear = || [Line::from(CROUCHED.ears), Line::from(0.75)];
    let mut me = Goer {
        lawn,
        dice,
        t: -1.0,
        at,
        facing,
        soles: [Vec::new(), Vec::new()],
        paws: [Vec::new(), Vec::new()],
        lifts: Vec::new(),
        base: at.map(Line::from),
        yaw: Line::from(facing),
        up: Line::from(CROUCHED.up),
        pitch: Line::from(CROUCHED.pitch),
        chest: [CROUCHED.chest[0], 0.0, CROUCHED.chest[1]].map(Line::from),
        leans: Line::from(CROUCHED.leans),
        head: [CROUCHED.head[0], 0.0, CROUCHED.head[1]].map(Line::from),
        looks: [0.0, CROUCHED.nods, 0.0].map(Line::from),
        ears: [ear(), ear()],
        heels: none(),
        hangs: none(),
        washes: none(),
        nibbles: none(),
        rubs: none(),
    };
    for side in 0..2 {
        me.sets(true, side, (-2.0, -1.0), 0.0);
        me.sets(false, side, (-2.0, -1.0), 0.0);
    }
    let above = |p: [f32; 2]| [p[0], p[1], lawn.high(p[0], p[1]) + 0.10];
    me.t = 0.8;
    // Home again at the end, and there it stays.
    let turns_back = round - 32.0;
    while me.t < turns_back {
        let long = me.dice.between(9.0, 34.0);
        let till = (me.t + long).min(turns_back);
        while me.t < till {
            let luck = me.dice.roll();
            let someone = traffic.near(above(me.at), (me.t, me.t + 2.0)) < 0.55;
            if someone && luck < 0.6 {
                me.listens(false);
            } else if luck < 0.52 {
                let secs = me.dice.between(2.0, 6.0);
                me.feeds(secs);
                for _ in 0..(me.dice.roll() * 2.6) as usize {
                    let long = me.dice.between(0.04, 0.09);
                    me.shuffles(long);
                }
            } else if luck < 0.68 {
                let upright = me.dice.roll() < 0.35;
                me.listens(upright);
            } else if luck < 0.78 {
                me.washes();
            } else {
                let secs = me.dice.between(1.5, 5.0);
                me.crouches(secs);
            }
        }
        // To another place that will be free for a while.
        let ways = field.ways(me.at);
        let near: Vec<usize> = (0..ways.len()).filter(|n| ways[*n].is_some_and(|w| (6..38).contains(&w.1))).collect();
        if near.is_empty() {
            continue;
        }
        let mut best: Option<(f32, Vec<[f32; 2]>)> = None;
        for _ in 0..24 {
            let to = near[(me.dice.roll() * near.len() as f32) as usize % near.len()];
            let path = field.path(me.at, &ways, to);
            let clear = clears(&path, me.at, me.t, traffic, above, 26.0);
            if best.as_ref().is_none_or(|b| clear > b.0) {
                best = Some((clear, path));
            }
            if clear > 0.75 {
                break;
            }
        }
        if let Some((_, path)) = best.filter(|b| b.0 > 0.42) {
            let haste = if me.dice.roll() < 0.25 { 0.62 } else { me.dice.between(0.28, 0.48) };
            me.bounds(&path, haste);
        }
    }
    let ways = field.ways(me.at);
    if ways[Field::cell(at)].is_some() {
        let mut path = field.path(me.at, &ways, Field::cell(at));
        path.push(at);
        for _ in 0..6 {
            if clears(&path, me.at, me.t, traffic, above, 1.0) > 0.42 {
                break;
            }
            me.crouches(2.0);
        }
        me.bounds(&path, 0.45);
    }
    me.settles(at, facing, round);
    me.track(round)
}

/// How near anybody comes to one that goes along a way from now on and then
/// stays `long` where that ends.
fn clears(path: &[[f32; 2]], from: [f32; 2], now: f32, traffic: &Traffic, above: impl Fn([f32; 2]) -> V3, long: f32) -> f32 {
    let (mut at, mut t, mut near) = (from, now + 0.4, f32::MAX);
    for to in path {
        let far = (to[0] - at[0]).hypot(to[1] - at[1]);
        let many = (far / 0.25).ceil().max(1.0) as usize;
        for n in 1..=many {
            let k = n as f32 / many as f32;
            t += far / many as f32 / 1.1;
            near = near.min(traffic.near(above([mix(at[0], to[0], k), mix(at[1], to[1], k)]), (t - 0.8, t + 0.8)));
        }
        at = *to;
    }
    near.min(traffic.near(above(at), (t, t + long)))
}

impl Goer<'_> {
    /// As it was at the start, so that the round can begin again.
    fn settles(&mut self, at: [f32; 2], facing: f32, round: f32) {
        let t = self.t.min(round - 2.0);
        self.t = t;
        // The short way round, or a few turns more than it had.
        self.facing += (facing - self.facing + PI).rem_euclid(TAU) - PI;
        self.at = at;
        self.is(CROUCHED, 0.5);
        for side in 0..2 {
            let when = 0.12 * side as f32;
            self.sets(false, side, (t + when, t + when + 0.2), 0.0);
            self.sets(true, side, (t + 0.4 + 0.5 * when, t + 0.62 + 0.5 * when), 0.0);
            self.ears[side][1].goes(t, t + 0.4, 0.75);
        }
        self.lifts.push((t, t + 0.70, 0.022));
        for c in 0..2 {
            self.base[c].goes(t + 0.1, t + 0.65, at[c]);
        }
        self.yaw.goes(t + 0.1, t + 0.65, self.facing);
        for line in [&mut self.hangs, &mut self.washes, &mut self.nibbles, &mut self.rubs] {
            line.goes(t, t + 0.3, 0.0);
        }
    }

    /// All of it as muscles would have it, moment by moment.
    fn track(self, round: f32) -> Rabbit {
        let many = (round * RATE).ceil() as usize + 1;
        let soft = |line: &Line, s: f32| line.smooth(many, s);
        let three = |lines: &[Line; 3], s: f32| [0, 1, 2].map(|c| soft(&lines[c], s));
        let (base, yaw) = ([soft(&self.base[0], 0.030), soft(&self.base[1], 0.030)], soft(&self.yaw, 0.045));
        let (up, pitch, leans) = (soft(&self.up, 0.028), soft(&self.pitch, 0.036), soft(&self.leans, 0.036));
        let (chest, head, looks) = (three(&self.chest, 0.030), three(&self.head, 0.045), three(&self.looks, 0.050));
        let ears = [0, 1].map(|n: usize| [soft(&self.ears[n][0], 0.055 + 0.012 * n as f32), soft(&self.ears[n][1], 0.050)]);
        let (heels, hangs, washes) = (soft(&self.heels, 0.028), soft(&self.hangs, 0.050), soft(&self.washes, 0.055));
        let (nibbles, rubs) = (soft(&self.nibbles, 0.04), soft(&self.rubs, 0.05));
        let mut lifts = self.lifts.iter().peekable();
        let mut now: Vec<(f32, f32, f32)> = Vec::new();
        let all = (0..many)
            .map(|i| {
                let t = i as f32 / RATE;
                while let Some(l) = lifts.next_if(|l| l.0 <= t + 0.5) {
                    now.push(*l);
                }
                now.retain(|l| l.1 > t - 0.5);
                let high = now.iter().filter(|l| (l.0..=l.1).contains(&t)).map(|l| l.2).fold(0.012, f32::max);
                let steps = |prints: &[Print]| -> V3 {
                    let ([x, y], u) = foot(prints, t, false);
                    [x, y, self.lawn.high(x, y) + 0.004 + if u < 1.0 { high * (PI * u).sin().max(0.0) } else { 0.0 }]
                };
                let at = [base[0][i], base[1][i]];
                let ground = self.lawn.high(at[0], at[1]);
                // What is under its paws carries its chest.
                let there = turned([chest[0][i], chest[1][i], 0.0], yaw[i]);
                let rises = self.lawn.high(at[0] + there[0], at[1] + there[1]) - ground;
                let chews = nibbles[i] * (t * 27.0).sin();
                let rub = rubs[i] * (t * 21.0).sin();
                Crouched {
                    at: [at[0], at[1], ground + up[i]],
                    yaw: yaw[i],
                    pitch: pitch[i] + 0.7 * (rises / chest[0][i].max(0.05)).atan(),
                    chest: [chest[0][i], chest[1][i], chest[2][i] - up[i] + rises],
                    chest_pitch: leans[i] + 0.7 * (rises / chest[0][i].max(0.05)).atan(),
                    head: [head[0][i], head[1][i], head[2][i] - up[i] + 1.4 * rises + 0.0014 * chews - 0.004 * rub],
                    // Its nose is hardly ever still.
                    looks: [looks[0][i], looks[1][i] + 0.030 * chews + 0.10 * rub + 0.006 * (t * 31.0).sin() * (0.5 + 0.5 * (t * 0.9).sin()), looks[2][i]],
                    ears: ears.each_ref().map(|e| [e[0][i], e[1][i]]),
                    soles: [steps(&self.soles[0]), steps(&self.soles[1])],
                    heels: heels[i].max(0.0),
                    paws: [steps(&self.paws[0]), steps(&self.paws[1])],
                    hangs: hangs[i].clamp(0.0, 1.0),
                    washes: washes[i].clamp(0.0, 1.0),
                    breath: (t * 5.2).sin(),
                }
                .all()
            })
            .collect();
        Rabbit { track: Track { rate: RATE, all }, round }
    }
}

/// The rabbits of a wood, among the birds that are there.
pub(super) fn gather(lawn: &Lawn, birds: &[Bird], round: f32, seed: u32) -> Vec<Rabbit> {
    let field = Field::new(lawn);
    let mut dice = Dice::new(seed ^ 0x5eed);
    let many = (round * 2.0) as usize + 2;
    let mut traffic = Traffic(birds.iter().map(|b| (0..many).map(|n| b.pose(n as f32 * 0.5).mid).collect()).collect());
    // Where one can go some way from, and somewhat apart from each other.
    let open: Vec<usize> = (0..field.free.len()).filter(|n| field.free[*n]).collect();
    let mut all: Vec<Rabbit> = Vec::new();
    let mut homes: Vec<[f32; 2]> = Vec::new();
    for _ in 0..400 {
        if all.len() == MANY || open.is_empty() {
            break;
        }
        let at = Field::middle(open[(dice.roll() * open.len() as f32) as usize % open.len()]);
        let apart = homes.iter().all(|h| (h[0] - at[0]).hypot(h[1] - at[1]) > 1.6);
        let high = [at[0], at[1], lawn.high(at[0], at[1]) + 0.1];
        let free = traffic.near(high, (0.0, 14.0)).min(traffic.near(high, (round - 26.0, round))) > 0.6;
        if !apart || !free || field.ways(at).iter().flatten().count() < 260 {
            continue;
        }
        let rabbit = one(&field, at, round, (dice.roll() * 1e6) as u32 + 7, &traffic);
        traffic.0.push((0..many).map(|n| rabbit.held(n as f32 * 0.5).at).collect());
        homes.push(at);
        all.push(rabbit);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::super::wildlife::Animal;
    use super::super::{firs, winter};
    use super::*;

    #[test]
    fn they_are_there_and_go_about_as_rabbits_do() {
        const STEP: f32 = 1.0 / 60.0;
        for (wood, animals) in [firs::animals(5), firs::animals(77)].iter().chain([&*winter::animals(5)]).enumerate() {
            let rabbits: Vec<&Rabbit> = animals.iter().filter_map(|a| if let Animal::Rabbit(r) = a { Some(r) } else { None }).collect();
            assert_eq!(rabbits.len(), MANY, "wood {wood}");
            for (n, rabbit) in rabbits.iter().enumerate() {
                let (mut slid, mut went, mut last) = (0, 0.0, rabbit.held(0.0));
                let mut speed: Option<V3> = None;
                for i in 1..=(rabbit.round / STEP) as usize + 60 {
                    let t = i as f32 * STEP;
                    let h = rabbit.held(t);
                    let pose = joined(&h);
                    assert!(pose.parts.iter().flatten().all(|s| s.is_upright() && s.rows().iter().all(|v| v.is_finite())), "at {t}");
                    let goes = sub(h.at, last.at);
                    let changes = speed.map_or(0.0, |s| length(sub(goes, s)) / STEP);
                    assert!(length(goes) < 0.06 && changes < 0.75, "wood {wood}, rabbit {n}: {} m and {changes} m/s at {t}", length(goes));
                    // A foot stands where it is, or it is off the snow.
                    for (is, was) in h.soles.iter().chain(&h.paws).zip(last.soles.iter().chain(&last.paws)) {
                        let far = (is[0] - was[0]).hypot(is[1] - was[1]);
                        slid += usize::from((0.0006..0.0025).contains(&far));
                    }
                    went += length(goes);
                    (speed, last) = (Some(goes), h);
                }
                let part = slid as f32 / (rabbit.round * 60.0 * 4.0);
                assert!(part < 0.03, "wood {wood}, rabbit {n} slides {part} of the time");
                assert!(went > 12.0, "wood {wood}, rabbit {n} only went {went} m");
            }
            // Not one through the other, nor through a bird.
            for t in 0..rabbits[0].round as usize {
                let at: Vec<(V3, bool)> = animals.iter().map(|a| (a.pose(t as f32).mid, matches!(a, Animal::Rabbit(_)))).collect();
                for (i, (a, one)) in at.iter().enumerate() {
                    for (b, other) in &at[i + 1..] {
                        assert!(!one && !other || length(sub(*a, *b)) > 0.22, "wood {wood}: too near at {t}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_goes_where_it_is_told() {
        let mut line = Line::from(1.0);
        line.goes(1.0, 2.0, 3.0);
        line.goes(1.5, 1.7, 0.0);
        assert_eq!([0.0, 1.5, 1.7, 9.0].map(|t| line.at(t)), [1.0, 2.0, 0.0, 0.0]);
    }
}
