//! How a bird hangs together: from where its body, its head and its feet are
//! to where each of its stiff parts is. Its legs bend to reach its feet, and
//! its neck to reach its head.

use super::birds::{frame, Kind, CREST, EYES, FOLDED, HEAD, PARTS, SHANK, TAIL, THIGH, TOES, TORSO, WING};
use super::plumed;
use super::wings;
use super::shape::{add, cross, dot, mix, step, sub, times, unit, V3};

/// How something is turned, as the ways its three axes go, and where it is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stance {
    pub(super) axes: [V3; 3],
    pub(super) at: V3,
}

impl Stance {
    /// Turned to the left, its front raised, and rolled over to the right.
    pub(super) fn turned(at: V3, yaw: f32, pitch: f32, roll: f32) -> Self {
        let ((sy, cy), (sp, cp), (sr, cr)) = (yaw.sin_cos(), pitch.sin_cos(), roll.sin_cos());
        let x = [cy * cp, sy * cp, sp];
        let (side, up) = ([-sy, cy, 0.0], [-cy * sp, -sy * sp, cp]);
        Self { axes: [x, add(times(side, cr), times(up, sr)), add(times(up, cr), times(side, -sr))], at }
    }

    /// Its front along `ahead`, and its back rather toward `up`.
    pub(super) fn along(at: V3, ahead: V3, up: V3) -> Self {
        let side = unit(cross(up, ahead));
        Self { axes: [ahead, side, cross(ahead, side)], at }
    }

    pub(super) fn way(&self, v: V3) -> V3 {
        add(add(times(self.axes[0], v[0]), times(self.axes[1], v[1])), times(self.axes[2], v[2]))
    }

    pub(super) fn place(&self, v: V3) -> V3 {
        add(self.at, self.way(v))
    }

    /// Another that is joined to this one.
    pub(super) fn then(&self, next: Stance) -> Stance {
        Stance { axes: next.axes.map(|a| self.way(a)), at: self.place(next.at) }
    }

    pub(super) fn scaled(mut self, by: V3) -> Stance {
        for (axis, by) in self.axes.iter_mut().zip(by) {
            *axis = times(*axis, by);
        }
        self
    }

    /// In three rows, each a turn and a place.
    pub(super) fn rows(&self) -> [f32; 12] {
        std::array::from_fn(|n| if n % 4 == 3 { self.at[n / 4] } else { self.axes[n % 4][n / 4] })
    }

    /// The same for a shader.
    pub(super) fn fours(&self) -> [[f32; 4]; 3] {
        let rows = self.rows();
        std::array::from_fn(|n| std::array::from_fn(|c| rows[4 * n + c]))
    }

    /// Whether it is turned and not mirrored, which rays want.
    #[cfg(test)]
    pub(super) fn is_upright(&self) -> bool {
        dot(cross(self.axes[0], self.axes[1]), self.axes[2]) > 0.0
    }
}

/// A bird at a moment.
pub(super) struct Pose {
    pub(super) parts: [Option<Stance>; PARTS],
    /// Where its skin is held, if it is there.
    pub(super) skin: Option<[Stance; plumed::HOLDS]>,
    /// Its middle, and how large it is about that.
    pub(super) mid: V3,
    pub(super) wide: f32,
}

/// How a bird holds itself.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Held {
    /// The middle of its body, and how that is turned.
    pub(super) at: V3,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) roll: f32,
    /// How far its head is from where the neck starts: ahead, to the left and
    /// up. And which way it looks, from the way the body goes.
    pub(super) reach: V3,
    pub(super) looks: V3,
    pub(super) feet: [V3; 2],
    /// How far its toes hang down.
    pub(super) limp: f32,
    /// How far down the tail is held, and how far it is spread.
    pub(super) tail: [f32; 2],
    /// As wings.rs has them, the last how far they are shut.
    pub(super) wings: [f32; wings::NUMBERS],
    /// How far its feathers stand off, and how far its crest is laid back or
    /// an owl's eyes are shut.
    pub(super) fluff: f32,
    pub(super) crest: f32,
}

