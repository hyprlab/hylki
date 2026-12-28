//! The boles of the winter wood where they come out of the ground: no two
//! roots of one are alike. The trees are built by this, and the snow that
//! lies against them.

use std::f32::consts::{PI, TAU};

use super::shape::{rough, Dice, V3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Of {
    Birch,
    Pine,
    /// What was left of a spruce.
    Stump,
    Stone,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bole {
    pub(super) of: Of,
    pub(super) seed: u32,
    pub(super) high: f32,
    pub(super) r: f32,
}

pub(super) const BIRCH: Bole = Bole { of: Of::Birch, seed: 14, high: 11.0, r: 0.095 };
pub(super) const THIN_BIRCH: Bole = Bole { of: Of::Birch, seed: 15, high: 9.0, r: 0.070 };
pub(super) const MID_BIRCH: Bole = Bole { of: Of::Birch, seed: 16, high: 10.0, r: 0.080 };
pub(super) const PINE: Bole = Bole { of: Of::Pine, seed: 11, high: 21.0, r: 0.27 };
pub(super) const MID_PINE: Bole = Bole { of: Of::Pine, seed: 12, high: 20.0, r: 0.21 };
pub(super) const FAR_PINE: Bole = Bole { of: Of::Pine, seed: 13, high: 19.0, r: 0.20 };
pub(super) const STUMP: Bole = Bole { of: Of::Stump, seed: 26, high: 0.38, r: 0.185 };
pub(super) const BOULDER: Bole = Bole { of: Of::Stone, seed: 23, high: 0.6, r: 0.5 };
pub(super) const STONE: Bole = Bole { of: Of::Stone, seed: 24, high: 0.6, r: 0.5 };

/// How far a root stands out on the side `a`, 0 to 1: `many` of them, each
/// with a way, a width and a strength of its own.
fn roots(seed: u32, many: usize, a: f32) -> f32 {
    let mut dice = Dice::new(seed + 700);
    (0..many).fold(0.0, |most: f32, n| {
        let mid = TAU * (n as f32 + 0.75 * dice.roll()) / many as f32;
        let (wide, much) = (dice.between(0.20, 0.48), dice.between(0.30, 1.0));
        let off = (a - mid + PI).rem_euclid(TAU) - PI;
        most.max(much * (-(off / wide).powi(2)).exp())
    })
}

/// The shape of a stone, as far as its middle is from its skin.
pub(super) fn stone(seed: u32, v: V3) -> f32 {
    1.0 + 0.26 * rough(v[0] * 1.2 + seed as f32, v[1] * 1.2 + 1.7 * v[2], seed, 5, 0.55)
}

impl Bole {
    /// How thick it is on the side `a`, so high up.
    pub(super) fn wide(&self, a: f32, z: f32) -> f32 {
        let (k, low, (s, c)) = (self.seed as f32, z.max(0.0), a.sin_cos());
        let less = |by: f32| self.r * (1.0 - by * low / self.high);
        let flare = |deep: f32| (-low / deep).exp();
        match self.of {
            Of::Birch => less(0.90) * (1.0 + (0.20 + 0.85 * roots(self.seed, 5, a)) * flare(0.17) + 0.05 * rough(c * 2.0 + k, s * 2.0 + z * 2.0, self.seed, 3, 0.5)),
            Of::Pine => less(0.72) * (1.0 + (0.24 + 0.62 * roots(self.seed, 7, a)) * flare(0.33) + 0.050 * rough(c * 3.0 + k, s * 3.0 + z * 1.1, self.seed, 4, 0.6)),
            Of::Stump => self.r * (1.0 + (0.15 + 0.95 * roots(self.seed, 6, a)) * flare(0.12) + 0.10 * rough(c * 2.0 + k, s * 2.0 + z, self.seed, 4, 0.55)),
            Of::Stone => self.r * stone(self.seed, [c, s, -0.1]),
        }
    }

    /// Where its middle is, so high up.
    pub(super) fn mid(&self, z: f32) -> [f32; 2] {
        let k = self.seed as f32;
        match self.of {
            Of::Birch => {
                let lean = Dice::new(self.seed).about(0.09);
                [lean * z + 0.10 * (z * 0.45 + k).sin() * (z * 0.2).min(1.0), 0.05 * (z * 0.6 + k).cos() * (z * 0.2).min(1.0)]
            }
            Of::Pine => [0.16 * (z * 0.21 + k).sin() * (z * 0.12).clamp(0.0, 1.0), 0.0],
            Of::Stump | Of::Stone => [0.0; 2],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bole_stands_on_roots_and_closes_around_itself() {
        for bole in [BIRCH, THIN_BIRCH, MID_BIRCH, PINE, MID_PINE, FAR_PINE, STUMP] {
            let ring = |z: f32| -> Vec<f32> { (0..90).map(|n| bole.wide(n as f32 / 90.0 * TAU, z)).collect() };
            let (low, up) = (ring(0.05), ring(0.30));
            assert!(low.iter().zip(&up).all(|(a, b)| a > b), "{bole:?}");
            let (least, most) = (low.iter().copied().fold(f32::MAX, f32::min), low.iter().copied().fold(0.0, f32::max));
            assert!(most > 1.25 * least, "{bole:?}: as round as a pipe, {least} to {most}");
            assert!((bole.wide(0.0, 0.1) - bole.wide(TAU, 0.1)).abs() < 1e-3, "{bole:?}");
        }
    }
}
