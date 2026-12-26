//! The crabs on the sand. They go sideways, some slowly and some at a run,
//! pick through the sand with their claws, and hold them up to each other
//! where they meet. A foot that stands stays where it stands: the body goes
//! over it, until the leg has to be put forward.

use std::f32::consts::{PI, TAU};

use super::chain::Fours;
use super::ground::{Ground, V2};
use super::reef::bed;
use super::shape::{add, cross, dot, mix, on, step, sub, times, unit, Curve, Dice, Shape, V3};
use super::swimmers::{BODY, EYE, LIMB};

/// Its arms with the claws.
const CLAW: f32 = 4.0;

/// How high its body is above its feet.
const HIGH: f32 = 0.105;

/// Where they are about, and how large they are over their legs.
const HOMES: [(V2, f32); 5] = [([1.0, 8.9], 0.64), ([0.0, 9.8], 0.56), ([-0.6, 9.0], 0.50), ([1.5, 10.8], 0.62), ([-0.2, 11.8], 0.60)];
pub(super) const MANY: usize = HOMES.len();

/// So near it does not let an octopus come.
const SHY: f32 = 0.95;

/// How many columns of the table one takes: its feet, two to a column, how it
/// lies and what its eyes do, and its claws. dwellers.vert has it as well.
pub(super) const SPAN: usize = 6;

const STEP: f32 = 1.0 / 60.0;

/// Where its feet are as it stands, from its middle: a leg's root and how far
/// that is out, as `crab` has them.
fn stands(leg: usize) -> V3 {
    let (k, side) = ((leg % 4) as f32, if leg < 4 { 1.0 } else { -1.0 });
    [0.075 - 0.058 * k + 0.17 - 0.135 * k, side * (0.165 + 0.335 * LONG[leg % 4]), -HIGH]
}

const LONG: [f32; 4] = [0.93, 1.0, 0.98, 0.86];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Rests,
    /// It picks through the sand, now with one claw and now with the other.
    Eats,
    Walks,
    /// It turns where it stands.
    Turns,
    /// It holds its claws up to another that has come too near.
    Threatens,
}

/// Something that swings after where it should be.
#[derive(Clone, Copy, Default)]
struct Swing {
    at: f32,
    goes: f32,
}

impl Swing {
    fn go_on(&mut self, to: f32, quick: f32, by: f32) {
        self.goes += ((to - self.at) * quick * quick - 1.7 * quick * self.goes) * by;
        self.at += self.goes * by;
    }
}

/// One of its feet: where it stands on the sand or is about to, where it came
/// from, and how far it is on its way, which takes so long.
#[derive(Clone, Copy)]
struct Foot {
    at: V3,
    from: V3,
    on: f32,
    takes: f32,
}

/// How a claw is held: how high, how far in before its mouth, and how open.
#[derive(Clone, Copy, Default)]
struct Claw {
    up: Swing,
    in_: Swing,
    open: Swing,
    /// How far it is with what it does, and how long that takes.
    on: f32,
    takes: f32,
}

#[derive(Clone)]
struct Crab {
    dice: Dice,
    home: V2,
    size: f32,
    own: f32,
    secs: f32,
    does: Does,
    left: f32,
    at: V3,
    /// Which way it looks, how fast it turns, and would like to.
    turn: f32,
    spin: f32,
    veers: f32,
    /// How fast it goes to its left and ahead, and would like to.
    pace: V2,
    wish: V2,
    /// Its own up, seen from outside, and how that swings.
    up: [Swing; 2],
    high: Swing,
    feet: [Foot; 8],
    claws: [Claw; 2],
    eyes: [Swing; 2],
    looks: V2,
}

pub(super) struct Crabs {
    all: Vec<Crab>,
    owed: f32,
}

