//! What grows in the rainforest: leaves as large as a door, ferns, trunks on
//! roots like walls and the vines that hang between them.

use std::f32::consts::{PI, TAU};

use super::plants::{ball, bush, frond, Fine};
use super::shape::{add, cross, rough, times, unit, Dice, Shape, POINT, V3};

/// What a thing is, for the shader.
pub(super) const BARK: f32 = 0.0;
pub(super) const EAR: f32 = 1.0;
pub(super) const BANANA: f32 = 2.0;
pub(super) const SLIT: f32 = 3.0;
pub(super) const FERN: f32 = 4.0;
pub(super) const SHRUB: f32 = 5.0;
pub(super) const STALK: f32 = 6.0;
pub(super) const BLOOM: f32 = 7.0;
pub(super) const ROCK: f32 = 8.0;

/// How a leaf is made.
#[derive(Clone, Copy)]
struct Blade {
    kind: f32,
    long: f32,
    wide: f32,
    /// How steeply it leaves its stalk, and how far it bends down.
    up: f32,
    droop: f32,
    /// How much its sides hang, or stand up.
    hang: f32,
    /// How far it reaches back past its stalk.
    lobes: f32,
    /// Where it is widest: below 1 near the stalk, above it near the tip.
    belly: f32,
}

/// A leaf from `at` on, toward `turn`. Points know how far along and across
/// it they are.
fn blade(shape: &mut Shape, dice: &mut Dice, at: V3, turn: f32, b: Blade) {
    const ALONG: usize = 14;
    const ACROSS: usize = 9;
    let which = dice.roll();
    let (s, c) = turn.sin_cos();
    let side = [-s, c, 0.0];
    let (mut spine, mut ways) = (vec![at], Vec::new());
    for i in 0..=ALONG {
        let a = b.up - b.droop * (i as f32 / ALONG as f32).powf(1.2);
        let way = [c * a.cos(), s * a.cos(), a.sin()];
        ways.push(way);
        spine.push(add(spine[i], times(way, b.long / ALONG as f32)));
    }
    let (first, from) = (shape.len(), shape.order.len());
    let wave = dice.roll() * TAU;
    for i in 0..=ALONG {
        let t = i as f32 / ALONG as f32;
        let half = b.wide / 2.0 * (PI * (0.03 + 0.97 * t).powf(b.belly)).sin().max(0.0).powf(0.72);
        let half = if b.lobes > 0.0 { half.max(b.wide * 0.42 * (1.0 - t * 3.0)) } else { half };
        let out = unit(cross(ways[i], side));
        for k in 0..ACROSS {
            let v = k as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
            let fall = b.hang * v * v * half + 0.035 * b.wide * (t * 17.0 + wave + 2.0 * v.signum()).sin() * v * v;
            let back = b.lobes * b.long * v.abs().powf(1.4) * (1.0 - t).powi(4);
            let p = add(add(spine[i], times(side, v * half)), add(times(out, -fall), times(ways[i], -back)));
            shape.point(p, [0.0, 0.0, 1.0], [b.kind, v, which, t]);
        }
    }
    let w = ACROSS as u32;
    for i in 0..ALONG as u32 {
        for k in 0..w - 1 {
            let a = first as u32 + i * w + k;
            shape.quad(a, a + w, a + w + 1, a + 1);
        }
    }
    shape.smooth_from(first, from);
}

/// A stalk that bends over, and where it ends and how it is turned there.
fn stalk(shape: &mut Shape, dice: &mut Dice, turn: f32, long: f32, lean: f32, thick: f32) -> V3 {
    let (s, c) = turn.sin_cos();
    let which = dice.roll();
    let path: Vec<V3> = (0..=6)
        .map(|i| {
            let t = i as f32 / 6.0;
            let r = long * lean * t * (0.45 + 0.55 * t);
            [r * c, r * s, long * t * (1.0 - 0.28 * lean * t) - 0.05]
        })
        .collect();
    let radii: Vec<f32> = (0..=6).map(|i| thick * (1.0 - 0.1 * i as f32)).collect();
    shape.tube(&path, &radii, 6, |t| [STALK, 0.0, which, 0.25 * t]);
    path[6]
}

