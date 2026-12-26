//! The octopuses of the reef. Each has a few places on the floor where it
//! hides between the stones. There it sits most of the time, breathes, looks
//! about and has its arms never quite still. When it leaves it creeps, from
//! cover to cover, and only now and then it lets go and jets a little way,
//! close over the ground. All that is worked out here and in arms.rs and
//! handed to the card, which only puts the skin on.

use std::f32::consts::{PI, TAU};

use super::arms::{long, part, thick, Arm, Body, ARMS, NODES};
use super::chain::{pipe, Fours, Track};
use super::ground::{Ground, V2};
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, Shape, V3};

/// How many columns of the table one octopus takes: the arms, then how its
/// body lies.
pub(super) const SPAN: usize = ARMS * NODES + 2;

pub(super) const MANY: usize = 2;

const STEP: f32 = 1.0 / 60.0;

/// The parts of it, for the shader.
const BODY: f32 = 0.0;
const SIPHON: f32 = 1.0;
const WEB: f32 = 2.0;
const ARM: f32 = 3.0;
const EYE: f32 = 5.0;

/// How large each of them is, as long as its arms, and where it hides: on the
/// floor beside a stone, and never on coral. The first is where it is at the
/// start. Then the ledges in the walls that it goes up to: bare stones too.
pub(super) const DENS: [(f32, &[V2], &[V2]); MANY] = [
    (1.02, &[[1.42, 9.45], [0.85, 10.25], [0.95, 8.35], [1.62, 12.90]], &[[4.60, 8.90], [5.70, 9.95]]),
    (0.92, &[[-1.30, 9.68], [-2.30, 9.62], [-1.82, 11.12]], &[[-2.70, 4.45], [-4.40, 9.82]]),
];

/// Neither do they cross anything higher than that.
const CEILING: f32 = -5.4;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Hides,
    Creeps,
    /// It has made up its mind to leave: it turns its back to where it is
    /// going, ducks, and fills itself with water.
    Readies,
    Swims,
}

/// Something that swings after where it should be.
#[derive(Clone, Copy, Default)]
struct Swing {
    at: f32,
    goes: f32,
}

impl Swing {
    fn go_on(&mut self, to: f32, quick: f32, by: f32) {
        self.goes += ((to - self.at) * quick * quick - 1.5 * quick * self.goes) * by;
        self.at += self.goes * by;
    }
}

struct Octopus {
    dice: Dice,
    /// The places it knows: first its dens, `low` of them, and then its
    /// ledges.
    dens: Vec<V2>,
    low: usize,
    den: usize,
    size: f32,
    does: Does,
    /// How long it goes on with that.
    left: f32,
    secs: f32,
    /// The middle of its arms, and how fast that goes.
    at: V3,
    goes: V3,
    /// Which way its face looks, seen from above, and how fast that turns.
    turn: f32,
    spin: f32,
    /// What it looks at, and for how long still.
    looks: f32,
    gaze: f32,
    /// How high it holds its head, and until when it holds it up to see.
    tall: Swing,
    peeks: f32,
    /// Where on the ground it is.
    mark: V2,
    /// The way it takes, how far along it is, how fast, and how long it
    /// stops there.
    track: Track,
    on: f32,
    pace: f32,
    stops: f32,
    /// How far beside it that it was when it let go.
    slip: V3,
    /// Since when it has been in this stroke, how long that takes in all and
    /// how strong it is.
    stroke: (f32, f32, f32),
    /// How far it is in this breath, how long that takes and how deep it is.
    breath: (f32, f32, f32),
    /// How much it swims rather than sits, and how small it makes itself.
    free: f32,
    hides: f32,
    /// How its body lies: away from the arms at their root, and toward the
    /// end of its mantle; how fast both swing; and with its side how it lay a
    /// step ago.
    lies: [V3; 2],
    swings: [V3; 2],
    lay: [V3; 3],
    /// How full of water it is, and how fast that changes.
    full: Swing,
    /// How dark it has turned, 0 to 1.
    mood: f32,
    arms: [Arm; ARMS],
}

