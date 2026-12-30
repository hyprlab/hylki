//! Butterflies: how they fly from flower to flower, each at a pace of its
//! own, how they come down on one and what they do there. What is worked out
//! here is where each of them is and how it holds its wings; the shaders do
//! the rest.

pub(super) mod scales;

use std::f32::consts::{PI, TAU};

use super::kept::keeps;
use super::super::gl::{Gl, Mesh, Table, Uniforms};
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, PARTS, V3};
use scales::Sort;

/// What a shader needs to draw one, and what it needs for the shadows.
pub(super) const WINGED: &str = include_str!("flutter/winged.glsl");

/// The most there are in a scene.
pub(super) const MOST: usize = 18;

/// Seconds of a step.
const TICK: f32 = 1.0 / 120.0;

/// Where one can sit: on a flower, as that is when there is no wind.
#[derive(Clone, Copy, Debug)]
pub(super) struct Seat {
    pub(super) at: V3,
    /// Its foot, and what the shader that bends it goes by.
    pub(super) foot: V3,
    pub(super) own: f32,
    pub(super) gives: f32,
}
keeps!(Seat { at, foot, own, gives });

/// A value that is drawn after another as if by a spring that never swings
/// past it.
#[derive(Clone, Copy, Default)]
struct Eased {
    at: f32,
    rate: f32,
}

impl Eased {
    fn new(at: f32) -> Self {
        Self { at, rate: 0.0 }
    }

    fn go(&mut self, to: f32, quick: f32) {
        self.rate += (quick * quick * (to - self.at) - 2.0 * quick * self.rate) * TICK;
        self.at += self.rate * TICK;
    }

    /// The same for an angle, the short way round.
    fn turn(&mut self, to: f32, quick: f32) {
        let off = (to - self.at + PI).rem_euclid(TAU) - PI;
        self.go(self.at + off, quick);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    /// On its way to some place in the air, for no reason.
    Roams,
    /// It has seen a flower.
    Nears(usize),
    Sits(usize),
}

/// How one is held at a moment, for the shader.
#[derive(Clone, Copy, Default)]
pub(super) struct Held {
    /// Three rows, each a turn and a place.
    pub(super) rows: [[f32; 4]; 3],
    /// How far up the wings are: in front at the root and the tip, then those
    /// behind.
    pub(super) wings: [f32; 4],
    /// How far the front ones are drawn back, how much it goes along with the
    /// flower it sits on, and how far that reaches from its foot.
    pub(super) more: [f32; 4],
    /// What bends that flower: where its foot is, and two of its own.
    pub(super) flower: [f32; 4],
}

pub(super) struct Butterfly {
    pub(super) sort: Sort,
    pub(super) size: f32,
    beats: f32,
    dice: Dice,
    /// How far off it keeps, from and to.
    range: (f32, f32),
    at: V3,
    speed: V3,
    yaw: Eased,
    pitch: Eased,
    roll: Eased,
    /// Where in a beat its wings are, and how much they beat.
    phase: f32,
    effort: Eased,
    /// How far its wings are up while it sits, and how much of that it is.
    spread: Eased,
    sits: Eased,
    holds: Eased,
    doing: Doing,
    aim: V3,
    /// When it does something else, when it darts aside, beats or glides, and
    /// moves its wings on a flower.
    until: f32,
    darts: (f32, V3),
    glides: (f32, bool),
    opens: (f32, f32),
    faces: f32,
    clock: f32,
    /// The flowers it was on last, which it leaves alone for a while.
    left: [usize; 5],
    /// The flower that bends under it, still for a while after it has left.
    on: Option<Seat>,
}

/// The field they fly in.
pub(super) struct Air<'a> {
    pub(super) seats: &'a [Seat],
    pub(super) floor: fn(f32, f32) -> f32,
    pub(super) eye: V3,
}