fn far(a: V2, b: V2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Crab {
    fn new(n: usize) -> Self {
        let (home, size) = HOMES[n];
        let mut dice = Dice::new(1200 + n as u32);
        let turn = -PI * 0.5 + dice.about(0.7);
        let foot = Foot { at: [0.0; 3], from: [0.0; 3], on: 1.0, takes: 0.2 };
        let mut one = Self {
            home,
            size,
            own: dice.roll() * 0.98,
            secs: dice.roll() * 60.0,
            does: Does::Rests,
            left: dice.between(0.3, 4.0),
            at: [home[0], home[1], bed(home[0], home[1]) + HIGH * size],
            turn,
            spin: 0.0,
            veers: 0.0,
            pace: [0.0; 2],
            wish: [0.0; 2],
            up: [Swing::default(); 2],
            high: Swing::default(),
            feet: [foot; 8],
            claws: [Claw { takes: 1.0, ..Claw::default() }; 2],
            eyes: [Swing::default(); 2],
            looks: [0.0; 2],
            dice,
        };
        for leg in 0..8 {
            let at = one.foothold(leg, 0.0);
            one.feet[leg] = Foot { at, from: at, ..foot };
        }
        one.at[2] = one.feet.iter().map(|f| f.at[2]).sum::<f32>() / 8.0 + HIGH * size;
        one
    }

    /// To its left, and ahead.
    fn axes(&self) -> [V2; 2] {
        let (s, c) = self.turn.sin_cos();
        [[-s, c], [c, s]]
    }

    fn goes(&self) -> V2 {
        let [left, ahead] = self.axes();
        std::array::from_fn(|c| left[c] * self.pace[0] + ahead[c] * self.pace[1])
    }

    /// Where a leg would like to stand when it has gone on for `secs`.
    fn foothold(&self, leg: usize, secs: f32) -> V3 {
        let rest = times(stands(leg), self.size);
        let turn = self.turn + self.spin * secs;
        let ((s, c), goes) = (turn.sin_cos(), self.goes());
        let at = [self.at[0] + c * rest[0] - s * rest[1] + goes[0] * secs, self.at[1] + s * rest[0] + c * rest[1] + goes[1] * secs];
        [at[0], at[1], bed(at[0], at[1])]
    }

    /// Whether something stands in the way toward `way`, or it is far from
    /// home and that leads farther off.
    fn is_barred(&self, way: V2, ground: &Ground, others: &[V2], fears: &[V2]) -> bool {
        let off = [self.at[0] - self.home[0], self.at[1] - self.home[1]];
        let ahead = 0.5 * self.size + 0.10;
        let there = [self.at[0] + way[0] * ahead, self.at[1] + way[1] * ahead];
        off[0].hypot(off[1]) > if fears.is_empty() { 0.95 } else { 1.25 } && off[0] * way[0] + off[1] * way[1] > 0.0
            || ground.at(there) > bed(there[0], there[1]) + 0.10
            || !ground.is_bare(there, 0.06)
            || others.iter().any(|o| far(*o, there) < 0.42 * self.size && far(*o, there) < far(*o, [self.at[0], self.at[1]]))
            || fears.iter().any(|o| far(*o, there) < SHY && far(*o, there) < far(*o, [self.at[0], self.at[1]]))
    }

    /// Away from what it is afraid of, as fast as it can: to its side, as
    /// ever.
    fn flees(&mut self, from: V2, ground: &Ground, others: &[V2]) {
        let away = [self.at[0] - from[0], self.at[1] - from[1]];
        let [left, _] = self.axes();
        let side = if left[0] * away[0] + left[1] * away[1] > 0.0 { 1.0 } else { -1.0 };
        if self.is_barred(left.map(|c| c * side), ground, others, &[from]) {
            // It cannot, and shows its claws.
            (self.wish, self.veers) = ([0.0; 2], 0.0);
            if self.does == Does::Threatens {
                self.turns();
            } else {
                (self.does, self.left) = (Does::Threatens, self.dice.between(0.8, 1.6));
            }
            return;
        }
        let to = away[1].atan2(away[0]) - side * PI * 0.5;
        self.wish = [side * self.dice.between(0.38, 0.55), 0.0];
        self.veers = (1.5 * ((to - self.turn + PI).rem_euclid(TAU) - PI)).clamp(-1.0, 1.0);
        (self.does, self.left) = (Does::Walks, self.dice.between(0.35, 0.7));
    }

    /// Something else to do.
    fn decide(&mut self, ground: &Ground, others: &[V2], fears: &[V2]) {
        let was = self.does;
        self.wish = [0.0; 2];
        self.veers = 0.0;
        let r = self.dice.roll();
        let rested = matches!(was, Does::Rests | Does::Eats | Does::Threatens | Does::Turns);
        if rested && r < 0.72 {
            let [left, _] = self.axes();
            let side = if self.dice.roll() < 0.72 && self.pace[0] != 0.0 { self.pace[0].signum() } else { -self.pace[0].signum() };
            let barred = |side: f32| self.is_barred(left.map(|c| c * side), ground, others, fears);
            let side = if !barred(side) {
                side
            } else if !barred(-side) {
                -side
            } else {
                0.0
            };
            if side != 0.0 {
                // Mostly it ambles. Now and then it runs.
                let how = self.dice.roll();
                let (fast, long) = if how < 0.50 {
                    (self.dice.between(0.07, 0.15), self.dice.between(1.6, 4.2))
                } else if how < 0.86 {
                    (self.dice.between(0.20, 0.36), self.dice.between(1.0, 2.6))
                } else {
                    (self.dice.between(0.46, 0.64), self.dice.between(0.45, 1.0))
                };
                self.wish = [side * fast, fast * self.dice.about(0.28)];
                self.veers = self.dice.about(0.32);
                (self.does, self.left) = (Does::Walks, long);
                return;
            }
            self.turns();
        } else if r < 0.60 && was != Does::Eats {
            (self.does, self.left) = (Does::Eats, self.dice.between(5.0, 14.0));
        } else if r < 0.72 && was != Does::Turns {
            self.turns();
        } else {
            (self.does, self.left) = (Does::Rests, self.dice.between(1.2, 5.0));
        }
    }

    fn turns(&mut self) {
        // Rather back to where it sees out of the reef.
        let off = (-PI * 0.5 + self.dice.about(1.1) - self.turn + PI).rem_euclid(TAU) - PI;
        let by = off.signum() * off.abs().clamp(0.35, 1.3);
        self.left = self.dice.between(0.9, 1.6);
        self.veers = by / self.left;
        self.does = Does::Turns;
    }

    fn go_on(&mut self, ground: &Ground, others: &[V2], fears: &[V2]) {
        let by = STEP;
        self.secs += by;
        self.left -= by;
        let t = self.secs;
        let near = others.iter().map(|o| far(*o, [self.at[0], self.at[1]])).fold(9.0, f32::min);
        let fears_it = fears.iter().copied().find(|o| far(*o, [self.at[0], self.at[1]]) < SHY);
        if let (Some(from), true) = (fears_it, self.left <= 0.0 || !matches!(self.does, Does::Threatens | Does::Walks)) {
            self.flees(from, ground, others);
        } else if near < 0.95 * self.size && self.does != Does::Threatens && self.dice.roll() < by * 0.9 {
            (self.does, self.left) = (Does::Threatens, self.dice.between(1.2, 2.8));
            (self.wish, self.veers) = ([0.0; 2], 0.0);
        } else if self.left <= 0.0 {
            self.decide(ground, others, fears);
        } else if self.does == Does::Walks {
            let goes = self.goes();
            let fast = goes[0].hypot(goes[1]);
            if fast > 0.02 && self.is_barred(goes.map(|c| c / fast), ground, others, fears) {
                self.wish = [0.0; 2];
                self.turns();
            }
        }
        // It starts and stops at once, but not in no time.
        for c in 0..2 {
            self.pace[c] += (self.wish[c] - self.pace[c]) * by * 5.5;
        }
        self.spin += (self.veers - self.spin) * by * 4.5;
        self.turn += self.spin * by;
        let goes = self.goes();
        self.at[0] += goes[0] * by;
        self.at[1] += goes[1] * by;
        self.walk(goes, by);

        // It lies as its feet stand, dips toward where it is going, and
        // breathes.
        let (mut high, mut slope) = (0.0, [0.0_f32; 2]);
        for (leg, foot) in self.feet.iter().enumerate() {
            let stood = if foot.on < 1.0 { bed(foot.at[0], foot.at[1]) } else { foot.at[2] };
            let rest = stands(leg);
            high += stood / 8.0;
            slope[0] += stood * rest[0] / 8.0;
            slope[1] += stood * rest[1] / 8.0;
        }
        let fast = self.pace[0].hypot(self.pace[1]);
        let low = match self.does {
            Does::Threatens => 0.030,
            Does::Eats => -0.012,
            Does::Rests => -0.022,
            _ => 0.010,
        };
        let steps = self.feet.iter().filter(|f| f.on < 1.0).count() as f32;
        self.high.go_on(low + 0.006 * (t * 1.5).sin() - 0.006 * steps * (fast / 0.3).min(1.0), 7.0, by);
        self.at[2] = high + (HIGH + self.high.at) * self.size;
        let threat = f32::from(u8::from(self.does == Does::Threatens));
        let lean = [-slope[0] / (0.021 * self.size) + 0.22 * threat, -slope[1] / (0.145 * self.size) + 0.16 * (self.wish[0] - self.pace[0]) - 0.10 * self.pace[0]];
        for (swing, to) in self.up.iter_mut().zip(lean) {
            swing.go_on(to.clamp(-0.4, 0.4) + 0.012 * (t * 0.9).sin(), 8.0, by);
        }
        self.work(by);
        // Its eyes go this way and that by themselves.
        if self.dice.roll() < by * 0.55 {
            self.looks = [self.dice.about(1.0), if self.dice.roll() > 0.82 { 1.0 } else { 0.0 }];
        }
        self.eyes[0].go_on(self.looks[0] + 0.5 * self.wish[0].signum() * (fast / 0.2).min(1.0), 9.0, by);
        self.eyes[1].go_on(self.looks[1], 13.0, by);
    }

    /// Put its feet forward: each stands where it is until the body has got
    /// too far away from it, and not while the ones beside it are in the air.
    fn walk(&mut self, goes: V2, by: f32) {
        let fast = goes[0].hypot(goes[1]) + 0.25 * self.spin.abs() * self.size;
        let takes = mix(0.30, 0.095, step(0.05, 0.60, fast));
        let least = self.size * mix(0.045, 0.080, step(0.03, 0.40, fast));
        for leg in 0..8 {
            if self.feet[leg].on < 1.0 {
                // It comes down where it will be of use then.
                let to = self.foothold(leg, (1.0 - self.feet[leg].on) * self.feet[leg].takes + mix(0.40, 0.90, step(0.10, 0.40, fast)) * least / fast.max(0.12));
                let foot = &mut self.feet[leg];
                foot.on = (foot.on + by / foot.takes).min(1.0);
                let on = step(0.0, 1.0, foot.on);
                foot.at = add(times(foot.from, 1.0 - on), times(to, on));
                foot.at[2] += self.size * mix(0.050, 0.085, step(0.1, 0.5, fast)) * (PI * foot.on).sin();
                if foot.on >= 1.0 {
                    foot.at[2] = bed(foot.at[0], foot.at[1]);
                }
                continue;
            }
            let wish = self.foothold(leg, 0.0);
            let away = far([wish[0], wish[1]], [self.feet[leg].at[0], self.feet[leg].at[1]]);
            let (side, k) = (leg / 4 * 4, leg % 4);
            let lifted = |leg: usize| self.feet[leg].on < 0.8;
            let held = self.feet.iter().filter(|f| f.on < 1.0).count() > 3 || k > 0 && lifted(side + k - 1) || k < 3 && lifted(side + k + 1) || lifted((leg + 4) % 8);
            let whim = fast < 0.02 && away > 0.012 && self.dice.roll() < by * 1.2;
            if (away > least || whim) && (!held || away > 0.14 * self.size && self.feet.iter().filter(|f| f.on < 1.0).count() < 5) {
                let takes = takes * self.dice.between(0.85, 1.2);
                let foot = &mut self.feet[leg];
                *foot = Foot { from: foot.at, on: 0.0, takes, ..*foot };
            }
        }
    }

    /// What its claws are at.
    fn work(&mut self, by: f32) {
        let t = self.secs;
        for n in 0..2 {
            let side = n as f32;
            let slow = |quick: f32, off: f32| (t * quick + off + 2.3 * side + 9.0 * self.own).sin();
            let claw = &mut self.claws[n];
            let (mut to, mut quick) = ([-0.20 + 0.07 * slow(0.7, 0.0), 0.10 + 0.12 * slow(0.43, 1.0), 0.25 + 0.2 * slow(0.6, 2.0)], 5.0);
            match self.does {
                Does::Eats => {
                    claw.on += by / claw.takes;
                    if claw.on >= 1.0 {
                        (claw.on, claw.takes) = (0.0, self.dice.between(1.3, 2.9));
                    }
                    // Down to the sand and open, shut on something, up to its
                    // mouth, and there it stays a little.
                    let p = (claw.on + 0.5 * side).fract();
                    quick = 8.0;
                    to = if p < 0.30 {
                        [-0.62, 0.20, 0.95]
                    } else if p < 0.42 {
                        [-0.68, 0.24, 0.0]
                    } else if p < 0.80 {
                        [0.16 + 0.05 * (t * 9.0).sin(), 0.95, 0.12 + 0.12 * (t * 9.0).sin()]
                    } else {
                        [0.0, 0.45, 0.35]
                    };
                }
                Does::Threatens => {
                    quick = 9.0;
                    to = [0.85 + 0.12 * (t * 2.6 + side).sin(), -0.62, 1.0];
                }
                Does::Walks => to = [0.26 + 0.06 * slow(2.1, 0.0), 0.16, 0.15],
                Does::Turns => to[0] = 0.10,
                Does::Rests => {}
            }
            claw.up.go_on(to[0], quick, by);
            claw.in_.go_on(to[1], quick, by);
            claw.open.go_on(to[2], 1.4 * quick, by);
        }
    }
}

impl Crabs {
    pub(super) fn new() -> Self {
        Self { all: (0..MANY).map(Crab::new).collect(), owed: 0.0 }
    }

    /// `fears` is where those are that eat crabs.
    pub(super) fn go_on(&mut self, ground: &Ground, secs: f32, fears: &[V2]) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            let places: Vec<V2> = self.all.iter().map(|c| [c.at[0], c.at[1]]).collect();
            for (n, crab) in self.all.iter_mut().enumerate() {
                let others: Vec<V2> = places.iter().enumerate().filter(|(k, _)| *k != n).map(|(_, p)| *p).collect();
                crab.go_on(ground, &others, fears);
            }
        }
    }

    /// Put crab `n` into a table from column `first` on. Its place and its
    /// size among the others come back.
    pub(super) fn put(&self, n: usize, into: &mut Fours, first: usize) -> [[f32; 4]; 2] {
        let crab = &self.all[n];
        let on = self.owed;
        let goes = crab.goes();
        let (at, turn) = ([crab.at[0] + goes[0] * on, crab.at[1] + goes[1] * on, crab.at[2]], crab.turn + crab.spin * on);
        let (s, c) = turn.sin_cos();
        let up = unit([crab.up[0].at, crab.up[1].at, 1.0]);
        // As dwellers.vert leans it.
        let side = unit([0.0, up[2], -up[1]]);
        let ahead = cross(side, up);
        for (leg, foot) in crab.feet.iter().enumerate() {
            let d = times(sub(foot.at, at), 1.0 / crab.size);
            let d = [c * d[0] + s * d[1], c * d[1] - s * d[0], d[2]];
            // How far it is from where it would be if none of it moved.
            let off = sub([dot(ahead, d), dot(side, d), dot(up, d)], stands(leg));
            into.put(first + leg % 4, leg / 4, off, 0.0);
        }
        into.put(first + 4, 0, up, crab.eyes[0].at);
        into.put(first + 4, 1, [0.0; 3], crab.eyes[1].at);
        for (n, claw) in crab.claws.iter().enumerate() {
            into.put(first + 5, n, [claw.up.at, claw.in_.at, claw.open.at], 0.0);
        }
        [[at[0], at[1], at[2], turn], [crab.size, n as f32, 0.0, crab.own]]
    }
}