/// The shorter way round from one direction to another.
fn off(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// How hard it is to creep over a place: easiest right beside something tall.
fn creeps(ground: &Ground, at: V2) -> Option<f32> {
    let high = ground.at(at);
    let open = step(0.45, 0.10, ground.top(at, 0.40) - high);
    (high < CEILING && ground.is_bare(at, 0.15)).then_some(1.0 + 0.9 * open)
}

/// How hard it is to swim over a place: the lower the easier.
fn swims(ground: &Ground, at: V2) -> Option<f32> {
    let high = ground.crown(at, 0.18);
    (high < CEILING).then_some(1.0 + 0.8 * (high + 10.1).max(0.0))
}

impl Octopus {
    fn new(n: usize, ground: &Ground) -> Self {
        let (size, dens, ledges) = DENS[n];
        let mut dice = Dice::new(900 + n as u32);
        let mark = dens[0];
        let at = [mark[0], mark[1], ground.at(mark) + 0.09 * size];
        let turn = (-mark[1]).atan2(-mark[0]) + dice.about(0.5);
        let mut one = Self {
            dens: [dens, ledges].concat(),
            low: dens.len(),
            den: 0,
            size,
            does: Does::Hides,
            left: 9.0 + 14.0 * n as f32,
            secs: 40.0 * n as f32,
            at,
            goes: [0.0; 3],
            turn,
            spin: 0.0,
            looks: turn,
            gaze: 3.0,
            tall: Swing::default(),
            peeks: 0.0,
            mark,
            track: Track::new(&[at, add(at, [0.0, 0.0, 1.0])], |p| p),
            on: 0.0,
            pace: 0.0,
            stops: 0.0,
            slip: [0.0; 3],
            stroke: (9.0, 9.0, 0.0),
            breath: (0.0, 2.4, 1.0),
            free: 0.0,
            hides: 1.0,
            lies: [[0.0, 0.0, 1.0]; 2],
            swings: [[0.0; 3]; 2],
            lay: [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            full: Swing::default(),
            mood: 0.3,
            arms: std::array::from_fn(|a| Arm::new(a, size, at, turn, &mut dice)),
            dice,
        };
        // It has long been there when one first sees it.
        one.left += 12.0;
        for _ in 0..60 * 12 {
            one.go_on(ground);
        }
        one
    }

    /// Where arm `a` would like to hold on: out from the body, a little ahead
    /// of where that goes, and never on anything that lives.
    fn reaches(&self, a: usize, ground: &Ground) -> V2 {
        let arm = &self.arms[a];
        let far = arm.long * mix(0.36, 0.21, self.hides);
        let wish = |far: f32, aside: f32| {
            let (s, c) = (self.turn + arm.round + aside).sin_cos();
            [self.at[0] + c * far + 0.9 * self.goes[0], self.at[1] + s * far + 0.9 * self.goes[1]]
        };
        for part in [1.0, 0.82, 0.64, 0.48] {
            for aside in [0.0, 0.25, -0.25, 0.5, -0.5] {
                let at = wish(far * part, aside);
                // Nor up a wall.
                if ground.is_bare(at, 0.05 * self.size) && (ground.at(at) - self.at[2]).abs() < 0.45 * self.size {
                    return at;
                }
            }
        }
        wish(0.40 * far, 0.0)
    }

    fn rests(&self, ground: &Ground, at: V2) -> V3 {
        [at[0], at[1], ground.soft(at).clamp(ground.at(at) - 0.02, ground.at(at) + 0.10) + (0.085 + self.tall.at) * self.size]
    }

    /// Something else to do.
    fn decide(&mut self, ground: &Ground) {
        self.left = self.dice.between(4.0, 9.0);
        let how = self.dice.roll();
        if how < 0.22 {
            // Only a little aside.
            let den = self.dens[self.den];
            for _ in 0..12 {
                let to = [den[0] + self.dice.about(0.30), den[1] + self.dice.about(0.30)];
                if (to[0] - self.at[0]).hypot(to[1] - self.at[1]) > 0.14 && ground.is_bare(to, 0.15) && (ground.at(to) - ground.at(den)).abs() < 0.30 {
                    self.sets_out(&[self.mark, to]);
                    break;
                }
            }
            return;
        }
        // Up to a ledge from below as often as not, and from there down, or
        // over to another.
        let up = self.dice.roll() < if self.den < self.low { 0.45 } else { 0.20 };
        let (from, many) = if up { (self.low, self.dens.len() - self.low) } else { (0, self.low) };
        let first = (self.dice.roll() * many as f32) as usize;
        let mut others = (0..many).map(|k| from + (first + k) % many).filter(|den| *den != self.den);
        if how < 0.50 {
            for den in others.clone() {
                if let Some(way) = ground.way(self.mark, self.dens[den], |at| creeps(ground, at)) {
                    self.den = den;
                    self.sets_out(&way);
                    return;
                }
            }
        }
        let Some(den) = others.next() else { return };
        let to = self.dens[den];
        if let Some(way) = ground.way(self.mark, to, |at| swims(ground, at)) {
            self.den = den;
            // Over all that stands in its way: now close, and now up through
            // the open water.
            let (from, end) = (self.at, self.rests(ground, to));
            let rise = if self.dice.roll() < 0.55 { self.dice.between(0.7, 1.6) } else { self.dice.between(0.0, 0.3) };
            let over = |at: V2| {
                let near = (at[0] - from[0]).hypot(at[1] - from[1]).min((at[0] - end[0]).hypot(at[1] - end[1]));
                let rests = (at[0] - end[0]).hypot(at[1] - end[1]) / (from[0] - end[0]).hypot(from[1] - end[1]).max(0.1);
                let flies = mix(end[2], from[2], rests.min(1.0)) + 0.35 * self.size;
                let floats = rise * (PI * rests.clamp(0.0, 1.0)).sin();
                [at[0], at[1], (ground.crown(at, 0.16) + 0.30 * self.size).max(mix(from[2].min(end[2]), flies, step(0.0, 0.5, near))) + floats]
            };
            let mut places = vec![from];
            places.extend(way.iter().skip(3).step_by(4).filter(|at| (at[0] - end[0]).hypot(at[1] - end[1]) > 0.35).map(|at| over(*at)));
            places.push(end);
            self.track = Track::new(&places, |p| [p[0], p[1], p[2].max(ground.crown([p[0], p[1]], 0.10) + 0.08 * self.size)]);
            self.does = Does::Readies;
            self.left = 0.0;
        }
    }

    /// Creep along there.
    fn sets_out(&mut self, way: &[V2]) {
        let mut places: Vec<V3> = way.iter().step_by(3).map(|at| [at[0], at[1], 0.0]).collect();
        let [x, y] = way[way.len() - 1];
        if way.len() % 3 != 1 {
            places.push([x, y, 0.0]);
        }
        self.track = Track::new(&places, |p| p);
        (self.on, self.pace, self.stops) = (0.0, 0.0, 0.0);
        self.does = Does::Creeps;
    }

    fn go_on(&mut self, ground: &Ground) {
        let by = STEP;
        self.secs += by;
        let t = self.secs;
        let (was, rushes) = (self.at, self.goes);
        let (mut free, mut open, mut flare, mut hides) = (0.0, 0.0, 0.0, 0.0);
        let mut quick = 0.45;
        // How steeply its body stands in the water, and how high it holds
        // itself.
        let (mut stands, mut tall) = (1.2, 0.0);
        self.breathes(by);
        let mut full = self.breath.2 * (0.13 * step(0.0, 0.62, self.breath.0) * step(1.0, 0.66, self.breath.0) - 0.055);
        // Its eyes are on something, for a while.
        self.gaze -= by;
        if self.gaze <= 0.0 {
            self.gaze = self.dice.between(5.0, 14.0);
            self.looks = (-self.at[1]).atan2(-self.at[0]) + self.dice.about(1.5);
        }
        let mut looks = self.looks;
        match self.does {
            Does::Hides => {
                self.left -= by;
                hides = 1.0;
                // Now and then it raises its head to see, and bobs it: that
                // tells it how far off things are.
                if self.peeks > 0.0 {
                    self.peeks -= by;
                    tall = 0.10 + 0.022 * (t * 3.1).sin();
                    hides = 0.45;
                } else if self.dice.roll() < by * 0.07 {
                    self.peeks = self.dice.between(1.6, 4.5);
                } else {
                    tall = -0.012;
                }
                if self.left <= 0.0 {
                    self.decide(ground);
                }
            }
            Does::Creeps => {
                let left = self.track.long() - self.on;
                if self.stops > 0.0 {
                    self.stops -= by;
                    tall = 0.05 + 0.018 * (t * 2.7).sin();
                } else if left > 0.4 && self.dice.roll() < by * 0.13 {
                    self.stops = self.dice.between(0.7, 2.8);
                    // It feels ahead before it goes on.
                    for a in [0, ARMS - 1] {
                        if self.dice.roll() < 0.6 {
                            self.arms[a].feeling = t + self.stops + self.dice.between(-0.4, 0.8);
                        }
                    }
                }
                // It flows on, in surges, as the arms draw it.
                let surge = 0.62 + 0.34 * (t * 1.55).sin() + 0.20 * (t * 0.71 + 2.0).sin();
                // It is no faster than they are.
                let drawn = self.arms.iter().map(Arm::drawn).fold(0.0, f32::max);
                let fast = if self.stops > 0.0 { 0.0 } else { 0.19 * self.size * surge * (left / 0.18).min(1.0) * step(1.45, 1.20, drawn) };
                self.pace += (fast - self.pace) * by * 2.2;
                self.on = (self.on + self.pace * by).min(self.track.long());
                let ([x, y, _], way) = (self.track.at(self.on), self.track.way(self.on + 0.15));
                self.mark = [x, y];
                looks = way[1].atan2(way[0]) + 0.40 * (t * 0.43).sin();
                quick = 0.75;
                tall += 0.012 * (t * 1.55 + 0.8).sin();
                if left < 0.02 {
                    self.settles(16.0, 38.0);
                }
            }
            Does::Readies => {
                self.left += by;
                let way = self.track.at((0.3 * self.track.long()).max(0.6));
                looks = (self.at[1] - way[1]).atan2(self.at[0] - way[0]);
                quick = 1.0;
                let ready = step(0.2, 1.4, self.left);
                full = mix(full, 0.16, ready);
                tall = -0.030 * ready;
                stands = 0.8;
                if self.left > 1.5 && off(self.turn, looks).abs() < 0.8 || self.left > 4.0 {
                    self.on = 0.0;
                    self.slip = sub(self.at, self.track.at(0.0));
                    self.does = Does::Swims;
                    self.pace = 0.0;
                    self.stroke = (0.0, 1.5, 0.95);
                    for arm in &mut self.arms {
                        arm.lets_go = true;
                        arm.wait = self.dice.between(0.0, 0.40);
                    }
                }
            }
            Does::Swims => {
                let left = self.track.long() - self.on;
                let (since, takes, strong) = &mut self.stroke;
                *since += by;
                if *since > *takes && left > 1.1 * self.size {
                    // No two strokes are alike.
                    (*since, *takes, *strong) = (0.0, self.dice.between(1.2, 1.9), self.dice.between(0.55, 0.95));
                }
                let (p, part) = (*since, *since / *takes);
                // Each stroke throws it ahead, and then it glides.
                // On a long way it makes more of each.
                let much = step(2.0, 4.5, self.track.long());
                let throws = mix(3.6, 4.8, much) * *strong * step(0.0, 0.12, p) * (-p / 0.26).exp();
                self.pace += (throws - 1.2 * self.pace) * by;
                let way = self.track.way(self.on);
                let most = 0.12 + 0.60 * left;
                let most = most.min(mix(9.0, 0.42, step(0.30, 0.60, -way[2])));
                self.pace += ((most - self.pace).min(0.0) * 4.0 + (0.17 - self.pace).max(0.0) * 4.0) * by;
                self.on = (self.on + self.pace * by).min(self.track.long());
                let level = way[0].hypot(way[1]);
                // At the end it rights itself, spreads its arms and lets
                // itself sink on them.
                // So it does wherever it goes down steeply.
                let sinks = step(1.3 * self.size, 0.35 * self.size, left).max(step(0.22, 0.50, -way[2]));
                quick = 1.2;
                looks = if level > 0.35 && sinks < 0.5 { (-way[1]).atan2(-way[0]) } else { self.turn + 0.5 * self.spin };
                stands = mix(0.24 + 0.5 * way[2].asin().max(-0.2), 1.25, sinks);
                free = step(0.0, 0.25 * self.size, self.on) * step(0.0, 0.30 * self.size, left);
                full = mix(-0.27 * *strong, 0.11, step(0.16, 0.95, part)) * step(0.0, 0.05, p);
                full = mix(full, 0.08, sinks);
                open = step(0.42, 0.95, part) * (1.0 - sinks);
                flare = sinks * step(0.45, 0.85, self.lies[0][2]);
                if left < 0.30 * self.size && self.on > 0.5 * self.size && self.arms[0].lets_go {
                    for a in 0..ARMS {
                        let to = self.reaches(a, ground);
                        let takes = self.dice.between(0.9, 1.7);
                        self.arms[a].lets_go = false;
                        self.arms[a].wait = self.dice.between(0.0, 0.40);
                        self.arms[a].reaches(to, takes, &mut self.dice);
                    }
                }
                if left < 0.02 {
                    self.settles(18.0, 40.0);
                }
            }
        }
        self.hides += (hides - self.hides) * by * 0.9;
        self.tall.go_on(tall, 3.2, by);
        if self.does == Does::Swims {
            self.at = add(self.track.at(self.on), times(self.slip, step(0.6 * self.size, 0.0, self.on)));
            self.goes = times(sub(self.at, was), 1.0 / by);
        } else {
            // Heavy and soft: it gets under way slowly, and settles. The arms
            // that hold on draw it this way and that.
            let to = self.rests(ground, self.mark);
            let mut draws = [0.0; 3];
            for arm in &self.arms {
                if let Some(first) = (2..NODES).find(|n| arm.holds[*n].is_some()) {
                    let d = sub(arm.now[first], self.at);
                    draws = add(draws, times(unit(d), (long(d) / (first as f32 * arm.long / (NODES - 1) as f32) - 0.85).clamp(-0.2, 0.4)));
                }
            }
            let pull = sub(add(times(sub(to, self.at), 9.0), times(draws, 0.16)), times(self.goes, 5.0));
            self.goes = add(self.goes, times(pull, by));
            self.at = add(self.at, times(self.goes, by));
        }
        let rushes = times(sub(self.goes, rushes), 1.0 / by);
        self.free += (free - self.free) * (by * 6.0).min(1.0);
        let spin = (1.3 * off(self.turn, looks)).clamp(-quick, quick);
        self.spin += (spin - self.spin) * by * 2.4;
        self.turn += self.spin * by;
        self.full.go_on(full, 11.0, by);
        // It is darkest as it creeps and as it leaves, and pales where it
        // sits.
        let mood = match self.does {
            Does::Hides if self.peeks > 0.0 => 0.72,
            Does::Hides => 0.40 + 0.24 * (t * 0.13).sin(),
            Does::Creeps => 0.72 + 0.18 * (t * 0.6).sin(),
            Does::Readies => 0.95,
            Does::Swims => 0.45,
        };
        self.mood += (mood - self.mood) * by * 1.2;
        self.lie(ground, stands, rushes, by);
        self.hold(ground);
        let ([root, mantle, side], z) = (self.axes(), self.size);
        let head = add(self.at, times(root, 0.13 * z));
        let bag = add(self.at, times(add(times(root, 0.165), times(mantle, 0.24)), z));
        // An arm that is loose streams along, one that feels about takes its
        // time.
        let quick = mix(mix(0.50, 0.26, self.hides), 1.7, self.free.max(if self.does == Does::Swims { 0.6 } else { 0.0 }));
        let body = Body { pace: long(self.goes), quick, size: z, at: self.at, root, side, front: cross(side, root), secs: t, open, flare, hides: self.hides, balls: [(head, 0.10 * z), (bag, 0.13 * z)] };
        for arm in &mut self.arms {
            arm.go_on(&body, ground, &mut self.dice, by);
        }
        part(&mut self.arms, z);
    }

    /// It has come to where it wants to be.
    fn settles(&mut self, least: f32, most: f32) {
        self.does = Does::Hides;
        self.left = self.dice.between(least, most);
        self.mark = [self.at[0], self.at[1]];
        self.peeks = if self.dice.roll() > 0.5 { self.dice.between(1.0, 3.0) } else { 0.0 };
    }

    /// In slowly and out at once, and never twice the same.
    fn breathes(&mut self, by: f32) {
        self.breath.0 += by / self.breath.1;
        if self.breath.0 >= 1.0 {
            let calm = self.does == Does::Hides && self.peeks <= 0.0;
            self.breath = (0.0, if calm { self.dice.between(2.1, 3.5) } else { self.dice.between(1.3, 2.1) }, self.dice.between(0.65, 1.25));
        }
    }

    /// Up from its arms, toward the end of its mantle, and to its side.
    fn axes(&self) -> [V3; 3] {
        let (s, c) = self.turn.sin_cos();
        let (root, side) = (self.lies[0], [-s, c, 0.0]);
        [root, self.lies[1], unit(sub(side, times(root, dot(side, root))))]
    }

    /// Now and then an arm lets go and takes hold elsewhere: one that has got
    /// too far off, and else one that feels like it. Never two beside each
    /// other.
    fn hold(&mut self, ground: &Ground) {
        for a in 0..ARMS {
            let arm = &self.arms[a];
            if arm.lets_go || arm.is_busy() || arm.loose > 0.05 {
                continue;
            }
            let busy = |a: usize| self.arms[a % ARMS].is_busy();
            let drawn = arm.drawn() > 1.13;
            if !drawn && (busy(a + 1) || busy(a + ARMS - 1) || self.arms.iter().filter(|a| a.is_busy()).count() > 2) {
                continue;
            }
            let (wish, hand) = (self.reaches(a, ground), self.arms[a].hand());
            let away = (wish[0] - hand[0]).hypot(wish[1] - hand[1]);
            let whim = self.dice.roll();
            let still = self.does == Does::Hides;
            if drawn || away > mix(0.17, 0.27, self.hides) * self.size || whim < STEP * 0.022 {
                let takes = if still { self.dice.between(3.2, 5.5) } else { self.dice.between(1.5, 2.3) };
                self.arms[a].reaches(wish, takes, &mut self.dice);
            } else if still && whim > 1.0 - STEP * 0.030 {
                self.arms[a].feeling = self.secs + self.dice.between(4.0, 9.0);
            }
        }
    }

    /// Swing its body toward how it should lie. The mantle is a bag of water:
    /// it comes after, and goes a little too far.
    fn lie(&mut self, ground: &Ground, stands: f32, rushes: V3, by: f32) {
        let (s, c) = self.turn.sin_cos();
        let t = self.secs;
        let (back, side) = ([-c, -s, 0.0], [-s, c, 0.0]);
        let up = ground.up([self.at[0], self.at[1]]);
        let up = unit([up[0], up[1], up[2] + 0.5]);
        let creeps = [self.goes[0], self.goes[1], 0.0];
        let rocks = add(times(side, 0.09 * (t * 0.83).sin() + 0.05 * (t * 1.9 + 1.0).sin()), times(back, 0.16 + 0.06 * (t * 0.61).sin()));
        let sits = unit(add(add(up, rocks), times(creeps, 1.2)));
        // At rest the mantle hangs over behind it, lower the more it hides,
        // and lies on what is there.
        let lifts = mix(0.75, 0.22, self.hides) + 0.12 * (t * 0.41).sin() + 2.5 * self.tall.at + 1.2 * self.full.at;
        let mut hangs = unit(add(add(back, times(up, lifts)), add(times(side, 0.28 * (t * 0.23).sin() + 0.10 * (t * 0.77 + 2.0).sin()), times(creeps, -1.0))));
        let neck = add(self.at, times(self.lies[0], 0.165 * self.size));
        for _ in 0..3 {
            let end = add(neck, times(hangs, 0.40 * self.size));
            let deep = ground.soft([end[0], end[1]]) + 0.10 * self.size - end[2];
            if deep > 0.0 {
                hangs = unit(add(hangs, [0.0, 0.0, 2.0 * deep / self.size]));
            }
        }
        let (sin, cos) = stands.sin_cos();
        let swims = add(times(back, cos), [0.0, 0.0, sin]);
        // It is bent into a turn.
        let trails = unit(add(swims, times(side, -0.30 * self.spin)));
        self.lay = self.axes();
        for (n, (sits, swims, quick, eases)) in [(sits, swims, 3.0, 0.9), (hangs, trails, 3.6, 0.50)].into_iter().enumerate() {
            let to = unit(add(times(sits, 1.0 - self.free), times(swims, self.free)));
            let mut pull = sub(times(sub(to, self.lies[n]), quick * quick), times(self.swings[n], 2.0 * eases * quick));
            if n == 1 {
                pull = sub(pull, times(rushes, 1.1 * (3.0 / long(rushes).max(3.0))));
            }
            self.swings[n] = add(self.swings[n], times(pull, by));
            let now = unit(add(self.lies[n], times(self.swings[n], by)));
            self.swings[n] = sub(self.swings[n], times(now, dot(self.swings[n], now)));
            self.lies[n] = now;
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

    /// Where they are.
    pub(super) fn places(&self) -> [V3; MANY] {
        std::array::from_fn(|n| self.all[n].at)
    }

    /// Put octopus `n` into a table from column `first` on. Its place and its
    /// size among the others come back.
    pub(super) fn put(&self, n: usize, into: &mut Fours, first: usize) -> [[f32; 4]; 2] {
        let one = &self.all[n];
        let on = self.owed / STEP;
        for (a, arm) in one.arms.iter().enumerate() {
            for k in 0..NODES {
                let (was, is) = (arm.was[k], arm.now[k]);
                into.put(first + a * NODES + k, 0, add(was, times(sub(is, was), on)), 0.0);
                into.put(first + a * NODES + k, 1, arm.under[k], 0.0);
            }
        }
        let at = sub(one.at, times(one.goes, STEP * (1.0 - on)));
        let lies = one.axes();
        let [root, mantle, side]: [V3; 3] = std::array::from_fn(|n| unit(add(one.lay[n], times(sub(lies[n], one.lay[n]), on))));
        into.put(first + ARMS * NODES, 0, root, one.full.at);
        into.put(first + ARMS * NODES, 1, mantle, one.mood);
        into.put(first + ARMS * NODES + 1, 0, side, one.free);
        [[at[0], at[1], at[2], one.turn], [one.size, 0.0, 0.0, n as f32]]
    }

    /// Rough bodies in their place, for rays: a pipe from 0 to 1 along x and a
    /// ball, both 1 thick, and where they stand.
    pub(super) fn stand_ins(&self, mut put: impl FnMut(bool, [f32; 12])) {
        for one in &self.all {
            for arm in &one.arms {
                for k in 0..NODES - 1 {
                    let s = (k as f32 + 1.0) / (NODES - 1) as f32;
                    put(false, pipe(arm.now[k], arm.now[k + 1], 0.78 * thick(s) * one.size));
                }
            }
            let [root, mantle] = one.lies;
            // Along the same bend as in dwellers.vert, and well within the skin:
            // where one stuck out there would be a black spot.
            let z = one.size;
            let a = sub(one.at, times(root, 0.03 * z));
            let b = add(one.at, times(root, 0.165 * z));
            let c = add(b, times(mantle, 0.43 * z));
            for (u, long, r) in [(0.20, 0.060, 0.066), (0.70, 0.120, 0.095)] {
                let mid = add(add(times(a, (1.0 - u) * (1.0 - u)), times(b, 2.0 * u * (1.0 - u))), times(c, u * u));
                let way = unit(add(times(sub(b, a), 1.0 - u), times(sub(c, b), u)));
                put(true, pipe(mid, add(mid, times(way, long * z)), r * z));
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
    use super::super::ultra::grounds;
    use super::*;

    #[test]
    fn it_has_places_to_hide_and_gets_from_each_to_each() {
        for (ground, (_, dens, ledges)) in grounds().iter().flat_map(|g| DENS.map(|d| (g, d))) {
            for den in dens {
                assert!(ground.at(*den) < -9.2 && ground.is_bare(*den, 0.15), "{den:?} {}", ground.at(*den));
                // Something taller is right beside it.
                let beside = ground.crown(*den, 0.60) - ground.at(*den);
                assert!(beside > 0.20, "{den:?} {beside}");
                for to in dens.iter().chain(ledges) {
                    assert!(ground.way(*den, *to, |at| swims(ground, at)).is_some(), "{den:?} {to:?}");
                }
            }
            for ledge in ledges {
                assert!(ground.at(*ledge) > -8.95 && ground.is_bare(*ledge, 0.15), "{ledge:?} {}", ground.at(*ledge));
                assert!(ground.way(*ledge, dens[0], |at| swims(ground, at)).is_some(), "{ledge:?}");
            }
            assert!(dens[1..].iter().filter(|to| ground.way(dens[0], **to, |at| creeps(ground, at)).is_some()).count() > 1, "{dens:?}");
        }
    }

    #[test]
    fn it_gets_about_and_moves_like_something_soft() {
        for (ground, n) in grounds().iter().flat_map(|g| (0..MANY).map(move |n| (g, n))) {
            let mut one = Octopus::new(n, ground);
            let mut did = [0.0_f32; 4];
            let mut dens = vec![0];
            let mut up = 0.0;
            let (mut calm, mut went) = (0.0, vec![[0.0; 3]; ARMS * NODES]);
            let (mut goes, mut held, mut lives) = (one.goes, 0, 0);
            for _ in 0..60 * 300 {
                let (at, was) = (one.at, one.lies);
                one.go_on(ground);
                did[one.does as usize] += STEP;
                if !dens.contains(&one.den) {
                    dens.push(one.den);
                }
                assert!(long(sub(one.at, at)) / STEP < 1.6, "{:?} {}", one.does, long(sub(one.at, at)) / STEP);
                assert!(long(sub(one.goes, goes)) / STEP < 9.0, "{:?} {:?}", one.does, sub(one.goes, goes));
                goes = one.goes;
                let over = one.at[2] - ground.top([one.at[0], one.at[1]], 0.35);
                up += if one.at[2] > -8.7 { STEP } else { 0.0 };
                assert!(over < if one.does == Does::Swims { 3.6 } else { 0.55 * one.size } && one.at[2] < -4.5, "{:?} {over} {:?}", one.does, one.at);
                assert!(one.does == Does::Swims || ground.is_bare([one.at[0], one.at[1]], 0.0), "{:?} {:?}", one.does, one.at);
                // It never stands on its head, and swings round slowly.
                assert!(one.lies.iter().all(|l| l[2] > -0.25), "{:?} {:?}", one.does, one.lies);
                let swings = one.lies.iter().zip(&was).map(|(a, b)| long(sub(*a, *b)) / STEP).fold(0.0, f32::max);
                assert!(swings < 2.6 && one.spin.abs() < 1.3 && one.full.at.abs() < 0.4, "{:?} {swings}", one.does);
                calm = if one.does == Does::Hides { calm + STEP } else { 0.0 };
                for (a, arm) in one.arms.iter().enumerate() {
                    let whole: f32 = arm.now.windows(2).map(|w| long(sub(w[1], w[0]))).sum();
                    assert!((0.70..1.60).contains(&(whole / arm.long)), "{:?} {}", one.does, whole / arm.long);
                    for (m, (p, q)) in arm.now.iter().zip(&arm.was).enumerate() {
                        // Its arms are slow, and neither start nor stop at
                        // once.
                        let v = times(sub(*p, *q), 1.0 / STEP);
                        let jerks = long(sub(v, std::mem::replace(&mut went[a * NODES + m], v))) / STEP;
                        let (fast, hard) = if calm > 3.0 { (0.75, 9.0) } else { (3.0, 60.0) };
                        assert!(m == 0 || long(v) < fast && jerks < hard, "{:?} {m} {} {jerks}", one.does, long(v));

                        assert!(p.iter().all(|v| v.is_finite()) && p[2] > ground.at([p[0], p[1]]) - 0.60 && p[2] < -4.0, "{:?} {p:?} {}", one.does, ground.at([p[0], p[1]]));
                        assert!(long(sub(*p, *q)) / STEP < 7.0, "{:?} {p:?} {q:?}", one.does);
                    }
                    for hold in arm.holds.iter().flatten() {
                        held += 1;
                        lives += usize::from(!ground.is_bare([hold[0], hold[1]], 0.0));
                    }
                }
            }
            assert!(held > 100_000 && lives * 200 < held, "{n}: {lives} of {held}");
            // Mostly it sits, and a good part of the time not on the floor.
            assert!(did[0] > 100.0 && did[3] < 115.0 && dens.len() > 2 && up > 45.0, "{n}: {did:?} {dens:?} {up}");
        }
    }
}
