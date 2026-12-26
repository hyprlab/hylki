//! The octopuses of the reef. Each has a few places it likes. It sits there
//! with its arms spread over whatever is below, creeps about a little, and now
//! and then lets go and jets over to another. Every arm is a chain of places
//! that is worked out here and handed to the card, which only puts the skin on.

use std::f32::consts::{PI, TAU};

use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, Shape, V3};
use super::stand::{stands, Place};

const ARMS: usize = 8;
/// Places along an arm.
const NODES: usize = 14;
/// How many columns of the table one octopus takes, two fours in each: the
/// arms, then how its body lies. dwellers.vert has it as well.
pub(super) const SPAN: usize = ARMS * NODES + 2;

pub(super) const MANY: usize = 2;

const STEP: f32 = 1.0 / 60.0;

/// The parts of it, for the shader.
const BODY: f32 = 0.0;
const SIPHON: f32 = 1.0;
const WEB: f32 = 2.0;
const ARM: f32 = 3.0;
const EYE: f32 = 5.0;

type V2 = [f32; 2];

/// How high the reef is at a place, with all that is firm on it.
#[derive(Clone)]
pub(super) struct Ground {
    high: Vec<f32>,
    /// The same without its edges: how high a body lies on it.
    soft: Vec<f32>,
}

impl Ground {
    const FROM: V2 = [-8.6, 2.0];
    const CELL: f32 = 0.055;
    const WIDE: usize = 320;
    const DEEP: usize = 230;

    fn place(n: usize) -> V2 {
        [Self::FROM[0] + (n % Self::WIDE) as f32 * Self::CELL, Self::FROM[1] + (n / Self::WIDE) as f32 * Self::CELL]
    }

    /// Of the bottom `bed` and what stands on it: a shape and all its places.
    pub(super) fn new<'a>(bed: impl Fn(f32, f32) -> f32, stand: impl Iterator<Item = (&'a Shape, &'a Place)>) -> Self {
        let mut high: Vec<f32> = (0..Self::WIDE * Self::DEEP).map(|n| bed(Self::place(n)[0], Self::place(n)[1])).collect();
        for (shape, place) in stand {
            let ([x, y, ..], size) = (place[0], place[1][0]);
            let ([u, v], reach) = (Self::cell([x, y]), 1.5 * size / Self::CELL);
            if u < -reach || v < -reach || u > Self::WIDE as f32 + reach || v > Self::DEEP as f32 + reach {
                continue;
            }
            let m = stands(place);
            let points: Vec<V3> = shape
                .points
                .as_chunks::<{ super::shape::POINT }>()
                .0
                .iter()
                .map(|p| std::array::from_fn(|r| m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]))
                .collect();
            for t in shape.order.as_chunks::<3>().0 {
                Self::cover(&mut high, t.map(|i| points[i as usize]));
            }
        }
        let mut soft = high.clone();
        for _ in 0..2 {
            soft = Self::blurred(&soft, 5);
        }
        Self { high, soft }
    }

    fn cell([x, y]: V2) -> V2 {
        [(x - Self::FROM[0]) / Self::CELL, (y - Self::FROM[1]) / Self::CELL]
    }

    /// Lay a triangle over the heights.
    fn cover(high: &mut [f32], t: [V3; 3]) {
        let [a, b, c] = t.map(|p| Self::cell([p[0], p[1]]));
        let span = |k: usize, most: usize| {
            let (low, up) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            (low.ceil().max(0.0) as usize, (up.floor() + 1.0).clamp(0.0, most as f32) as usize)
        };
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            return;
        }
        for j in span(1, Self::DEEP).0..span(1, Self::DEEP).1 {
            for i in span(0, Self::WIDE).0..span(0, Self::WIDE).1 {
                let (x, y) = (i as f32 - a[0], j as f32 - a[1]);
                let v = (x * (c[1] - a[1]) - y * (c[0] - a[0])) / area;
                let w = (y * (b[0] - a[0]) - x * (b[1] - a[1])) / area;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    let z = &mut high[j * Self::WIDE + i];
                    *z = z.max(t[0][2] * (1.0 - v - w) + t[1][2] * v + t[2][2] * w);
                }
            }
        }
    }

    fn blurred(from: &[f32], by: i32) -> Vec<f32> {
        let pass = |from: &[f32], (dx, dy): (i32, i32)| -> Vec<f32> {
            let at = |i: i32, j: i32| from[j.clamp(0, Self::DEEP as i32 - 1) as usize * Self::WIDE + i.clamp(0, Self::WIDE as i32 - 1) as usize];
            (0..from.len() as i32)
                .map(|n| {
                    let (i, j) = (n % Self::WIDE as i32, n / Self::WIDE as i32);
                    (-by..=by).map(|k| at(i + k * dx, j + k * dy)).sum::<f32>() / (2 * by + 1) as f32
                })
                .collect()
        };
        pass(&pass(from, (1, 0)), (0, 1))
    }

    fn read(of: &[f32], at: V2) -> f32 {
        let [u, v] = Self::cell(at);
        let (u, v) = (u.clamp(0.0, Self::WIDE as f32 - 1.01), v.clamp(0.0, Self::DEEP as f32 - 1.01));
        let (i, j, s, t) = (u as usize, v as usize, u.fract(), v.fract());
        let four = |a: usize, b: usize| of[(j + b) * Self::WIDE + i + a];
        mix(mix(four(0, 0), four(1, 0), s), mix(four(0, 1), four(1, 1), s), t)
    }

    pub(super) fn at(&self, at: V2) -> f32 {
        Self::read(&self.high, at)
    }

    fn soft(&self, at: V2) -> f32 {
        Self::read(&self.soft, at)
    }

    /// Which way it faces, by and large.
    fn up(&self, [x, y]: V2) -> V3 {
        let by = 0.18;
        unit([self.soft([x - by, y]) - self.soft([x + by, y]), self.soft([x, y - by]) - self.soft([x, y + by]), 2.0 * by])
    }
}

