//! How the small birds go about on the snow. What they do is laid out once, as
//! a list of hops and glances, and smoothed as muscles would: a foot stays
//! where it was set down until it is lifted, and the rest follows the feet.

use super::birds::{frame, Kind};
use super::joints::{turned, Held, HOLDS};
use super::perches::{Lawn, Spot};
use super::wings::SHUT;
use super::shape::{add, mix, step, sub, Dice, V3};

/// How many moments a second are kept of it.
const RATE: f32 = 30.0;

/// Values that change at moments, each until the next one.
#[derive(Default)]
struct Keys(Vec<(f32, f32)>);

impl Keys {
    fn from(v: f32) -> Self {
        Self(vec![(f32::MIN, v)])
    }

    fn set(&mut self, at: f32, v: f32) {
        // One that was laid for later is not meant any more.
        while self.0.last().is_some_and(|k| k.0 > at) {
            self.0.pop();
        }
        self.0.push((at, v));
    }

    /// `many` moments of it, each change spread over about four times `soft`
    /// seconds.
    fn smooth(&self, many: usize, rate: f32, soft: f32) -> Vec<f32> {
        let mut next = 0;
        let raw: Vec<f32> = (0..many)
            .map(|i| {
                let t = i as f32 / rate;
                while self.0.get(next + 1).is_some_and(|k| k.0 <= t) {
                    next += 1;
                }
                // A change between two moments counts for its part.
                match self.0.get(next + 1) {
                    Some((at, v)) if (at - t) * rate < 1.0 => mix(self.0[next].1, *v, 1.0 - (at - t) * rate),
                    _ => self.0[next].1,
                }
            })
            .collect();
        blurred(raw, soft * rate)
    }
}

/// Each value as a bell of its neighbors makes it, `soft` of them wide.
fn blurred(raw: Vec<f32>, soft: f32) -> Vec<f32> {
    let reach = (soft * 3.0).ceil() as i32;
    if soft < 0.2 {
        return raw;
    }
    let bell: Vec<f32> = (-reach..=reach).map(|k| (-0.5 * (k as f32 / soft).powi(2)).exp()).collect();
    let all: f32 = bell.iter().sum();
    let last = raw.len() as i32 - 1;
    (0..=last).map(|i| bell.iter().enumerate().map(|(k, b)| b * raw[(i + k as i32 - reach).clamp(0, last) as usize]).sum::<f32>() / all).collect()
}

/// One of N numbers for every moment of a stay.
#[derive(Clone)]
pub(super) struct Track<const N: usize> {
    pub(super) rate: f32,
    pub(super) all: Vec<[f32; N]>,
}

impl<const N: usize> Track<N> {
    /// Between two moments, as smooth as through all of them.
    pub(super) fn at(&self, secs: f32) -> [f32; N] {
        let last = self.all.len() as i32 - 1;
        let t = (secs * self.rate).clamp(0.0, last as f32);
        let (i, f) = (t as i32, t.fract());
        let [a, b, c, d] = [-1, 0, 1, 2].map(|k| &self.all[(i + k).clamp(0, last) as usize]);
        std::array::from_fn(|n| b[n] + 0.5 * f * (c[n] - a[n] + f * (2.0 * a[n] - 5.0 * b[n] + 4.0 * c[n] - d[n] + f * (3.0 * (b[n] - c[n]) + d[n] - a[n]))))
    }
}

/// Where a foot is set down, when it is lifted for that, and when it is there.
#[derive(Clone, Copy)]
struct Print {
    lifts: f32,
    lands: f32,
    at: [f32; 2],
}

/// Where a foot is at a moment, and how far on its way to the next place.
fn foot(prints: &[Print], t: f32) -> ([f32; 2], f32) {
    let k = prints.iter().rposition(|p| p.lifts <= t).unwrap_or(0);
    let p = &prints[k];
    if t >= p.lands || k == 0 {
        return (p.at, 1.0);
    }
    let u = (t - p.lifts) / (p.lands - p.lifts);
    let from = prints[k - 1].at;
    ([mix(from[0], p.at[0], u), mix(from[1], p.at[1], u)], u)
}