impl Butterfly {
    fn new(n: usize, air: &Air) -> Self {
        let mut dice = Dice::new(9001 + 77 * n as u32);
        // The first ones keep near, the others are for the field behind.
        let range = if n < NEAR { (1.5, 4.6) } else { (3.5, 13.0) };
        let sort = [Sort::Swallowtail, Sort::Tortoiseshell, Sort::Blue, Sort::White, Sort::Peacock, Sort::Blue, Sort::Brimstone, Sort::Swallowtail, Sort::White, Sort::Tortoiseshell, Sort::Brimstone, Sort::White, Sort::Peacock, Sort::Blue, Sort::Tortoiseshell, Sort::Swallowtail, Sort::Blue, Sort::Peacock][n % 18];
        let (size, beats) = sort.size();
        let mut one = Self {
            sort,
            size: size * dice.between(0.92, 1.10),
            beats: beats * dice.between(0.88, 1.14),
            range,
            at: [0.0; 3],
            speed: [0.0; 3],
            yaw: Eased::new(dice.roll() * TAU),
            pitch: Eased::default(),
            roll: Eased::default(),
            phase: dice.roll() * TAU,
            effort: Eased::new(1.0),
            spread: Eased::new(1.2),
            sits: Eased::default(),
            holds: Eased::default(),
            doing: Doing::Roams,
            aim: [0.0; 3],
            until: 0.0,
            darts: (0.0, [0.0; 3]),
            glides: (0.0, false),
            opens: (0.0, 1.3),
            faces: 0.0,
            clock: 0.0,
            left: [usize::MAX; 5],
            on: None,
            dice,
        };
        one.at = one.somewhere(air);
        // Some are on their flowers when one first looks.
        if let Some(seat) = one.choose(air, &[]).filter(|_| n % 5 < 2) {
            one.at = add(air.seats[seat].at, [0.0, 0.0, FEET * one.size]);
            one.doing = Doing::Sits(seat);
            one.until = one.dice.between(2.0, 11.0);
            one.faces = one.yaw.at;
            one.effort = Eased::new(0.0);
            (one.sits, one.holds) = (Eased::new(1.0), Eased::new(1.0));
            one.on = Some(air.seats[seat]);
        }
        one
    }

    /// Some place in the air that can be seen.
    fn somewhere(&mut self, air: &Air) -> V3 {
        let y = mix(self.range.0, self.range.1, self.dice.roll().powf(1.4));
        let x = (0.35 + 0.72 * y) * self.dice.between(-1.0, 1.0);
        // Seldom as high as the eye.
        [x, y, (air.floor)(x, y) + 0.50 + 1.05 * self.dice.roll().powf(1.6)]
    }

