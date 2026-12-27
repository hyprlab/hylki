//! What the birds do: sit, look about, feed on the snow, and fly from one
//! place each of them knows to the next. The owl is seldom there, and keeps
//! to the boles. All of it follows from the time alone.

use std::f32::consts::TAU;

use super::shape::{add, dot, mix, step, sub, times, unit, V3};
use super::birds::{frame, luck, Kind, ARM, ARM_R, EYES, FOLDED, HAND, HAND_R, HEAD, LEGS, PARTS, TAIL, TORSO};
use super::limbs::{on_limb, Limb};

/// How something is turned, as the ways its three axes go, and where it is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stance {
    axes: [V3; 3],
    pub(super) at: V3,
}

impl Stance {
    /// Turned to the left, its front raised, and rolled over to the right.
    fn turned(at: V3, yaw: f32, pitch: f32, roll: f32) -> Self {
        let ((sy, cy), (sp, cp), (sr, cr)) = (yaw.sin_cos(), pitch.sin_cos(), roll.sin_cos());
        let x = [cy * cp, sy * cp, sp];
        let (side, up) = ([-sy, cy, 0.0], [-cy * sp, -sy * sp, cp]);
        Self { axes: [x, add(times(side, cr), times(up, sr)), add(times(up, cr), times(side, -sr))], at }
    }

    fn way(&self, v: V3) -> V3 {
        add(add(times(self.axes[0], v[0]), times(self.axes[1], v[1])), times(self.axes[2], v[2]))
    }

    fn place(&self, v: V3) -> V3 {
        add(self.at, self.way(v))
    }

    /// Another that is joined to this one.
    fn then(&self, next: Stance) -> Stance {
        Stance { axes: next.axes.map(|a| self.way(a)), at: self.place(next.at) }
    }

    fn scaled(mut self, by: V3) -> Stance {
        for (axis, by) in self.axes.iter_mut().zip(by) {
            *axis = times(*axis, by);
        }
        self
    }

    /// In three rows, each a turn and a place.
    pub(super) fn rows(&self) -> [f32; 12] {
        std::array::from_fn(|n| if n % 4 == 3 { self.at[n / 4] } else { self.axes[n % 4][n / 4] })
    }
}

/// What a place is to a bird.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum On {
    /// A limb, which it sits across.
    Limb,
    /// Something flat: it sits as it likes.
    Flat,
    /// The snow, where it looks for seeds.
    Snow,
    /// Somewhere out of sight.
    Away,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    at: V3,
    yaw: f32,
    on: On,
}

/// A stay at a spot, and the flight there from the one before.
#[derive(Clone, Copy, Debug)]
struct Stay {
    /// When it sets out, and when it has arrived.
    sets_out: f32,
    there: f32,
    spot: Spot,
    /// How far aside and up the flight bends to keep clear of the trees.
    bulge: (f32, f32),
}

#[derive(Clone)]
pub(super) struct Bird {
    pub(super) kind: Kind,
    stays: Vec<Stay>,
    round: f32,
    own: f32,
    /// How high the snow lies.
    ground: fn(f32, f32) -> f32,
}

/// A bird at a moment.
pub(super) struct Pose {
    pub(super) parts: [Option<Stance>; PARTS],
    /// Its middle, and how large it is about that.
    pub(super) mid: V3,
    pub(super) wide: f32,
}

/// How fast it flies, in meters a second, and how often it beats its wings.
fn flies(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Cardinal | Kind::Hen => (5.6, 8.0),
        Kind::Dove => (7.0, 6.0),
        Kind::Owl => (5.0, 2.3),
    }
}

