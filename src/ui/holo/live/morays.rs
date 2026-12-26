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
/// number of its own for each that says which of the two kinds it is.
const HOLES: [(V2, f32, f32, f32); 4] = [
    ([3.72, 10.5], -2.7, 1.9, 0.2),
    ([-3.8, 7.66], -0.7, 1.6, 0.3),
    ([4.86, 7.52], -2.5, 1.45, 0.8),
    ([-3.9, 5.5], -0.6, 1.3, 0.7),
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
        let deep = 1.35 * size;
        let mut way = vec![
            off(hole, looks, -0.06 * size, -deep),
            off(hole, looks, -0.03 * size, -0.4 * size),
            hole,
            off(hole, looks, 0.09 * size, 0.22 * size),
            // From here it looks out.
            off(hole, looks, 0.40 * size, 0.33 * size),
            off(hole, looks, 0.66 * size, 0.34 * size),
        ];
        // It keeps to the open side, where one can see it.
        let (side, wide, long) = (if dice.roll() > 0.5 { 1.0 } else { -1.0 }, dice.between(0.75, 1.0), dice.between(1.05, 1.5));
        let (s, c) = looks.sin_cos();
        let high = dice.between(0.20, 0.42);
        const ROUND: usize = 7;
        for k in 1..ROUND {
            let a = side * (k as f32 / ROUND as f32 * TAU * 0.86 + 0.30) - PI;
            let (ahead, aside) = (long * (1.0 + a.cos()) * dice.between(0.9, 1.1), wide * a.sin() * dice.between(0.85, 1.15));
            let at = [hole[0] + c * ahead - s * aside, hole[1] + s * ahead + c * aside];
            way.push([at[0], at[1], ground.soft(at) + high + dice.about(0.10)]);
        }
        // Back over its hole from behind, and in.
        way.extend([off(hole, looks, 0.20 * size, 0.42 * size), off(hole, looks, 0.02 * size, 0.20 * size), off(hole, looks, -0.02 * size, -0.25 * size), off(hole, looks, -0.06 * size, -deep)]);
        let clear = 0.075 * size + 0.07;
        Track::new(&way, |p| {
            let near = (p[0] - hole[0]).hypot(p[1] - hole[1]);
            let least = ground.top([p[0], p[1]], 0.17) + clear;
            [p[0], p[1], p[2].max(mix(p[2], least, step(0.12, 0.40, near)))]
        })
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
