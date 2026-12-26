//! The morays. Each has a hole in the reef that it looks out of, and now and
//! then it comes out, swims a round close over the corals and goes back in
//! head first. All of it follows its head: it lies along the way that has
//! gone, and a wave runs down it that pushes it on.

use std::f32::consts::{PI, TAU};

use super::chain::{pipe, Fours, Track};
use super::ground::{Ground, V2};
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, V3};

/// Places along one. dwellers.vert has it as well.
const NODES: usize = 24;
/// How many columns of the table one takes.
pub(super) const SPAN: usize = NODES;

/// Where their holes are, which way they look, how large they are, and a
/// number of its own for each that says which of the two kinds it is. reef.rs
/// has a gap between stones there, and nothing that grows before it.
pub(super) const HOLES: [(V2, f32, f32, f32); 4] = [
    ([3.72, 10.5], -2.7, 1.9, 0.2),
    ([-3.8, 8.6], -0.4, 1.6, 0.3),
    ([6.0, 8.6], -2.9, 1.45, 0.8),
    ([-3.55, 5.2], -0.15, 1.3, 0.7),
];
pub(super) const MANY: usize = HOLES.len();

const STEP: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    /// It is down in its hole, with all of it.
    Hides,
    /// It looks out, for so long.
    Looks,
    Swims,
}

struct Moray {
    dice: Dice,
    hole: V3,
    looks: f32,
    size: f32,
    own: f32,
    does: Does,
    left: f32,
    secs: f32,
    track: Track,
    /// Which way its back is along that, every `EVERY`.
    backs: Vec<V3>,
    /// How far along that its hole is, and its head as it looks out.
    mouth: f32,
    out: f32,
    /// Where its head is and how fast it goes, and how fast it would like to.
    at: f32,
    pace: f32,
    likes: f32,
    /// How far the wave has run down it, and how wide that is.
    wave: f32,
    wide: f32,
    /// How far it has drawn back, and until when it does.
    shy: f32,
    hush: f32,
    now: [V3; NODES],
    was: [V3; NODES],
    ups: [V3; NODES],
}

/// How much room one so large needs to each side, so far from its hole: there
/// it is held in, and farther off its waves go wide.
fn room(size: f32, far: f32) -> f32 {
    mix(0.07, 0.19, step(0.25 * size, 0.60 * size, far)) * size
}

/// A place level with `at`, so far off toward `way`, and `up` higher.
fn off(at: V3, way: f32, far: f32, up: f32) -> V3 {
    let (s, c) = way.sin_cos();
    [at[0] + c * far, at[1] + s * far, at[2] + up]
}

impl Moray {
    fn new(n: usize, ground: &Ground) -> Self {
        let ([x, y], looks, size, own) = HOLES[n];
        let mut dice = Dice::new(1500 + n as u32);
        let hole = [x, y, ground.at([x, y]) - 0.05];
        let track = Self::round(hole, looks, size, &mut dice, ground);
        // The second is the first to come out.
        let left = [31.0, 12.0, 52.0, 74.0][n];
        let mut one = Self {
            hole,
            looks,
            size,
            own,
            does: Does::Looks,
            left,
            secs: 17.0 * n as f32,
            track,
            backs: Vec::new(),
            mouth: 0.0,
            out: 0.0,
            at: 0.0,
            pace: 0.0,
            likes: 0.5,
            wave: 0.0,
            wide: 0.0,
            shy: 0.0,
            hush: 0.0,
            now: [hole; NODES],
            was: [hole; NODES],
            ups: [[0.0, 0.0, 1.0]; NODES],
            dice,
        };
        one.finds();
        one.at = one.out;
        for _ in 0..120 {
            one.go_on();
        }
        one
    }

    /// Up out of the hole, a round over the reef, and down again: the first
    /// and the last of it the same each time, for it to go from one round to
    /// the next while it is out of sight.
    fn round(hole: V3, looks: f32, size: f32, dice: &mut Dice, ground: &Ground) -> Track {
        // The best of a few: one that touches nothing.
        let mut best: Option<(f32, Track)> = None;
        for _ in 0..8 {
            let track = Self::goes_round(hole, looks, size, dice, ground);
            let hits = Self::hits(hole, size, &track, ground);
            if best.as_ref().is_none_or(|(least, _)| hits < *least) {
                best = Some((hits, track));
            }
            if hits <= 0.0 {
                break;
            }
        }
        best.expect("a round").1
    }

    /// How deep a way leads into what is there, once it is out of the hole.
    fn hits(hole: V3, size: f32, track: &Track, ground: &Ground) -> f32 {
        let mut most = f32::MIN;
        for n in 0..(track.long() / EVERY) as usize {
            let p = track.at(n as f32 * EVERY);
            let far = (p[0] - hole[0]).hypot(p[1] - hole[1]);
            if far > 0.30 * size {
                most = most.max(ground.crown([p[0], p[1]], room(size, far) - 0.06) + 0.06 * size - p[2]);
            }
        }
        most
    }