/// An elephant's ear: hearts on long stalks, tips to the ground.
fn ear(seed: u32, leaves: usize, tall: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.3);
        let young = i as f32 / leaves as f32;
        let long = tall * (0.62 + 0.45 * young) * dice.between(0.85, 1.1);
        let end = stalk(&mut shape, &mut dice, turn, long, 0.72 - 0.5 * young, 0.020 * tall);
        let size = tall * dice.between(0.52, 0.74);
        let leaf = Blade { kind: EAR, long: size, wide: size * 0.86, up: -0.12 + 0.3 * young, droop: 0.95, hang: 0.30, lobes: 0.36, belly: 0.62 };
        blade(&mut shape, &mut dice, end, turn, leaf);
    }
    shape
}

/// A banana plant: long blades that arch out of a thick stem.
fn banana(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    shape.tube(&[[0.0, 0.0, -0.1], [0.02, 0.0, 0.6], [0.0, 0.03, 1.35]], &[0.13, 0.10, 0.07], 9, |_| [STALK, 0.0, 0.4, 0.0]);
    for i in 0..leaves {
        let young = i as f32 / leaves as f32;
        let turn = i as f32 * 2.52 + dice.about(0.35);
        let (s, c) = turn.sin_cos();
        let from = [0.05 * c, 0.05 * s, 1.0 + 0.4 * young];
        let up = 0.80 + 0.55 * young + dice.about(0.10);
        let long = 0.55;
        let end = add(from, [c * up.cos() * long, s * up.cos() * long, up.sin() * long]);
        shape.tube(&[from, end], &[0.040, 0.026], 6, |_| [STALK, 0.0, 0.4, 0.0]);
        let size = dice.between(1.75, 2.45);
        let leaf = Blade { kind: BANANA, long: size, wide: size * 0.27, up, droop: 1.55 + dice.about(0.3), hang: -0.22, lobes: 0.0, belly: 0.86 };
        blade(&mut shape, &mut dice, end, turn, leaf);
    }
    shape
}

/// Broad leaves with slits; the shader cuts them.
fn slit(seed: u32, leaves: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..leaves {
        let turn = i as f32 * 2.399_96 + dice.about(0.4);
        let long = dice.between(0.55, 1.15);
        let lean = dice.between(0.35, 0.85);
        let end = stalk(&mut shape, &mut dice, turn, long, lean, 0.013);
        let size = dice.between(0.48, 0.72);
        let leaf = Blade { kind: SLIT, long: size, wide: size * 0.92, up: 0.15 + dice.about(0.2), droop: 0.95, hang: 0.16, lobes: 0.22, belly: 0.66 };
        blade(&mut shape, &mut dice, end, turn, leaf);
    }
    shape
}

fn fern(seed: u32, fronds: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let fine = Fine { fronds, leaflets: 26, pieces: 2, sides: 4, wide: 2.5 };
    for i in 0..fronds {
        let turn = i as f32 * 2.399_96 + dice.about(0.2);
        let (long, droop, up) = (dice.between(0.85, 1.35), dice.between(0.50, 0.72), dice.between(0.25, 0.85));
        frond(&mut shape, &mut dice, fine, [0.0, 0.0, 0.02], long, droop, (up, turn), FERN);
    }
    shape
}

/// Stiff leaves round a red heart.
fn bloom(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..22 {
        let young = i as f32 / 22.0;
        let long = 0.62 - 0.30 * young;
        let kind = if young > 0.52 { BLOOM } else { EAR };
        let leaf = Blade { kind, long, wide: 0.075, up: 0.35 + 0.9 * young, droop: 1.05 - 0.4 * young, hang: -0.5, lobes: 0.0, belly: 0.55 };
        blade(&mut shape, &mut dice, [0.0, 0.0, 0.03], i as f32 * 2.399_96, leaf);
    }
    shape
}