/// Its head over the middle of its feet when it looks about, as it goes, and
/// when it looks for seeds: ahead and up.
const ALERT: [f32; 2] = [0.034, 0.098];
const GOES: [f32; 2] = [0.040, 0.092];
const SEEKS: [f32; 2] = [0.052, 0.062];
/// How it holds its body then, and when it feeds.
const PITCH: f32 = 0.48;
const FEEDS: f32 = -0.20;
/// How far from its feet it pecks, and how far its bill is from the middle of
/// its head.
const PECKS: f32 = 0.070;
const BILL: f32 = 0.0285;

/// It as it goes about, while all of it is laid out.
struct Goer<'a> {
    kind: Kind,
    lawn: &'a Lawn,
    home: [f32; 2],
    dice: Dice,
    t: f32,
    at: [f32; 2],
    facing: f32,
    prints: [Vec<Print>; 2],
    hops: Vec<(f32, f32, f32)>,
    /// Where the head is over the feet: ahead, aside, up; and which way it
    /// looks.
    head: [Keys; 3],
    looks: [Keys; 3],
    yaw: Keys,
    pitch: Keys,
    roll: Keys,
    lift: Keys,
    tail: Keys,
}

impl Goer<'_> {
    fn ahead(&self, far: f32, aside: f32) -> [f32; 2] {
        let v = turned([far, aside, 0.0], self.facing);
        [self.at[0] + v[0], self.at[1] + v[1]]
    }

    fn holds_head(&mut self, at: f32, [ahead, up]: [f32; 2], aside: f32) {
        for (key, v) in self.head.iter_mut().zip([ahead, aside, up]) {
            key.set(at, v);
        }
    }

    fn looks_at(&mut self, at: f32, to: V3) {
        for (key, v) in self.looks.iter_mut().zip(to) {
            key.set(at, v);
        }
    }

    /// Feet for where it stands now, both or the one whose turn it is.
    fn sets(&mut self, side: usize, lifts: f32, lands: f32) {
        let apart = frame(self.kind).apart * if side == 0 { 1.0 } else { -1.0 } + self.dice.about(0.0015);
        let ahead = self.dice.about(0.003);
        let at = self.ahead(ahead, apart);
        self.prints[side].push(Print { lifts, lands, at });
    }

    /// Head up, and a few looks this way and that, now with the one eye and
    /// now with the other.
    fn looks_about(&mut self, many: usize) {
        self.holds_head(self.t, ALERT, 0.0);
        self.pitch.set(self.t, PITCH + self.dice.about(0.06));
        self.lift.set(self.t, 0.0);
        for _ in 0..many {
            let turn = self.dice.about(1.25);
            let to = [turn, self.dice.about(0.22) - 0.03, self.dice.about(0.16)];
            self.looks_at(self.t, to);
            // The neck goes a little with it.
            let to = [ALERT[0] * (1.0 - 0.05 * turn.abs()), ALERT[1] + self.dice.about(0.004)];
            self.holds_head(self.t, to, 0.006 * turn);
            self.t += if self.dice.roll() < 0.3 { self.dice.between(0.22, 0.45) } else { self.dice.between(0.6, 1.9) };
        }
    }

    /// Body down, and one seed after the other.
    fn feeds(&mut self, many: usize) {
        self.pitch.set(self.t, FEEDS);
        self.lift.set(self.t, -0.009);
        self.holds_head(self.t, SEEKS, 0.0);
        self.looks_at(self.t, [0.0, -0.55, 0.0]);
        self.t += self.dice.between(0.22, 0.40);
        for n in 0..many {
            let aside = self.dice.about(0.020);
            let far = PECKS + self.dice.about(0.012);
            // Down until the tip of its bill is in the snow.
            let tilt = -1.12_f32;
            let to = [aside / far, tilt, self.dice.about(0.10)];
            self.looks_at(self.t, to);
            self.holds_head(self.t, [far - BILL * tilt.cos(), -BILL * tilt.sin() - 0.004], aside);
            self.pitch.set(self.t, FEEDS - 0.10);
            self.t += self.dice.between(0.10, 0.17);
            // Up a little, and it has it.
            self.pitch.set(self.t, FEEDS + 0.02);
            let up = self.dice.between(0.0, 0.012);
            self.holds_head(self.t, [SEEKS[0], SEEKS[1] + up], aside * 0.6);
            let to = [self.dice.about(0.35), -0.50, self.dice.about(0.12)];
            self.looks_at(self.t, to);
            self.t += self.dice.between(0.16, 0.50);
            if self.dice.roll() < 0.55 {
                // Upright, while it works on the husk.
                self.looks_about(1);
                if n + 1 < many {
                    self.pitch.set(self.t, FEEDS);
                    self.lift.set(self.t, -0.009);
                    self.holds_head(self.t, SEEKS, 0.0);
                    self.looks_at(self.t, [0.0, -0.55, 0.0]);
                    self.t += 0.18;
                }
            }
        }
    }

    /// Somewhere near by where nothing is in its way.
    fn somewhere(&mut self, near: f32, far: f32) -> Option<[f32; 2]> {
        (0..12).find_map(|_| {
            let (a, d) = (self.facing + self.dice.about(1.8), self.dice.between(near, far));
            let to = [self.at[0] + d * a.cos(), self.at[1] + d * a.sin()];
            let keeps = (to[0] - self.home[0]).hypot(to[1] - self.home[1]) < 0.75;
            (keeps && self.lawn.is_open(self.at, to, 0.08)).then_some(to)
        })
    }

    /// Toward a place, turning as it goes.
    fn bears(&self, to: [f32; 2]) -> f32 {
        use std::f32::consts::{PI, TAU};
        ((to[1] - self.at[1]).atan2(to[0] - self.at[0]) - self.facing + 3.0 * PI).rem_euclid(TAU) - PI
    }

    /// Both feet at once, low and quick.
    fn hops(&mut self, to: [f32; 2]) {
        for _ in 0..5 {
            let left = (to[0] - self.at[0]).hypot(to[1] - self.at[1]);
            if left < 0.04 {
                break;
            }
            let turn = self.bears(to).clamp(-0.9, 0.9);
            // It crouches, and is off.
            self.holds_head(self.t, GOES, 0.0);
            self.looks_at(self.t, [0.5 * turn, 0.05, 0.0]);
            self.lift.set(self.t, -0.013);
            self.pitch.set(self.t, PITCH - 0.16);
            self.t += self.dice.between(0.07, 0.10);
            self.facing += turn;
            let long = self.dice.between(0.075, 0.150).min(left) * (1.0 - 0.6 * step(0.3, 0.9, turn.abs()));
            self.at = self.ahead(long, 0.0);
            let air = 0.115 + 0.55 * long;
            self.lift.set(self.t, 0.002);
            self.pitch.set(self.t, PITCH + 0.10);
            self.yaw.set(self.t + 0.35 * air, self.facing);
            for side in 0..2 {
                self.sets(side, self.t, self.t + air + 0.012 * side as f32);
            }
            self.hops.push((self.t, self.t + air, 0.020 + 0.14 * long));
            self.t += air;
            // It comes down on its legs and is low for a moment.
            self.lift.set(self.t, -0.016);
            self.pitch.set(self.t, PITCH - 0.10);
            self.tail.set(self.t - 0.03, 0.10);
            self.tail.set(self.t + 0.09, -0.10);
            self.t += self.dice.between(0.08, 0.13);
            self.lift.set(self.t, 0.0);
            self.pitch.set(self.t, PITCH);
            self.t += if self.dice.roll() < 0.6 { self.dice.between(0.02, 0.10) } else { self.dice.between(0.25, 0.70) };
        }
    }
}

