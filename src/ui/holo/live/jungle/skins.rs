//! The grain of things in the forest that is finer than their shapes, each a
//! sheet that goes on at its edges, and the light that gets through the
//! leaves high above.

use std::f32::consts::TAU;

use super::super::shape::step;
use super::super::ultra::skins::{grain, nearest, noise, rough, sheet, stone};

/// How far it is from a line that is `wide`: 1 on it.
fn line(off: f32, wide: f32) -> f32 {
    1.0 - step(wide * 0.35, wide, off)
}

/// The finest veins of a leaf: a net, and a finer one in each of its
/// meshes, with the skin arched up between.
fn net(u: f32, v: f32) -> (f32, f32) {
    // Nothing that grows runs straight.
    let (du, dv) = (0.012 * (rough(u, v, 9, 3, 5) - 0.5), 0.012 * (rough(u, v, 9, 3, 15) - 0.5));
    let (u, v) = ((u + du).rem_euclid(1.0).min(0.999_99), (v + dv).rem_euclid(1.0).min(0.999_99));
    let mesh = |cells, wide, seed| {
        let (d, next, own) = nearest(u, v, cells, 0.75, seed);
        let off = next - d[0].hypot(d[1]);
        (line(off, wide), step(0.0, 0.55, off), own)
    };
    let ((a, up, own), (b, less, _), (c, least, _)) = (mesh(8, 0.13, 3), mesh(23, 0.17, 13), mesh(58, 0.24, 23));
    let vein = a.max(0.70 * b).max(0.42 * c);
    (0.25 + 0.34 * up + 0.24 * less + 0.14 * least - 0.16 * vein + 0.05 * own, vein)
}

/// Moss from above: one little star of leaves beside the other.
fn moss(u: f32, v: f32) -> (f32, f32) {
    let (mut high, mut own) = (0.0_f32, 0.0);
    for (cells, up, seed) in [(17, 0.10, 31), (22, 0.04, 41), (29, 0.0, 51), (37, -0.05, 61)] {
        let (d, _, mine) = nearest(u, v, cells, 0.9, seed);
        let far = d[0].hypot(d[1]) / (0.42 + 0.25 * mine);
        let leaves = 0.5 + 0.5 * (d[1].atan2(d[0]) * 7.0 + TAU * mine).cos();
        let star = (1.0 - far).max(0.0) * (0.35 + 0.65 * leaves.powf(0.7)) + 0.30 * (1.0 - step(0.0, 0.30, far));
        let here = star * 0.85 + if star > 0.02 { up } else { 0.0 };
        if here > high {
            (high, own) = (here, mine);
        }
    }
    (0.10 + 0.80 * high, own)
}

/// Bark between the large furrows: fibers along it, cracks across, scales
/// that come off.
fn bark(u: f32, v: f32) -> (f32, f32) {
    let along = |wide: i32, seed: u32| (0..3).map(|o| 0.55_f32.powi(o) * noise(u, v, (wide << o, (wide << o) / 5), seed + o as u32)).sum::<f32>() / 1.8525;
    let crest = 1.0 - (2.0 * along(20, 5) - 1.0).abs() * 1.8;
    let fine = along(70, 15);
    let scale = step(0.50, 0.53, 0.6 * rough(u, v, 8, 4, 25) + 0.4 * along(15, 35));
    let across = 1.0 - (2.0 * noise(u, v, (7, 26), 45) - 1.0).abs() * 7.0;
    (0.16 + 0.42 * crest.max(0.0) + 0.26 * fine + 0.14 * scale - 0.12 * across.max(0.0), scale)
}

/// What lies on the ground until it is ground itself: bits of leaves, one on
/// the other.
fn duff(u: f32, v: f32) -> (f32, f32) {
    let (mut high, mut own) = (0.16 + 0.20 * rough(u, v, 40, 3, 7), 0.12);
    for (n, (cells, seed)) in [(27, 3), (21, 13), (16, 23), (12, 33), (9, 43)].into_iter().enumerate() {
        let (d, _, mine) = nearest(u, v, cells, 0.95, seed);
        let (s, c) = (mine * 40.0).sin_cos();
        let (x, y) = (d[0] * c - d[1] * s, d[0] * s + d[1] * c);
        // Pointed at both ends, torn at one side.
        let (long, wide) = (0.62, 0.17 + 0.16 * (mine * 9.0).fract());
        let half = wide * (1.0 - (x / long).powi(2)).max(0.0) * (1.0 + 0.25 * (x * 23.0 + mine * 50.0).sin());
        let inside = half - y.abs();
        if inside > 0.0 && (mine * 31.0).fract() > 0.25 {
            let rib = line(y.abs(), 0.05);
            high = 0.22 + 0.11 * n as f32 + 0.30 * step(0.0, 0.09, inside) * (0.5 + 0.8 * inside) + 0.05 * rib;
            own = 0.15 + 0.85 * (mine * 17.0).fract();
        }
    }
    (high, own)
}

