//! The squid that come by. They keep together, but each swims for itself:
//! it hangs in the water on the waves of its fins, drifts after the others,
//! and where it has fallen behind it catches up with a stroke or two. Now and
//! then all of them stop, and then one shoots off and the others after it.

use std::f32::consts::{PI, TAU};

use super::ground::Ground;
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, V3};

const STEP: f32 = 1.0 / 60.0;

struct Squid {
    size: f32,
    own: f32,
    at: V3,
    goes: V3,
    /// Which way the tip of its mantle points, how steeply, and how fast both
    /// change.
    turn: f32,
    spin: f32,
    steep: f32,
    tips: f32,
    /// How far it is in its stroke, how long that takes, and how strong it is.
    stroke: f32,
    takes: f32,
    strong: f32,
    /// How long until it may make another.
    rests: f32,
    /// Its place among the others, and how quickly it wanders about that.
    place: V3,
    slow: V3,
    /// How much it hangs in the water rather than swims.
    hangs: f32,
}

pub(super) struct School {
    dice: Dice,
    all: Vec<Squid>,
    /// How fast all of them get on, and would like to: 1 is as they mostly do.
    pace: f32,
    wish: f32,
    left: f32,
    secs: f32,
    owed: f32,
}

fn long(v: V3) -> f32 {
    dot(v, v).sqrt()
}

impl School {
    /// So `many` of that size about `at`, on their way toward `way`.
    pub(super) fn new(ground: &Ground, seed: u32, many: usize, size: f32, (at, way): (V3, V3)) -> Self {
        let mut dice = Dice::new(seed);
        let ahead = unit(way);
        let side = unit(cross([0.0, 0.0, 1.0], ahead));
        let mut places: Vec<V3> = Vec::new();
        // Side by side in a loose line, none in another's way.
        while places.len() < many {
            let mut place = [dice.about(1.05), dice.about(0.26 * many as f32 + 0.3), dice.about(0.55)];
            let mut tries = 0;
            while places.iter().any(|p| long(sub(*p, place)) < 0.62) && tries < 40 {
                place = [dice.about(1.3), dice.about(0.30 * many as f32 + 0.5), dice.about(0.70)];
                tries += 1;
            }
            places.push(place);
        }
        let turn = way[1].atan2(way[0]);
        let all = places
            .into_iter()
            .map(|place| Squid {
                size: size * dice.between(0.80, 1.14),
                own: dice.roll() * 0.98,
                at: add(at, add(add(times(ahead, place[0]), times(side, place[1])), [0.0, 0.0, place[2]])),
                goes: times(ahead, 0.2),
                turn: turn + dice.about(0.3),
                spin: 0.0,
                steep: 0.0,
                tips: 0.0,
                stroke: 1.0,
                takes: 1.0,
                strong: 0.0,
                rests: dice.between(0.0, 2.0),
                place,
                slow: [dice.between(0.16, 0.34), dice.between(0.16, 0.34), dice.between(0.2, 0.4)],
                hangs: 0.7,
            })
            .collect();
        let mut all: Vec<Squid> = all;
        for one in &mut all {
            one.at[2] = one.at[2].max(ground.clear(one.at, one.at) + 0.45);
        }
        Self { dice, all, pace: 0.4, wish: 0.35, left: 4.0, secs: 0.0, owed: 0.0 }
    }

    /// Go on for `secs`. `since` is how far they are on their way, and `along`
    /// says where that is and which way it leads there.
    pub(super) fn go_on(&mut self, ground: &Ground, secs: f32, since: &mut f32, along: impl Fn(f32) -> (V3, V3)) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            self.secs += STEP;
            self.left -= STEP;
            if self.left <= 0.0 {
                (self.wish, self.left) = if self.wish > 0.7 {
                    (self.dice.between(0.08, 0.28), self.dice.between(3.0, 6.5))
                } else if self.dice.roll() > 0.45 {
                    (self.dice.between(1.9, 2.5), self.dice.between(1.2, 2.4))
                } else {
                    (self.dice.between(0.8, 1.2), self.dice.between(3.0, 6.0))
                };
            }
            self.pace += (self.wish - self.pace) * STEP * if self.wish > self.pace { 2.2 } else { 1.0 };
            *since += self.pace * STEP;
            let (at, way) = along(*since);
            let ahead = unit(way);
            let was = along(*since - 0.1).0;
            let goes = times(sub(at, was), self.pace / 0.1);
            let places: Vec<V3> = self.all.iter().map(|s| s.at).collect();
            for one in &mut self.all {
                one.go_on(ground, self.secs, (at, goes, ahead), &places, &mut self.dice);
            }
        }
    }

    /// Where each of them is, as guests.rs has it for all.
    pub(super) fn places(&self, mut put: impl FnMut(V3, f32, f32, f32, f32, f32)) {
        for one in &self.all {
            let on = self.owed;
            let bend = (one.spin / 1.1).clamp(-1.0, 1.0);
            let levels = |v: f32| (v.clamp(0.0, 1.0) * 60.0).round();
            let all = (one.stroke + on / one.takes).min(0.999) + levels(one.strong) + 64.0 * levels(one.hangs);
            put(add(one.at, times(one.goes, on)), one.turn + one.spin * on, one.size, all, one.steep + one.tips * on, one.own + (bend * 100.0).round());
        }
    }
}