/// How many numbers that is, and where some of them are.
pub(super) const HOLDS: usize = 29;
pub(super) const AT: usize = 0;
pub(super) const YAW: usize = 3;
pub(super) const REACH: usize = 6;
pub(super) const FEET: usize = 12;
pub(super) const TAILS: usize = 19;
pub(super) const WINGS: usize = 21;
pub(super) const FOLDS: usize = WINGS + wings::NUMBERS - 1;

impl Held {
    pub(super) fn all(&self) -> [f32; HOLDS] {
        let [a, b] = self.feet;
        let (p, r, l, w) = (self.at, self.reach, self.looks, self.wings);
        [
            p[0], p[1], p[2], self.yaw, self.pitch, self.roll, r[0], r[1], r[2], l[0], l[1], l[2], a[0], a[1], a[2], b[0], b[1], b[2], self.limp, self.tail[0], self.tail[1], w[0], w[1], w[2], w[3], w[4], w[5], self.fluff, self.crest,
        ]
    }

    pub(super) fn of(v: &[f32; HOLDS]) -> Self {
        let three = |n: usize| [v[n], v[n + 1], v[n + 2]];
        Self {
            at: three(AT),
            yaw: v[YAW],
            pitch: v[4],
            roll: v[5],
            reach: three(REACH),
            looks: three(9),
            feet: [three(FEET), three(FEET + 3)],
            limp: v[18],
            tail: [v[TAILS], v[TAILS + 1]],
            wings: std::array::from_fn(|n| v[WINGS + n]),
            fluff: v[FOLDS + 1],
            crest: v[FOLDS + 2],
        }
    }

    /// The body alone.
    pub(super) fn body(&self) -> Stance {
        Stance::turned(self.at, self.yaw, self.pitch, self.roll)
    }
}

