//! The squid of the reef. A few of them live low between the corals on the
//! floor. Mostly they hover there on the waves of their fins, breathe, and
//! drift a little back and forth, each for itself. Now and then they move on
//! together to another spot, close over the ground, and whichever falls
//! behind catches up with a stroke or two.

use std::f32::consts::{PI, TAU};

use super::chain::Track;
use super::ground::{Ground, V2};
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

/// Where they like to be: low over the floor, with something to hide behind.
const SPOTS: [V2; 5] = [[0.10, 9.75], [1.00, 11.80], [-2.05, 10.45], [0.10, 13.10], [-0.85, 10.35]];

/// And where they come to have a look at whoever looks at them: right before
/// the eye, to its sides.
const CLOSE: [V3; 4] = [[-1.50, 2.45, -6.85], [1.55, 2.55, -7.00], [-1.15, 2.05, -7.05], [1.20, 2.00, -6.75]];

/// So high over all that is below them they keep.
const OVER: f32 = 0.26;

pub(super) struct School {
    dice: Dice,
    all: Vec<Squid>,
    /// Which of the spots they are at, or on their way to: those after the
    /// last of `SPOTS` are `CLOSE`.
    spot: usize,
    /// The way there, if they are on it, and how far along it they are.
    way: Option<Track>,
    on: f32,
    /// Where all of them are, more or less, and which way they lie.
    at: V3,
    lies: f32,
    /// How fast they get on, and would like to.
    pace: f32,
    wish: f32,
    /// How long until something else, and until they are off again.
    left: f32,
    stays: f32,
    secs: f32,
    owed: f32,
}