/// A limb through some places, as thick there as `thick` says. Its tint has
/// the part, how far out on it a point is, which limb it is, and its side.
fn limb(shape: &mut Shape, part: f32, path: &[V3], thick: &Curve, which: f32, side: f32, grain: usize) {
    let rows = 10 * grain;
    let last = (path.len() - 1) as f32;
    let at = |t: f32| {
        let u = (t * last).min(last - 1e-3);
        let i = u as usize;
        // Joints, not a hose: only a little round where it bends.
        let v = u - i as f32;
        std::array::from_fn(|c| mix(path[i][c], path[i + 1][c], v))
    };
    let path: Vec<V3> = (0..=rows).map(|i| at(i as f32 / rows as f32)).collect();
    let radii: Vec<f32> = (0..=rows).map(|i| on(thick, i as f32 / rows as f32)).collect();
    shape.tube(&path, &radii, 7 * grain, |t| [part, t, which, side]);
}

/// A lump with its middle at `at` and three half axes.
fn lump(shape: &mut Shape, at: V3, axes: [V3; 3], grain: usize, tint: [f32; 4]) {
    shape.loft(
        (8 * grain, 12 * grain),
        |t, a| {
            let ((s, c), (sin, cos)) = ((t * PI).sin_cos(), a.sin_cos());
            add(at, add(times(axes[0], c), add(times(axes[1], s * cos), times(axes[2], s * sin))))
        },
        |_, _| tint,
    );
}

