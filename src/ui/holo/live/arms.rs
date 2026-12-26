//! The arms of an octopus. Each is a string of muscle and suckers with a
//! will of its own. It wants to be bent so and so, a little different every
//! moment, and the water, the ground and its own suckers have their say in
//! what comes of that. Where a sucker touches bare ground it takes hold; an
//! arm that is drawn too far lets go from the root on, stretches out ahead
//! and lays itself down again.

use std::f32::consts::{PI, TAU};

use super::ground::{Ground, V2};
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, V3};

pub(super) const ARMS: usize = 8;
/// Places along an arm. animal.vert has it as well.
pub(super) const NODES: usize = 22;

pub(super) type Chain = [V3; NODES];

/// What an arm has to know of the rest of the animal.
pub(super) struct Body {
    pub(super) size: f32,
    pub(super) at: V3,
    pub(super) root: V3,
    pub(super) side: V3,
    pub(super) front: V3,
    pub(super) secs: f32,
    /// How far the arms open for the next stroke, and how far they are
    /// spread to sink on.
    pub(super) open: f32,
    pub(super) flare: f32,
    /// How fast it gets on, and how fast an arm may move by itself.
    pub(super) pace: f32,
    pub(super) quick: f32,
    /// How much it makes itself small.
    pub(super) hides: f32,
    /// What there is of it that an arm cannot go through.
    pub(super) balls: [(V3, f32); 2],
}

#[derive(Clone)]
pub(super) struct Arm {
    /// Which way it leaves the body, off the way that looks, and how long.
    pub(super) round: f32,
    pub(super) long: f32,
    /// A number of its own, for no two to do the same.
    own: f32,
    /// How it is rolled at its end, and how it is bent before that.
    curl: f32,
    bow: f32,
    /// How far it is with reaching for another place, how long that takes in
    /// all, and where that is.
    on: f32,
    takes: f32,
    goal: V2,
    /// How much it swims rather than holds on, whether it should, and how
    /// long until it does.
    pub(super) loose: f32,
    pub(super) lets_go: bool,
    pub(super) wait: f32,
    /// How much it feels about with its end, and until when it does.
    feels: f32,
    pub(super) feeling: f32,
    pub(super) now: Chain,
    pub(super) was: Chain,
    pub(super) under: Chain,
    /// Where each part holds on, and how long until it may again.
    pub(super) holds: [Option<V3>; NODES],
    free: [f32; NODES],
}