    /// A flower that is free, and rather one close by.
    fn choose(&mut self, air: &Air, taken: &[usize]) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for _ in 0..14 {
            let n = (self.dice.roll() * air.seats.len() as f32) as usize;
            let Some(seat) = air.seats.get(n) else { continue };
            let far = seat.at[0].hypot(seat.at[1]);
            if taken.contains(&n) || self.left.contains(&n) || far < self.range.0 || far > self.range.1 {
                continue;
            }
            let off = sub(seat.at, self.at);
            let cost = (dot(off, off).sqrt() - 1.0).abs() + self.dice.between(0.0, 1.6);
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, n));
            }
        }
        best.map(|(_, n)| n)
    }

    fn go(&mut self, air: &Air, taken: &[usize]) {
        self.clock += TICK;
        let now = self.clock;
        let far = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt();
        // It never flies straight for long.
        if now > self.darts.0 {
            let d = &mut self.dice;
            self.darts = (now + d.between(0.16, 0.62), [d.about(0.95), d.about(0.95), d.about(0.60)]);
        }
        if now > self.glides.0 {
            let glides = !self.glides.1 && self.dice.roll() < 0.7;
            self.glides = (now + if glides { self.dice.between(0.18, 0.75) } else { self.dice.between(0.5, 2.6) }, glides);
        }
        let mut wish: V3;
        // How soon it is as fast as it wishes to be.
        let mut late = 0.24;
        let mut effort = if self.glides.1 { 0.0 } else { 1.0 };
        let (mut pitch, mut holds) = (0.30, 0.0);
        match self.doing {
            Doing::Roams => {
                let off = sub(self.aim, self.at);
                if now > self.until || far(self.aim, self.at) < 0.30 {
                    let rested = self.dice.roll() < 0.62;
                    match self.choose(air, taken).filter(|_| rested) {
                        Some(seat) => self.doing = Doing::Nears(seat),
                        None => self.aim = self.somewhere(air),
                    }
                    self.until = now + self.dice.between(1.6, 4.5);
                }
                wish = add(times(unit(off), 0.80), self.darts.1);
            }
            Doing::Nears(n) => {
                let seat = add(air.seats[n].at, [0.0, 0.0, FEET * self.size]);
                let flat = (seat[0] - self.at[0]).hypot(seat[1] - self.at[1]);
                // It comes in from above, and slower and slower.
                let to = sub(add(seat, [0.0, 0.0, (0.55 * flat).min(0.22)]), self.at);
                let left = far(seat, self.at);
                let calm = step(0.05, 0.75, left);
                wish = add(times(unit(to), (0.05 + 1.5 * left).min(0.85)), times(self.darts.1, 0.75 * calm));
                late = mix(0.09, 0.24, calm);
                effort = if left < 0.8 { 1.0 } else { effort };
                pitch = mix(0.62, 0.30, calm);
                holds = step(0.34, 0.04, left);
                self.on = if holds > 0.0 { Some(air.seats[n]) } else { self.on };
                if left < 0.016 {
                    self.doing = Doing::Sits(n);
                    self.until = now + if self.dice.roll() < 0.25 { self.dice.between(0.9, 2.2) } else { self.dice.between(3.0, 13.0) };
                    self.faces = self.yaw.at;
                    self.opens = (now + self.dice.between(0.5, 1.4), 1.42);
                } else if now > self.until + 9.0 || (taken.contains(&n) && left > 0.1) {
                    self.doing = Doing::Roams;
                    self.until = now;
                }
            }
            Doing::Sits(n) => {
                let seat = add(air.seats[n].at, [0.0, 0.0, FEET * self.size]);
                // Its legs take up what is left of its speed.
                const LEGS: f32 = 13.0;
                wish = add(self.speed, times(sub(times(sub(seat, self.at), LEGS * LEGS), times(self.speed, 2.0 * LEGS)), TICK));
                late = 0.0;
                (effort, holds, pitch) = (0.0, 1.0, 0.16);
                if now > self.opens.0 {
                    // Shut, half open, or flat in the sun.
                    let how = [1.46, 1.46, 0.95, 0.42, 0.16][(self.dice.roll() * 5.0) as usize % 5];
                    self.opens = (now + if self.dice.roll() < 0.4 { self.dice.between(0.35, 0.8) } else { self.dice.between(1.2, 5.0) }, how);
                    if self.dice.roll() < 0.35 {
                        self.faces += self.dice.about(0.9);
                    }
                }
                if now > self.until {
                    self.doing = Doing::Roams;
                    self.left.rotate_right(1);
                    self.left[0] = n;
                    self.until = now + self.dice.between(1.4, 4.0);
                    self.aim = self.somewhere(air);
                    self.glides = (now + self.dice.between(0.7, 1.6), false);
                    self.darts = (now + 0.30, [self.dice.about(0.4), self.dice.about(0.4), 0.55]);
                }
            }
        }
        if late > 0.0 {
            // Not into the grass, nor into one's face.
            let over = self.at[2] - (air.floor)(self.at[0], self.at[1]);
            if self.doing == Doing::Roams {
                wish[2] += 2.4 * (0.52 - over).max(0.0) - 1.2 * (over - 1.7).max(0.0);
                wish[2] -= if self.glides.1 { 0.16 } else { 0.0 };
            }
            let off = sub(self.at, air.eye);
            let close = dot(off, off).sqrt();
            wish = add(wish, times(unit(off), 3.5 * (0.85 - close).max(0.0)));
            let by = 1.0 - (-TICK / late).exp();
            self.speed = add(self.speed, times(sub(wish, self.speed), by));
        } else {
            self.speed = wish;
        }
        self.at = add(self.at, times(self.speed, TICK));

        let sits = matches!(self.doing, Doing::Sits(_));
        let fast = self.speed[0].hypot(self.speed[1]);
        let turned = self.yaw.rate;
        if sits {
            self.yaw.turn(self.faces, 5.0);
        } else if fast > 0.06 {
            self.yaw.turn(self.speed[0].atan2(self.speed[1]), mix(2.0, 8.0, step(0.06, 0.6, fast)));
        } else {
            self.yaw.go(self.yaw.at, 6.0);
        }
        self.roll.go(if sits { 0.0 } else { (0.11 * turned).clamp(-0.75, 0.75) }, 8.0);
        self.pitch.go(pitch + if sits { 0.0 } else { (0.45 * self.speed[2]).clamp(-0.45, 0.45) }, 8.0);
        self.effort.go(effort, if sits { 11.0 } else { 15.0 });
        self.sits.go(f32::from(sits), if sits { 9.0 } else { 16.0 });
        self.holds.go(holds, 12.0);
        self.spread.go(if sits { self.opens.1 } else { 1.35 }, 4.2);
        // The wings come to rest where they are when it glides.
        self.phase = (self.phase + TAU * self.beats * TICK * (0.25 + 0.75 * self.effort.at.clamp(0.0, 1.0)) * if late == 0.09 { 1.1 } else { 1.0 }).rem_euclid(TAU);
    }

    /// How far up the wings are at a moment of the beat: down they go faster
    /// than up again.
    fn beat(&self, phase: f32, part: f32) -> f32 {
        let effort = self.effort.at.clamp(0.0, 1.05);
        let flown = mix(0.24, 0.50, effort) + 0.92 * part * effort * (phase + 0.38 * phase.sin()).cos();
        mix(flown, self.spread.at, self.sits.at.clamp(0.0, 1.0))
    }

    pub(super) fn held(&self) -> Held {
        let flies = self.effort.at.clamp(0.0, 1.0) * (1.0 - self.sits.at.clamp(0.0, 1.0));
        // Each stroke down lifts it.
        let bob = -0.30 * self.size * flies * self.phase.cos();
        let (sy, cy) = self.yaw.at.sin_cos();
        let (sp, cp) = (self.pitch.at + 0.16 * flies * self.phase.sin()).sin_cos();
        let ahead = [sy * cp, cy * cp, sp];
        let level = unit(cross(ahead, [0.0, 0.0, 1.0]));
        let (sr, cr) = self.roll.at.sin_cos();
        let up = cross(level, ahead);
        let (side, up) = (add(times(level, cr), times(up, -sr)), add(times(up, cr), times(level, sr)));
        let at = [self.at[0], self.at[1], self.at[2] + bob];
        let on = self.on.unwrap_or(Seat { at: [0.0; 3], foot: [0.0; 3], own: 0.0, gives: 0.0 });
        let sits = self.sits.at.clamp(0.0, 1.0);
        // Shut, the front wings slip down between the others.
        let back = sits * mix(0.10, 0.62, step(0.5, 1.4, self.spread.at));
        Held {
            rows: std::array::from_fn(|r| [side[r] * self.size, ahead[r] * self.size, up[r] * self.size, at[r]]),
            wings: [self.beat(self.phase, 1.0), self.beat(self.phase - 0.75, 1.10), self.beat(self.phase - 0.30, 0.86), self.beat(self.phase - 1.0, 0.95)],
            more: [back, self.holds.at.clamp(0.0, 1.0), on.at[2] - on.foot[2], 0.0],
            flower: [on.foot[0], on.foot[1], on.own, on.gives],
        }
    }
}