fn length(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// Where a flight is after `t` of it, 0 to 1.
fn flown(a: V3, b: V3, (aside, up): (f32, f32), t: f32) -> V3 {
    // It takes a moment to get going, and comes in slowly.
    let t = mix(t, t * t * (3.0 - 2.0 * t), 0.72);
    let way = sub(b, a);
    let (far, side) = (length(way), unit([-way[1], way[0], 0.0]));
    let arch = 4.0 * t * (1.0 - t);
    // Off the perch it drops a little, and it swings up to the next.
    let dip = -0.045 * far.min(8.0) * ((TAU * t).sin() * 0.5 + 0.5 * arch) * step(0.0, 0.2, t);
    add(add(a, times(way, t)), add(times(side, aside * arch), [0.0, 0.0, dip + up * arch]))
}

/// Whether a flight keeps clear of the boles, the snow and the eye.
fn is_clear(a: V3, b: V3, bulge: (f32, f32), ground: fn(f32, f32) -> f32, boles: &[(V3, f32)], half: f32) -> bool {
    (1..40).all(|i| {
        let t = i as f32 / 40.0;
        let p = flown(a, b, bulge, t);
        let near = t < 0.10 || t > 0.90;
        let free = boles.iter().all(|(at, r)| near || (p[0] - at[0]).hypot(p[1] - at[1]) > r + half);
        let high = near || p[2] > ground(p[0], p[1]) + 0.25;
        free && high && (p[0].hypot(p[1]) > 1.9)
    })
}

pub(super) struct Plan {
    pub(super) kind: Kind,
    /// Where it goes, and how long it stays there.
    pub(super) stays: Vec<(Spot, f32)>,
}

/// The places a wood has for birds.
pub(super) struct Haunts<'a> {
    pub(super) limbs: &'a [Limb],
    pub(super) ground: fn(f32, f32) -> f32,
    /// How high something comes to rest that is let go of at a place.
    pub(super) rests: &'a dyn Fn(V3) -> f32,
}

impl Haunts<'_> {
    pub(super) fn limb(&self, n: usize, which: usize, turned: bool) -> Spot {
        let (at, way) = on_limb(&self.limbs[n], which);
        // Across it, and rather toward the light and the eye than away.
        let yaw = way[1].atan2(way[0]) + if turned { 1.30 } else { -1.30 };
        Spot { at: [at[0], at[1], (self.rests)([at[0], at[1], at[2] + 0.09])], yaw, on: On::Limb }
    }

    /// On something flat, below `from`.
    pub(super) fn flat(&self, x: f32, y: f32, from: f32, yaw: f32) -> Spot {
        Spot { at: [x, y, (self.rests)([x, y, from])], yaw, on: On::Flat }
    }

    pub(super) fn snow(&self, x: f32, y: f32, yaw: f32) -> Spot {
        Spot { at: [x, y, (self.ground)(x, y)], yaw, on: On::Snow }
    }
}

/// Somewhere out of sight.
pub(super) fn away(x: f32, y: f32, z: f32) -> Spot {
    Spot { at: [x, y, z], yaw: 0.0, on: On::Away }
}

/// All of them, once it is known where they can sit.
pub(super) fn gather(plans: Vec<Plan>, ground: fn(f32, f32) -> f32, boles: &[(V3, f32)]) -> Vec<Bird> {
    let one = |(n, plan): (usize, Plan)| {
        let own = n as f32 + 1.0;
        let (speed, _) = flies(plan.kind);
        let half = 0.16 + frame(plan.kind).wrist * 1.6;
        let known = plan.stays;
        // One round after the other is not alike: they stay longer or less.
        let (mut stays, mut now) = (Vec::new(), 0.0);
        for k in 0..3 * known.len() {
            let from = known[(k + known.len() - 1) % known.len()].0;
            let (spot, long) = known[k % known.len()];
            let ways = [(0.0, 0.0), (0.0, 0.5), (0.8, 0.3), (-0.8, 0.3), (1.6, 0.5), (-1.6, 0.5), (0.0, 1.2), (2.6, 0.8), (-2.6, 0.8), (3.8, 1.0), (-3.8, 1.0), (0.0, 2.4)];
            let bulge = ways.into_iter().find(|b| is_clear(from.at, spot.at, *b, ground, boles, half)).unwrap_or((0.0, 2.4));
            let takes = length(sub(spot.at, from.at)) / speed + 0.45;
            stays.push(Stay { sets_out: now, there: now + takes, spot, bulge });
            now += takes + long * (0.65 + 0.7 * luck(own, k as f32));
        }
        Bird { kind: plan.kind, stays, round: now, own, ground }
    };
    plans.into_iter().enumerate().map(one).collect()
}

/// How it holds itself.
struct Held {
    root: Stance,
    pitch: f32,
    /// Which way it looks, from the way it sits.
    looks: (f32, f32, f32),
    tail: (f32, f32),
    /// The arm's turn and the hand's, and how far they are swept back, when
    /// the wings are spread.
    wings: Option<(f32, f32, f32)>,
    shut: bool,
}

/// Looks one way and then, at once, another: which, by the turn of a clock
/// that has no beat.
fn glances(own: f32, time: f32, each: f32, quick: f32) -> (f32, f32) {
    let beat = time / each + 0.35 * (time * 0.61 + own).sin();
    let (turn, since) = (beat.floor(), beat.fract());
    let go = step(0.0, quick / each, since);
    (mix(luck(own + 3.0, turn - 1.0), luck(own + 3.0, turn), go), mix(luck(own + 9.0, turn - 1.0), luck(own + 9.0, turn), go))
}