pub(super) fn long(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// How thick an arm is so far down it, as dwellers.vert has it.
pub(super) fn thick(s: f32) -> f32 {
    0.056 * (1.0 - s).powf(1.05) + 0.0035
}

/// Highest at `at`, and nothing `wide` away from there.
fn bump(s: f32, at: f32, wide: f32) -> f32 {
    step(wide, 0.0, (s - at).abs())
}

/// Where along it an arm reaches with: about there it is to hold on.
const HAND: usize = 9;

impl Arm {
    pub(super) fn new(a: usize, size: f32, at: V3, turn: f32, dice: &mut Dice) -> Self {
        let round = (a as f32 + 0.5) * TAU / ARMS as f32;
        let long = size * dice.between(0.88, 1.10);
        let mut way = turn + round;
        let curl = if dice.roll() > 0.5 { 1.0 } else { -1.0 } * dice.between(0.7, 1.3);
        // Rolled up already, more and more toward its tip.
        let mut p = [at[0] + 0.075 * size * way.cos(), at[1] + 0.075 * size * way.sin(), at[2]];
        let now: Chain = std::array::from_fn(|n| {
            let (s, share) = (n as f32 / (NODES - 1) as f32, 1.0 / (NODES - 1) as f32);
            if n > 0 {
                p = add(p, times([way.cos(), way.sin(), 0.0], 0.92 * long * share));
            }
            way += curl * (9.5 * s * s - 1.5 * (1.0 - s)) * share;
            p
        });
        Self {
            round,
            long,
            own: a as f32 * 1.7 + dice.roll(),
            curl,
            bow: -0.6 * curl,
            on: 1.0,
            takes: 1.0,
            goal: [now[HAND][0], now[HAND][1]],
            loose: 0.0,
            lets_go: false,
            wait: 0.0,
            feels: 0.0,
            feeling: 0.0,
            now,
            was: now,
            under: [[0.0, 0.0, -1.0]; NODES],
            holds: [None; NODES],
            free: [0.0; NODES],
        }
    }

    /// Another way to be bent.
    fn bends(&mut self, dice: &mut Dice) {
        self.curl = if dice.roll() > 0.3 { self.curl.signum() } else { -self.curl.signum() } * dice.between(0.55, 1.35);
        self.bow = -self.curl.signum() * dice.between(0.2, 1.3);
    }

    /// Reach for another place.
    pub(super) fn reaches(&mut self, goal: V2, takes: f32, dice: &mut Dice) {
        (self.goal, self.takes, self.on) = (goal, takes, 0.0);
        self.bends(dice);
    }

    pub(super) fn is_busy(&self) -> bool {
        self.on < 0.7
    }

    /// How much it is drawn out, 1 being as it likes it.
    pub(super) fn drawn(&self) -> f32 {
        self.now[..=HAND + 3].windows(2).map(|w| long(sub(w[1], w[0]))).sum::<f32>() / (self.long * (HAND + 3) as f32 / (NODES - 1) as f32)
    }

    /// Where it holds on, more or less.
    pub(super) fn hand(&self) -> V3 {
        self.now[HAND]
    }

    /// How it wants to be bent at `s`: to its side, and toward its suckers.
    /// In radians for all of its length.
    fn muscles(&self, s: f32, body: &Body) -> (f32, f32) {
        let (t, own) = (body.secs, self.own);
        // Waves of its own run down it, to no end but that it is alive.
        let wave = (0.5 + 1.9 * s) * ((0.27 * t + 2.1 * own - 4.2 * s).sin() + 0.5 * (0.58 * t + 5.3 * own - 7.0 * s).sin());
        let lift = if self.on < 1.0 { (PI * self.on).sin() } else { 0.0 };
        // As it stretches out it is straight up to a bend that runs toward
        // its tip.
        let front = mix(0.10, 1.10, self.on);
        let straight = lift * mix(1.0, 0.35, step(front - 0.1, front + 0.1, s));
        let rolls = self.curl * (0.8 + 8.0 * s * s) * (0.80 + 0.30 * (0.31 * t + 3.0 * own).sin());
        let lies = self.bow * (1.4 + 2.2 * body.hides) * (1.0 - s);
        let mut aside = (1.0 - 0.85 * straight) * (rolls + lies) + wave * (1.0 - 0.6 * lift);
        let mut under = 0.6 + 3.4 * lift * step(front - 0.12, front + 0.12, s);
        // It lifts its end off the ground, and that looks for something.
        under += self.feels * (4.5 * step(0.60, 1.0, s) * (0.4 + 0.6 * (0.42 * t + own).sin()) - 5.0 * bump(s, 0.42, 0.20));
        aside += self.feels * 2.2 * s * (0.50 * t + 1.7 * own).sin();
        // Swimming, they bow in toward each other, and the ends roll in.
        let sways = 0.35 * wave;
        let bows = 0.5 + 1.8 * body.open * (1.0 - s) - 1.2 * body.flare * (1.0 - s) + (1.5 + 2.5 * body.flare) * s * s + 0.5 * (0.8 * t + own - 3.0 * s).sin();
        (mix(aside, sways, self.loose), mix(under, bows, self.loose))
    }

    /// Whether the part at `s` may hold on now.
    fn grips(&self, s: f32) -> bool {
        self.loose < 0.05 && s < 0.86 && !(self.feels > 0.25 && s > 0.36) && (self.on >= 1.0 || s > 2.4 * self.on || s < 2.4 * (self.on - 0.56))
    }

    pub(super) fn go_on(&mut self, body: &Body, ground: &Ground, dice: &mut Dice, by: f32) {
        let (sin, cos) = self.round.sin_cos();
        let out = add(times(body.front, cos), times(body.side, sin));
        let (t, z) = (body.secs, body.size);
        let from = add(body.at, times(out, 0.075 * z));
        self.wait -= by;
        if self.wait <= 0.0 {
            let to = f32::from(u8::from(self.lets_go));
            self.loose += (to - self.loose).clamp(-by / 1.1, by / 0.7);
        }
        self.on = (self.on + by / self.takes).min(1.0);
        let feels = f32::from(u8::from(t < self.feeling && !self.lets_go));
        self.feels += (feels - self.feels) * by * 0.7;
        let (loose, lift) = (self.loose, if self.on < 1.0 { (PI * self.on).sin() } else { 0.0 });

        // How it leaves the body: along the ground, or behind it.
        let rises = -0.28 + 0.62 * lift + 0.10 * (0.35 * t + 2.0 * self.own).sin();
        let falls = 0.10 + 0.62 * body.open + 1.20 * body.flare + 0.06 * (0.9 * t + self.own).sin();
        let along = add(times(out, rises.cos()), times(body.root, rises.sin()));
        let after = add(times(out, falls.sin()), times(body.root, -falls.cos()));
        let first = unit(add(times(along, 1.0 - loose), times(after, loose)));

        let share = 1.0 / (NODES - 1) as f32;
        let link = self.long * share;
        let part = |n: usize| n as f32 * share;
        let before = self.now;
        let mut p = self.now;
        p[0] = from;
        // On as they were going, as far as the water lets them: along itself
        // an arm slips through it, across it does not.
        for n in 1..NODES {
            let v = sub(before[n], self.was[n]);
            let way = unit(sub(before[n], before[n - 1]));
            let on = times(way, dot(v, way));
            let keeps = |drag: f32| (-drag * by).exp();
            let v = add(times(on, keeps(mix(14.0, 1.6, loose))), times(sub(v, on), keeps(mix(16.0, 5.5, loose))));
            p[n] = add(before[n], v);
            p[n][2] -= mix(1.5, 0.25, loose) * by * by;
        }
        // The muscles, from the root on.
        let mut across = unit(cross(body.root, out));
        let mut backs = [body.root; NODES];
        backs[0] = cross(first, across);
        p[1] = add(p[1], times(sub(add(p[0], times(first, link)), p[1]), mix(0.15, 0.45, loose)));
        for n in 2..NODES {
            let s = part(n);
            let way = unit(sub(p[n - 1], p[n - 2]));
            let mut back = cross(way, unit(sub(across, times(way, dot(across, way)))));
            let r = thick(s) * z;
            let near = step(3.5 * r + 0.03, r + 0.005, p[n - 1][2] - ground.at([p[n - 1][0], p[n - 1][1]])) * (1.0 - loose);
            back = unit(add(times(back, 1.0 - 0.5 * near), times(ground.up([p[n - 1][0], p[n - 1][1]]), 0.5 * near)));
            back = unit(sub(back, times(way, dot(back, way))));
            across = cross(back, way);
            backs[n - 1] = back;
            let (aside, under) = self.muscles(s, body);
            let ((sa, ca), (su, cu)) = ((aside * share).sin_cos(), (under * share).sin_cos());
            let to = add(times(way, ca), times(across, sa));
            let to = add(times(to, cu), times(back, -su));
            let will = if self.holds[n].is_some() { 0.04 } else { mix(mix(0.12, 0.05, s), mix(0.32, 0.055, s.sqrt()), loose) };
            p[n] = add(p[n], times(sub(add(p[n - 1], times(to, link)), p[n]), will));
        }
        backs[NODES - 1] = backs[NODES - 2];
        // The hand goes where it is to hold on.
        if self.on < 1.0 && loose < 0.05 {
            let over = ground.at(self.goal) + z * (0.03 + 0.11 * lift);
            let pulls = 0.05 * step(0.12, 0.40, self.on) * step(1.0, 0.92, self.on);
            for (n, much) in [(HAND - 2, 0.5), (HAND - 1, 0.8), (HAND, 1.0), (HAND + 1, 0.8), (HAND + 2, 0.5)] {
                let past = (n as f32 - HAND as f32) * link;
                let d = [self.goal[0] - from[0], self.goal[1] - from[1]];
                let far = d[0].hypot(d[1]).max(1e-3);
                let to = [self.goal[0] + d[0] / far * past, self.goal[1] + d[1] / far * past, over];
                p[n] = add(p[n], times(sub(to, p[n]), pulls * much));
            }
        }
        // What holds on stays, and it is as long as it is, but for what it
        // stretches and draws in.
        let stretch = |s: f32| 1.0 + 0.16 * lift - 0.10 * body.hides * (1.0 - loose) + 0.05 * (0.8 * t + self.own - 5.0 * s).sin();
        for _ in 0..5 {
            for n in 1..NODES {
                let d = sub(p[n], p[n - 1]);
                let has = long(d).max(1e-6);
                let gone = times(d, (has - link * stretch(part(n))) / has);
                let weight = |n: usize| if n == 0 { 0.0 } else if self.holds[n].is_some() { 0.12 } else { 1.0 };
                let (a, b) = (weight(n - 1), weight(n));
                p[n - 1] = add(p[n - 1], times(gone, 0.9 * a / (a + b)));
                p[n] = sub(p[n], times(gone, 0.9 * b / (a + b)));
            }
            for n in 1..NODES {
                if let Some(hold) = self.holds[n] {
                    p[n] = add(p[n], times(sub(hold, p[n]), 0.45));
                }
            }
        }
        for n in 1..NODES {
            let s = part(n);
            let r = thick(s) * z;
            if n > 2 {
                for (middle, wide) in body.balls {
                    let d = sub(p[n], middle);
                    let near = wide + r - long(d);
                    if near > 0.0 {
                        p[n] = add(p[n], times(unit(d), near.min(1.6 * by)));
                    }
                }
            }
            let at = [p[n][0], p[n][1]];
            let over = ground.at(at) + 0.6 * r;
            let deep = over - p[n][2];
            if deep > 0.0 {
                if deep > 0.08 {
                    // Beside a stone rather than through it.
                    let up = ground.up(at);
                    p[n] = add(p[n], times([up[0], up[1], 0.0], (0.4 * deep).min(1.2 * by)));
                }
                p[n][2] = over.min(p[n][2].max(before[n][2]) + (2.0 + 8.0 * (deep - 0.10).max(0.0)) * by);
                // It does not slide.
                let slides = 0.45;
                (p[n][0], p[n][1]) = (mix(p[n][0], before[n][0], slides), mix(p[n][1], before[n][1], slides));
            }
            // Nor does it like to touch what lives.
            let barer = ground.barer([p[n][0], p[n][1]]);
            p[n] = add(p[n], times([barer[0], barer[1], 0.0], 0.10 * (1.0 - loose) * by));

            let d = sub(p[n], p[n - 1]);
            if long(d) > 1.32 * link {
                p[n] = add(p[n - 1], times(unit(d), 1.32 * link));
            }
            // The water is thick for something so soft: it gets under way
            // slowly, and never goes faster than that.
            let most = body.quick * mix(0.75, 1.25, s) + 1.2 * body.pace;
            let was = times(sub(before[n], self.was[n]), 1.0 / by);
            let to = times(sub(p[n], before[n]), 1.0 / by);
            let to = times(to, most / (most + 0.35 * long(to)).max(long(to)));
            let v = add(was, times(sub(to, was), (by * mix(9.0, 14.0, loose)).min(1.0)));
            p[n] = add(before[n], times(v, by));

            self.free[n] -= by;
            match self.holds[n] {
                Some(hold) => {
                    let drawn = long(sub(p[n], hold)) > 0.45 * link || long(sub(p[n], p[n - 1])) > 1.24 * link;
                    if drawn || !self.grips(s) || dice.roll() < by * mix(0.16, 0.10, body.hides) * (0.5 + 2.0 * s) {
                        self.holds[n] = None;
                        self.free[n] = if drawn { 0.25 } else { dice.between(0.5, 2.0) };
                    }
                }
                None => {
                    let at = [p[n][0], p[n][1]];
                    if self.free[n] <= 0.0 && self.grips(s) && p[n][2] - ground.at(at) < 1.3 * r + 0.004 && long(sub(p[n], before[n])) < 0.35 * by && ground.is_bare(at, 0.0) {
                        self.holds[n] = Some(p[n]);
                    }
                }
            }
            self.under[n] = unit(sub(self.under[n], times(add(self.under[n], backs[n]), by * 9.0)));
        }
        self.under[0] = self.under[1];
        self.was = before;
        self.now = p;
    }
}

/// No arm goes through another.
pub(super) fn part(arms: &mut [Arm; ARMS], size: f32) {
    let thick: [f32; NODES] = std::array::from_fn(|n| 0.95 * size * thick(n as f32 / (NODES - 1) as f32));
    for a in 0..ARMS {
        for b in a + 1..ARMS {
            for i in 4..NODES {
                let mut j = 4;
                while j < NODES {
                    let k = j;
                    let d = sub(arms[b].now[k], arms[a].now[i]);
                    let near = thick[i] + thick[k];
                    let far = dot(d, d);
                    // From so far off the next ones cannot touch it either.
                    j += if far > size * size * 0.09 { 3 } else { 1 };
                    if far < near * near {
                        // One of them comes to lie over the other.
                        let push = times(unit([d[0], d[1], d[2] + 0.3 * near]), 0.12 * (near - far.sqrt()));
                        arms[a].now[i] = sub(arms[a].now[i], times(push, 0.5));
                        arms[b].now[k] = add(arms[b].now[k], times(push, 0.5));
                    }
                }
            }
        }
    }
}