/// The places each of them likes, and how large it is: as long as its arms.
/// The first is at the side, where an open message does not hide it.
const SEATS: [(f32, &[V2]); MANY] = [
    (1.20, &[[5.3, 8.3], [3.1, 7.9], [6.1, 9.4]]),
    (1.05, &[[-4.2, 6.2], [-2.0, 8.3], [-3.7, 10.2]]),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Sits,
    Creeps,
    Swims,
}

/// Where an arm holds on to something.
#[derive(Clone, Copy)]
struct Hold {
    from: V2,
    to: V2,
    /// How far it is on its way from the one to the other.
    on: f32,
}

type Chains = [[V3; NODES]; ARMS];

struct Octopus {
    dice: Dice,
    seats: &'static [V2],
    seat: usize,
    size: f32,
    does: Does,
    /// How long it goes on with that.
    left: f32,
    secs: f32,
    /// The middle of its arms, and how fast that goes.
    at: V3,
    goes: V3,
    /// Which way its face looks, seen from above.
    turn: f32,
    /// Where it creeps to, and the way it swims and how far along it is.
    to: V2,
    way: [V3; 3],
    on: f32,
    /// How much it swims rather than sits, and how far the stroke is.
    free: f32,
    beat: f32,
    ahead: V3,
    /// How its body lies, and lay a step ago: away from the arms at their
    /// root, toward the end of its mantle, and to its side.
    lies: [V3; 3],
    lay: [V3; 3],
    /// How dark it has turned, 0 to 1.
    mood: f32,
    holds: [Hold; ARMS],
    long: [f32; ARMS],
    curls: [f32; ARMS],
    arms: Chains,
    was: Chains,
    under: Chains,
}

fn ease(t: f32) -> f32 {
    step(0.0, 1.0, t)
}