/// `v` as something that is turned by `yaw` has it, and back again.
pub(super) fn turned(v: V3, yaw: f32) -> V3 {
    let (s, c) = yaw.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

/// Its parts, each where the one it hangs on has it.
pub(super) fn joined(kind: Kind, h: &Held) -> Pose {
    let f = frame(kind);
    let torso = h.body();
    let puffed = 1.0 + 0.07 * h.fluff;
    let mut parts = [None; PARTS];
    parts[TORSO] = Some(torso.scaled([1.0 + 0.02 * h.fluff, puffed, puffed]));
    // Its head is kept level, whatever the rest of it does.
    let head = Stance::turned(add(torso.place(f.neck), turned(h.reach, h.yaw)), h.yaw + h.looks[0], h.looks[1], h.looks[2]);
    parts[HEAD] = Some(head.scaled([1.0, 1.0 + 0.04 * h.fluff, 1.0 + 0.04 * h.fluff]));
    parts[EYES] = Some(head);
    let skin = plumed::bent(kind, &torso, &head, h.fluff);
    for (part, at) in plumed::pieces(&skin) {
        parts[part] = Some(at);
    }
    parts[CREST] = Some(if kind == Kind::Owl {
        // Its lids turn down over both eyes, about the line through them.
        const EYES: V3 = [0.0499, 0.0, -0.0020];
        let laid = Stance::turned(EYES, 0.0, -1.65 * h.crest, 0.0);
        head.then(Stance { at: sub(EYES, laid.way(EYES)), ..laid })
    } else {
        // It goes back over the crown as it is laid down.
        let laid = Stance::turned([-0.0020 * h.crest, 0.0, -0.0005 * h.crest], 0.0, h.crest, 0.0);
        head.then(laid).scaled([1.0, 1.0, 1.0 - 0.18 * h.crest])
    });
    parts[TAIL] = Some(torso.then(Stance::turned(f.rump, 0.0, -h.tail[0], 0.0)).scaled([1.0, h.tail[1], 1.0]));
    let folds = h.wings[wings::NUMBERS - 1];
    if folds < 0.97 {
        for (part, one) in parts[WING..].iter_mut().zip(wings::held(kind, &torso, h.pitch, h.wings)) {
            *part = Some(one);
        }
    }
    if folds > 0.80 {
        // The feathers of the side come over them as they shut.
        let out = mix(0.84, 1.0, step(0.80, 0.97, folds)) * puffed;
        parts[FOLDED] = Some(torso.scaled([1.0, out, out]));
    }
    for (n, side) in [1.0_f32, -1.0].into_iter().enumerate() {
        let hip = torso.place([f.hip[0], side * f.hip[1], f.hip[2]]);
        let (heel, foot) = bent(hip, h.feet[n], (f.thigh, f.shank), times(unit([torso.axes[0][0], torso.axes[0][1], 0.0001]), -1.0));
        let ahead = turned([1.0, 0.0, 0.0], h.yaw);
        parts[THIGH + n] = Some(Stance::along(hip, unit(sub(heel, hip)), ahead));
        parts[SHANK + n] = Some(Stance::along(heel, unit(sub(foot, heel)), ahead));
        parts[TOES + n] = Some(Stance::turned(foot, h.yaw, -h.limp, 0.0));
    }
    Pose { parts, skin: Some(skin), mid: torso.at, wide: f.neck[0] - f.rump[0] }
}

/// Where a leg's joint is, and its foot, which it may not quite reach. A
/// bird's heel is what bends backward.
pub(super) fn bent(hip: V3, foot: V3, (thigh, shank): (f32, f32), back: V3) -> (V3, V3) {
    let way = sub(foot, hip);
    let far = dot(way, way).sqrt().max(1e-5);
    let way = times(way, 1.0 / far);
    let reach = far.clamp((thigh - shank).abs() + 1e-4, (thigh + shank) * 0.998);
    let along = (reach * reach + thigh * thigh - shank * shank) / (2.0 * reach);
    let off = (thigh * thigh - along * along).max(0.0).sqrt();
    let aside = unit(sub(back, times(way, dot(back, way))));
    (add(add(hip, times(way, along)), times(aside, off)), add(hip, times(way, reach)))
}

/// Where something is that was `off` its place, and went there as fast as
/// `rate`, `secs` after it was left to swing: `quick` in radians a second,
/// and `lame` as it is slowed, 1 so that it only just does not swing past.
pub(super) fn swings(off: f32, rate: f32, (quick, lame): (f32, f32), secs: f32) -> f32 {
    let lame = lame.min(0.995);
    let turns = quick * (1.0 - lame * lame).sqrt();
    let (s, c) = (turns * secs).sin_cos();
    (-lame * quick * secs).exp() * (off * c + (rate + lame * quick * off) / turns * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_swings_starts_as_it_was_left_and_comes_to_rest() {
        for how in [(8.0, 0.3), (20.0, 1.0)] {
            let at = |t| swings(0.4, -1.5, how, t);
            assert!((at(0.0) - 0.4).abs() < 1e-5);
            assert!(((at(1e-3) - at(0.0)) / 1e-3 + 1.5).abs() < 0.05);
            assert!(at(4.0).abs() < 1e-3);
        }
    }

    #[test]
    fn a_leg_is_as_long_as_it_is() {
        for foot in [[0.0, 0.0, -0.04], [0.02, 0.01, -0.03], [0.0, 0.0, -0.9]] {
            let (heel, at) = bent([0.0; 3], foot, (0.03, 0.025), [-1.0, 0.0, 0.0]);
            let far = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt();
            assert!((far(heel, [0.0; 3]) - 0.03).abs() < 1e-4 && (far(heel, at) - 0.025).abs() < 1e-4 && heel[0] <= 1e-4, "{heel:?} {at:?}");
        }
    }

    #[test]
    fn held_comes_out_as_it_went_in() {
        let v: [f32; HOLDS] = std::array::from_fn(|n| if n == HOLDS - 1 { 0.0 } else { n as f32 + 1.0 });
        assert_eq!(Held::of(&v).all(), v);
    }
}