/// A trunk on roots that stand out like walls.
fn trunk(seed: u32, r: f32, roots: f32) -> Shape {
    let k = seed as f32;
    let first = Shape::sheet(49, 40, |s, t| {
        let a = s * TAU;
        let z = -0.2 + 15.0 * t.powf(1.7);
        let wall = (0.5 + 0.5 * (a * roots + k + 0.35 * (a * 2.0).sin()).cos()).powi(5);
        let wide = r * (1.0 + 3.1 * wall * (-z.max(0.0) / (r * 3.4)).exp() + 0.30 * (-z.max(0.0) / 0.7).exp()) * (1.0 - 0.018 * z)
            + 0.05 * r * rough(a.cos() * 3.0 + k, a.sin() * 3.0 + z * 0.5, seed, 3, 0.5);
        ([wide * a.cos(), wide * a.sin(), z], [0.0, 0.0, 1.0], [BARK, s, 0.5, 0.0])
    });
    let mut shape = Shape::default();
    shape.put(&first, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(0, 0);
    // Vines wind up it.
    let mut dice = Dice::new(seed + 50);
    for n in 0..3 {
        let from = dice.roll() * TAU;
        let path: Vec<V3> = (0..=40)
            .map(|i| {
                let z = i as f32 * 0.32;
                let a = from + z * (0.35 - 0.3 * n as f32) + 0.3 * (z * 1.3).sin();
                let wide = r * (1.0 + 0.30 * (-z / 0.7).exp()) * (1.0 - 0.018 * z) + 0.015;
                [wide * a.cos(), wide * a.sin(), z]
            })
            .collect();
        shape.tube(&path, &[0.022; 41], 5, |_| [STALK, 0.0, 0.2, 0.0]);
        for p in path.iter().skip(2) {
            if dice.roll() < 0.62 {
                let out = p[1].atan2(p[0]) + dice.about(0.8);
                let size = dice.between(0.14, 0.30);
                let leaf = Blade { kind: EAR, long: size, wide: size * 0.8, up: 0.1, droop: 1.2, hang: 0.2, lobes: 0.3, belly: 0.62 };
                blade(&mut shape, &mut dice, *p, out, leaf);
            }
        }
    }
    shape
}

/// A vine that hangs from high up to a little over the ground.
fn vine(seed: u32, long: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let bend = dice.between(0.15, 0.45);
    let path: Vec<V3> = (0..=30)
        .map(|i| {
            let t = i as f32 / 30.0;
            [bend * (t * 5.0).sin() * (1.0 - t * 0.3), bend * 0.6 * (t * 3.7 + 1.0).cos(), -long * t]
        })
        .collect();
    shape.tube(&path, &[0.014; 31], 5, |_| [STALK, 0.0, 0.2, 0.0]);
    for p in &path {
        for _ in 0..2 {
            let size = dice.between(0.10, 0.21);
            let leaf = Blade { kind: EAR, long: size, wide: size * 0.62, up: -0.5, droop: 0.9, hang: 0.2, lobes: 0.15, belly: 0.7 };
            let turn = dice.roll() * TAU;
            blade(&mut shape, &mut dice, *p, turn, leaf);
        }
    }
    shape
}

fn shrub(seed: u32) -> Shape {
    let mut shape = bush(seed, 420);
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        // Its own four are: what, how far out, which, and nothing.
        (p[6], p[9]) = (SHRUB, 0.5);
    }
    shape
}

fn rock(seed: u32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32 * 2.3;
    let swell = |v: V3, _: f32| 1.0 + 0.55 * rough(v[0] * 1.3 + k, v[1] * 1.3 + v[2], seed, 4, 0.5);
    ball(&mut shape, [0.0, 0.0, 0.05], 0.5, (28, 16), swell, |_| [ROCK, 0.0, 0.5, 0.0]);
    shape
}

/// The kinds, in the order the forest puts them in their places.
pub(super) struct Kinds {
    pub(super) ears: [Shape; 3],
    pub(super) bananas: [Shape; 2],
    pub(super) slits: [Shape; 2],
    pub(super) ferns: [Shape; 2],
    pub(super) shrub: Shape,
    pub(super) blooms: [Shape; 1],
    pub(super) trunks: [Shape; 3],
    pub(super) vines: [Shape; 2],
    pub(super) rocks: [Shape; 2],
}

pub(super) fn kinds() -> Kinds {
    Kinds {
        ears: [ear(1, 8, 1.5), ear(2, 7, 1.1), ear(3, 9, 1.9)],
        bananas: [banana(4, 9), banana(5, 8)],
        slits: [slit(6, 10), slit(7, 12)],
        ferns: [fern(8, 15), fern(9, 12)],
        shrub: shrub(10),
        blooms: [bloom(11)],
        trunks: [trunk(12, 0.42, 2.5), trunk(13, 0.26, 2.0), trunk(14, 0.62, 3.0)],
        vines: [vine(15, 5.5), vine(16, 4.0)],
        rocks: [rock(17), rock(18)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_grows_is_whole() {
        let k = kinds();
        let all = k.ears.iter().chain(&k.bananas).chain(&k.slits).chain(&k.ferns).chain([&k.shrub]).chain(&k.blooms);
        for shape in all.chain(&k.trunks).chain(&k.vines).chain(&k.rocks) {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()));
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{p:?}");
                assert!((0.0..=ROCK).contains(&p[6]) && (0.0..=1.0).contains(&p[9]), "{p:?}");
            }
        }
    }
}
