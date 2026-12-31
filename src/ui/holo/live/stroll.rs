//! How a dove goes about on the snow. It is worked out moment by moment: it
//! speeds up, turns and slows down as a body with some weight does, so its
//! way is all bows, and its feet are set down where that takes them. Its head
//! stays where it is while the body goes on below it, and is then put ahead
//! again; it looks first where the rest will turn.

use std::f32::consts::{PI, TAU};

use super::birds::{frame, Kind};
use super::gait::{bearing, Eased, Foot, Others, Track, D, ROOM};
use super::joints::{turned, Held, HOLDS};
use super::lawn::Lawn;
use super::perches::Spot;
use super::shape::{noise, step, sub, Dice, V3};
use super::wings::SHUT;

/// How many moments are worked out for each that is kept.
const FINE: usize = 4;

/// How long a step is, and how far it turns with one.
const STEP: f32 = 0.046;
const TURN: f32 = 0.40;
/// Its head over the middle of its feet as it looks about, as it walks and as
/// it looks for seeds: ahead and up.
const ALERT: [f32; 2] = [0.064, 0.161];
const WALKS: [f32; 2] = [0.084, 0.136];
const SEEKS: [f32; 2] = [0.100, 0.058];
/// How far its bill is from the middle of its head.
const BILL: f32 = 0.0300;
/// How much room it takes as it goes, and how near to a corner it turns on to
/// what is behind that.
const GOES_BY: f32 = 0.05;
const BOW: f32 = 0.06;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Looks,
    Goes([f32; 2]),
    Feeds,
}

/// A dove while all it does is worked out.
struct Dove<'a> {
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
    at: [f32; 2],
    facing: f32,
    speed: Eased,
    turns: Eased,
    pace: f32,
    /// Which way it would rather stand.
    rather: f32,
    feet: [Foot; 2],
    side: usize,
    phase: f32,
    /// Its head in the world; where that should be, ahead of it, aside and
    /// up; and where it stays in the world during a step.
    head: [Eased; 3],
    head_to: V3,
    stays: [f32; 2],
    looks: [Eased; 3],
    looks_to: V3,
    quick: f32,
    /// When it next looks elsewhere, or pecks.
    next: f32,
    pecks: u32,
    down: bool,
    pitch: Eased,
    lift: Eased,
    sway: Eased,
    goes: Eased,
    tail: Eased,
}

