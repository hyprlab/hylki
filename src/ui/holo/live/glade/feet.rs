//! Where things come out of the snow. It is nowhere flat there: the wind
//! drove it up against them on one side and scooped it out on the other, some
//! of it packed on to the bark, and some fell from above and broke.

use std::f32::consts::TAU;

use super::super::boles::{Bole, BIRCH, BOULDER, MID_BIRCH, MID_PINE, PINE, STONE, STUMP, THIN_BIRCH};
use super::super::shape::{mix, noise, rough, step, Shape, POINT};
use super::super::stand::Place;
use super::kinds::{what, GROUND};
use super::land::{ashore, Snow};
use super::Grows;

/// Where the last storm came from, as coat.frag has it.
const WIND: [f32; 2] = [-0.978, -0.210];
/// How far off none of it is to be seen any more, and nothing is done.
const FAR: f32 = 38.0;

#[derive(Clone, Copy, Debug)]
enum Is {
    Upright(Bole),
    /// A log this long and this thick at its broken end, as bare.rs has it.
    Lying(f32, f32),
    /// Rods that come up side by side, this far around.
    Clump(f32),
}

/// One thing that stands in the snow.
#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Foot {
    is: Is,
    at: [f32; 3],
    turn: f32,
    size: f32,
    /// How much snow it gathers: a thick one more than a thin one.
    big: f32,
}

/// All of them that are near enough.
pub(in super::super) fn of(runs: &[(Grows, Vec<Place>)]) -> Vec<Foot> {
    let is = |kind: &Grows| {
        Some(match kind {
            Grows::Birch => Is::Upright(BIRCH),
            Grows::ThinBirch => Is::Upright(THIN_BIRCH),
            Grows::MidBirch => Is::Upright(MID_BIRCH),
            Grows::Pine => Is::Upright(PINE),
            Grows::MidPine => Is::Upright(MID_PINE),
            Grows::Stump => Is::Upright(STUMP),
            Grows::Boulder => Is::Upright(BOULDER),
            Grows::Stone => Is::Upright(STONE),
            Grows::Log => Is::Lying(super::LOG.0, super::LOG.1),
            Grows::Bush | Grows::Berries => Is::Clump(0.15),
            Grows::LowBush => Is::Clump(0.12),
            Grows::Beech | Grows::LowBeech => Is::Clump(0.03),
            _ => return None,
        })
    };
    let mut all = Vec::new();
    for (is, run) in runs.iter().filter_map(|(kind, run)| Some((is(kind)?, run))) {
        for [[x, y, z, turn], [size, ..]] in run.iter().filter(|p| p[0][1] < FAR) {
            let big = match is {
                Is::Upright(Bole { r, .. }) | Is::Lying(_, r) => (r * size / 0.10).sqrt().clamp(0.85, 1.5),
                Is::Clump(r) => 0.42 + 1.4 * r,
            };
            all.push(Foot { is, at: [*x, *y, *z], turn: *turn, size: *size, big });
        }
    }
    all
}

impl Foot {
    fn reach(&self) -> f32 {
        0.44 * self.big
    }

    /// The middle of it, and how far from there it changes the snow.
    pub(in super::super) fn around(&self) -> (f32, f32, f32) {
        match self.is {
            Is::Upright(b) => (self.at[0], self.at[1], 1.9 * b.r * self.size + self.reach()),
            Is::Clump(r) => (self.at[0], self.at[1], r * self.size + self.reach()),
            Is::Lying(long, r) => {
                let half = 0.5 * long * self.size;
                (self.at[0] + half * self.turn.cos(), self.at[1] + half * self.turn.sin(), half + r + self.reach())
            }
        }
    }

    /// How far a place is from its skin, less than nothing in it, and how
    /// much that side faces the wind.
    fn beside(&self, x: f32, y: f32) -> (f32, f32) {
        let (s, c) = self.turn.sin_cos();
        let (dx, dy) = ((x - self.at[0]) / self.size, (y - self.at[1]) / self.size);
        let (u, v) = (dx * c + dy * s, dy * c - dx * s);
        let (off, out) = match self.is {
            Is::Upright(b) => {
                let [a, b_] = b.mid(0.12);
                let (u, v) = (u - a, v - b_);
                (u.hypot(v) - b.wide(v.atan2(u), 0.12), [u, v])
            }
            Is::Clump(r) => (u.hypot(v) - r, [u, v]),
            Is::Lying(long, r) => {
                let t = (u / long).clamp(0.0, 1.0);
                let (v, past) = (v - 0.10 * (t * 5.0).sin(), u - t * long);
                let beside = v.abs() - r * mix(0.86, 0.52, t);
                (if past == 0.0 { beside } else { past.hypot(beside.max(0.0)) }, [past, v])
            }
        };
        let l = out[0].hypot(out[1]).max(1e-4);
        let out = [(out[0] * c - out[1] * s) / l, (out[0] * s + out[1] * c) / l];
        let wind = out[0] * WIND[0] + out[1] * WIND[1];
        // What lies low is soon blown over: it holds up less of it.
        (off * self.size, if matches!(self.is, Is::Lying(..)) { wind.min(0.0) } else { wind })
    }