/// Turn `from` toward `to` by `most` at most: straight there, or about `side`
/// where they are opposite.
fn toward(from: V3, to: V3, side: V3, most: f32) -> V3 {
    let c = dot(from, to).clamp(-1.0, 1.0);
    if c.acos() <= most {
        return to;
    }
    let off = sub(to, times(from, c));
    let off = if c < -0.98 { cross(side, from) } else { off };
    unit(add(times(from, most.cos()), times(unit(off), most.sin())))
}

/// How thick an arm is so far down it, as dwellers.vert has it.
fn thick(s: f32) -> f32 {
    0.056 * (1.0 - s).powf(1.05) + 0.0035
}

/// Which way arm `a` leaves the body, off the way it looks.
fn round(a: usize) -> f32 {
    (a as f32 + 0.5) * TAU / ARMS as f32
}

/// From this far down an arm on it lies loose.
const HOLDS: f32 = 0.46;

impl Octopus {
    fn new(n: usize, ground: &Ground) -> Self {
        let (size, seats) = SEATS[n];
        let mut dice = Dice::new(900 + n as u32);
        let at = seats[0];
        let long = std::array::from_fn(|_| size * dice.between(0.86, 1.08));
        let curls = std::array::from_fn(|_| if dice.roll() > 0.5 { 1.0 } else { -1.0 } * dice.between(0.75, 1.3));
        let mut one = Self {
            seats,
            seat: 0,
            size,
            does: Does::Sits,
            left: 9.0 + 14.0 * n as f32,
            secs: 40.0 * n as f32,
            at: [at[0], at[1], ground.soft(at) + 0.09 * size],
            goes: [0.0; 3],
            turn: (-at[1]).atan2(-at[0]) + dice.about(0.5),
            to: at,
            way: [[0.0; 3]; 3],
            on: 0.0,
            free: 0.0,
            beat: 0.0,
            ahead: [0.0, 0.0, 1.0],
            lies: [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            lay: [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            mood: 0.3,
            holds: [Hold { from: at, to: at, on: 1.0 }; ARMS],
            long,
            curls,
            arms: [[[at[0], at[1], 0.0]; NODES]; ARMS],
            was: [[[at[0], at[1], 0.0]; NODES]; ARMS],
            under: [[[0.0, 0.0, -1.0]; NODES]; ARMS],
            dice,
        };
        for a in 0..ARMS {
            let to = one.reaches(a);
            one.holds[a] = Hold { from: to, to, on: 1.0 };
        }
        // It has long been there when one first sees it.
        for _ in 0..240 {
            one.go_on(ground);
        }
        one
    }

    /// Where arm `a` would like to hold on.
    fn reaches(&self, a: usize) -> V2 {
        let (s, c) = (self.turn + round(a)).sin_cos();
        let far = self.long[a] * (0.27 + 0.13 * (a as f32 * 2.4).sin().abs());
        [self.at[0] + c * far + 0.7 * self.goes[0], self.at[1] + s * far + 0.7 * self.goes[1]]
    }

    fn rests(&self, ground: &Ground, at: V2) -> V3 {
        [at[0], at[1], ground.soft(at) + 0.09 * self.size]
    }

    /// Something else to do.
    fn decide(&mut self, ground: &Ground) {
        if self.dice.roll() < 0.50 {
            // Around its seat, not off to where it has never been.
            let seat = self.seats[self.seat];
            self.to = [seat[0] + self.dice.about(0.45), seat[1] + self.dice.about(0.40)];
            self.does = Does::Creeps;
        } else {
            self.seat = (self.seat + 1 + (self.dice.roll() * (self.seats.len() - 1) as f32) as usize) % self.seats.len();
            let to = self.rests(ground, self.seats[self.seat]);
            let mut mid = times(add(self.at, to), 0.5);
            mid[2] = self.at[2].max(to[2]) + self.dice.between(1.1, 1.9);
            // Out over the lane, where one sees it.
            mid[0] *= 0.42;
            self.way = [self.at, mid, to];
            self.on = 0.0;
            self.beat = 0.0;
            self.to = [to[0], to[1]];
            self.does = Does::Swims;
        }
    }

    fn go_on(&mut self, ground: &Ground) {
        let by = STEP;
        self.secs += by;
        self.was = self.arms;
        let before = self.at;
        let mut free = 0.0;
        let mut looks = (-self.at[1]).atan2(-self.at[0]) + 0.75 * (self.secs * 0.043).sin();
        match self.does {
            Does::Sits => {
                self.left -= by;
                if self.left <= 0.0 {
                    self.decide(ground);
                }
            }
            Does::Creeps => {
                let off = [self.to[0] - self.at[0], self.to[1] - self.at[1]];
                let far = off[0].hypot(off[1]);
                let fast = 0.13 * (far / 0.12).min(1.0) * (0.75 + 0.35 * (self.secs * 2.1).sin());
                if far < 0.02 {
                    self.does = Does::Sits;
                    self.left = self.dice.between(6.0, 16.0);
                } else {
                    self.at[0] += off[0] / far * fast * by;
                    self.at[1] += off[1] / far * fast * by;
                }
            }
            Does::Swims => {
                let long = {
                    let [a, b, c] = self.way;
                    let l = |v: V3| dot(v, v).sqrt();
                    0.5 * (l(sub(b, a)) + l(sub(c, b)) + l(sub(c, a)))
                };
                self.beat += by / 1.55;
                // Each stroke throws it ahead, and then it glides.
                let p = self.beat.fract();
                let thrust = 0.30 + 1.05 * step(0.0, 0.14, p) * (-2.6 * p).exp();
                let fast = thrust * step(-0.12, 0.10, self.on) * mix(1.0, 0.40, step(0.62, 0.98, self.on));
                self.on = (self.on + fast * by / long).min(1.0);
                let [a, b, c] = self.way;
                let t = self.on;
                let to = add(add(times(a, (1.0 - t) * (1.0 - t)), times(b, 2.0 * t * (1.0 - t))), times(c, t * t));
                let way = add(times(sub(b, a), 1.0 - t), times(sub(c, b), t));
                self.at = to;
                self.at[2] = to[2].max(ground.soft([to[0], to[1]]) + 0.09 * self.size);
                self.ahead = unit(add(self.ahead, times(sub(unit(way), self.ahead), (by * 3.0).min(1.0))));
                free = step(0.0, 0.05, t) * step(0.93, 0.74, t);
                if free > 0.4 {
                    looks = (-self.ahead[1]).atan2(-self.ahead[0]);
                }
                if t >= 0.999 {
                    self.does = Does::Sits;
                    self.left = self.dice.between(11.0, 24.0);
                }
            }
        }
        if self.does != Does::Swims {
            let z = self.rests(ground, [self.at[0], self.at[1]])[2];
            self.at[2] += (z - self.at[2]) * (by * 3.0).min(1.0);
            self.ahead = [0.0, 0.0, 1.0];
        }
        self.goes = add(self.goes, times(sub(times(sub(self.at, before), 1.0 / by), self.goes), (by * 6.0).min(1.0)));
        self.free += (free - self.free) * (by * 2.6).min(1.0);
        let off = (looks - self.turn + PI).rem_euclid(TAU) - PI;
        self.turn += off.clamp(-1.0, 1.0) * by * mix(0.35, 2.4, self.free);
        // It is darkest as it creeps, and pales where it sits.
        let mood = match self.does {
            Does::Sits => 0.38 + 0.26 * (self.secs * 0.11).sin(),
            Does::Creeps => 0.85,
            Does::Swims => 0.55,
        };
        self.mood += (mood - self.mood) * by * 0.8;
        self.hold(by);
        self.lie(ground, by);
        self.reach(ground, by);
    }

    /// Let go of what is too far off, and take hold of something nearer.
    fn hold(&mut self, by: f32) {
        let mut going = self.holds.iter().filter(|h| h.on < 1.0).count();
        for a in 0..ARMS {
            let wish = self.reaches(a);
            let h = &mut self.holds[a];
            let off = (wish[0] - h.to[0]).hypot(wish[1] - h.to[1]);
            if self.free > 0.5 {
                *h = Hold { from: wish, to: wish, on: 1.0 };
            } else if h.on < 1.0 {
                h.on = (h.on + by / 0.85).min(1.0);
            } else if off > 0.20 * self.size && going < 3 || self.dice.roll() < by * 0.012 {
                let to = [wish[0] + self.dice.about(0.07), wish[1] + self.dice.about(0.07)];
                *h = Hold { from: h.to, to, on: 0.0 };
                going += 1;
            }
        }
    }

    /// Turn its body toward how it should lie, no faster than one can follow.
    fn lie(&mut self, ground: &Ground, by: f32) {
        let (s, c) = self.turn.sin_cos();
        let up = ground.up([self.at[0], self.at[1]]);
        let sway = 0.10 * (self.secs * 0.5).sin();
        let side = [-s, c, 0.0];
        // At rest the mantle hangs over behind it.
        let back = unit(add(add(times([c, s, 0.0], -1.0), times(up, 0.62 + sway)), times(side, 0.25 * (self.secs * 0.23).sin())));
        let up = unit([up[0], up[1], up[2] + 0.4]);
        let swims = self.ahead;
        let mantle = unit(add(times(back, 1.0 - self.free), times(swims, self.free)));
        let root = unit(add(times(up, 1.0 - self.free), times(swims, self.free)));
        self.lay = self.lies;
        let root = toward(self.lies[0], root, side, 2.2 * by);
        let mantle = toward(self.lies[1], mantle, side, 2.6 * by);
        self.lies = [root, mantle, unit(sub(side, times(root, dot(side, root))))];
    }

    /// Bring every arm nearer to where it would like to be.
    fn reach(&mut self, ground: &Ground, by: f32) {
        let [root, _, side] = self.lies;
        let front = cross(side, root);
        let t = self.secs;
        // The arms open before a stroke, and close with it.
        let p = self.beat.fract();
        let open = step(0.30, 0.92, p) * step(1.0, 0.94, p) + step(0.16, 0.0, p) * f32::from(self.beat > 0.5);
        let landing = step(0.60, 0.85, self.on);
        for a in 0..ARMS {
            let (sin, cos) = round(a).sin_cos();
            let out = add(times(front, cos), times(side, sin));
            let from = add(self.at, times(out, 0.075 * self.size));
            let long = self.long[a];
            let link = long / (NODES - 1) as f32;
            let own = a as f32 * 1.7;
            let mut wish = [[0.0; 3]; NODES];
            let mut under = [[0.0; 3]; NODES];
            // Sitting: over to what it holds, and from there it curls.
            let h = self.holds[a];
            let on = ease(h.on);
            let hold = [mix(h.from[0], h.to[0], on), mix(h.from[1], h.to[1], on)];
            let to = [hold[0] - from[0], hold[1] - from[1]];
            let far = to[0].hypot(to[1]).max(1e-3);
            let bow = 0.62 * ((HOLDS * long).powi(2) - far * far).max(0.0).sqrt() * self.curls[a].signum();
            let mid = [from[0] + 0.5 * to[0] - to[1] / far * bow, from[1] + 0.5 * to[1] + to[0] / far * bow];
            let mut way = (hold[1] - mid[1]).atan2(hold[0] - mid[0]);
            let mut at = hold;
            let lifts = (t * 0.21 + own * 1.9).sin().max(0.0).powi(2);
            for n in 0..NODES {
                let s = n as f32 / (NODES - 1) as f32;
                let flat = if s <= HOLDS {
                    let u = s / HOLDS;
                    std::array::from_fn(|c| (1.0 - u) * (1.0 - u) * from[c] + 2.0 * u * (1.0 - u) * mid[c] + u * u * hold[c])
                } else {
                    let g = (s - HOLDS) / (1.0 - HOLDS);
                    // Loose at first, a snail at the tip, and never still.
                    let bends = -self.curls[a] * (1.1 + 9.0 * g * g * (0.62 + 0.38 * (t * 0.31 + own).sin())) + 2.2 * (t * 0.47 + own * 2.0 - 4.0 * g).sin() * (1.0 - 0.5 * g);
                    way += bends / self.size * link;
                    let (sin, cos) = way.sin_cos();
                    at = [at[0] + cos * link, at[1] + sin * link];
                    at
                };
                let g = ((s - HOLDS) / (1.0 - HOLDS)).max(0.0);
                let r = thick(s) * self.size;
                let down = ground.at(flat) + 0.62 * r;
                let arch = mix(from[2], down, step(0.0, 0.80 * HOLDS, s));
                let step_up = 0.16 * self.size * (PI * h.on.min(1.0)).sin() * step(0.05, HOLDS, s);
                let z = down.max(arch) + step_up + 0.26 * self.size * lifts * g * g;
                // The suckers are below, and inside where it curls.
                let turned = way - self.curls[a].signum() * PI * 0.5;
                let inner = step(0.25, 0.80, g);
                let below = unit([turned.cos() * inner, turned.sin() * inner, -1.0 + 0.72 * inner]);

                // Swimming: they trail, and flare for the next stroke.
                let f = 0.10 + open * (0.62 - 0.35 * s) + landing * (0.95 - 0.5 * s) + 0.05 * (t * 1.3 + own - 5.0 * s).sin();
                let (fs, fc) = f.sin_cos();
                let last = if n == 0 { from } else { wish[n - 1] };
                let sways = times(cross(root, out), 0.10 * s * (t * 1.1 + own - 4.0 * s).sin());
                let trail = if n == 0 { from } else { add(last, times(unit(add(add(times(root, -fc), times(out, fs)), sways)), link)) };
                let sits = if n == 0 { from } else { [flat[0], flat[1], z] };
                wish[n] = add(times(sits, 1.0 - self.free), times(trail, self.free));
                under[n] = unit(add(times(below, 1.0 - self.free), times(out, -self.free)));
            }
            let arm = &mut self.arms[a];
            arm[0] = from;
            for n in 1..NODES {
                let s = n as f32 / (NODES - 1) as f32;
                // What is thin follows late.
                let quick = mix(mix(11.0, 4.0, s), mix(12.0, 2.6, s), self.free);
                let follow = 1.0 - (-quick * by).exp();
                let mut p = add(arm[n], times(sub(wish[n], arm[n]), follow));
                let low = ground.at([p[0], p[1]]) + 0.55 * thick(s) * self.size;
                p[2] = p[2].max(low);
                // It is as long as it is.
                let d = sub(p, arm[n - 1]);
                let is = dot(d, d).sqrt().max(1e-5);
                let to = add(arm[n - 1], times(d, is.clamp(0.80 * link, 1.06 * link) / is));
                // The water holds it back: where it has to turn right round
                // it does not snap.
                let d = sub(to, arm[n]);
                let fast = dot(d, d).sqrt() / by;
                arm[n] = add(arm[n], times(d, (3.4 / fast.max(1e-5)).min(1.0)));
            }
            for (now, to) in self.under[a].iter_mut().zip(under) {
                *now = unit(add(*now, times(sub(to, *now), (by * 4.0).min(1.0))));
            }
        }
    }
}

pub(super) struct Octopuses {
    pub(super) ground: Ground,
    all: [Octopus; MANY],
    owed: f32,
}

impl Octopuses {
    pub(super) fn new(ground: Ground) -> Self {
        Self { all: std::array::from_fn(|n| Octopus::new(n, &ground)), ground, owed: 0.0 }
    }

    pub(super) fn go_on(&mut self, secs: f32) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            for one in &mut self.all {
                one.go_on(&self.ground);
            }
        }
    }