/// How high its body is over what it stands on, in lengths of a wing.
const FEET: f32 = 0.205;
/// So many are near enough for their shadows to be seen.
pub(super) const NEAR: usize = 8;

/// All of them.
pub(super) struct Flutter {
    pub(super) all: Vec<Butterfly>,
    seats: Vec<Seat>,
    floor: fn(f32, f32) -> f32,
    eye: V3,
    secs: Option<f32>,
    /// How they are held now, and in the picture before.
    pub(super) held: Vec<[Held; 2]>,
}

impl Flutter {
    pub(super) fn new(many: usize, seats: Vec<Seat>, floor: fn(f32, f32) -> f32, eye: V3) -> Self {
        let air = Air { seats: &seats, floor, eye };
        let mut all: Vec<Butterfly> = Vec::new();
        for n in 0..many.min(MOST) {
            let mut one = Butterfly::new(n, &air);
            // No two on one flower.
            if one.doing != Doing::Roams && all.iter().any(|b| b.doing == one.doing) {
                one.doing = Doing::Roams;
            }
            all.push(one);
        }
        let held = all.iter().map(|b| [b.held(); 2]).collect();
        Self { all, seats, floor, eye, secs: None, held }
    }

    /// Let them go on until `secs`. After a break they go on where they were.
    pub(super) fn go_on(&mut self, secs: f32) {
        let gone = (secs - self.secs.unwrap_or(secs)).clamp(0.0, 0.1);
        let steps = (gone / TICK).round() as usize;
        // What is left of a step is made up for in the next.
        self.secs = Some(match self.secs {
            Some(was) if secs - was <= 0.1 && secs >= was => was + steps as f32 * TICK,
            _ => secs,
        });
        for _ in 0..steps {
            let air = Air { seats: &self.seats, floor: self.floor, eye: self.eye };
            for n in 0..self.all.len() {
                let taken: Vec<usize> = self.all.iter().enumerate().filter(|(k, _)| *k != n).filter_map(|(_, b)| match b.doing {
                    Doing::Nears(s) | Doing::Sits(s) => Some(s),
                    Doing::Roams => None,
                }).collect();
                self.all[n].go(&air, &taken);
            }
        }
        for (held, one) in self.held.iter_mut().zip(&self.all) {
            *held = [one.held(), held[0]];
        }
    }