/// All it does on the snow from when it has come down until it leaves, about
/// `secs` later, and where it is then.
pub(super) fn about(kind: Kind, spot: &Spot, secs: f32, seed: u32, lawn: &Lawn) -> (Track<HOLDS>, Spot) {
    let f = frame(kind);
    let at = [spot.at[0], spot.at[1]];
    let none = || Keys::from(0.0);
    let mut me = Goer {
        kind,
        lawn,
        home: at,
        dice: Dice::new(seed),
        t: -1.0,
        at,
        facing: spot.yaw,
        prints: [Vec::new(), Vec::new()],
        hops: Vec::new(),
        head: [ALERT[0], 0.0, ALERT[1]].map(Keys::from),
        looks: [none(), none(), none()],
        yaw: Keys::from(spot.yaw),
        pitch: Keys::from(PITCH),
        roll: none(),
        lift: none(),
        tail: Keys::from(-0.10),
    };
    me.sets(0, -2.0, -1.0);
    me.sets(1, -2.0, -1.0);
    me.t = 0.7;
    let ends = secs - 1.3;
    me.looks_about(2);
    while me.t < ends {
        let luck = me.dice.roll();
        if luck < 0.42 {
            match me.somewhere(0.08, 0.50) {
                Some(to) => me.hops(to),
                None => me.looks_about(1),
            }
        } else if luck < 0.80 {
            let many = 1 + (me.dice.roll() * 2.5) as usize;
            me.feeds(many);
        } else {
            let many = 1 + (me.dice.roll() * 3.0) as usize;
            me.looks_about(many);
        }
    }
    me.looks_about(1);
    let many = (secs.max(me.t) * RATE).ceil() as usize + 2;
    let soft = |k: &Keys, s: f32| k.smooth(many, RATE, s);
    let feet: Vec<[([f32; 2], f32); 2]> = (0..many).map(|i| [0, 1].map(|s| foot(&me.prints[s], i as f32 / RATE))).collect();
    // The body goes with the middle of its feet, but more evenly.
    let body: [Vec<f32>; 2] = [0, 1].map(|c| blurred(feet.iter().map(|f| 0.5 * (f[0].0[c] + f[1].0[c])).collect(), 0.028 * RATE));
    let head = [0, 1, 2].map(|c| soft(&me.head[c], 0.040));
    let looks = [0, 1, 2].map(|c| soft(&me.looks[c], 0.030));
    let (yaw, pitch, roll) = (soft(&me.yaw, 0.035), soft(&me.pitch, 0.040), soft(&me.roll, 0.08));
    let (lift, tail) = (soft(&me.lift, 0.026), soft(&me.tail, 0.030));
    let all = (0..many)
        .map(|i| {
            let t = i as f32 / RATE;
            let arc = me.hops.iter().find(|h| (h.0..h.1).contains(&t)).map_or(0.0, |h| {
                let u = (t - h.0) / (h.1 - h.0);
                4.0 * h.2 * u * (1.0 - u)
            });
            let [x, y] = [body[0][i], body[1][i]];
            let ground = lawn.high(x, y);
            let mut h = Held { at: [x, y, ground + f.stands + lift[i] + arc], yaw: yaw[i], pitch: pitch[i], roll: roll[i], limp: if arc > 0.0 { 0.7 * step(0.0, 0.012, arc) } else { 0.0 }, tail: [tail[i], 1.0], wings: SHUT, ..Held::default() };
            let to = add([x, y, ground + arc], turned([head[0][i], head[1][i], head[2][i]], yaw[i]));
            h.reach = turned(sub(to, h.body().place(f.neck)), -yaw[i]);
            h.looks = [looks[0][i], looks[1][i], looks[2][i]];
            for (to, (at, u)) in h.feet.iter_mut().zip(&feet[i]) {
                *to = [at[0], at[1], lawn.high(at[0], at[1]) + 0.001 + if *u < 1.0 { 0.75 * arc } else { 0.0 }];
            }
            h.all()
        })
        .collect();
    let end = Spot { at: [me.at[0], me.at[1], lawn.high(me.at[0], me.at[1])], yaw: me.facing, ..*spot };
    (Track { rate: RATE, all }, end)
}