/// Drops that stand on a leaf, of all sizes. The second number is 1 in one.
fn beads(u: f32, v: f32) -> (f32, f32) {
    let (mut high, mut there) = (0.0_f32, 0.0_f32);
    for (cells, seed) in [(6, 3), (11, 13), (19, 23), (34, 33), (52, 43)] {
        let (d, _, mine) = nearest(u, v, cells, 0.8, seed);
        let r = 0.09 + 0.30 * ((mine * 13.0).fract()).powi(2);
        let far = d[0].hypot(d[1] * (0.85 + 0.3 * mine)) / r;
        if far < 1.0 && (mine * 29.0).fract() > 0.35 {
            let dome = (1.0 - far * far).sqrt();
            high = high.max(dome * r * 9.0 / cells as f32);
            there = there.max(step(1.0, 0.86, far));
        }
    }
    (high, there)
}

/// All of them, as coat.frag numbers them.
pub(super) fn sheets() -> Vec<u8> {
    let kinds: [(fn(f32, f32) -> (f32, f32), f32); 7] = [(net, 6.0), (moss, 5.0), (bark, 6.0), (stone, 7.0), (duff, 5.0), (beads, 6.0), (grain, 4.5)];
    let made: Vec<Vec<u8>> = std::thread::scope(|s| {
        let jobs: Vec<_> = kinds.into_iter().map(|(of, steep)| s.spawn(move || sheet(of, steep))).collect();
        jobs.into_iter().map(|j| j.join().expect("a skin")).collect()
    });
    made.concat()
}

/// Points of the roof a side.
pub(super) const ROOF: usize = 256;

/// How much of the sun gets through the leaves above, where it does: gaps of
/// all sizes, and about as much of it shut. It goes on at its edges.
fn gaps(u: f32, v: f32) -> f32 {
    let large = rough(u, v, 3, 2, 203);
    let leaves = rough(u, v, 10, 4, 217);
    let holes = {
        let (d, _, own) = nearest(u, v, 15, 0.95, 229);
        (1.0 - step(0.10, 0.10 + 0.22 * own, d[0].hypot(d[1]))) * step(0.45, 0.55, own)
    };
    let open = step(0.505, 0.60, 0.62 * large + 0.38 * leaves + 0.02);
    (open * (0.55 + 0.45 * step(0.35, 0.60, leaves)) + 0.75 * holes * step(0.42, 0.52, large)).min(1.0)
}

/// The roof of the forest, a byte a point.
pub(super) fn roof() -> Vec<u8> {
    let at = |i: usize| (i as f32 + 0.5) / ROOF as f32;
    (0..ROOF * ROOF).map(|n| (gaps(at(n % ROOF), at(n / ROOF)) * 255.0).round() as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::super::super::ultra::skins::SIDE;
    use super::*;

    #[test]
    fn a_skin_has_no_seam() {
        for of in [net as fn(f32, f32) -> (f32, f32), bark] {
            for k in 0..40 {
                let t = k as f32 / 40.0;
                assert!((of(0.0, t).0 - of(0.999_99, t).0).abs() < 0.06 && (of(t, 0.0).0 - of(t, 0.999_99).0).abs() < 0.06, "{t}");
            }
        }
        let all = sheets();
        assert_eq!(all.len(), 7 * 4 * SIDE * SIDE);
    }

    #[test]
    fn some_of_the_sun_gets_through_the_roof() {
        let roof = roof();
        let much = roof.iter().map(|v| f32::from(*v)).sum::<f32>() / roof.len() as f32 / 255.0;
        assert!((0.35..0.70).contains(&much), "{much}");
    }
}
