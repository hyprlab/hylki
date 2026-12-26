//! The octopuses of the reef. Each has a few bare stones it likes. It sits
//! there with its arms spread, creeps about a little, and now and then lets
//! go and jets over to another. Every arm is a rope with a will of its own:
//! where it holds on it stays, and what is loose follows late, for the water
//! holds it back. All that is worked out here and handed to the card, which
//! only puts the skin on.

use std::f32::consts::{PI, TAU};

use super::chain::{pipe, Fours, Track};
use super::ground::{Ground, V2};
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Dice, Shape, V3};

const ARMS: usize = 8;
/// Places along an arm. dwellers.vert has it as well.
const NODES: usize = 18;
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

/// A stone one likes to sit on: where, and how large it is.
pub(super) type Seat = (V2, f32);

/// How large each of them is, as long as its arms, and its stones. It never
/// sits on coral. The first is where it is at the start: at the side, where
/// an open message does not hide it.
pub(super) const SEATS: [(f32, &[Seat]); MANY] = [
    (1.20, &[([5.6, 8.6], 2.0), ([3.0, 8.7], 1.8), ([7.3, 11.2], 2.3)]),
    (1.05, &[([-4.75, 6.75], 1.9), ([-2.35, 8.7], 1.7), ([-3.9, 9.9], 2.0)]),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Sits,
    Creeps,
    /// It has made up its mind to leave: it turns its back to where it is
    /// going, ducks, and fills itself with water.
    Readies,
    Swims,
}

/// How an arm lies on the ground: where it holds on, which way it runs
/// there, and how the loose end of it is rolled.
#[derive(Clone, Copy)]
struct Lay {
    hold: V2,
    way: f32,
    curls: f32,
}

/// What an arm has to know of the rest of the animal.
struct Body {
    /// Whether it is going down.
    sinks: f32,
    size: f32,
    at: V3,
    root: V3,
    side: V3,
    front: V3,
    secs: f32,
    /// How far the arms open for the next stroke, and how far they are
    /// spread to sink on.
    open: f32,
    flare: f32,
}

type Chain = [V3; NODES];

struct Arm {
    /// Which way it leaves the body, off the way that looks, and how long.
    round: f32,
    long: f32,
    /// A number of its own, for no two to do the same.
    own: f32,
    /// It lays itself over from the one to the other, from its root to its
    /// tip, and is so far with that.
    lays: [Lay; 2],
    on: f32,
    takes: f32,
    /// How much it swims rather than holds on, whether it should, and how
    /// long until it does.
    loose: f32,
    lets_go: bool,
    wait: f32,
    /// How much it feels about with its end, and until when it does.
    feels: f32,
    feeling: f32,
    now: Chain,
    was: Chain,
    under: Chain,
}

struct Octopus {
    dice: Dice,
    seats: &'static [Seat],
    seat: usize,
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
    /// Where on the ground it is creeping, and where to.
    mark: V2,
    to: V2,
    /// The way it swims, how far along it is and how fast.
    track: Track,
    on: f32,
    pace: f32,
    /// How far beside it that it was when it let go.
    slip: V3,
    /// Since when it has been in this stroke, how long that takes in all and
    /// how strong it is.
    stroke: (f32, f32, f32),
    /// How much it swims rather than sits.
    free: f32,
    /// How its body lies: away from the arms at their root, and toward the
    /// end of its mantle; how fast both swing; and with its side how it lay a
    /// step ago.
    lies: [V3; 2],
    swings: [V3; 2],
    lay: [V3; 3],
    /// How full of water it is, and how fast that changes.
    full: (f32, f32),
    /// How dark it has turned, 0 to 1.
    mood: f32,
    arms: [Arm; ARMS],
}

fn ease(t: f32) -> f32 {
    step(0.0, 1.0, t)
}