    fn goes_round(hole: V3, looks: f32, size: f32, dice: &mut Dice, ground: &Ground) -> Track {
        let flat = |[x, y, _]: V3| [x, y];
        let first = flat(off(hole, looks, 0.09 * size, 0.0));
        // It keeps to the open side, where one can see it, and rather goes
        // round what is tall than over it.
        let (side, wide, far) = (if dice.roll() > 0.5 { 1.0 } else { -1.0 }, dice.between(0.70, 1.0), dice.between(0.95, 1.5));
        let (s, c) = looks.sin_cos();
        let least = hole[2] + 0.25;
        let above = |at: V2| (ground.about(at) - least).max(0.0);
        let costs = |at: V2| Some(1.0 + 5.0 * above(at) + 30.0 * (above(at) - 0.45).max(0.0));
        let mut level = vec![first, flat(off(hole, looks, 0.40 * size, 0.0))];
        for k in 1..5 {
            let a = side * (k as f32 / 5.0 * TAU * 0.84 + 0.42) - PI;
            let (ahead, aside) = (far * (1.0 + a.cos()) * dice.between(0.9, 1.1), wide * a.sin() * dice.between(0.85, 1.15));
            // Nowhere it would have to climb to.
            let to = [1.0, 0.85, 0.7, 0.55].map(|part| [hole[0] + part * (c * ahead - s * aside), hole[1] + part * (s * ahead + c * aside)]);
            let Some(to) = to.into_iter().find(|to| above(*to) < 0.35) else {
                continue;
            };
            let way = ground.way(level[level.len() - 1], to, costs).expect("nothing bars it");
            let last = way.len() - 1;
            level.extend(way.into_iter().enumerate().skip(1).filter(|(n, _)| n % 4 == 0 && last - n > 1 || *n == last).map(|(_, at)| at));
        }
        level.extend([flat(off(hole, looks, 0.34 * size, 0.0)), first]);
        // How high it has to be there, seen from above: so far off things
        // that its waves do not touch them either.
        let above = Track::new(&level.iter().map(|[x, y]| [*x, *y, 0.0]).collect::<Vec<_>>(), |p| p);
        let count = (above.long() / EVERY).ceil() as usize;
        let at = |n: usize| above.at(n as f32 / count as f32 * above.long());
        let (high, slow) = (dice.between(0.04, 0.20), dice.between(1.5, 3.0));
        let needs: Vec<f32> = (0..=count)
            .map(|n| {
                let [x, y, _] = at(n);
                let far = (x - hole[0]).hypot(y - hole[1]);
                let floats = high * step(0.3, 0.9, far) * (1.0 + 0.6 * (slow * n as f32 * EVERY).sin());
                (ground.crown([x, y], room(size, far)) + 0.09 * size + 0.05 + floats).max(hole[2] + mix(0.24, 0.33, step(0.1 * size, 0.4 * size, far)) * size - 9.0 * step(0.45 * size, 1.4 * size, far))
            })
            .collect();
        // It begins to climb before it has to: the highest from there to
        // there, and of that the middle, which is never below what it needs.
        let by = (0.40 / EVERY) as usize;
        let around = |of: &[f32], n: usize, by: usize| of[n.saturating_sub(by)..(n + by + 1).min(of.len())].to_vec();
        let most: Vec<f32> = (0..=count).map(|n| around(&needs, n, by).into_iter().fold(f32::MIN, f32::max)).collect();
        let middle = |of: &[f32]| -> Vec<f32> { (0..=count).map(|n| around(of, n, by / 2)).map(|l| l.iter().sum::<f32>() / l.len() as f32).collect() };
        let high = middle(&middle(&most));
        let deep = 1.35 * size;
        let mut way = vec![off(hole, looks, -0.02 * size, -deep), off(hole, looks, 0.0, -0.4 * size), hole];
        way.extend((0..=count).step_by(4).map(|n| {
            let [x, y, _] = at(n);
            [x, y, high[n]]
        }));
        way.extend([off(hole, looks, 0.03 * size, 0.12 * size), off(hole, looks, 0.0, -0.4 * size), off(hole, looks, -0.02 * size, -deep)]);
        Track::new(&way, |p| p)
    }

