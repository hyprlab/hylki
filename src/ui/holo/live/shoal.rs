//! The fish that live in the reef. Each steers for a place that wanders about
//! its home, and like any fish it can only go where it is headed: to turn
//! back it has to swim round.

use std::f32::consts::{PI, TAU};

use super::shape::{mix, Dice, V3};

/// Fish that stay about one place.
pub(super) struct Home {
    pub(super) shape: usize,
    pub(super) size: f32,
    pub(super) at: V3,
    pub(super) room: V3,
    pub(super) many: usize,
}

/// From this many on they are a school and go about together.
const SCHOOL: usize = 20;

pub(super) const STEP: f32 = 1.0 / 30.0;

#[derive(Clone)]
pub(super) struct Fish {
    pub(super) home: usize,
    pub(super) at: V3,
    /// Which way it is headed, and how fast that changes.
    pub(super) turn: f32,
    veer: f32,
    pace: f32,
    pub(super) steep: f32,
    pub(super) size: f32,
    /// Its own numbers from 0 to 1.
    pub(super) own: V3,
    /// Its place among the others, from -1 to 1 each way, and how quickly it
    /// wanders about it.
    rest: V3,
    slow: V3,
}

/// How fast one of that size can turn at most, in radians a second: the
/// larger, the slower.
pub(super) fn nimble(size: f32) -> f32 {
    0.50 / size.sqrt()
}

/// The shorter way round from one direction to another.
fn round(by: f32) -> f32 {
    (by + PI).rem_euclid(TAU) - PI
}

impl Fish {
    /// Where it would like to be at `secs`, and how fast that place moves.
    fn wish(&self, home: &Home, secs: f32) -> (V3, V3) {
        let (mut at, mut goes) = (home.at, [0.0; 3]);
        // How much of its home is its place in it, the way of all, its own.
        let (place, all, alone) = if home.many >= SCHOOL { (0.55, 0.42, 0.12) } else { (0.34, 0.0, 0.62) };
        for c in 0..3 {
            let quick = [0.31, 0.43, 0.37][c];
            let a = secs * quick + self.home as f32 * 2.3 + c as f32 * 1.9;
            let b = secs * self.slow[c] + self.own[c] * TAU;
            at[c] += home.room[c] * (self.rest[c] * place + all * a.sin() + alone * b.sin());
            goes[c] = home.room[c] * (all * quick * a.cos() + alone * self.slow[c] * b.cos());
        }
        (at, goes)
    }

    fn go_on(&mut self, home: &Home, secs: f32, by: f32) {
        let (to, goes) = self.wish(home, secs);
        let want: V3 = std::array::from_fn(|c| goes[c] + 0.55 * (to[c] - self.at[c]));
        let fast = want[0].hypot(want[1]);
        let least = 0.09 * home.room[0].min(home.room[1]) + 0.02;
        let mut off = round(want[1].atan2(want[0]) - self.turn);
        // Once it has begun to turn back one way it does not think again.
        if off.abs() > 2.2 && off * self.veer < 0.0 && self.veer.abs() > 0.04 {
            off = -off;
        }
        let most = nimble(self.size);
        // With nowhere to go to it keeps the way it has.
        let veer = (off * 0.9).clamp(-most, most) * (fast / least).min(1.0);
        self.veer += (veer - self.veer) * (by * 2.0).min(1.0);
        self.turn = round(self.turn + self.veer * by);
        let (s, c) = self.turn.sin_cos();
        let pace = (want[0] * c + want[1] * s).max(least);
        self.pace += (pace - self.pace) * (by * 1.6).min(1.0);
        self.at[0] += c * self.pace * by;
        self.at[1] += s * self.pace * by;
        // It rises and sinks no more steeply than it swims.
        let up = want[2].clamp(-0.45 * self.pace, 0.45 * self.pace);
        self.at[2] += up * by;
        self.steep += ((up / self.pace.max(0.01)).atan() - self.steep) * (by * 1.8).min(1.0);
    }

    /// How much its body is bent into the turn it makes, from -1 to 1.
    pub(super) fn bend(&self) -> f32 {
        (self.veer / nimble(self.size)).clamp(-1.0, 1.0)
    }
}

#[derive(Clone)]
pub(super) struct Shoals {
    pub(super) fish: Vec<Fish>,
    secs: f32,
    owed: f32,
}

impl Shoals {
    pub(super) fn new(homes: &[Home]) -> Self {
        let mut fish = Vec::new();
        for (n, home) in homes.iter().enumerate() {
            let mut dice = Dice::new(300 + n as u32);
            for _ in 0..home.many {
                let mut three = |a: f32, b: f32| [dice.between(a, b), dice.between(a, b), dice.between(a, b)];
                let (own, rest, slow) = (three(0.0, 1.0), three(-1.0, 1.0), three(0.24, 0.46));
                let size = home.size * dice.between(0.75, 1.15);
                let mut one = Fish { home: n, at: home.at, turn: 0.0, veer: 0.0, pace: 0.0, steep: 0.0, size, own, rest, slow };
                let (at, goes) = one.wish(home, 0.0);
                one.at = at;
                one.turn = goes[1].atan2(goes[0]);
                fish.push(one);
            }
        }
        let mut all = Self { fish, secs: 0.0, owed: 0.0 };
        // They are well on their way when one first sees them.
        all.go_on(homes, 6.0);
        all
    }

    pub(super) fn go_on(&mut self, homes: &[Home], secs: f32) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            self.secs += STEP;
            for fish in &mut self.fish {
                fish.go_on(&homes[fish.home], self.secs, STEP);
            }
        }
    }

    /// Where one is between two steps, and which way it is headed.
    pub(super) fn now(&self, fish: &Fish) -> (V3, f32) {
        let (s, c) = fish.turn.sin_cos();
        let on = fish.pace * self.owed;
        ([fish.at[0] + c * on, fish.at[1] + s * on, fish.at[2] + mix(0.0, on, fish.steep.tan())], fish.turn + fish.veer * self.owed)
    }
}