/// A crab that looks toward +x, 1 wide from foot to foot.
pub(super) fn crab(grain: usize) -> Shape {
    let mut shape = Shape::default();
    // Its shell: broad in front, narrow behind, with teeth along the edge.
    shape.loft(
        (20 * grain, 40 * grain),
        |t, a| {
            let ((s, c), (sin, cos)) = ((t * PI).sin_cos(), a.sin_cos());
            let r = s.max(0.0).powf(0.80);
            let (x, y) = (cos * r, sin * r);
            let wide = 0.215 * (1.0 + 0.16 * x) * (1.0 - 0.10 * (x.max(0.0)).powi(3));
            let teeth = 1.0 + 0.045 * step(0.75, 1.0, r) * (0.5 + 0.5 * x) * (a * 14.0).cos();
            [0.150 * x * teeth, wide * y * teeth, if c > 0.0 { 0.075 * c.powf(0.85) } else { -0.050 * (-c).powf(0.8) }]
        },
        |t, a| [BODY, a.cos() * (t * PI).sin(), a.sin() * (t * PI).sin(), (t * PI).cos()],
    );
    for side in [1.0_f32, -1.0] {
        for leg in 0..4 {
            let k = leg as f32;
            let (root, spread) = (0.075 - 0.058 * k, 0.17 - 0.135 * k);
            let long = LONG[leg];
            limb(
                &mut shape,
                LIMB,
                &[[root, side * 0.165, -0.012], [root + 0.35 * spread, side * (0.165 + 0.165 * long), 0.085], [root + 0.75 * spread, side * (0.165 + 0.275 * long), 0.005], [root + spread, side * (0.165 + 0.335 * long), -HIGH]],
                &[(0.0, 0.022), (0.16, 0.031), (0.33, 0.021), (0.45, 0.022), (0.66, 0.016), (0.80, 0.012), (1.0, 0.0025)],
                k,
                side,
                grain,
            );
        }
        // One of its claws is the larger.
        let big = if side > 0.0 { 1.42 } else { 1.12 };
        limb(&mut shape, CLAW, &[[0.095, side * 0.140, -0.012], [0.165, side * 0.245, 0.020], [0.265, side * 0.235, 0.018]], &[(0.0, 0.026), (0.3, 0.036), (0.5, 0.027), (0.8, 0.034), (1.0, 0.030)], 0.0, side, grain);
        let hand = [0.300, side * 0.195, 0.018];
        let way = unit([0.62, -0.72 * side, 0.02]);
        let out = unit(cross([0.0, 0.0, 1.0], way));
        lump(&mut shape, hand, [times(way, 0.072 * big), times(out, 0.042 * big), [0.0, 0.0, 0.036 * big]], grain, [CLAW, 1.0, 0.0, side]);
        for (finger, off) in [(1.0_f32, 0.020), (-1.0, -0.020)] {
            let root = add(hand, add(times(way, 0.048 * big), times(out, off * big)));
            let tip = add(root, times(way, 0.105 * big));
            let mid = add(add(root, times(way, 0.055 * big)), times(out, 0.022 * finger * big));
            limb(&mut shape, CLAW, &[root, mid, sub(tip, times(out, off * 0.7 * big))], &[(0.0, 0.021), (0.5, 0.016), (1.0, 0.003)], 2.0 + finger, side, grain);
        }
        shape.tube(&[[0.128, side * 0.052, 0.022], [0.150, side * 0.060, 0.052], [0.158, side * 0.064, 0.074]], &[0.010, 0.008, 0.009], 6 * grain, |_| [BODY, 1.0, 0.3 * side, 0.4]);
        lump(&mut shape, [0.161, side * 0.065, 0.086], [[0.0, 0.0, 0.017], [0.014, 0.0, 0.0], [0.0, 0.014, 0.0]], grain, [EYE, 0.0, 0.0, 0.0]);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crab_keeps_to_the_sand_and_its_feet_do_not_slide() {
        let ground = Ground::new(bed, std::iter::empty());
        let mut crabs = Crabs::new();
        let mut went = [0.0_f32; MANY];
        let mut did = std::collections::HashSet::new();
        for _ in 0..60 * 300 {
            let was = crabs.all.clone();
            crabs.go_on(&ground, STEP, &[]);
            for ((crab, was), went) in crabs.all.iter().zip(&was).zip(&mut went) {
                let off = far([crab.at[0], crab.at[1]], crab.home);
                *went = went.max(off);
                did.insert(format!("{:?}", crab.does));
                assert!(off < 1.7 && bed(crab.at[0], crab.at[1]) < -8.0, "{:?}", crab.at);
                // It never jumps, nor turns in no time.
                assert!((crab.turn - was.turn).abs() / STEP < 1.6 && far([crab.at[0], crab.at[1]], [was.at[0], was.at[1]]) / STEP < 0.85);
                assert!((crab.at[2] - was.at[2]).abs() / STEP < 0.35, "{}", (crab.at[2] - was.at[2]) / STEP);
                let mut stand = 0;
                for (leg, (a, b)) in crab.feet.iter().zip(&was.feet).enumerate() {
                    if a.on >= 1.0 && b.on >= 1.0 {
                        assert_eq!(a.at, b.at);
                    }
                    stand += usize::from(a.on >= 1.0);
                    let wish = crab.foothold(leg, 0.0);
                    assert!(far([wish[0], wish[1]], [a.at[0], a.at[1]]) < 0.30 * crab.size, "{leg} {:?} {:?}", crab.does, crab.pace);
                }
                assert!(stand >= 3, "{stand}");
            }
        }
        assert!(went.iter().all(|w| *w > 0.3), "{went:?}");
        assert_eq!(did.len(), 5, "{did:?}");
    }

    #[test]
    fn it_stands_on_its_feet() {
        let shape = crab(1);
        assert!(shape.points.iter().all(|v| v.is_finite()) && shape.order.iter().all(|i| (*i as usize) < shape.len()));
        let low = shape.points.as_chunks::<{ super::super::shape::POINT }>().0.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        assert!((low + HIGH).abs() < 0.01, "{low}");
    }
}