impl Bird {
    /// How it is at a moment.
    pub(super) fn pose(&self, secs: f32) -> Pose {
        // Each is somewhere else in its round at first.
        let time = (secs + self.round * luck(self.own, 77.0)).rem_euclid(self.round);
        let k = self.stays.iter().rposition(|s| s.sets_out <= time).unwrap_or(0);
        let stay = &self.stays[k];
        let from = self.stays[(k + self.stays.len() - 1) % self.stays.len()].spot;
        if time < stay.there {
            return self.joined(&self.in_flight(from, stay, time));
        }
        let leaves = self.stays.get(k + 1).map_or(self.round, |s| s.sets_out);
        if stay.spot.on == On::Away {
            return Pose { parts: [None; PARTS], mid: stay.spot.at, wide: 0.0 };
        }
        self.joined(&self.sitting(&stay.spot, time - stay.there, leaves - time))
    }

    /// The limb or the bough it left last, and how long ago: that sheds some
    /// of its snow.
    pub(super) fn shook(&self, secs: f32) -> Option<(V3, f32)> {
        let time = (secs + self.round * luck(self.own, 77.0)).rem_euclid(self.round);
        let k = self.stays.iter().rposition(|s| s.sets_out <= time)?;
        let from = self.stays[(k + self.stays.len() - 1) % self.stays.len()].spot;
        matches!(from.on, On::Limb | On::Flat).then(|| (from.at, time - self.stays[k].sets_out))
    }

    fn in_flight(&self, from: Spot, stay: &Stay, time: f32) -> Held {
        let (a, b) = (from.at, stay.spot.at);
        let takes = stay.there - stay.sets_out;
        let t = (time - stay.sets_out) / takes;
        let at = |t: f32| flown(a, b, stay.bulge, t.clamp(0.0, 1.0));
        let (d, high) = (0.02, frame(self.kind).high);
        let (way, before) = (sub(at(t + d), at(t - d)), sub(at(t - d), at(t - 3.0 * d)));
        let yaw = way[1].atan2(way[0]);
        // Out of how it sat, and into how it will sit.
        let (out, in_) = (step(0.0, 0.16, t), step(0.80, 1.0, t));
        let turn = |a: f32, b: f32, t: f32| a + ((b - a + 1.5 * TAU).rem_euclid(TAU) - 0.5 * TAU) * t;
        let yaw = turn(turn(from.yaw, yaw, out), stay.spot.yaw, in_ * in_);
        let bank = (unit(before)[0] * unit(way)[1] - unit(before)[1] * unit(way)[0]).clamp(-0.3, 0.3) * -3.0;
        let climbs = way[2].atan2(way[0].hypot(way[1]));
        let (_, beats) = flies(self.kind);
        let since = time - stay.sets_out;
        let phase = since * beats * TAU;
        // Small ones beat and fold by turns, large ones beat and glide.
        let rest = match self.kind {
            Kind::Owl => step(0.35, 0.65, (since * 0.42 + 0.1).sin() * 0.5 + 0.5),
            Kind::Dove => 0.15 * step(0.6, 0.9, (since * 2.0).sin()),
            _ => 0.55 * step(0.45, 0.80, (since * 7.5).sin()),
        } * (1.0 - in_) * out;
        let strong = mix(1.0, 0.10, rest);
        let arm = 0.16 + 0.85 * strong * phase.sin() + 0.35 * in_;
        let hand = -0.12 + 0.75 * strong * (phase - 0.95).sin();
        let sweep = mix(0.10, 0.75, rest * f32::from(self.kind != Kind::Owl));
        let pitch = mix(mix(0.85, 0.16 + 0.55 * climbs, out), 1.05, in_);
        let bob = if self.kind == Kind::Owl { 0.02 } else { 0.012 } * -(phase - 0.5).sin() * strong;
        let mut p = at(t);
        p[2] += high + bob;
        Held { root: Stance::turned(p, yaw, 0.0, bank * out * (1.0 - in_)), pitch, looks: (0.0, 0.0, 0.0), tail: (mix(-0.05, 0.55, in_), mix(1.6, 3.6, in_.max(1.0 - out))), wings: Some((arm, hand, sweep)), shut: false }
    }

