//! The grain of things in the winter wood that is finer than their shapes,
//! each a sheet that goes on at its edges.

use super::super::shape::step;
use super::super::ultra::skins::{grain, nearest, noise, rough, sheet, stone};

/// Snow from close by: flakes that lie on each other every way, crumbs that
/// fell from above, and small hollows.
fn powder(u: f32, v: f32) -> (f32, f32) {
    let mut high = 0.40 * rough(u, v, 26, 4, 5) + 0.20 * rough(u, v, 7, 2, 15);
    let mut own = 0.0;
    for (cells, much, seed) in [(17, 0.42, 31), (41, 0.26, 41), (90, 0.20, 51)] {
        let (d, _, mine) = nearest(u, v, cells, 0.95, seed);
        let r = 0.16 + 0.34 * mine;
        let lump = 1.0 - step(r * 0.2, r, d[0].hypot(d[1]) * (1.0 + 0.5 * (rough(u, v, 60, 2, seed) - 0.5)));
        high += much * lump * step(0.45, 0.60, (mine * 7.0).fract());
        own = mine;
    }
    (high, own)
}

/// A pine's bark: plates in layers like a map, one flaked off over the next.
fn plates(u: f32, v: f32) -> (f32, f32) {
    let layer = |cells: i32, seed: u32| {
        let field = 0.6 * noise(u, v, (cells, cells / 3), seed) + 0.4 * rough(u, v, cells * 2, 3, seed + 3);
        field
    };
    let (mut high, mut edge) = (0.0, 0.0_f32);
    for (n, (cells, seed)) in [(9, 3), (12, 13), (15, 23), (18, 33)].into_iter().enumerate() {
        let f = layer(cells, seed);
        let up = step(0.50, 0.525, f);
        high += 0.17 * up;
        edge = edge.max((1.0 - step(0.0, 0.05, (f - 0.50).abs())) * (1.0 - 0.15 * n as f32));
    }
    let fine = rough(u, v, 44, 3, 63);
    (0.16 + high + 0.14 * fine - 0.12 * edge, edge)
}

/// Birch bark: paper in strips that go round it, with short dark lines
/// across, torn and curled where it splits.
fn paper(u: f32, v: f32) -> (f32, f32) {
    let around = |wide: i32, high: i32, seed: u32| noise(u, v, (wide, high), seed);
    let strips = 0.55 * around(3, 34, 5) + 0.45 * around(6, 90, 7);
    let mut line = 0.0_f32;
    for (wide, high, seed, least) in [(9, 46, 21, 0.70), (15, 80, 23, 0.76), (5, 28, 25, 0.80)] {
        line = line.max(step(least, least + 0.05, around(wide, high, seed)));
    }
    let curl = step(0.62, 0.66, around(4, 13, 41)) - step(0.66, 0.74, around(4, 13, 41));
    (0.40 + 0.35 * (strips - 0.5) - 0.30 * line + 0.35 * curl, line)
}

/// A spruce's bark: small round scales, some with lichen on them.
fn scales(u: f32, v: f32) -> (f32, f32) {
    let mut high = 0.12 + 0.16 * rough(u, v, 30, 3, 5);
    let mut own = 0.0;
    for (cells, up, seed) in [(11, 0.0, 31), (15, 0.14, 41), (20, 0.26, 51)] {
        let (d, _, mine) = nearest(u, v, cells, 0.9, seed);
        let far = d[0].hypot(d[1] * 0.75) / (0.40 + 0.18 * mine);
        if far < 1.0 && (mine * 5.0).fract() > 0.30 {
            high = 0.22 + up + 0.26 * (1.0 - far * far) + 0.10 * d[1];
            own = mine;
        }
    }
    (high, own)
}

/// Ice: old cracks, trapped air, and frost that grew across it like ferns.
fn frozen(u: f32, v: f32) -> (f32, f32) {
    let (d, next, _) = nearest(u, v, 5, 0.9, 3);
    let crack = 1.0 - step(0.0, 0.030, next - d[0].hypot(d[1]));
    let (e, more, own) = nearest(u, v, 14, 0.95, 13);
    let fine = 1.0 - step(0.0, 0.05, more - e[0].hypot(e[1]));
    let a = e[1].atan2(e[0]) * 6.0;
    let fern = (0.5 + 0.5 * a.cos()).powi(3) * (1.0 - step(0.1, 0.6, e[0].hypot(e[1]))) * step(0.4, 0.6, own);
    (0.30 + 0.30 * rough(u, v, 5, 3, 5) + 0.35 * crack + 0.18 * fine + 0.25 * fern, crack.max(0.5 * fern))
}

/// All of them, as coat.frag numbers them.
pub(super) fn sheets() -> Vec<u8> {
    let kinds: [(fn(f32, f32) -> (f32, f32), f32); 7] = [(powder, 5.0), (plates, 7.0), (paper, 5.0), (scales, 6.0), (stone, 7.0), (frozen, 5.0), (grain, 4.5)];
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
    fn every_skin_has_heights_that_are_neither_all_high_nor_all_low() {
        let all = sheets();
        assert_eq!(all.len(), 7 * 4 * SIDE * SIDE);
        for (n, one) in all.chunks(4 * SIDE * SIDE).enumerate() {
            let clipped = one.iter().step_by(4).filter(|h| **h == 0 || **h == 255).count();
            assert!(clipped < SIDE * SIDE / 12, "{n}: {clipped}");
        }
    }
}