    /// Where on its way the hole is, and its head as it looks out of that.
    fn finds(&mut self) {
        // It has its back up, and does not roll over where it goes straight
        // up or down: there it keeps it where it had it.
        let mut back = off([0.0; 3], self.looks, -1.0, 0.0);
        self.backs.clear();
        for n in 0..=(self.track.long() / EVERY) as usize + 1 {
            let way = self.track.way(n as f32 * EVERY);
            let up = times(sub([0.0, 0.0, 1.0], times(way, way[2])), 0.22);
            let was = sub(back, times(way, dot(back, way)));
            back = unit(add(was, up));
            self.backs.push(back);
        }
        let half = 0.5 * self.track.long();
        self.mouth = self.track.nearest(self.hole, 0.0, half);
        self.out = self.track.nearest(off(self.hole, self.looks, 0.40 * self.size, 0.33 * self.size), self.mouth, half.min(self.mouth + 1.2 * self.size));
    }

    fn go_on(&mut self) {
        let by = STEP;
        self.secs += by;
        self.left -= by;
        let t = self.secs;
        match self.does {
            Does::Hides => {
                self.pace = 0.0;
                if self.left <= 0.0 {
                    self.does = Does::Looks;
                    self.left = self.dice.between(24.0, 60.0);
                }
            }
            Does::Looks => {
                // Never quite still, and gone in a moment when something
                // startles it; it takes its time to come out again.
                let hush = t < self.hush;
                self.shy += (f32::from(u8::from(hush)) - self.shy) * by * if hush { 7.0 } else { 0.45 };
                if !hush && self.dice.roll() < by * 0.045 {
                    self.hush = t + self.dice.between(0.5, 2.2);
                }
                let to = self.out - self.size * (0.07 + 0.05 * (t * 0.31).sin() + 0.03 * (t * 0.83 + 1.0).sin() + 0.17 * self.shy);
                let pace = (1.6 * (to - self.at)).clamp(-0.9, 0.17);
                self.pace += (pace - self.pace) * by * if hush { 9.0 } else { 2.0 };
                if self.left <= 0.0 && self.shy < 0.1 {
                    self.does = Does::Swims;
                    self.likes = self.dice.between(0.46, 0.62);
                }
            }
            Does::Swims => {
                // Out slowly, then along, now a little faster and now slower,
                // and it feels its way in.
                let (gone, left) = (self.at - self.out, self.track.long() - 1.35 * self.size - self.at);
                let pace = self.likes * mix(0.42, 1.0, step(-0.1, 1.3, gone)) * mix(0.55, 1.0, step(-0.1, 0.9, left)) * (1.0 + 0.16 * (t * 0.7).sin());
                self.pace += (pace - self.pace) * by * 1.3;
                if self.at > self.track.long() - 0.12 * self.size {
                    self.does = Does::Hides;
                    self.left = self.dice.between(3.0, 9.0);
                }
            }
        }
        self.at += self.pace * by;
        // The wave runs back a little faster than it gets ahead.
        self.wave += TAU * (1.35 * self.pace.max(0.0) / self.size * WAVES + 0.05) * by;
        let wide = 0.10 + 0.90 * step(0.05, 0.40, self.pace);
        self.wide += (wide - self.wide) * by * 1.6;
        self.lie();
    }

    /// Start on another round, once it is out of sight.
    fn turns_back(&mut self, ground: &Ground) {
        if self.does == Does::Hides && self.at > self.out {
            self.track = Self::round(self.hole, self.looks, self.size, &mut self.dice, ground);
            self.finds();
            self.at = self.mouth - 0.12 * self.size;
            self.shy = 0.0;
            self.lie();
            self.was = self.now;
        }
    }

    fn lie(&mut self) {
        self.was = self.now;
        let (t, z) = (self.secs, self.size);
        let end = self.track.long() - 1.35 * z;
        for n in 0..NODES {
            let s = n as f32 / (NODES - 1) as f32;
            // A little slack: it is bent, and so it is shorter than it is.
            let d = self.at - s * z * (1.0 - 0.05 * self.wide);
            let (at, way) = (self.track.at(d.max(0.0)), self.track.way(d));
            let k = (d / EVERY).clamp(0.0, self.backs.len() as f32 - 1.01);
            let (a, b) = (self.backs[k as usize], self.backs[k as usize + 1]);
            let up = add(a, times(sub(b, a), k.fract()));
            let up = unit(sub(up, times(way, dot(up, way))));
            let side = cross(up, way);
            // In its hole there is no room for a wave.
            let free = step(0.0, 0.60 * z, d - self.mouth) * step(0.05 * z, 0.5 * z, end - d);
            let wave = z * self.wide * (0.018 + 0.098 * s.powf(1.15)) * (TAU * WAVES * s - self.wave).sin();
            // As it looks out it sways, and turns its head to this and that.
            let still = (1.0 - self.wide) * step(0.0, 0.5 * z, d - self.mouth);
            let sway = z * still * (0.060 * (t * 0.53 + 9.0 * self.own).sin() + 0.030 * (t * 1.07 + 5.0 * self.own - 5.0 * s).sin());
            let nods = z * still * 0.026 * (t * 0.71 + 3.0 * self.own).sin();
            self.now[n] = add(at, add(times(side, wave * free + sway), times(up, nods)));
            self.ups[n] = up;
        }
    }
}