    fn sitting(&self, spot: &Spot, since: f32, left: f32) -> Held {
        let own = self.own;
        let (high, time) = (frame(self.kind).high, since + own * 13.0);
        let small = self.kind != Kind::Owl;
        // It settles where it came down, and crouches before it leaves.
        let lands = (-since * 7.0).exp() * (since * 21.0).cos();
        let crouch = step(0.30, 0.05, left);
        let breath = (time * if small { 6.5 } else { 1.9 }).sin();
        let mut p = spot.at;
        let mut yaw = spot.yaw;
        let mut pitch = match (self.kind, spot.on) {
            (Kind::Owl, _) => 1.36,
            (Kind::Dove, On::Limb) => 0.62,
            (Kind::Dove, _) => 0.30,
            (_, On::Snow) => 0.42,
            _ => 0.86,
        };
        let (each, quick) = match self.kind {
            Kind::Owl => (7.5, 1.3),
            Kind::Dove => (2.6, 0.12),
            _ => (1.15, 0.075),
        };
        let (a, b) = glances(own, time, each, quick);
        let mut looks = match self.kind {
            Kind::Owl => ((a - 0.5) * 3.4, (b - 0.62) * 0.55, 0.0),
            _ => ((a - 0.5) * 2.5, (b - 0.45) * 0.80, (b - 0.5) * 0.45),
        };
        if spot.on == On::Snow {
            // A step or a hop to another place near by, then it pecks there.
            let long = if self.kind == Kind::Dove { 3.4 } else { 2.3 };
            let beat = since / long + luck(own, 5.0);
            let (turn, part) = (beat.floor(), beat.fract());
            let about = |n: f32| {
                let (a, r) = (TAU * luck(own + 21.0, n), 0.30 * luck(own + 22.0, n).sqrt());
                [r * a.cos(), r * a.sin()]
            };
            let (from, to) = (about(turn - 1.0), about(turn));
            let go = step(0.0, 0.16, part);
            let way = [to[0] - from[0], to[1] - from[1]];
            // The first stay is where it came down, the last where it leaves from.
            let much = step(0.0, 1.2, since) * step(0.3, 1.4, left);
            p[0] += much * mix(from[0], to[0], go);
            p[1] += much * mix(from[1], to[1], go);
            p[2] = (self.ground)(p[0], p[1]) - 0.004;
            let hops = if self.kind == Kind::Dove { 0.004 } else { 0.028 };
            p[2] += much * hops * (go * TAU * 1.5).sin().abs() * f32::from(go < 1.0);
            let facing = |n: f32| {
                let (a, b) = (about(n - 1.0), about(n));
                (b[1] - a[1]).atan2(b[0] - a[0])
            };
            let was = facing(turn - 1.0);
            let is = if way[0].hypot(way[1]) > 0.02 { way[1].atan2(way[0]) } else { was };
            let turned = was + ((is - was + 1.5 * TAU).rem_euclid(TAU) - 0.5 * TAU) * step(0.0, 0.07, part);
            yaw += ((turned - yaw + 1.5 * TAU).rem_euclid(TAU) - 0.5 * TAU) * much;
            let pecks = (0.5 - 0.5 * ((part - 0.25) * TAU * 3.0).cos()) * f32::from((0.25..0.917).contains(&part)) * much * step(0.25, 0.4, luck(own + 31.0, turn));
            pitch -= 0.62 * pecks;
            looks.1 = mix(looks.1, -0.75, pecks);
            looks.0 *= 1.0 - pecks;
        }
        // A flick of the tail now and then.
        let beat = time * 0.37 + luck(own, 8.0);
        let flick = (-((beat.fract() - 0.1) / 0.022).powi(2)).exp() * f32::from(small);
        let tail = if self.kind == Kind::Owl { 0.12 } else { -0.10 } + 0.30 * flick - 0.22 * lands * f32::from(small);
        let blinks = {
            let beat = time * if small { 0.31 } else { 0.17 } + own;
            beat.fract() < if small { 0.03 } else { 0.05 }
        };
        let low = 0.24 * crouch - 0.10 * lands.abs() * f32::from(since < 0.6);
        p[2] += high * (1.0 - low.max(0.0)) + 0.0004 * breath;
        Held { root: Stance::turned(p, yaw, 0.0, 0.0), pitch: pitch + 0.10 * lands - 0.30 * crouch, looks, tail: (tail, 1.0 + 0.8 * flick), wings: None, shut: blinks }
    }