impl Dove<'_> {
    /// Where something is that is so far ahead and to the left of it, `secs`
    /// from now if it goes on as it does.
    fn beside(&self, [ahead, aside]: [f32; 2], secs: f32) -> [f32; 2] {
        let mid = self.facing + 0.5 * self.turns.is * secs;
        let far = self.speed.is * secs;
        let v = turned([ahead, aside, 0.0], self.facing + self.turns.is * secs);
        [self.at[0] + far * mid.cos() + v[0], self.at[1] + far * mid.sin() + v[1]]
    }

    fn is_crowded(&self) -> bool {
        self.others.come_near(self.at, ROOM, (self.t, self.t + 0.8))
    }

    /// How it gets somewhere near by, rather ahead of it.
    fn somewhere(&mut self) -> Option<Vec<[f32; 2]>> {
        (0..26).find_map(|n| {
            let wide = if n < 10 { 0.95 } else { PI };
            let (a, d) = (self.facing + self.dice.about(wide), self.dice.between(0.16, 0.75));
            let to = [self.at[0] + d * a.cos(), self.at[1] + d * a.sin()];
            let keeps = (to[0] - self.home[0]).hypot(to[1] - self.home[1]) < 0.80;
            (keeps && !self.others.come_near(to, 1.3 * ROOM, (self.t, self.t + 6.0))).then(|| self.lawn.way(self.at, to, GOES_BY)).flatten()
        })
    }

    /// What it does next.
    fn chooses(&mut self, ends: f32) {
        let luck = self.dice.roll();
        // It seldom does the same again, and mostly feeds where it went to.
        let (goes, feeds) = match self.does {
            Does::Looks => (0.55, 0.40),
            Does::Goes(_) => (0.22, 0.58),
            Does::Feeds => (0.62, 0.0),
        };
        // It makes room for one that comes near, or waits for that.
        self.yields = self.t + 1.0;
        let goes = if self.is_crowded() { 1.0 } else { goes };
        self.does = Does::Looks;
        self.rather = self.facing;
        self.until = self.t + self.dice.between(1.6, 5.0);
        self.next = self.t + self.dice.between(0.05, 0.40);
        self.head_to = [ALERT[0], 0.0, ALERT[1]];
        self.quick = 14.0;
        if self.t >= ends {
            self.until = f32::MAX;
        } else if luck < goes {
            self.then = self.somewhere().unwrap_or_default();
            if let Some(to) = self.then.pop() {
                (self.does, self.until, self.pace) = (Does::Goes(to), self.t + 9.0, self.dice.between(0.095, 0.155));
            }
        } else if luck < goes + feeds {
            (self.does, self.until, self.down) = (Does::Feeds, self.t + 30.0, false);
            self.pecks = 3 + (self.dice.roll() * 7.0) as u32;
            self.next = self.t + self.dice.between(0.35, 0.60);
            // It looks where it will peck, and goes down to that.
            self.head_to = [SEEKS[0], self.dice.about(0.012), SEEKS[1] + 0.010];
            self.looks_to = [self.facing + self.dice.about(0.2), -0.50, 0.0];
            self.quick = 9.0;
        }
    }

    /// How fast it would go and turn now.
    fn steers(&mut self) -> (f32, f32) {
        match self.does {
            Does::Goes(to) => {
                let mut left = (to[0] - self.at[0]).hypot(to[1] - self.at[1]);
                if !self.then.is_empty() {
                    // Round the corner without a stop.
                    if left < BOW {
                        self.does = self.then.pop().map_or(self.does, Does::Goes);
                    }
                    left = 1.0;
                }
                let off = bearing(self.facing, (to[1] - self.at[1]).atan2(to[0] - self.at[0]));
                let nose = self.beside([0.10, 0.0], 0.15);
                if left < 0.05 || self.t > self.until {
                    self.until = self.t;
                    return (0.0, 0.0);
                }
                // It never goes quite straight.
                let strays = 1.5 * (noise(self.t * 0.75, 3.3, self.seed) - 0.5) * step(0.05, 0.25, left);
                // It keeps off an edge on the one side by turning to the other.
                let clear = |a: f32| self.lawn.has_room(self.beside([0.11 * a.cos(), 0.11 * a.sin()], 0.15), 0.05);
                let shies = 1.1 * (f32::from(clear(0.6)) - f32::from(clear(-0.6)));
                let turns = (1.9 * off + strays + shies).clamp(-1.35, 1.35);
                if !self.lawn.has_room(nose, 0.05) {
                    if self.speed.is < 0.02 && off.abs() < 0.3 {
                        self.until = self.t;
                    }
                    return (0.0, turns);
                }
                let slower = 1.0 - 0.60 * step(0.5, 1.7, off.abs());
                ((self.pace * slower).min(0.035 + 1.1 * left), turns)
            }
            // On from seed to seed, a little this way and a little that way.
            Does::Feeds if self.t > self.until - 29.2 => {
                let on = step(0.52, 0.66, noise(self.t * 0.55, 8.1, self.seed));
                let free = self.lawn.has_room(self.beside([0.11, 0.0], 0.2), 0.05);
                (if free { 0.050 * on } else { 0.0 }, 2.2 * (noise(self.t * 0.45, 5.7, self.seed) - 0.5) * on)
            }
            _ => {
                let off = bearing(self.facing, self.rather);
                (0.0, if off.abs() > 0.07 { (2.4 * off).clamp(-1.1, 1.1) } else { 0.0 })
            }
        }
    }

    /// Where it holds its head, and where it looks.
    fn minds(&mut self) {
        match self.does {
            Does::Looks if self.t >= self.next => {
                // Mostly a little on from where it looked, now and then far.
                let was = bearing(self.facing, self.looks_to[0]);
                let wide = if self.dice.roll() < 0.22 { 1.25 } else { 0.42 };
                let to = (0.62 * was + self.dice.about(wide)).clamp(-1.5, 1.5);
                self.looks_to = [self.facing + to, self.dice.about(0.17) - 0.02, 0.10 * to + self.dice.about(0.12)];
                self.quick = (25.0 - 8.0 * (to - was).abs()).max(13.0) * self.dice.between(0.85, 1.1);
                // What it wants to see better it turns to.
                if to.abs() > 0.75 || self.dice.roll() < 0.12 {
                    self.rather = self.facing + self.dice.between(0.35, 0.80) * to;
                }
                self.next = self.t + if self.dice.roll() < 0.35 { self.dice.between(0.25, 0.60) } else { self.dice.between(0.7, 2.4) };
                self.head_to[2] = ALERT[1] + self.dice.about(0.007);
            }
            Does::Feeds if self.t >= self.next => {
                let high = SEEKS[1] + self.dice.between(-0.004, 0.012);
                if self.down || self.pecks == 0 {
                    if self.pecks == 0 {
                        self.until = self.t;
                        return;
                    }
                    // Up a little, and on to the next one.
                    self.down = false;
                    self.pecks -= 1;
                    let aside = self.dice.about(0.024);
                    self.head_to = [SEEKS[0] + self.dice.about(0.008), aside, high];
                    self.looks_to = [self.facing + 9.0 * aside + self.dice.about(0.22), -0.55 + self.dice.about(0.12), self.dice.about(0.14)];
                    self.quick = 17.0;
                    self.next = self.t + if self.dice.roll() < 0.6 { self.dice.between(0.20, 0.42) } else { self.dice.between(0.5, 1.2) };
                } else {
                    self.down = true;
                    let (far, tilt) = (0.114 + self.dice.about(0.013), -1.10 + self.dice.about(0.08));
                    let aside = 0.7 * self.head_to[1] + self.dice.about(0.012);
                    self.head_to = [far - BILL * tilt.cos(), aside, -BILL * tilt.sin() - 0.004];
                    self.looks_to = [self.facing + aside / far, tilt, self.dice.about(0.10)];
                    self.quick = 27.0;
                    self.next = self.t + self.dice.between(0.15, 0.21);
                }
            }
            _ => {}
        }
    }

    /// One foot after the other, as fast as it goes or turns.
    fn treads(&mut self) {
        let f = frame(Kind::Dove);
        let beat = (self.speed.is / STEP).hypot(self.turns.is / TURN);
        let own = |side: usize| [0.0, f.apart * if side == 0 { 1.0 } else { -1.0 }];
        if beat > 0.75 {
            let beat = beat.clamp(1.7, 3.7);
            self.phase += beat * D;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.side = 1 - self.side;
                let takes = 0.62 / beat;
                // It is under its body in the middle of the time it stands.
                let to = self.beside(own(self.side), 0.5 * takes + 0.92 / beat);
                self.lifts(self.side, to, takes);
                self.strides(beat);
            }
            return;
        }
        self.phase = 0.85;
        // At rest the feet come to stand side by side.
        if self.feet.iter().all(|k| k.lands + 0.05 < self.t) {
            let off = |side: usize| {
                let (is, to) = (self.feet[side].to, self.beside(own(side), 0.0));
                (is[0] - to[0]).hypot(is[1] - to[1])
            };
            let side = usize::from(off(1) > off(0));
            if off(side) > 0.014 {
                let to = self.beside(own(side), 0.0);
                self.lifts(side, to, 0.14);
            }
        }
    }

    fn lifts(&mut self, side: usize, to: [f32; 2], takes: f32) {
        let foot = &mut self.feet[side];
        *foot = Foot { from: foot.at(self.t).0, to, lifts: self.t, lands: self.t + takes, high: 0.015 };
    }

    /// With a step its head goes to where the body will be, and stays there
    /// until the next.
    fn strides(&mut self, beat: f32) {
        let Does::Goes(to) = self.does else { return };
        self.stays = self.beside(WALKS_AT, 0.62 / beat);
        let off = bearing(self.facing, (to[1] - self.at[1]).atan2(to[0] - self.at[0])).clamp(-1.2, 1.2);
        let glance = if self.dice.roll() < 0.14 { self.dice.about(0.75) } else { self.dice.about(0.10) };
        self.looks_to = [self.facing + 0.4 * self.turns.is / beat + 0.42 * off + glance, self.dice.about(0.05) - 0.03, 0.06 * off + self.dice.about(0.04)];
        self.quick = 20.0;
    }

    /// One moment on.
    fn lives(&mut self, ends: f32) {
        // What it is at is done with when it is time to leave.
        let leaves = self.t >= ends && self.until < f32::MAX;
        if self.t >= self.until || leaves || !matches!(self.does, Does::Goes(_)) && self.t > self.yields && self.t < ends && self.is_crowded() {
            self.chooses(ends);
        }
        let (speed, turns) = self.steers();
        self.speed.to(speed, 7.0);
        self.turns.to(turns, 6.5);
        let mid = self.facing + 0.5 * self.turns.is * D;
        let next = [self.at[0] + self.speed.is * mid.cos() * D, self.at[1] + self.speed.is * mid.sin() * D];
        if self.lawn.has_room(next, 0.04) {
            self.at = next;
        } else {
            // Up to the edge, and no farther.
            self.speed = Eased::new(0.0);
        }
        self.facing += self.turns.is * D;
        self.minds();
        self.treads();
        // Where its head has to be in the world.
        let going = matches!(self.does, Does::Goes(_)) && self.speed.is > 0.030;
        if !going {
            self.stays = self.beside(WALKS_AT, 0.0);
        }
        let look = bearing(self.facing, self.looks_to[0]).clamp(-1.75, 1.75);
        let (to, high, quick) = match self.does {
            Does::Goes(_) if going => (self.stays, WALKS[1], 24.0),
            Does::Goes(_) => (self.stays, WALKS[1], 13.0),
            Does::Looks => (self.beside([ALERT[0] - 0.007 * look.abs(), 0.009 * look], 0.0), self.head_to[2], 12.0),
            Does::Feeds => (self.beside([self.head_to[0], self.head_to[1]], 0.0), self.head_to[2], self.quick),
        };
        // Bent down it goes by the snow below its bill, not below its feet, as
        // far as its neck can follow a slope down.
        let mut ground = self.lawn.high(self.at[0], self.at[1]);
        if self.does == Does::Feeds {
            ground = self.lawn.high(to[0], to[1]).max(ground - 0.008);
        }
        for (k, to) in self.head.iter_mut().zip([to[0], to[1], ground + high]) {
            k.to(to, quick);
        }
        for (k, to) in self.looks.iter_mut().zip([self.facing + look, self.looks_to[1], self.looks_to[2]]) {
            k.to(to, self.quick);
        }
        let (pitch, lift) = match self.does {
            Does::Looks => (0.42, 0.002),
            Does::Goes(_) => (0.21, 0.0),
            Does::Feeds => (if self.down { -0.36 } else { -0.27 }, -0.007),
        };
        let moves = self.goes.is;
        self.pitch.to(pitch + 0.02 * (self.t * 0.6).sin(), if self.does == Does::Feeds { 9.0 } else { 6.0 });
        self.lift.to(lift, 7.0);
        self.goes.to(f32::from(self.speed.is > 0.025), 7.0);
        self.sway.to(if self.side == 0 { -moves } else { moves }, 10.0);
        self.tail.to(-0.10 + 0.05 * self.sway.is.abs(), 9.0);
        self.t += D;
    }

    fn held(&self) -> Held {
        let f = frame(Kind::Dove);
        let sway = self.sway.is;
        // Its weight is over the foot it stands on, and it is lowest while it
        // is on both.
        let aside = turned([0.0, 0.0035 * sway + 0.0015 * (self.t * 0.8).sin(), 0.0], self.facing);
        let [x, y] = [self.at[0] + aside[0], self.at[1] + aside[1]];
        let bob = -0.0020 * self.goes.is * (TAU * self.phase).cos() + 0.0006 * (self.t * 6.5).sin();
        let mut h = Held {
            at: [x, y, self.lawn.high(self.at[0], self.at[1]) + f.stands + self.lift.is + bob],
            yaw: self.facing + 0.045 * sway,
            pitch: self.pitch.is,
            roll: -0.055 * sway,
            tail: [self.tail.is, 1.0],
            wings: SHUT,
            ..Held::default()
        };
        h.reach = turned(sub(self.head.map(|k| k.is), h.body().place(f.neck)), -h.yaw);
        h.looks = [self.looks[0].is - h.yaw, self.looks[1].is, self.looks[2].is];
        h.feet = self.feet.map(|k| {
            let (at, up) = k.at(self.t);
            [at[0], at[1], self.lawn.high(at[0], at[1]) + 0.001 + up]
        });
        h
    }
}