/// How far apart along its way it is known where its back is.
const EVERY: f32 = 0.05;

/// How many waves run down one at a time.
const WAVES: f32 = 1.15;

pub(super) struct Morays {
    all: Vec<Moray>,
    owed: f32,
}

impl Morays {
    pub(super) fn new(ground: &Ground) -> Self {
        Self { all: (0..MANY).map(|n| Moray::new(n, ground)).collect(), owed: 0.0 }
    }

    pub(super) fn go_on(&mut self, ground: &Ground, secs: f32) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            for one in &mut self.all {
                one.go_on();
                one.turns_back(ground);
            }
        }
    }

    /// Put moray `n` into a table from column `first` on. The place of its
    /// head and its size among the others come back.
    pub(super) fn put(&self, n: usize, into: &mut Fours, first: usize) -> [[f32; 4]; 2] {
        let one = &self.all[n];
        let on = self.owed / STEP;
        for k in 0..NODES {
            let (was, is) = (one.was[k], one.now[k]);
            into.put(first + k, 0, add(was, times(sub(is, was), on)), 0.0);
            into.put(first + k, 1, one.ups[k], 0.0);
        }
        let [x, y, z] = one.now[0];
        [[x, y, z, 0.0], [one.size, 9.0 * one.own + 0.7 * x, n as f32, one.own]]
    }

    /// Rough bodies in their place, for rays: pipes from 0 to 1 along x.
    pub(super) fn stand_ins(&self, mut put: impl FnMut([f32; 12])) {
        for one in &self.all {
            for k in 0..NODES - 1 {
                let s = (k as f32 + 0.5) / (NODES - 1) as f32;
                put(pipe(one.now[k], one.now[k + 1], one.size * 0.024 * step(-0.02, 0.10, s) * step(1.08, 0.5, s)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_a_moray_goes_through_a_coral() {
        for ground in super::super::ultra::grounds() {
            for n in 0..MANY {
                let mut one = Moray::new(n, ground);
                let (mut trips, mut outside) = (0, 0);
                for _ in 0..60 * 300 {
                    let was = one.does;
                    one.go_on();
                    one.turns_back(ground);
                    trips += usize::from(was == Does::Swims && one.does == Does::Hides);
                    for p in &one.now {
                        let deep = ground.crown([p[0], p[1]], 0.03 * one.size) + 0.03 * one.size - p[2];
                        if (p[0] - one.hole[0]).hypot(p[1] - one.hole[1]) > 0.35 * one.size {
                            outside += 1;
                            assert!(deep < 0.0, "{n} {:?} {p:?} {deep}", one.does);
                        } else {
                            // In its gap it may touch the stones.
                            assert!(deep < 0.40 || p[2] < one.hole[2], "{n} {:?} {p:?} {deep}", one.does);
                        }
                    }
                }
                assert!(trips > 2 && outside > 50_000, "{n}: {trips} {outside}");
            }
        }
    }

    #[test]
    fn a_moray_comes_out_and_goes_back_in() {
        let ground = Ground::new(super::super::reef::bed, std::iter::empty());
        for n in 0..MANY {
            let mut one = Moray::new(n, &ground);
            let mut trips = 0;
            for _ in 0..60 * 300 {
                let (did, pace) = (one.does, one.pace);
                one.go_on();
                assert!(did == Does::Hides || (one.pace - pace).abs() / STEP < 9.0, "{did:?}");
                for (p, q) in one.now.iter().zip(&one.was) {
                    let d = sub(*p, *q);
                    assert!(p.iter().all(|v| v.is_finite()) && dot(d, d).sqrt() / STEP < 1.6, "{did:?} {d:?}");
                }
                for w in one.now.windows(3) {
                    assert!(dot(unit(sub(w[1], w[0])), unit(sub(w[2], w[1]))) > 0.70, "{did:?} {w:?}");
                }
                if did == Does::Swims && one.does == Does::Hides {
                    trips += 1;
                    // Nothing of it is left outside.
                    assert!(one.now.iter().all(|p| p[2] < one.hole[2] + 0.02), "{:?}", one.now);
                }
                let was = one.now;
                one.turns_back(&ground);
                assert!(one.now == was || one.now.iter().all(|p| p[2] < one.hole[2]), "{:?}", one.now);
            }
            assert!(trips > 1, "{n}: {trips}");
        }
    }
}