    /// Its parts, each where the one it hangs on has it.
    fn joined(&self, h: &Held) -> Pose {
        let f = frame(self.kind);
        let torso = h.root.then(Stance::turned([0.0; 3], 0.0, h.pitch, 0.0));
        let mut parts = [None; PARTS];
        parts[TORSO] = Some(torso);
        // Its head is kept level, whatever the rest of it does.
        let level = h.root.then(Stance::turned([0.0; 3], h.looks.0, h.looks.1, h.looks.2));
        let ahead = if self.kind == Kind::Owl { [0.012, 0.0, 0.030] } else { [0.004, 0.0, 0.006] };
        let head = Stance { at: add(torso.place(f.neck), level.way(ahead)), ..level };
        parts[HEAD] = Some(head);
        // Shut, its eyes are behind the lids.
        parts[EYES] = Some(if h.shut { head.scaled([0.80; 3]) } else { head });
        parts[TAIL] = Some(torso.then(Stance::turned(f.rump, 0.0, -h.tail.0, 0.0)).scaled([1.0, h.tail.1, 1.0]));
        if let Some((arm, hand, sweep)) = h.wings {
            for (side, arm_, hand_) in [(1.0, ARM, HAND), (-1.0, ARM_R, HAND_R)] {
                let at = [f.shoulder[0], side * f.shoulder[1], f.shoulder[2]];
                // Flat along the way it flies, not along its back.
                let level = Stance::turned([0.0; 3], 0.0, -h.pitch * 0.75, 0.0);
                let one = torso.then(Stance { at, ..level }).then(Stance::turned([0.0; 3], side * sweep, 0.0, side * arm));
                parts[arm_] = Some(one);
                parts[hand_] = Some(one.then(Stance::turned([0.0, side * f.wrist, 0.0], side * sweep * 1.3, 0.0, side * hand)));
            }
        } else {
            parts[FOLDED] = Some(torso);
            parts[LEGS] = Some(Stance { at: add(h.root.at, [0.0, 0.0, -f.high]), ..h.root });
        }
        Pose { parts, mid: torso.at, wide: f.neck[0] - f.rump[0] }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{firs, winter};
    use super::super::shape::cross;
    use super::*;

    /// Rays want every part turned, never mirrored.
    fn is_upright(s: &Stance) -> bool {
        dot(cross(s.axes[0], s.axes[1]), s.axes[2]) > 0.0
    }

    /// The birds of each wood, and its boles.
    fn woods() -> [(Vec<Bird>, Vec<(V3, f32)>); 2] {
        [firs::flock(), winter::flock()]
    }

    #[test]
    fn none_of_them_ever_jumps() {
        for bird in woods().iter().flat_map(|(all, _)| all) {
            let mut last = bird.pose(0.0);
            for n in 1..60_000 {
                let pose = bird.pose(n as f32 / 60.0);
                assert!(pose.parts.iter().flatten().all(|s| s.rows().iter().all(|v| v.is_finite()) && is_upright(s)));
                if pose.wide > 0.0 && last.wide > 0.0 {
                    let far = length(sub(pose.mid, last.mid));
                    assert!(far < 0.30, "{:?} went {far} m at {}", bird.kind, n as f32 / 60.0);
                }
                last = pose;
            }
        }
    }

    #[test]
    fn they_keep_clear_of_the_boles_and_the_eye() {
        for (bird, boles) in woods().iter().flat_map(|(all, boles)| all.iter().map(move |b| (b, boles))) {
            for (k, stay) in bird.stays.iter().enumerate() {
                let from = bird.stays[(k + bird.stays.len() - 1) % bird.stays.len()].spot;
                assert!(is_clear(from.at, stay.spot.at, stay.bulge, bird.ground, boles, 0.05), "{:?}: {:?} to {:?}", bird.kind, from.at, stay.spot.at);
            }
        }
    }

    #[test]
    fn no_two_sit_in_one_place() {
        for (n, a, birds) in woods().iter().flat_map(|(all, _)| all.iter().enumerate().map(move |(n, a)| (n, a, all))) {
            for b in &birds[n + 1..] {
                for (s, t) in a.stays.iter().flat_map(|s| b.stays.iter().map(move |t| (s.spot, t.spot))) {
                    assert!(length(sub(s.at, t.at)) > 0.15, "{:?} {:?}", s, t);
                }
            }
        }
    }

    #[test]
    fn the_owl_is_seldom_there_and_the_others_always() {
        let there = |b: &Bird| (0..3000).filter(|n| b.pose(*n as f32).wide > 0.0).count() as f32 / 3000.0;
        for bird in woods().iter().flat_map(|(all, _)| all) {
            let part = there(bird);
            assert!(if bird.kind == Kind::Owl { (0.30..0.60).contains(&part) } else { part == 1.0 }, "{:?}: {part}", bird.kind);
        }
    }
}