/// As `beside` takes it.
const WALKS_AT: [f32; 2] = [WALKS[0], 0.0];

/// All it does on the snow from when it has come down until it leaves, `secs`
/// later, and where it is then.
pub(super) fn about(spot: &Spot, secs: f32, seed: u32, lawn: &Lawn, others: &Others) -> (Track<HOLDS>, Spot) {
    let at = [spot.at[0], spot.at[1]];
    let apart = frame(Kind::Dove).apart;
    let foot = |side: f32| {
        let v = turned([0.0, side * apart, 0.0], spot.yaw);
        let to = [at[0] + v[0], at[1] + v[1]];
        Foot { from: to, to, lifts: -2.0, lands: -1.0, high: 0.0 }
    };
    let ahead = turned([ALERT[0], 0.0, 0.0], spot.yaw);
    let mut me = Dove {
        lawn,
        others,
        dice: Dice::new(seed),
        seed,
        home: at,
        t: 0.0,
        does: Does::Looks,
        then: Vec::new(),
        until: 0.0,
        yields: 1.4,
        at,
        facing: spot.yaw,
        speed: Eased::new(0.0),
        turns: Eased::new(0.0),
        pace: 0.12,
        rather: spot.yaw,
        feet: [foot(1.0), foot(-1.0)],
        side: 0,
        phase: 0.85,
        head: [at[0] + ahead[0], at[1] + ahead[1], lawn.high(at[0], at[1]) + ALERT[1]].map(Eased::new),
        head_to: [0.0, 0.0, ALERT[1]],
        stays: [at[0] + ahead[0], at[1] + ahead[1]],
        looks: [spot.yaw, 0.0, 0.0].map(Eased::new),
        looks_to: [spot.yaw, 0.0, 0.0],
        quick: 18.0,
        next: 0.9,
        pecks: 0,
        down: false,
        pitch: Eased::new(0.42),
        lift: Eased::new(0.002),
        sway: Eased::new(0.0),
        goes: Eased::new(0.0),
        tail: Eased::new(-0.10),
    };
    // It stands for a while and looks where it has come to.
    me.until = me.dice.between(1.4, 3.2);
    let rate = 1.0 / (D * FINE as f32);
    let many = (secs * rate).ceil() as usize + 2;
    let all = (0..many)
        .map(|_| {
            let now = me.held().all();
            (0..FINE).for_each(|_| me.lives(secs - 1.8));
            now
        })
        .collect();
    let end = Spot { at: [me.at[0], me.at[1], lawn.high(me.at[0], me.at[1])], yaw: me.facing, ..*spot };
    (Track { rate, all }, end)
}