    /// Put octopus `n` into a table with rows of `row` fours, the first of its
    /// columns `first`. Its place and its size among the others come back.
    pub(super) fn put(&self, n: usize, into: &mut [f32], row: usize, first: usize) -> [[f32; 4]; 2] {
        let one = &self.all[n];
        let on = self.owed / STEP;
        let mut four = |column: usize, line: usize, v: V3, w: f32| into[4 * (line * row + first + column)..][..4].copy_from_slice(&[v[0], v[1], v[2], w]);
        for a in 0..ARMS {
            for k in 0..NODES {
                let (was, is) = (one.was[a][k], one.arms[a][k]);
                four(a * NODES + k, 0, add(was, times(sub(is, was), on)), 0.0);
                four(a * NODES + k, 1, one.under[a][k], 0.0);
            }
        }
        let at = sub(one.at, times(one.goes, STEP * (1.0 - on)));
        let [root, mantle, side]: [V3; 3] = std::array::from_fn(|n| unit(add(one.lay[n], times(sub(one.lies[n], one.lay[n]), on))));
        // It breathes, and to swim it presses the water out.
        let p = one.beat.fract();
        let strokes = step(0.0, 0.16, p) * step(0.75, 0.22, p);
        let full = mix(0.05 * (one.secs * 1.9).sin(), 0.09 - 0.30 * strokes, one.free);
        four(ARMS * NODES, 0, root, full);
        four(ARMS * NODES, 1, mantle, one.mood);
        four(ARMS * NODES + 1, 0, side, one.free);
        [[at[0], at[1], at[2], one.turn], [one.size, 0.0, 0.0, n as f32]]
    }