    /// The same with how much of the sun each keeps off as it holds its wings.
    pub(super) fn shadows(&self) -> [[f32; 4]; NEAR] {
        std::array::from_fn(|n| match (self.all.get(n), self.held.get(n)) {
            (Some(b), Some([held, _])) => [b.at[0], b.at[1], b.at[2], b.size * mix(0.22, 0.72, held.wings[0].cos().abs())],
            _ => [0.0; 4],
        })
    }

    /// The middle of the first few, and how far each reaches: for shadows.
    pub(super) fn near(&self) -> [[f32; 4]; NEAR] {
        std::array::from_fn(|n| match self.all.get(n) {
            Some(b) => [b.at[0], b.at[1], b.at[2], 1.45 * b.size],
            None => [0.0; 4],
        })
    }
}

/// Their shapes on the card, and what is painted on their wings.
pub(super) struct Drawn {
    meshes: Vec<Mesh>,
    pub(super) sheets: Table,
}

/// The same off it.
pub(super) struct Made {
    shapes: Vec<super::shape::Shape>,
    sheets: Vec<u8>,
}
keeps!(Made { shapes, sheets });

impl Made {
    pub(super) fn new() -> Self {
        Self { shapes: Sort::ALL.map(scales::shape).into(), sheets: scales::sheets() }
    }
}

impl Drawn {
    pub(super) fn new(gl: &Gl, made: &Made) -> Result<Self, String> {
        let meshes = made.shapes.iter().map(|s| gl.large_mesh(&s.points, &s.order, &PARTS)).collect::<Result<_, _>>()?;
        Ok(Self { meshes, sheets: gl.sheets(scales::SIDE as i32, &made.sheets)? })
    }

    /// One of them, with a program that has WINGED.
    pub(super) fn put(&self, gl: &Gl, u: &Uniforms, one: &Butterfly, [is, was]: &[Held; 2]) {
        u.v4s("uHeldIs", &is.rows).v4s("uHeldWas", &was.rows).v4s("uWingsIs", &[is.wings, is.more, is.flower]).v4s("uWingsWas", &[was.wings, was.more, was.flower]);
        gl.draw(&self.meshes[one.sort as usize]);
    }