fn long(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// How hard it is for them to get over a place: they keep low.
fn costs(ground: &Ground, at: V2) -> Option<f32> {
    let high = ground.crown(at, 0.20);
    (high < -8.95).then_some(1.0 + 4.0 * (high + 10.1).max(0.0))
}

impl School {
    pub(super) fn new(ground: &Ground, seed: u32, many: usize, size: f32) -> Self {
        let mut dice = Dice::new(seed);
        let [x, y] = SPOTS[0];
        let at = [x, y, ground.crown([x, y], 0.2) + OVER];
        let mut places: Vec<V3> = Vec::new();
        // Loosely side by side, none in another's way.
        while places.len() < many {
            let mut place = [dice.about(0.42), dice.about(0.13 * many as f32), dice.between(0.0, 0.24)];
            let mut tries = 0;
            while places.iter().any(|p| long(sub(*p, place)) < 0.36) && tries < 60 {
                place = [dice.about(0.48), dice.about(0.16 * many as f32), dice.between(0.0, 0.28)];
                tries += 1;
            }
            places.push(place);
        }
        let lies = 0.35;
        let all = places
            .into_iter()
            .map(|place| Squid {
                size: size * dice.between(0.78, 1.16),
                own: dice.roll() * 0.98,
                at: add(at, [place[1], place[0], place[2]]),
                goes: [0.0; 3],
                turn: lies + dice.about(0.5),
                spin: 0.0,
                steep: 0.0,
                tips: 0.0,
                stroke: 1.0,
                takes: 1.0,
                strong: 0.0,
                rests: dice.between(0.0, 2.0),
                place,
                slow: [dice.between(0.16, 0.34), dice.between(0.16, 0.34), dice.between(0.2, 0.4)],
                hangs: 1.0,
            })
            .collect();
        let mut one = Self { all, spot: 0, way: None, on: 0.0, at, lies, pace: 0.0, wish: 0.0, left: 0.0, stays: 24.0, secs: 0.0, owed: 0.0, dice };
        one.go_on(ground, 6.0, &[]);
        one
    }

    /// `shuns` is what they make way for.
    pub(super) fn go_on(&mut self, ground: &Ground, secs: f32, shuns: &[V3]) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            self.secs += STEP;
            self.left -= STEP;
            let was = self.at;
            self.leads(ground);
            let goes = times(sub(self.at, was), 1.0 / STEP);
            let (s, c) = self.lies.sin_cos();
            let places: Vec<V3> = self.all.iter().map(|s| s.at).collect();
            for one in &mut self.all {
                one.go_on(ground, self.secs, (self.at, goes, [c, s, 0.0]), (&places, shuns), &mut self.dice);
            }
        }
    }

    /// Mostly they hover where they are. Then all of them move on, close over
    /// the floor, to another spot.
    fn leads(&mut self, ground: &Ground) {
        let Some(way) = &self.way else {
            self.stays -= STEP;
            // They turn a little, now this way and now that.
            self.lies += 0.05 * (0.11 * self.secs).sin() * STEP;
            if self.spot >= SPOTS.len() {
                // Close by they show their side.
                let side = if self.lies.rem_euclid(TAU) < PI * 0.5 || self.lies.rem_euclid(TAU) > PI * 1.5 { 0.3 } else { PI - 0.3 };
                self.lies += (0.5 * ((side - self.lies + PI).rem_euclid(TAU) - PI)).clamp(-0.3, 0.3) * STEP;
            }
            if self.stays <= 0.0 {
                let from = [self.at[0], self.at[1]];
                let near = self.spot >= SPOTS.len();
                if !near && self.dice.roll() < 0.55 || near && self.dice.roll() < 0.25 {
                    // Up through the open water between the walls.
                    let to = (self.dice.roll() * CLOSE.len() as f32) as usize % CLOSE.len();
                    let end = CLOSE[to];
                    let on = |t: f32, up: f32| [mix(self.at[0], end[0], t), mix(self.at[1], end[1], t), mix(self.at[2], end[2], t) + up];
                    let up = self.dice.between(-0.3, 0.5);
                    self.goes(ground, &[self.at, on(0.35, up), on(0.7, 0.5 * up), end]);
                    self.spot = SPOTS.len() + to;
                    self.stays = self.dice.between(9.0, 20.0);
                    return;
                }
                let to = (self.spot + 1 + (self.dice.roll() * (SPOTS.len() - 1) as f32) as usize) % SPOTS.len();
                if near {
                    let [x, y] = SPOTS[to];
                    let end = [x, y, ground.crown([x, y], 0.20) + OVER];
                    self.goes(ground, &[self.at, std::array::from_fn(|c| mix(self.at[c], end[c], 0.5)), end]);
                } else if let Some(way) = ground.way(from, SPOTS[to], |at| costs(ground, at)) {
                    let over = |[x, y]: V2| [x, y, ground.crown([x, y], 0.20) + OVER];
                    let mut places = vec![self.at];
                    places.extend(way.iter().skip(3).step_by(3).filter(|at| (at[0] - SPOTS[to][0]).hypot(at[1] - SPOTS[to][1]) > 0.3).map(|at| over(*at)));
                    places.push(over(SPOTS[to]));
                    self.goes(ground, &places);
                }
                self.spot = to;
                self.stays = self.dice.between(14.0, 34.0);
            }
            return;
        };
        if self.left <= 0.0 {
            // On their fins, and now and then a dash.
            (self.wish, self.left) = if self.dice.roll() > 0.72 { (self.dice.between(0.65, 0.95), self.dice.between(0.7, 1.4)) } else { (self.dice.between(0.16, 0.40), self.dice.between(1.5, 4.5)) };
        }
        let left = way.long() - self.on;
        // None is left behind.
        let last = self.all.iter().map(|s| long(sub(s.at, self.at))).fold(0.0, f32::max);
        let wish = self.wish.min(0.06 + 0.7 * left) * step(1.55, 0.95, last);
        self.pace += (wish - self.pace) * STEP * if wish > self.pace { 1.8 } else { 1.4 };
        self.on = (self.on + self.pace * STEP).min(way.long());
        self.at = way.at(self.on);
        let goes = way.way(self.on);
        let off = (goes[1].atan2(goes[0]) - self.lies + PI).rem_euclid(TAU) - PI;
        self.lies += (0.8 * off).clamp(-0.7, 0.7) * STEP;
        if left < 0.02 {
            (self.way, self.pace) = (None, 0.0);
        }
    }

    /// Off through these places, over what is there.
    fn goes(&mut self, ground: &Ground, places: &[V3]) {
        self.way = Some(Track::new(places, |p| [p[0], p[1], p[2].max(ground.crown([p[0], p[1]], 0.12) + OVER)]));
        (self.on, self.left) = (0.0, 0.0);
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
    fn go_on(&mut self, ground: &Ground, secs: f32, (lead, goes, ahead): (V3, V3, V3), (others, shuns): (&[V3], &[V3]), dice: &mut Dice) {
        let by = STEP;
        let side = unit(cross([0.0, 0.0, 1.0], ahead));
        let wander = |c: usize| [0.20, 0.16, 0.05][c] * ((secs * self.slow[c] + TAU * self.own * (c + 2) as f32).sin() + 0.4 * (secs * 2.7 * self.slow[c] + 5.0 * self.own).sin());
        let place: V3 = std::array::from_fn(|c| self.place[c] + wander(c));
        let mut to = add(lead, add(add(times(ahead, place[0]), times(side, place[1])), [0.0, 0.0, place[2]]));
        // Over what is there, not through it.
        let under = ground.crown([to[0], to[1]], 0.14).max(ground.crown([self.at[0], self.at[1]], 0.14));
        to[2] = to[2].max(under + 0.20);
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
        // Each breath shoves it on a little, and then it drifts back.
        let breath = (0.62 * secs + self.own * 7.0).fract();
        fins = add(fins, times(nose, 0.20 * self.hangs * (step(0.0, 0.10, breath) * step(0.34, 0.14, breath) - 0.19)));
        fins[2] += 5.0 * (under + 0.14 - self.at[2]).clamp(0.0, 0.3);
        fins[2] += 0.05 * self.hangs * (1.3 * secs + 9.0 * self.own).sin();
        for other in others {
            let d = sub(self.at, *other);
            let far = long(d);
            if far > 1e-4 && far < 0.70 * self.size {
                fins = add(fins, times(d, 0.55 * (0.70 * self.size - far) / far));
            }
        }
        for from in shuns {
            let d = sub(self.at, *from);
            fins = add(fins, times(unit([d[0], d[1], 0.3 * d[2].max(0.0)]), 1.5 * (1.15 - long(d)).clamp(0.0, 0.6)));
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
        let calm = ahead[1].atan2(ahead[0]) + 0.55 * (secs * 0.19 + TAU * self.own).sin() + 0.18 * (secs * 0.53 + 11.0 * self.own).sin();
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
    use super::super::reef::EYE;
    use super::*;

    #[test]
    fn they_keep_together_and_none_turns_in_no_time() {
        for ground in super::super::ultra::grounds() {
            get_about(ground);
        }
    }

    fn get_about(ground: &Ground) {
        for from in SPOTS {
            assert!(SPOTS.iter().all(|to| ground.way(from, *to, |at| costs(ground, at)).is_some()), "{from:?}");
        }
        let mut school = School::new(ground, 7, 4, 0.55);
        let (mut strokes, mut hung, mut spots, mut close, mut calm) = (0, 0, vec![0], 0, 0.0);
        for _ in 0..60 * 300 {
            let was: Vec<_> = school.all.iter().map(|s| (s.goes, s.spin, s.stroke)).collect();
            school.go_on(ground, STEP, &[EYE]);
            close += usize::from(school.at[1] < 3.0);
            if !spots.contains(&school.spot) {
                spots.push(school.spot);
            }
            for (one, (goes, spin, stroke)) in school.all.iter().zip(was) {
                assert!(one.at.iter().all(|v| v.is_finite()) && long(sub(one.at, school.at)) < 1.9, "{:?} {:?}", one.at, school.at);
                let over = one.at[2] - ground.crown([one.at[0], one.at[1]], 0.3);
                let low = school.spot < SPOTS.len() && school.way.is_none();
                calm = if low { calm + STEP } else { 0.0 };
                assert!((over < 1.0 && one.at[2] < -7.8 || calm < 60.0) && one.at[2] < -5.6 && one.at[2] > ground.at([one.at[0], one.at[1]]) + 0.03, "{over} {:?}", one.at);
                assert!(long(one.goes) < 1.6 && long(sub(one.goes, goes)) / STEP < 6.0, "{:?}", one.goes);
                assert!(one.spin.abs() < 1.1 && (one.spin - spin).abs() / STEP < 6.0 && one.steep.abs() < 0.7);
                // Close, but never into the eye.
                assert!(long(sub(one.at, EYE)) > 0.85, "{:?}", one.at);
                strokes += usize::from(one.stroke < stroke);
                hung += usize::from(one.hangs > 0.6);
            }
        }
        assert!(strokes > 20 && hung > 40_000 && spots.len() > 2 && close > 60 * 20, "{strokes} {hung} {spots:?} {close}");
    }
}