fn long(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// How thick an arm is so far down it, as dwellers.vert has it.
fn thick(s: f32) -> f32 {
    0.056 * (1.0 - s).powf(1.05) + 0.0035
}

/// The shorter way round from one direction to another.
fn off(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// So much of an arm lies between the body and where it holds on.
const HOLDS: f32 = 0.46;

impl Arm {
    fn new(a: usize, size: f32, at: V3, dice: &mut Dice) -> Self {
        let curls = if dice.roll() > 0.5 { 1.0 } else { -1.0 } * dice.between(0.75, 1.3);
        let lay = Lay { hold: [at[0], at[1]], way: 0.0, curls };
        Self {
            round: (a as f32 + 0.5) * TAU / ARMS as f32,
            long: size * dice.between(0.86, 1.08),
            own: a as f32 * 1.7 + dice.roll(),
            lays: [lay; 2],
            on: 1.0,
            takes: 1.0,
            loose: 0.0,
            lets_go: false,
            wait: 0.0,
            feels: 0.0,
            feeling: 0.0,
            now: [at; NODES],
            was: [at; NODES],
            under: [[0.0, 0.0, -1.0]; NODES],
        }
    }

    /// Lay itself over to `lay`.
    fn takes_hold(&mut self, lay: Lay, takes: f32) {
        self.lays = [self.lays[1], lay];
        self.on = 0.0;
        self.takes = takes;
    }

    /// Where all of it is, seen from above, as it lies one way, and which way
    /// it runs at each place. It leaves the body toward `out`.
    fn lies(&self, lay: &Lay, from: V2, out: V2, body: &Body) -> [(V2, f32, f32); NODES] {
        const PARTS: usize = 14;
        let (sin, cos) = lay.way.sin_cos();
        let line = |m: f32| -> [V2; PARTS + 1] {
            std::array::from_fn(|k| {
                let t = k as f32 / PARTS as f32;
                let (u, b, c) = (1.0 - t, 3.0 * (1.0 - t) * (1.0 - t) * t, 3.0 * (1.0 - t) * t * t);
                let (p, q) = ([from[0] + m * out[0], from[1] + m * out[1]], [lay.hold[0] - m * cos, lay.hold[1] - m * sin]);
                std::array::from_fn(|x| u * u * u * from[x] + b * p[x] + c * q[x] + t * t * t * lay.hold[x])
            })
        };
        let length = |l: &[V2; PARTS + 1]| l.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f32>();
        // What it has more than it needs lies in a bow.
        let has = HOLDS * self.long;
        let (mut low, mut high) = (0.15 * has, 0.85 * has);
        for _ in 0..6 {
            let mid = 0.5 * (low + high);
            if length(&line(mid)) < has { low = mid } else { high = mid }
        }
        let bow = line(0.5 * (low + high));
        let near = length(&bow);
        let link = self.long / (NODES - 1) as f32;
        let (mut k, mut gone, mut way, mut at) = (0, 0.0, lay.way, lay.hold);
        let mut last = 0.0;
        std::array::from_fn(|n| {
            let d = n as f32 * link;
            if d < near {
                while k < PARTS - 1 && gone + (bow[k + 1][0] - bow[k][0]).hypot(bow[k + 1][1] - bow[k][1]) < d {
                    gone += (bow[k + 1][0] - bow[k][0]).hypot(bow[k + 1][1] - bow[k][1]);
                    k += 1;
                }
                let (a, b) = (bow[k], bow[k + 1]);
                let t = ((d - gone) / (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-5)).min(1.0);
                last = d;
                ([mix(a[0], b[0], t), mix(a[1], b[1], t)], (b[1] - a[1]).atan2(b[0] - a[0]), 0.0)
            } else {
                // Loose at first, a snail at the tip, and never quite still.
                let g = (d - near) / (self.long - near).max(1e-3);
                let t = body.secs;
                let bends = lay.curls * (0.7 + 8.5 * g * g * (0.62 + 0.38 * (t * 0.23 + self.own).sin())) + 1.7 * (t * 0.37 + self.own * 2.0 - 3.5 * g).sin() * (1.0 - 0.5 * g);
                let part = d - last.max(near);
                last = d;
                way += bends / body.size * part;
                let (sin, cos) = way.sin_cos();
                at = [at[0] + cos * part, at[1] + sin * part];
                (at, way, g)
            }
        })
    }

    fn go_on(&mut self, body: &Body, ground: &Ground, by: f32) {
        let (sin, cos) = self.round.sin_cos();
        let out = add(times(body.front, cos), times(body.side, sin));
        let from = add(body.at, times(out, 0.075 * body.size));
        let (t, z) = (body.secs, body.size);
        self.wait -= by;
        if self.wait <= 0.0 {
            let to = f32::from(u8::from(self.lets_go));
            self.loose += (to - self.loose).clamp(-by / 1.3, by / 0.9);
        }
        self.on = (self.on + by / self.takes).min(1.0);
        let feels = f32::from(u8::from(t < self.feeling && !self.lets_go));
        self.feels += (feels - self.feels) * by * 1.1;
        let loose = ease(self.loose);

        // Holding on: over to where it does, and from there it lies as it
        // likes.
        let flat = unit([out[0], out[1], 1e-4]);
        let [old, new] = self.lays.map(|lay| self.lies(&lay, [from[0], from[1]], [flat[0], flat[1]], body));
        let link = self.long / (NODES - 1) as f32;
        let was = self.now;
        self.now[0] = from;
        for n in 1..NODES {
            let s = n as f32 / (NODES - 1) as f32;
            let r = thick(s) * z;
            let v = times(sub(was[n], self.was[n]), 1.0 / by);
            // It is laid over from the root on: a bend runs down it.
            let u = ease((self.on * 1.75 - 0.75 * s).clamp(0.0, 1.0));
            let ((a, wa, ga), (b, wb, gb)) = (old[n], new[n]);
            let (way, g) = (wa + off(wa, wb) * u, mix(ga, gb, u));
            let feels = self.feels * g * g;
            let aside = 0.16 * z * feels * (t * 1.05 + self.own - 3.0 * g).sin();
            let at = [mix(a[0], b[0], u) - way.sin() * aside, mix(a[1], b[1], u) + way.cos() * aside];
            let down = ground.at(at) + 0.62 * r;
            let arch = mix(from[2], down, step(0.0, 0.62 * HOLDS, s));
            let raised = z * (0.17 * (PI * u).sin() * step(0.05, 0.5, s) + (0.36 + 0.07 * (t * 0.8 + self.own).sin()) * feels);
            let sits = [at[0], at[1], down.max(arch) + raised];

            // Swimming: each part goes where the one before it points, but
            // the water has it more than it has itself.
            let f = 0.05 + body.open * (0.42 - 0.25 * s) + body.flare * (1.25 - 1.05 * s) + 0.07 * (t * 0.9 + self.own - 3.5 * s).sin();
            let (fs, fc) = f.sin_cos();
            let sway = times(cross(body.root, out), 0.16 * s * (t * 0.7 + self.own * 1.3 - 3.0 * s).sin());
            let mut to = unit(add(add(times(body.root, -fc), times(out, fs)), sway));
            // They are a little heavier than the water: they hang rather than
            // stand up.
            to[2] = to[2].min(0.10 + 0.25 * s) - 0.10 * s;
            let trails = add(self.now[n - 1], times(unit(to), link));

            let (stiff, will) = (mix(105.0, 26.0, s), mix(85.0, 3.5 + 9.0 * body.flare.max(body.sinks), s.powf(0.6)));
            let hold = sub(times(sub(sits, was[n]), stiff), times(v, 2.0 * stiff.sqrt() * mix(1.0, 0.80, s)));
            let swim = sub(times(sub(trails, was[n]), will), times(v, mix(9.0, 3.2, s)));
            let pull = add(times(hold, 1.0 - loose), times(swim, loose));
            let v = add(v, times(pull, by));
            let mut p = add(was[n], times(times(v, (4.0 / long(v).max(1e-5)).min(1.0)), by));
            if n > 1 {
                // It has no joints: it cannot fold up sharply.
                let d = sub(p, self.now[n - 2]);
                let least = link * mix(1.72, 1.25, step(0.25, 0.8, s));
                if long(d) < least {
                    p = add(self.now[n - 2], times(unit(d), least));
                }
            }
            if n > 2 {
                let (middle, r) = (add(body.at, times(body.root, 0.13 * z)), 0.115 * z + r);
                let d = sub(p, middle);
                if long(d) < r {
                    p = add(middle, times(unit(d), r));
                }
            }
            // A steep stone moves it aside and up, but does not throw it.
            let over = ground.at([p[0], p[1]]) + 0.55 * r;
            p[2] = p[2].max(over.min(was[n][2] + (3.0 + 9.0 * (over - was[n][2] - 0.10).max(0.0)) * by));
            // It is as long as it is, give or take a little.
            let d = sub(p, self.now[n - 1]);
            self.now[n] = add(self.now[n - 1], times(unit(d), long(d).clamp(0.80 * link, 1.10 * link)));

            // The suckers are below, inside where it curls, and swimming
            // toward the others.
            let turned = way + self.lays[1].curls.signum() * PI * 0.5;
            let inner = step(0.25, 0.80, g);
            let below = [turned.cos() * inner, turned.sin() * inner, -1.0 + 0.72 * inner];
            let to = unit(add(times(below, 1.0 - loose), times(out, -loose)));
            self.under[n] = unit(add(self.under[n], times(sub(to, self.under[n]), by * 3.5)));
        }
        self.under[0] = self.under[1];
        self.was = was;
    }
}

impl Octopus {
    fn new(n: usize, ground: &Ground) -> Self {
        let (size, seats) = SEATS[n];
        let mut dice = Dice::new(900 + n as u32);
        let mark = seats[0].0;
        let at = [mark[0], mark[1], ground.at(mark) + 0.09 * size];
        let mut one = Self {
            seats,
            seat: 0,
            size,
            does: Does::Sits,
            left: 7.0 + 13.0 * n as f32,
            secs: 40.0 * n as f32,
            at,
            goes: [0.0; 3],
            turn: (-mark[1]).atan2(-mark[0]) + dice.about(0.5),
            spin: 0.0,
            mark,
            to: mark,
            track: Track::new(&[at, add(at, [0.0, 0.0, 1.0])], |p| p),
            on: 0.0,
            pace: 0.0,
            slip: [0.0; 3],
            stroke: (9.0, 9.0, 0.0),
            free: 0.0,
            lies: [[0.0, 0.0, 1.0]; 2],
            swings: [[0.0; 3]; 2],
            lay: [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            full: (0.0, 0.0),
            mood: 0.3,
            arms: std::array::from_fn(|a| Arm::new(a, size, at, &mut dice)),
            dice,
        };
        for a in 0..ARMS {
            let lay = one.lays(a, ground);
            one.arms[a].lays = [lay; 2];
        }
        // It has long been there when one first sees it.
        for _ in 0..300 {
            one.go_on(ground);
        }
        one
    }

    /// Where arm `a` would like to hold on: out from the body, a little ahead
    /// of where that goes, and never on anything that lives.
    fn reaches(&self, a: usize, ground: &Ground) -> V2 {
        let arm = &self.arms[a];
        let far = arm.long * (0.27 + 0.11 * (arm.own * 2.4).sin().abs());
        let wish = |far: f32, aside: f32| {
            let (s, c) = (self.turn + arm.round + aside).sin_cos();
            [self.at[0] + c * far + 0.8 * self.goes[0], self.at[1] + s * far + 0.8 * self.goes[1]]
        };
        for part in [1.0, 0.82, 0.64, 0.48] {
            for aside in [0.0, 0.22, -0.22, 0.42, -0.42] {
                if ground.is_bare(wish(far * part, aside), 0.05 * self.size) {
                    return wish(far * part, aside);
                }
            }
        }
        wish(0.40 * far, 0.0)
    }

    /// How arm `a` would lie from here.
    fn lays(&mut self, a: usize, ground: &Ground) -> Lay {
        let hold = self.reaches(a, ground);
        let hold = [hold[0] + self.dice.about(0.05), hold[1] + self.dice.about(0.05)];
        let out = (hold[1] - self.at[1]).atan2(hold[0] - self.at[0]);
        // It bends to one side, and curls up toward the other or the same,
        // whichever keeps its end off the corals.
        let most = self.dice.between(0.75, 1.35);
        let first = if self.dice.roll() > 0.25 { self.arms[a].lays[1].curls.signum() } else { -self.arms[a].lays[1].curls.signum() };
        let bow = self.dice.between(0.2, 0.9);
        let lay = |sign: f32| Lay { hold, way: out - sign * bow, curls: sign * most };
        let ends = |lay: &Lay| {
            let (s, c) = (lay.way + 0.6 * lay.curls).sin_cos();
            let far = 0.26 * self.size;
            ground.is_bare([hold[0] + c * far, hold[1] + s * far], 0.06 * self.size)
        };
        let (one, other) = (lay(first), lay(-first));
        if ends(&one) || !ends(&other) { one } else { other }
    }

    fn rests(&self, ground: &Ground, at: V2) -> V3 {
        [at[0], at[1], ground.soft(at).max(ground.at(at) - 0.02) + 0.09 * self.size]
    }

    /// Something else to do.
    fn decide(&mut self, ground: &Ground) {
        self.left = self.dice.between(5.0, 12.0);
        if self.dice.roll() < 0.55 {
            // Around its seat, and only where it is bare.
            let (seat, _) = self.seats[self.seat];
            for _ in 0..12 {
                let to = [seat[0] + self.dice.about(0.42), seat[1] + self.dice.about(0.42)];
                let far = (to[0] - self.at[0]).hypot(to[1] - self.at[1]);
                if far > 0.18 && ground.is_bare(to, 0.26 * self.size) {
                    self.to = to;
                    self.mark = [self.at[0], self.at[1]];
                    self.pace = 0.0;
                    self.does = Does::Creeps;
                    break;
                }
            }
            return;
        }
        self.seat = (self.seat + 1 + (self.dice.roll() * (self.seats.len() - 1) as f32) as usize) % self.seats.len();
        let to = self.rests(ground, self.seats[self.seat].0);
        let up = self.at[2].max(to[2]) + self.dice.between(0.6, 1.1) * self.size;
        // Out over the lane, where one sees it, and down from right above.
        // Rather over the open middle, the more so the farther it goes: on a
        // short way it would have to turn back.
        let far = (to[0] - self.at[0]).hypot(to[1] - self.at[1]);
        let bulge = |least: f32, t: f32| 1.0 - (1.0 - least) * step(2.0, 6.0, far) * (PI * t).sin();
        let on = |t: f32, z: f32| [mix(self.at[0], to[0], t) * bulge(0.72, t), mix(self.at[1], to[1], t) * bulge(0.93, t), z];
        let first = add(self.at, [0.0, 0.0, 0.42 * self.size]);
        let last = add(to, [0.0, 0.0, 0.50 * self.size]);
        let clear = 0.42 * self.size;
        let (from, end) = (self.at, to);
        self.track = Track::new(&[self.at, first, on(0.30, up), on(0.68, up + 0.1), last, to], |p| {
            // Over all that stands in its way, but for where it begins and
            // where it ends.
            let near = (p[0] - from[0]).hypot(p[1] - from[1]).min((p[0] - end[0]).hypot(p[1] - end[1]));
            [p[0], p[1], p[2].max(ground.top([p[0], p[1]], 0.25) + clear * step(0.10, 0.90, near))]
        });
        self.does = Does::Readies;
        self.left = 0.0;
    }

    fn go_on(&mut self, ground: &Ground) {
        let by = STEP;
        self.secs += by;
        let t = self.secs;
        let (was, rushes) = (self.at, self.goes);
        let mut looks = (-self.at[1]).atan2(-self.at[0]) + 0.7 * (t * 0.05).sin();
        let mut quick = 0.28;
        let (mut free, mut open, mut flare) = (0.0, 0.0, 0.0);
        // How steeply its body stands in the water.
        let mut stands = 1.3;
        let breath = t * 2.0;
        let mut full = 0.055 * (breath + 0.6 * breath.sin()).sin();
        let mut ducks = 0.0;
        match self.does {
            Does::Sits => {
                self.left -= by;
                if self.left <= 0.0 {
                    self.decide(ground);
                }
            }
            Does::Creeps => {
                let to = [self.to[0] - self.mark[0], self.to[1] - self.mark[1]];
                let far = to[0].hypot(to[1]);
                // It draws itself on, a little with each arm that has got
                // hold.
                let fast = 0.15 * (far / 0.15).min(1.0) * (0.72 + 0.34 * (t * 1.7).sin());
                self.pace += (fast - self.pace) * by * 2.5;
                ducks = -0.035 * self.size;
                if far < 0.02 {
                    self.does = Does::Sits;
                    self.left = self.dice.between(5.0, 13.0);
                } else {
                    let on = (self.pace * by).min(far) / far;
                    self.mark = [self.mark[0] + to[0] * on, self.mark[1] + to[1] * on];
                }
            }
            Does::Readies => {
                self.left += by;
                let way = self.track.at(0.35 * self.track.long());
                looks = (self.at[1] - way[1]).atan2(self.at[0] - way[0]);
                quick = 1.0;
                let ready = step(0.2, 1.5, self.left);
                full = mix(full, 0.15, ready);
                ducks = 0.045 * self.size * ready;
                if self.left > 1.7 && off(self.turn, looks).abs() < 0.7 || self.left > 4.0 {
                    self.on = 0.0;
                    self.slip = sub(self.at, self.track.at(0.0));
                    self.does = Does::Swims;
                    self.pace = 0.0;
                    self.stroke = (0.0, 1.5, 1.05);
                    for arm in &mut self.arms {
                        arm.lets_go = true;
                        arm.wait = self.dice.between(0.0, 0.45);
                    }
                }
            }
            Does::Swims => {
                let left = self.track.long() - self.on;
                let (since, takes, strong) = &mut self.stroke;
                *since += by;
                if *since > *takes && left > 1.15 * self.size {
                    // No two strokes are alike.
                    (*since, *takes, *strong) = (0.0, self.dice.between(1.15, 1.75), self.dice.between(0.72, 1.08));
                }
                let (p, part) = (*since, *since / *takes);
                // Each stroke throws it ahead, and then it glides.
                let throws = 4.3 * *strong * step(0.0, 0.10, p) * (-p / 0.24).exp();
                self.pace += (throws - 1.15 * self.pace) * by;
                let most = 0.15 + 0.62 * left;
                self.pace += ((most - self.pace).min(0.0) * 5.0 + (0.19 - self.pace).max(0.0) * 4.0) * by;
                self.on = (self.on + self.pace * by).min(self.track.long());
                let way = self.track.way(self.on);
                let level = way[0].hypot(way[1]);
                // To go down it does not dive: it rights itself, spreads its
                // arms and lets itself sink.
                let sinks = step(1.9 * self.size, 0.5 * self.size, left).max(step(0.14, 0.55, -way[2]));
                quick = 1.25;
                looks = if level > 0.35 && sinks < 0.5 { (-way[1]).atan2(-way[0]) } else { self.turn + 0.5 * self.spin };
                let cruise = 0.34 + if way[2] > 0.0 { 0.42 } else { -0.9 } * way[2].asin();
                stands = mix(1.35, cruise, step(0.1, 0.9 * self.size, self.on) * (1.0 - sinks));
                free = step(0.0, 0.30 * self.size, self.on) * step(0.0, 0.34 * self.size, left);
                full = mix(-0.27 * *strong, 0.11, step(0.16, 0.95, part)) * step(0.0, 0.05, p);
                full = mix(full, 0.08, sinks);
                open = step(0.42, 0.95, part) * (1.0 - sinks);
                // Only once it is upright, or they would be in its way.
                flare = sinks * step(0.60, 0.92, self.lies[0][2]);
                if left < 0.42 * self.size && self.on > self.size && self.arms[0].lets_go {
                    for a in 0..ARMS {
                        let lay = self.lays(a, ground);
                        let wait = self.dice.between(0.0, 0.55);
                        let arm = &mut self.arms[a];
                        (arm.lays, arm.on, arm.lets_go, arm.wait) = ([lay; 2], 1.0, false, wait);
                    }
                }
                if left < 0.015 {
                    self.does = Does::Sits;
                    self.left = self.dice.between(9.0, 20.0);
                    self.mark = [self.at[0], self.at[1]];
                    self.to = self.mark;
                }
            }
        }
        if self.does == Does::Swims {
            self.at = add(self.track.at(self.on), times(self.slip, step(0.7 * self.size, 0.0, self.on)));
            self.goes = times(sub(self.at, was), 1.0 / by);
        } else {
            // Heavy and soft: it gets under way slowly, and settles.
            let mut to = self.rests(ground, self.mark);
            to[2] += 0.012 * self.size * (t * 0.7).sin() - ducks;
            let pull = sub(times(sub(to, self.at), 9.0), times(self.goes, 6.0));
            self.goes = add(self.goes, times(pull, by));
            self.at = add(self.at, times(self.goes, by));
        }
        let rushes = times(sub(self.goes, rushes), 1.0 / by);
        self.free += (free - self.free) * (by * 6.0).min(1.0);
        let spin = (1.5 * off(self.turn, looks)).clamp(-quick, quick);
        self.spin += (spin - self.spin) * by * 3.0;
        self.turn += self.spin * by;
        self.full.1 += ((full - self.full.0) * 190.0 - self.full.1 * 22.0) * by;
        self.full.0 += self.full.1 * by;
        // It is darkest as it creeps and as it leaves, and pales where it
        // sits.
        let mood = match self.does {
            Does::Sits => 0.38 + 0.26 * (t * 0.11).sin(),
            Does::Creeps => 0.85,
            Does::Readies => 0.95,
            Does::Swims => 0.50,
        };
        self.mood += (mood - self.mood) * by * 0.9;
        self.lie(ground, stands, rushes, by);
        self.hold(ground);
        let [root, _, side] = self.axes();
        let sinks = step(0.15, 0.60, -self.goes[2]);
        let body = Body { sinks, size: self.size, at: self.at, root, side, front: cross(side, root), secs: t, open, flare };
        for arm in &mut self.arms {
            arm.go_on(&body, ground, by);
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
            if arm.lets_go || arm.on < 1.0 || arm.loose > 0.05 {
                continue;
            }
            let busy = |a: usize| self.arms[a % ARMS].on < 0.75;
            if busy(a + 1) || busy(a + ARMS - 1) || self.arms.iter().filter(|a| a.on < 1.0).count() > 2 {
                continue;
            }
            let wish = self.reaches(a, ground);
            let hold = self.arms[a].lays[1].hold;
            let away = (wish[0] - hold[0]).hypot(wish[1] - hold[1]);
            let whim = self.dice.roll();
            if away > 0.17 * self.size || whim < STEP * 0.035 {
                let takes = if self.does == Does::Sits { self.dice.between(1.3, 2.1) } else { self.dice.between(0.85, 1.25) };
                let lay = self.lays(a, ground);
                self.arms[a].takes_hold(lay, takes);
            } else if whim > 1.0 - STEP * 0.045 {
                self.arms[a].feeling = self.secs + self.dice.between(2.5, 6.0);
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
        let sits = unit(add(add(up, times(back, 0.16)), times(creeps, 1.2)));
        // At rest the mantle hangs over behind it.
        let hangs = unit(add(add(back, times(up, 0.62 + 0.12 * (t * 0.41).sin())), add(times(side, 0.24 * (t * 0.23).sin()), times(creeps, -1.0))));
        let (sin, cos) = stands.sin_cos();
        let swims = add(times(back, cos), [0.0, 0.0, sin]);
        // It is bent into a turn.
        let trails = unit(add(swims, times(side, -0.30 * self.spin)));
        self.lay = self.axes();
        for (n, (sits, swims, quick, eases)) in [(sits, swims, 3.0, 1.0), (hangs, trails, 3.7, 0.62)].into_iter().enumerate() {
            let to = unit(add(times(sits, 1.0 - self.free), times(swims, self.free)));
            let mut pull = sub(times(sub(to, self.lies[n]), quick * quick), times(self.swings[n], 2.0 * eases * quick));
            if n == 1 {
                pull = sub(pull, times(rushes, 0.9 * (3.0 / long(rushes).max(3.0))));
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

    /// Where octopus `n` is.
    pub(super) fn at(&self, n: usize) -> V3 {
        self.all[n].at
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
        into.put(first + ARMS * NODES, 0, root, one.full.0);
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
            for (u, long, r) in [(0.20, 0.060, 0.066), (0.70, 0.125, 0.100)] {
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
    use super::*;

    #[test]
    fn it_gets_about_and_never_stands_on_its_head() {
        let ground = Ground::new(super::super::reef::bed, std::iter::empty());
        for n in 0..MANY {
            let mut one = Octopus::new(n, &ground);
            let (mut swam, mut crept, mut seats) = (false, false, vec![0]);
            let mut goes = one.goes;
            for _ in 0..60 * 400 {
                let (at, was) = (one.at, one.lies);
                one.go_on(&ground);
                swam |= one.does == Does::Swims;
                crept |= one.does == Does::Creeps;
                if !seats.contains(&one.seat) {
                    seats.push(one.seat);
                }
                assert!(long(sub(one.at, at)) / STEP < 1.6, "{:?} {}", one.does, long(sub(one.at, at)) / STEP);
                assert!(long(sub(one.goes, goes)) / STEP < 7.0, "{:?} {:?}", one.does, sub(one.goes, goes));
                goes = one.goes;
                // Its arms are never above it, and it swings round slowly.
                assert!(one.lies.iter().all(|l| l[2] > -0.12), "{:?} {:?}", one.does, one.lies);
                let swings = one.lies.iter().zip(&was).map(|(a, b)| long(sub(*a, *b)) / STEP).fold(0.0, f32::max);
                assert!(swings < 2.4, "{:?} {swings}", one.does);
                assert!(one.spin.abs() < 1.3 && one.full.0.abs() < 0.4);
                for arm in &one.arms {
                    let whole: f32 = arm.now.windows(2).map(|w| long(sub(w[1], w[0]))).sum();
                    assert!((0.79..1.11).contains(&(whole / arm.long)), "{whole}");
                    for (p, q) in arm.now.iter().zip(&arm.was) {
                        assert!(p.iter().all(|v| v.is_finite()) && p[2] > ground.at([p[0], p[1]]) - 0.45 && p[2] < 0.0, "{p:?}");
                        assert!(long(sub(*p, *q)) / STEP < 8.5, "{:?} {p:?} {q:?}", one.does);
                    }
                }
            }
            assert!(swam && crept && seats.len() == SEATS[n].1.len(), "{n}: {seats:?}");
        }
    }

    #[test]
    fn it_never_sits_on_what_lives() {
        let kinds = super::super::colony::kinds(false);
        let mut all = Vec::new();
        super::super::reef::settle(&kinds, |kind, place| all.push((kind, place)));
        let ground = super::super::reef::ground(&kinds, &all);
        for n in 0..MANY {
            for (seat, _) in SEATS[n].1 {
                assert!(ground.is_bare(*seat, 0.30 * SEATS[n].0), "{seat:?}");
            }
            let mut one = Octopus::new(n, &ground);
            let (mut held, mut lives) = (0, 0);
            for _ in 0..60 * 200 {
                one.go_on(&ground);
                if one.does == Does::Sits || one.does == Does::Creeps {
                    assert!(ground.is_bare(one.mark, 0.12 * one.size), "{:?}", one.mark);
                    held += ARMS;
                    lives += one.arms.iter().filter(|arm| !ground.is_bare(arm.lays[1].hold, 0.0)).count();
                }
            }
            assert!(lives * 100 < held, "{n}: {lives} of {held}");
        }
    }
}