    /// How much higher the snow lies at a place than it would without it.
    fn bank(&self, x: f32, y: f32) -> f32 {
        let (off, wind) = self.beside(x, y);
        let (off, big) = (off.max(0.0), self.big);
        let high = big * (0.022 + 0.105 * step(-0.45, 1.0, wind)) * (1.0 + 0.60 * rough(x * 3.4, y * 3.4, 61, 2, 0.5));
        let wide = big * (0.080 + 0.080 * wind.max(0.0));
        // Crumbs and lumps of what came down along the bark.
        let fell = 0.020 * step(0.58, 0.80, noise(x * 12.0, y * 12.0, 63)) + 0.011 * rough(x * 8.0, y * 8.0, 64, 3, 0.55);
        // Behind it the wind went round and took some away, and here and
        // there the bark warmed a gap into it.
        let scoop = 0.055 * big.min(1.2) * step(0.25, -0.8, wind) * (-((off - 0.06) / 0.09).powi(2)).exp();
        let gap = 0.050 * step(0.50, 0.74, noise(x * 3.9, y * 3.9, 65)) * step(0.040, 0.0, off);
        (high * (-off / wide).exp() + fell * (-off / 0.15).exp() - scoop - gap) * step(self.reach(), 0.5 * self.reach(), off)
    }

    /// How deep the land itself has to stay under that, which is made finer
    /// than the land is.
    pub(super) fn sinks(&self, x: f32, y: f32) -> f32 {
        0.14 * step(0.72 * self.reach(), 0.45 * self.reach(), self.beside(x, y).0)
    }

    /// The snow around it, and what has packed on to its bark above that.
    fn shape(&self, snow: &Snow, most: usize) -> Shape {
        let about = About::new(snow, self);
        let fine = if self.at[1] < 11.5 { 6 } else if self.at[1] < 15.0 { 4 } else if self.at[1] < 22.0 { 2 } else { 1 };
        let fine = fine.min(most);
        let bole = match self.is {
            Is::Clump(r) => {
                let mut mound = Shape::sheet(12 * fine + 1, 5 * fine + 1, |a, t| {
                    let ((s, c), out) = ((a * TAU).sin_cos(), (r * self.size + self.reach()) * (1.0 - t));
                    about.point(self.at[0] + out * c, self.at[1] + out * s)
                });
                mound.smooth_from(0, 0);
                closed(&mut mound, 12 * fine + 1);
                return mound;
            }
            Is::Lying(long, r) => {
                let (s, c) = self.turn.sin_cos();
                let (more, wide) = (self.reach() / self.size, r + self.reach() / self.size);
                let mut patch = Shape::sheet(76 * fine + 1, 18 * fine + 1, |a, b| {
                    let (u, v) = (mix(-more, long + more, a) * self.size, wide * (2.0 * b - 1.0) * self.size);
                    about.point(self.at[0] + u * c - v * s, self.at[1] + u * s + v * c)
                });
                patch.smooth_from(0, 0);
                return patch;
            }
            Is::Upright(bole) => bole,
        };
        let packs = !matches!(bole.of, super::super::boles::Of::Stone);
        let (around, out, up) = (32 * fine + 1, 9 * fine, if packs { 6 * fine } else { 1 });
        let place = |a: f32, z: f32, off: f32| {
            let (z, [x, y]) = (z / self.size, bole.mid(z / self.size));
            let r = bole.wide(a, z) + off / self.size;
            let ((sa, ca), (s, c)) = (a.sin_cos(), self.turn.sin_cos());
            let (u, v) = ((x + r * ca) * self.size, (y + r * sa) * self.size);
            (self.at[0] + u * c - v * s, self.at[1] + u * s + v * c)
        };
        let mut shape = Shape::sheet(around, out + up + 1, |s, t| {
            let (a, j) = (s * TAU, t * (out + up) as f32);
            if j <= out as f32 {
                let (x, y) = place(a, 0.12 * self.size, self.reach() * (1.0 - j / out as f32).powf(1.7));
                return about.point(x, y);
            }
            // On up the bark, the thinner the higher, in clods that are
            // round at their rims; where there are none, the bark shows.
            let foot = place(a, 0.12 * self.size, 0.0);
            let (mut at, _, tint) = about.point(foot.0, foot.1);
            let wind = self.beside(foot.0, foot.1).1;
            let top = self.big * (0.016 + 0.055 * wind.max(0.0) + 0.050 * noise(foot.0 * 7.0, foot.1 * 7.0, 67));
            let q = (j - out as f32) / up as f32 * 1.9 * top;
            let (sa, ca) = a.sin_cos();
            let wide = bole.r * self.size;
            let some = 0.5 + 0.95 * rough(ca * wide * 24.0 + 3.0 * self.at[0], sa * wide * 24.0 + (at[2] + q) * 21.0, 68, 3, 0.55);
            let much = 1.45 * some - 0.20 - q / top;
            let thick = 0.015 * self.big * if much > 0.0 { much.sqrt() } else { 2.0 * much };
            at[2] += q;
            (at[0], at[1]) = place(a, at[2] - self.at[2], thick.clamp(-0.03, 0.03));
            (at, [0.0, 0.0, 1.0], tint)
        });
        shape.smooth_from(0, 0);
        closed(&mut shape, around);
        shape
    }
}