impl Squid {
    fn go_on(&mut self, ground: &Ground, secs: f32, (lead, goes, ahead): (V3, V3, V3), others: &[V3], dice: &mut Dice) {
        let by = STEP;
        let side = unit(cross([0.0, 0.0, 1.0], ahead));
        let wander = |c: usize| 0.30 * (secs * self.slow[c] + TAU * self.own * (c + 2) as f32).sin();
        let place: V3 = std::array::from_fn(|c| self.place[c] + wander(c));
        let mut to = add(lead, add(add(times(ahead, place[0]), times(side, place[1])), [0.0, 0.0, place[2]]));
        // Over the reef, not through it.
        to[2] = to[2].max(ground.clear(to, self.at) + 0.45);
        let off = sub(to, self.at);
        let wish = add(goes, times(off, 0.75));
        let (s, c) = self.turn.sin_cos();
        let (sin, cos) = self.steep.sin_cos();
        let nose = [c * cos, s * cos, sin];

        // With its fins alone it cannot do much. Where that is not enough it
        // makes a stroke.
        let lacks = dot(sub(wish, self.goes), nose);
        self.stroke = (self.stroke + by / self.takes).min(1.0);
        self.rests -= by;
        if self.stroke >= 1.0 {
            self.strong += (0.0 - self.strong) * by * 6.0;
            if lacks > 0.17 && self.rests <= 0.0 {
                self.strong = (1.35 * lacks).clamp(0.30, 1.0);
                self.stroke = 0.0;
                self.takes = mix(1.25, 0.80, self.strong) * dice.between(0.9, 1.15);
                self.rests = dice.between(0.85, 1.7);
            }
        }
        let since = self.stroke * self.takes;
        let throws = if self.stroke < 1.0 { 4.6 * self.strong * step(0.0, 0.09, since) * (-since / 0.20).exp() } else { 0.0 };
        let mut fins = times(sub(wish, self.goes), 0.9);
        fins = times(fins, (0.30 / long(fins).max(0.30)).min(1.0));
        for other in others {
            let d = sub(self.at, *other);
            let far = long(d);
            if far > 1e-4 && far < 0.75 * self.size {
                fins = add(fins, times(d, 0.55 * (0.75 * self.size - far) / far));
            }
        }
        // The water holds it back, much more so across than along.
        let along = dot(self.goes, nose);
        let across = sub(self.goes, times(nose, along));
        let drag = add(times(nose, along * (0.42 + 0.55 * along.abs())), times(across, 1.5));
        self.goes = add(self.goes, times(sub(add(fins, times(nose, throws)), drag), by));
        self.at = add(self.at, times(self.goes, by));

        // It points where it wants to go; hanging, all of them lie the same
        // way, more or less.
        let fast = long(wish);
        let level = wish[0].hypot(wish[1]);
        let hurry = step(0.12, 0.45, fast);
        let calm = ahead[1].atan2(ahead[0]) + 0.35 * (secs * 0.29 + TAU * self.own).sin();
        let round = |from: f32, to: f32| (to - from + PI).rem_euclid(TAU) - PI;
        let mut turn = round(self.turn, calm);
        let there = round(self.turn, wish[1].atan2(wish[0]));
        // To what lies behind it, it drifts back rather than turn round.
        if there.abs() < 1.7 {
            turn = mix(turn, there, hurry);
        }
        self.spin += ((1.7 * turn).clamp(-1.0, 1.0) - self.spin) * by * 2.6;
        self.turn += self.spin * by;
        let climbs = wish[2].atan2(level.max(0.12)).clamp(-0.5, 0.5);
        let steep = mix(0.16 + 0.10 * (secs * 0.41 + 9.0 * self.own).sin(), climbs, hurry);
        self.tips += ((steep - self.steep) * 5.0 - self.tips * 4.0) * by;
        self.steep += self.tips * by;
        let hangs = step(0.62, 0.14, long(self.goes));
        self.hangs += (hangs - self.hangs) * by * 2.2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_keep_together_and_none_turns_in_no_time() {
        let along = |since: f32| ([-8.0 + 0.48 * since, 6.0 + 0.1 * since, -5.0], [0.48, 0.1, 0.0]);
        let ground = Ground::new(|_, _| -9.0, std::iter::empty());
        for seed in 0..6 {
            let mut school = School::new(&ground, seed, 7, 0.7, along(0.0));
            let (mut since, mut strokes, mut hung) = (0.0, 0, 0);
            for _ in 0..60 * 60 {
                let was: Vec<_> = school.all.iter().map(|s| (s.goes, s.spin, s.stroke)).collect();
                school.go_on(&ground, STEP, &mut since, along);
                for (one, (goes, spin, stroke)) in school.all.iter().zip(was) {
                    assert!(one.at.iter().all(|v| v.is_finite()) && long(sub(one.at, along(since).0)) < 4.5, "{:?}", one.at);
                    assert!(long(one.goes) < 1.9 && long(sub(one.goes, goes)) / STEP < 6.0, "{:?}", one.goes);
                    assert!(one.spin.abs() < 1.1 && (one.spin - spin).abs() / STEP < 6.0 && one.steep.abs() < 0.7);
                    strokes += usize::from(one.stroke < stroke);
                    hung += usize::from(one.hangs > 0.6);
                }
            }
            assert!(strokes > 20 && hung > 1000, "{strokes} {hung}");
        }
    }
}