    /// Rough bodies in their place, for rays: a pipe from 0 to 1 along x and a
    /// ball, both 1 thick, and where they stand.
    pub(super) fn stand_ins(&self, mut put: impl FnMut(bool, [f32; 12])) {
        for one in &self.all {
            let mut pipe = |a: V3, b: V3, r: f32, ball: bool| {
                let way = sub(b, a);
                let ahead = unit(way);
                let side = unit(cross(ahead, if ahead[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
                let other = cross(ahead, side);
                put(ball, std::array::from_fn(|n| match n % 4 {
                    0 => way[n / 4],
                    1 => side[n / 4] * r,
                    2 => other[n / 4] * r,
                    _ => a[n / 4],
                }));
            };
            for arm in &one.arms {
                for k in 0..NODES - 1 {
                    let s = (k as f32 + 1.0) / (NODES - 1) as f32;
                    pipe(arm[k], arm[k + 1], 0.78 * thick(s) * one.size, false);
                }
            }
            let [root, mantle, _] = one.lies;
            // Along the same bend as in dwellers.vert, and well within the skin:
            // where one stuck out there would be a black spot.
            let z = one.size;
            let a = sub(one.at, times(root, 0.03 * z));
            let b = add(one.at, times(root, 0.165 * z));
            let c = add(b, times(mantle, 0.43 * z));
            for (u, long, r) in [(0.20, 0.060, 0.066), (0.70, 0.125, 0.100)] {
                let mid = add(add(times(a, (1.0 - u) * (1.0 - u)), times(b, 2.0 * u * (1.0 - u))), times(c, u * u));
                let way = unit(add(times(sub(b, a), 1.0 - u), times(sub(c, b), u)));
                pipe(mid, add(mid, times(way, long * z)), r * z, true);
            }
        }
    }
}

/// Its skin, for dwellers.vert to lay over the arms and the body: a point only
/// says which part it is on and where on that.
pub(super) fn octopus(grain: usize) -> Shape {
    let mut shape = Shape::default();
    let around = if grain > 1 { 20 } else { 10 };
    let mut sheet = |part: f32, which: f32, (across, along): (usize, usize)| {
        // The skin's grain goes by its first three, so that it moves with it.
        let on = |s: f32, t: f32| {
            let (sin, cos) = (TAU * s).sin_cos();
            match part {
                ARM => [t * 1.02, 0.31 * which + 0.050 * cos, 0.050 * sin],
                BODY => [0.55 * t, 3.0 + 0.12 * cos, 0.12 * sin],
                _ => [0.3 * t, 5.0 + 0.31 * which + 0.2 * s, 0.0],
            }
        };
        shape.put(&Shape::sheet(across, along, |s, t| (on(s, t), [0.0, 0.0, 1.0], [part, which, t, s])), [0.0; 3], 0.0, 1.0);
    };
    for a in 0..ARMS {
        sheet(ARM, a as f32, (around + 1, 44 * grain));
        sheet(WEB, a as f32, (6 * grain + 1, 8 * grain));
    }
    sheet(BODY, 0.0, (2 * around + 1, 34 * grain));
    sheet(SIPHON, 0.0, (around + 1, 8 * grain));
    for side in [1.0, -1.0] {
        sheet(EYE, side, (around + 1, 7 * grain));
    }
    shape
}

/// What rays meet in place of that: a pipe and a ball.
pub(super) fn stand_ins() -> [Shape; 2] {
    let turned = |s: f32| (TAU * s).sin_cos();
    let pipe = Shape::sheet(9, 2, |s, t| {
        let (sin, cos) = turned(s);
        ([t, cos, sin], [0.0, cos, sin], [1.0, 0.0, 0.0, 0.0])
    });
    let ball = Shape::sheet(17, 10, |s, t| {
        let ((sin, cos), (up, out)) = (turned(s), ((t - 0.5) * PI).sin_cos());
        ([up, cos * out, sin * out], [up, cos * out, sin * out], [1.0, 0.0, 0.0, 0.0])
    });
    [pipe, ball]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_about_and_keeps_its_arms() {
        let ground = Ground::new(super::super::reef::bed, std::iter::empty());
        for n in 0..MANY {
            let mut one = Octopus::new(n, &ground);
            let (mut swam, mut crept, mut seats) = (false, false, vec![0]);
            for _ in 0..60 * 400 {
                let (at, was) = (one.at, one.arms);
                one.go_on(&ground);
                assert!(sub(one.at, at).iter().all(|d| d.abs() / STEP < 2.5), "{:?}", one.does);
                swam |= one.does == Does::Swims;
                crept |= one.does == Does::Creeps;
                if !seats.contains(&one.seat) {
                    seats.push(one.seat);
                }
                for (a, (arm, was)) in one.arms.iter().zip(&was).enumerate() {
                    let long: f32 = arm.windows(2).map(|w| sub(w[1], w[0])).map(|d| dot(d, d).sqrt()).sum();
                    // As it pushes off, what still holds on is drawn out, and an arm may draw in for a moment.
                    assert!((0.7..1.3).contains(&(long / one.long[a])), "{long}");
                    for (p, q) in arm.iter().zip(was) {
                        assert!(p.iter().all(|v| v.is_finite()) && p[2] > ground.at([p[0], p[1]]) - 0.35 && p[2] < 0.0, "{p:?}");
                        assert!(sub(*p, *q).iter().all(|d| d.abs() / STEP < 3.5), "{p:?} {q:?}");
                    }
                }
            }
            assert!(swam && crept && seats.len() == SEATS[n].1.len(), "{n}: {seats:?}");
        }
    }

    #[test]
    fn the_ground_is_as_high_as_what_stands_on_it() {
        let [_, ball] = stand_ins();
        let place: Place = [[1.0, 6.0, -8.0, 0.0], [0.5, 0.0, 500.0 + 0.5, 0.0]];
        let ground = Ground::new(|_, _| -9.0, [(&ball, &place)].into_iter());
        assert!((ground.at([1.0, 6.0]) + 7.5).abs() < 0.05, "{}", ground.at([1.0, 6.0]));
        assert!((ground.at([1.0, 7.0]) + 9.0).abs() < 1e-4);
    }
}