    pub(super) fn close(self, gl: &Gl) {
        self.meshes.into_iter().for_each(|m| gl.drop_mesh(m));
        gl.drop_table(self.sheets);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seats() -> Vec<Seat> {
        let mut dice = Dice::new(5);
        (0..260)
            .map(|_| {
                let y = dice.between(1.3, 13.0);
                let x = dice.between(-0.6, 0.6) * y;
                Seat { at: [x, y, dice.between(0.28, 0.6)], foot: [x, y, 0.0], own: dice.roll(), gives: 0.85 }
            })
            .collect()
    }

    fn flutter() -> Flutter {
        Flutter::new(MOST, seats(), |_, _| 0.0, [0.0, 0.0, 1.12])
    }

    #[test]
    fn they_fly_smoothly_and_land_on_many_flowers() {
        let mut all = flutter();
        let mut landed: Vec<Vec<usize>> = vec![Vec::new(); MOST];
        let mut last: Vec<(V3, V3, f32)> = all.all.iter().map(|b| (b.at, b.speed, b.yaw.at)).collect();
        for k in 1..=(180 * 60) {
            all.go_on(k as f32 / 60.0);
            for (n, (b, was)) in all.all.iter().zip(&mut last).enumerate() {
                let speed = times(sub(b.at, was.0), 60.0);
                assert!(dot(speed, speed).sqrt() < 3.2, "{n} is off with {speed:?}");
                let push = times(sub(b.speed, was.1), 60.0);
                assert!(dot(push, push).sqrt() < 26.0, "{n} is jerked by {push:?} {:?}", b.doing);
                assert!(((b.yaw.at - was.2) * 60.0).abs() < 16.0, "{n} spins");
                assert!(b.at[1] > 0.2 && b.at[1] < 17.0 && b.at[0].abs() < 14.0 && (0.1..2.6).contains(&b.at[2]), "{n} is at {:?}", b.at);
                let near = sub(b.at, all.eye);
                assert!(dot(near, near).sqrt() > 0.42, "{n} is in one's face");
                match b.doing {
                    Doing::Sits(s) if landed[n].last() != Some(&s) => landed[n].push(s),
                    _ => {}
                }
                *was = (b.at, b.speed, b.yaw.at);
            }
        }
        let many: usize = landed.iter().map(Vec::len).sum();
        let mut places: Vec<usize> = landed.concat();
        places.sort_unstable();
        places.dedup();
        eprintln!("{many} landings on {} flowers", places.len());
        assert!(landed.iter().all(|l| l.len() > 4), "{:?}", landed.iter().map(Vec::len).collect::<Vec<_>>());
        assert!(places.len() * 2 > many, "{} of {many}", places.len());
        // Nor does any one of them go back and forth between a few.
        for own in &mut landed {
            let many = own.len();
            own.sort_unstable();
            own.dedup();
            assert!(own.len() * 3 > many * 2, "{} of {many}", own.len());
        }
    }

    #[test]
    fn one_that_lands_comes_to_rest_and_does_not_swing() {
        let mut all = flutter();
        let mut since = [0.0_f32; MOST];
        for k in 1..=(90 * 60) {
            all.go_on(k as f32 / 60.0);
            for (b, since) in all.all.iter().zip(&mut since) {
                let Doing::Sits(s) = b.doing else {
                    *since = 0.0;
                    continue;
                };
                *since += 1.0 / 60.0;
                let off = sub(b.at, add(all.seats[s].at, [0.0, 0.0, FEET * b.size]));
                assert!(dot(off, off).sqrt() < 0.024, "{off:?}");
                assert!(*since < 0.7 || dot(b.speed, b.speed).sqrt() < 0.004);
            }
        }
    }

    #[test]
    fn no_two_beat_alike_and_wings_never_jump() {
        let mut all = flutter();
        let mut last: Vec<(Held, f32)> = all.held.iter().map(|h| (h[0], 0.0)).collect();
        for k in 1..=(60 * 120) {
            all.go_on(k as f32 / 120.0);
            for ((one, held), was) in all.all.iter().zip(&all.held).zip(&mut last) {
                // As far as one that quick gets on its way down.
                let most = 0.05 + 0.92 * 1.4 * 1.1 * TAU * one.beats * (one.clock - was.1);
                for (a, b) in held[0].wings.iter().zip(was.0.wings) {
                    assert!((a - b).abs() < most, "{a} {b}, not {most}");
                    assert!((-0.9..1.75).contains(a), "{a}");
                }
                *was = (held[0], one.clock);
            }
        }
        for (n, a) in all.all.iter().enumerate() {
            assert!(all.all[..n].iter().all(|b| (a.beats - b.beats).abs() > 1e-3));
        }
    }
}
