//! The grain of the island that is finer than its shapes, each a sheet that
//! goes on at its edges: foam, trodden sand and rippled, a palm's bark, and
//! the crowns of the woods across the water.

use std::f32::consts::TAU;

use super::super::shape::step;
use super::super::ultra::skins::{nearest, noise, rough, sheet};

/// The same place pushed about a little: nothing here runs straight.
fn stirred(u: f32, v: f32, by: f32, cells: i32, seed: u32) -> (f32, f32) {
    let off = |s| by * (rough(u, v, cells, 3, s) - 0.5);
    ((u + off(seed)).rem_euclid(1.0).min(0.999_99), (v + off(seed + 40)).rem_euclid(1.0).min(0.999_99))
}

/// What foam leaves as it goes: walls round holes of all sizes, high where
/// they last the longest. The second number is one of the bubbles it is of.
fn lace(u: f32, v: f32) -> (f32, f32) {
    let wall = |cells, wide: f32, by, seed| {
        let (a, b) = stirred(u, v, by, 5, seed);
        let (d, next, own) = nearest(a, b, cells, 0.95, seed + 7);
        // Thicker here than there.
        1.0 - step(0.0, wide * (0.55 + 0.9 * own), next - d[0].hypot(d[1]))
    };
    let large = wall(5, 0.30, 0.10, 3);
    let mid = wall(11, 0.42, 0.06, 103);
    let small = wall(24, 0.55, 0.03, 203);
    let cloud = rough(u, v, 4, 5, 303);
    let high = 0.44 * large + 0.26 * mid * (0.5 + 0.5 * large) + 0.16 * small + 0.55 * (cloud - 0.32);
    let (d, _, own) = nearest(u, v, 60, 0.9, 407);
    let bubble = d[0].hypot(d[1]) / (0.30 + 0.45 * own);
    (high.clamp(0.0, 1.0), step(1.05, 0.70, bubble) * (0.55 + 0.45 * step(0.1, 0.8, bubble)))
}

/// Dry sand that has been walked on: hollows with a soft rim, one into the
/// other, and crumbs of what broke off.
fn trod(u: f32, v: f32) -> (f32, f32) {
    let mut high = 0.55 + 0.34 * (rough(u, v, 3, 4, 11) - 0.5);
    for (cells, deep, seed) in [(6, 0.30, 21), (9, 0.24, 31), (15, 0.15, 41), (27, 0.08, 51)] {
        let (a, b) = stirred(u, v, 0.03, 9, seed + 5);
        let (d, _, own) = nearest(a, b, cells, 0.95, seed);
        // Longer than wide, as a foot is.
        let (s, c) = (own * TAU).sin_cos();
        let r = (d[0] * c + d[1] * s).hypot(1.5 * (d[1] * c - d[0] * s)) / (0.34 + 0.26 * own);
        if (own * 37.0).fract() < 0.72 {
            high += deep * (0.42 * (-((r - 1.12) / 0.26).powi(2)).exp() - (1.0 - step(0.35, 1.0, r)));
        }
    }
    (high + 0.06 * (rough(u, v, 40, 3, 61) - 0.5), rough(u, v, 9, 3, 71))
}

/// What the wind draws on it: ridges that part and meet, steeper on the side
/// away from it.
fn ripple(u: f32, v: f32) -> (f32, f32) {
    let bend = 1.5 * (rough(u, v, 3, 3, 81) - 0.5) + 0.35 * (rough(u, v, 11, 2, 91) - 0.5);
    let at = (13.0 * v + 2.0 * u + 2.6 * bend).rem_euclid(1.0);
    let wave = if at < 0.68 { step(0.0, 0.68, at) } else { 1.0 - step(0.68, 1.0, at) };
    let much = 0.55 + 0.45 * step(0.30, 0.60, rough(u, v, 4, 3, 101));
    (0.15 + 0.62 * wave * much + 0.14 * rough(u, v, 30, 3, 111), much)
}

/// A palm's bark between its rings: cracks that run up it.
fn fiber(u: f32, v: f32) -> (f32, f32) {
    let along = |wide: i32, seed: u32| (0..3).map(|o| 0.55_f32.powi(o) * noise(u, v, (wide << o, (wide << o) / 6), seed + o as u32)).sum::<f32>() / 1.8525;
    let crack = 1.0 - step(0.0, 0.10, (2.0 * along(16, 121) - 1.0).abs());
    (0.30 + 0.62 * along(44, 131) - 0.42 * crack * step(0.35, 0.6, rough(u, v, 7, 3, 141)), crack)
}

/// Trees from above, shoulder to shoulder, some over the others.
fn crowns(u: f32, v: f32) -> (f32, f32) {
    let (mut high, mut own) = (0.0_f32, 0.0);
    for (cells, up, seed) in [(17, 0.16, 151), (24, 0.06, 161), (33, 0.0, 171)] {
        let (d, _, mine) = nearest(u, v, cells, 0.95, seed);
        let r = d[0].hypot(d[1]) / (0.55 + 0.35 * mine);
        let dome = (1.0 - r * r).max(0.0).sqrt() * (0.62 + 0.30 * mine);
        let here = dome + if dome > 0.05 { up } else { 0.0 };
        if here > high {
            (high, own) = (here, mine);
        }
    }
    (0.08 + 0.72 * high + 0.26 * (rough(u, v, 60, 2, 181) - 0.4), own)
}

/// All of them, as sand.glsl numbers them.
pub(super) fn sheets() -> Vec<u8> {
    let kinds: [(fn(f32, f32) -> (f32, f32), f32); 5] = [(lace, 4.0), (trod, 6.0), (ripple, 6.0), (fiber, 5.0), (crowns, 5.0)];
    let made: Vec<Vec<u8>> = std::thread::scope(|s| {
        let jobs: Vec<_> = kinds.into_iter().map(|(of, steep)| s.spawn(move || sheet(of, steep))).collect();
        jobs.into_iter().map(|j| j.join().expect("a skin")).collect()
    });
    made.concat()
}

#[cfg(test)]
mod tests {
    use super::super::super::ultra::skins::SIDE;
    use super::*;

    #[test]
    fn a_skin_has_no_seam() {
        for of in [lace as fn(f32, f32) -> (f32, f32), trod, ripple, crowns] {
            for k in 0..40 {
                let t = k as f32 / 40.0;
                assert!((of(0.0, t).0 - of(0.999_99, t).0).abs() < 0.06 && (of(t, 0.0).0 - of(t, 0.999_99).0).abs() < 0.06, "{t}");
            }
        }
        assert_eq!(sheets().len(), 5 * 4 * SIDE * SIDE);
    }

    /// Little foam is a net, and much of it covers all but its holes.
    #[test]
    fn foam_goes_little_by_little() {
        let all: Vec<f32> = (0..64 * 64).map(|n| lace((n % 64) as f32 / 64.0, (n / 64) as f32 / 64.0).0).collect();
        let part = |over: f32| all.iter().filter(|h| **h > over).count() as f32 / all.len() as f32;
        assert!(part(0.15) > 0.6 && (0.02..0.35).contains(&part(0.6)), "{} {}", part(0.15), part(0.6));
    }
}