/// The snow about one of them: with what the ones beside it do to it, or it
/// would end in a step where theirs begins.
struct About<'a> {
    snow: &'a Snow<'a>,
    feet: Vec<&'a Foot>,
}

impl<'a> About<'a> {
    fn new(snow: &'a Snow, foot: &Foot) -> Self {
        let (x, y, r) = foot.around();
        let feet = snow.feet.iter().filter(|f| {
            let (a, b, s) = f.around();
            (x - a).hypot(y - b) < r + s
        });
        Self { snow, feet: feet.collect() }
    }

    fn point(&self, x: f32, y: f32) -> ([f32; 3], [f32; 3], [f32; 4]) {
        let (mut up, mut down, mut near) = (0.0_f32, 0.0_f32, f32::MAX);
        for foot in &self.feet {
            let bank = foot.bank(x, y);
            (up, down, near) = (up.max(bank), down.min(bank), near.min(foot.beside(x, y).0));
        }
        let open = self.snow.open(x, y) * (1.0 - 0.42 * (-near.max(0.0) / 0.09).exp());
        ([x, y, self.snow.lies(x, y) + up + down], [0.0, 0.0, 1.0], [what(GROUND, open), 0.0, ashore(x, y).clamp(-1.0, 3.0), 0.0])
    }
}

/// A sheet that goes around something faces the same way where it begins as
/// where it ends.
fn closed(shape: &mut Shape, around: usize) {
    for row in shape.points.chunks_mut(around * POINT) {
        let last = (around - 1) * POINT;
        for c in 3..6 {
            let both = 0.5 * (row[c] + row[last + c]);
            (row[c], row[last + c]) = (both, both);
        }
    }
}

/// The snow by all of them, to lie on the land: `most` is how fine that of the
/// nearest is, 1 to 6.
pub(in super::super) fn banks(snow: &Snow, most: usize) -> Shape {
    let mut all = Shape::default();
    std::thread::scope(|s| {
        let hands: Vec<_> = snow.feet.chunks(snow.feet.len().div_ceil(8).max(1)).map(|some| s.spawn(move || some.iter().map(|f| f.shape(snow, most)).collect::<Vec<_>>())).collect();
        for one in hands.into_iter().flat_map(|h| h.join().expect("part of the banks")) {
            all.put(&one, [0.0; 3], 0.0, 1.0);
        }
    });
    all
}

#[cfg(test)]
mod tests {
    use super::super::{laid, land::ground};
    use super::*;

    #[test]
    fn the_snow_by_a_bole_is_neither_flat_nor_even_and_ends_on_the_land() {
        let laid = laid();
        let snow = Snow::new(&[], &laid.feet, false);
        let near: Vec<&Foot> = laid.feet.iter().filter(|f| f.at[1] < 12.0 && matches!(f.is, Is::Upright(_))).collect();
        assert!(near.len() > 5);
        for foot in near {
            let (x, y, _) = foot.around();
            // Close to its skin, all the way round.
            let heights: Vec<f32> = (0..72)
                .filter_map(|n| {
                    let (s, c) = (n as f32 / 72.0 * TAU).sin_cos();
                    (0..200).map(|k| k as f32 * 0.01).map(|r| (x + r * c, y + r * s)).find(|p| foot.beside(p.0, p.1).0 > 0.02).map(|p| foot.bank(p.0, p.1))
                })
                .collect();
            let (low, high) = (heights.iter().copied().fold(f32::MAX, f32::min), heights.iter().copied().fold(f32::MIN, f32::max));
            assert!(high - low > 0.06 && high < 0.32, "{foot:?}: {low} to {high}");
            for n in 0..24 {
                let ((s, c), r) = ((n as f32 / 24.0 * TAU).sin_cos(), foot.around().2);
                assert!(foot.bank(x + r * c, y + r * s).abs() < 1e-3 && foot.sinks(x + r * c, y + r * s) < 1e-3, "{foot:?}");
            }
        }
        let all = banks(&snow, 2);
        for p in all.points.as_chunks::<POINT>().0 {
            assert!(p.iter().all(|v| v.is_finite()), "{p:?}");
            assert!((p[2] - ground(p[0], p[1])).abs() < 0.80, "{p:?}");
        }
        println!("{} faces", all.order.len() / 3);
    }
}
