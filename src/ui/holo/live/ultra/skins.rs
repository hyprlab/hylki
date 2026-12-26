//! The grain of things that is finer than their shapes: cups of polyps, the
//! pores of sponges, worn rock and sand, each a sheet that goes on at its
//! edges. And the furrows of brain corals, which are in their shape.

use std::f32::consts::TAU;

use super::super::shape::{step, V3};

/// Points of a sheet, a side.
pub(in super::super) const SIDE: usize = 512;

fn hashed(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 13)).wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_215.0
}

/// Round again, for one that is less than `cells` out on either side.
fn again(i: i32, cells: i32) -> i32 {
    if i < 0 {
        i + cells
    } else if i >= cells {
        i - cells
    } else {
        i
    }
}

/// Soft noise, 0 to 1, that repeats after so many cells each way; `u` and `v`
/// go once round from 0 to 1.
pub(in super::super) fn noise(u: f32, v: f32, (wide, high): (i32, i32), seed: u32) -> f32 {
    let (x, y) = (u * wide as f32, v * high as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (s, t) = (ease(x - x.floor()), ease(y - y.floor()));
    let at = |a: i32, b: i32| hashed(again(i + a, wide), again(j + b, high), seed);
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * s, at(0, 1) + (at(1, 1) - at(0, 1)) * s);
    a + (b - a) * t
}

pub(in super::super) fn rough(u: f32, v: f32, cells: i32, octaves: i32, seed: u32) -> f32 {
    let (mut sum, mut all, mut part) = (0.0, 0.0, 1.0);
    for o in 0..octaves {
        sum += part * noise(u, v, (cells << o, cells << o), seed + o as u32);
        all += part;
        part *= 0.55;
    }
    sum / all
}

/// The nearest of the middles strewn about, one a cell: the way there in
/// cells, how far the next one is, and a number of its own.
pub(in super::super) fn nearest(u: f32, v: f32, cells: i32, loose: f32, seed: u32) -> ([f32; 2], f32, f32) {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let mut best = ([0.0; 2], 9.0, 9.0, 0.0);
    for b in -1..=1 {
        // Rows are pushed aside by turns, so one from farther off can be near.
        for a in -2..=2 {
            let (p, q) = (again(i + a, cells), again(j + b, cells));
            let mid = |c: u32| 0.5 + loose * (hashed(p, q, seed + c) - 0.5);
            let shift = if q % 2 == 0 { 0.25 } else { -0.25 };
            let d = [x - (i + a) as f32 - mid(0) - shift, y - (j + b) as f32 - mid(1)];
            let far = d[0].hypot(d[1]);
            if far < best.1 {
                best = (d, far, best.1, hashed(p, q, seed + 2));
            } else {
                best.2 = best.2.min(far);
            }
        }
    }
    (best.0, best.2, best.3)
}

/// Cups side by side: a raised rim, ribs that run in from it like the rays of
/// a star, and a knob amid.
fn cups(u: f32, v: f32) -> (f32, f32) {
    let (d, next, own) = nearest(u, v, 20, 0.42, 3);
    let far = d[0].hypot(d[1]) / (0.86 + 0.28 * own);
    let rim = (-((far - 0.36) / 0.085).powi(2)).exp();
    let ribs = 0.5 + 0.5 * (d[1].atan2(d[0]) * 12.0 + 6.0 * own).cos();
    let hollow = 1.0 - step(0.06, 0.30, far);
    let between = step(0.0, 0.22, next - d[0].hypot(d[1]));
    let high = 0.30 + 0.60 * rim - 0.18 * hollow + 0.14 * ribs * step(0.08, 0.2, far) * step(0.52, 0.34, far) + 0.16 * (1.0 - step(0.0, 0.07, far)) - 0.14 * (1.0 - between);
    (high + 0.10 * (rough(u, v, 48, 2, 91) - 0.5), own)
}

/// Holes of all sizes between threads.
fn pores(u: f32, v: f32) -> (f32, f32) {
    let mut high: f32 = 0.78 + 0.30 * (rough(u, v, 14, 4, 7) - 0.5);
    let mut own = 0.0;
    for (cells, wide, deep, seed) in [(9, 0.30, 0.75, 11), (17, 0.32, 0.55, 23), (39, 0.30, 0.35, 37)] {
        let (d, _, mine) = nearest(u, v, cells, 0.8, seed);
        let r = wide * (0.45 + 0.75 * mine);
        let hole = 1.0 - step(r * 0.55, r, d[0].hypot(d[1]));
        // Some places have none.
        high -= deep * hole * step(0.30, 0.45, mine);
        own = mine;
    }
    (high, own)
}

/// Worn limestone, bored through, with crusts that end in a step.
pub(in super::super) fn stone(u: f32, v: f32) -> (f32, f32) {
    let ridge = |cells, seed| 1.0 - (2.0 * rough(u, v, cells, 3, seed) - 1.0).abs() * 1.6;
    let mut high = 0.42 * rough(u, v, 5, 5, 51) + 0.30 * ridge(9, 57) + 0.22 * rough(u, v, 34, 3, 63);
    for (cells, seed) in [(13, 71), (31, 77)] {
        let (d, _, own) = nearest(u, v, cells, 0.9, seed);
        let r = 0.10 + 0.26 * own * own;
        high -= (0.42 - 0.006 * cells as f32) * (1.0 - step(r * 0.45, r, d[0].hypot(d[1]))) * step(0.35, 0.5, own);
    }
    let crust = step(0.54, 0.57, rough(u, v, 7, 4, 83));
    (high + 0.10 * crust, crust)
}

/// Grains, and now and then a bit of something larger.
pub(in super::super) fn grain(u: f32, v: f32) -> (f32, f32) {
    let (d, next, own) = nearest(u, v, 96, 0.9, 101);
    let one = d[0].hypot(d[1]);
    let (e, _, bit) = nearest(u, v, 21, 0.9, 113);
    let turn = bit * TAU * 3.0;
    let (s, c) = turn.sin_cos();
    let flake = [(e[0] * c - e[1] * s) * 2.6, (e[0] * s + e[1] * c) * 5.0 * (0.6 + bit)];
    let large = 1.0 - step(0.55, 0.85, flake[0].hypot(flake[1]));
    let lies = step(0.60, 0.62, (bit * 17.0).fract());
    let high = 0.25 + 0.30 * step(0.0, 0.5, next - one) * (0.5 + own) + 0.18 * rough(u, v, 24, 3, 131);
    (high + 0.32 * large * lies, if large * lies > 0.5 { (bit * 31.0).fract() } else { 0.25 + 0.5 * own })
}

/// All of them, one after the other as the shader numbers them: how high,
/// how that leans both ways, and which patch.
pub(super) fn sheets() -> Vec<u8> {
    let kinds: [(fn(f32, f32) -> (f32, f32), f32); 4] = [(cups, 7.0), (pores, 6.0), (stone, 7.0), (grain, 4.5)];
    let made: Vec<Vec<u8>> = std::thread::scope(|s| {
        let jobs: Vec<_> = kinds.into_iter().map(|(of, steep)| s.spawn(move || sheet(of, steep))).collect();
        jobs.into_iter().map(|j| j.join().expect("a skin")).collect()
    });
    made.concat()
}

pub(in super::super) fn sheet(of: fn(f32, f32) -> (f32, f32), steep: f32) -> Vec<u8> {
    let at = |i: usize| (i as f32 + 0.5) / SIDE as f32;
    let mut all = vec![(0.0, 0.0); SIDE * SIDE];
    std::thread::scope(|s| {
        let rows = SIDE / 8;
        for (n, some) in all.chunks_mut(rows * SIDE).enumerate() {
            s.spawn(move || {
                for (k, v) in some.iter_mut().enumerate() {
                    *v = of(at(k % SIDE), at(n * rows + k / SIDE));
                }
            });
        }
    });
    let high = |x: usize, y: usize| all[y % SIDE * SIDE + x % SIDE].0;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut bytes = Vec::with_capacity(4 * all.len());
    for (n, (h, own)) in all.iter().enumerate() {
        let (x, y) = (n % SIDE, n / SIDE);
        let (dx, dy) = (high(x + 1, y) - high(x + SIDE - 1, y), high(x, y + 1) - high(x, y + SIDE - 1));
        bytes.extend([byte(*h), byte(0.5 + 0.5 * steep * dx * 0.5), byte(0.5 + 0.5 * steep * dy * 0.5), byte(*own)]);
    }
    bytes
}

/// A block of walls that wind about each other, as they grow where each holds
/// off the next: high and low, -1 to 1. It goes on in every direction.
pub(super) struct Furrows(Vec<f32>);

const BLOCK: usize = 72;
/// From one wall to the next, in points.
const APART: f32 = 8.5;

impl Furrows {
    /// They take a while, and both makes of the brain coral have the same.
    pub(super) fn get() -> &'static Self {
        static ONE: std::sync::OnceLock<Furrows> = std::sync::OnceLock::new();
        ONE.get_or_init(Self::new)
    }

    fn new() -> Self {
        let cells = BLOCK * BLOCK * BLOCK;
        let mut now: Vec<f32> = (0..cells).map(|n| hashed(n as i32, (n / 977) as i32, 5) - 0.5).collect();
        for _ in 0..14 {
            // Near by like grows like, a little farther off it does not.
            let near = blurred(&now, APART * 0.17);
            let wide = blurred(&near, APART * 0.27);
            for (v, (a, b)) in now.iter_mut().zip(near.iter().zip(&wide)) {
                *v = ((a - b) * 9.0).clamp(-1.0, 1.0);
            }
        }
        Self(blurred(&now, 0.8))
    }

    /// At a place where one wall is about 1 from the next.
    pub(super) fn at(&self, p: V3) -> f32 {
        let q = p.map(|c| c * APART);
        let low = q.map(|c| c.floor());
        let part = [0, 1, 2].map(|c| q[c] - low[c]);
        let mut sum = 0.0;
        for n in 0..8 {
            let on = [n & 1, n >> 1 & 1, n >> 2];
            let i = [0, 1, 2].map(|c| (low[c] as i32 + on[c]).rem_euclid(BLOCK as i32) as usize);
            let w: f32 = (0..3).map(|c| if on[c] == 1 { part[c] } else { 1.0 - part[c] }).product();
            sum += w * self.0[(i[2] * BLOCK + i[1]) * BLOCK + i[0]];
        }
        sum
    }
}

fn blurred(from: &[f32], wide: f32) -> Vec<f32> {
    let reach = (wide * 2.6).ceil() as usize;
    let parts: Vec<f32> = (0..=reach).map(|i| (-0.5 * (i as f32 / wide).powi(2)).exp()).collect();
    let all = parts[0] + 2.0 * parts[1..].iter().sum::<f32>();
    let mut now = from.to_vec();
    for along in [1, BLOCK, BLOCK * BLOCK] {
        let was = now;
        now = vec![0.0; was.len()];
        std::thread::scope(|s| {
            let (was, parts) = (&was, &parts);
            let each = BLOCK * BLOCK * 12;
            for (n, some) in now.chunks_mut(each).enumerate() {
                s.spawn(move || {
                    // A row at a time, which is what makes it quick.
                    for (k, row) in some.chunks_mut(BLOCK).enumerate() {
                        let first = n * each + k * BLOCK;
                        blur_row(was, first, along, parts, row);
                        row.iter_mut().for_each(|v| *v /= all);
                    }
                });
            }
        });
    }
    now
}

/// The row of the block that begins at `first`, each point with those `along`
/// from it to both sides.
fn blur_row(was: &[f32], first: usize, along: usize, parts: &[f32], row: &mut [f32]) {
    let here = &was[first..first + BLOCK];
    for (v, a) in row.iter_mut().zip(here) {
        *v = parts[0] * a;
    }
    if along == 1 {
        let round: Vec<f32> = [here, here, here].concat();
        for (off, part) in parts.iter().enumerate().skip(1) {
            for (v, (a, b)) in row.iter_mut().zip(round[BLOCK + off..].iter().zip(&round[BLOCK - off..])) {
                *v += part * (a + b);
            }
        }
        return;
    }
    let at = first / along % BLOCK;
    let base = first - at * along;
    for (off, part) in parts.iter().enumerate().skip(1) {
        let (on, back) = (base + (at + off) % BLOCK * along, base + (at + BLOCK - off) % BLOCK * along);
        for (v, (a, b)) in row.iter_mut().zip(was[on..on + BLOCK].iter().zip(&was[back..back + BLOCK])) {
            *v += part * (a + b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blur_goes_round_the_block_alike_in_every_direction() {
        // One point near a corner: what it leaves behind is the same along
        // each axis, on both sides and over the edges.
        let mut one = vec![0.0; BLOCK * BLOCK * BLOCK];
        let at = |x: usize, y: usize, z: usize| (z % BLOCK * BLOCK + y % BLOCK) * BLOCK + x % BLOCK;
        one[at(1, 1, 1)] = 1.0;
        let soft = blurred(&one, 1.4);
        assert!((soft.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        for off in 0..5 {
            let there = soft[at(1 + off, 1, 1)];
            for other in [at(1, 1 + off, 1), at(1, 1, 1 + off), at(1 + BLOCK - off, 1, 1), at(1, 1 + BLOCK - off, 1), at(1, 1, 1 + BLOCK - off)] {
                assert!((soft[other] - there).abs() < 1e-6, "{off}");
            }
        }
    }

    #[test]
    fn a_skin_has_no_seam() {
        for (of, _) in [(cups as fn(f32, f32) -> (f32, f32), 0), (pores, 0), (stone, 0), (grain, 0)] {
            for k in 0..40 {
                let t = k as f32 / 40.0;
                assert!((of(0.0, t).0 - of(0.999_99, t).0).abs() < 0.05 && (of(t, 0.0).0 - of(t, 0.999_99).0).abs() < 0.05);
            }
        }
        let all = sheets();
        assert_eq!(all.len(), 4 * 4 * SIDE * SIDE);
        // And is neither flat nor cut off.
        for one in all.chunks(4 * SIDE * SIDE) {
            let ends = one.as_chunks::<4>().0.iter().filter(|p| p[0] == 0 || p[0] == 255).count();
            assert!(ends < SIDE * SIDE / 12, "{ends}");
        }
    }

    #[test]
    fn furrows_are_half_walls_and_half_valleys() {
        let furrows = Furrows::new();
        let all = 20_000;
        let mut dice = super::super::super::shape::Dice::new(4);
        let high = (0..all).filter(|_| furrows.at([dice.roll() * 9.0, dice.roll() * 9.0, dice.roll() * 9.0]) > 0.0).count();
        assert!((all * 2 / 5..all * 3 / 5).contains(&high), "{high}");
    }
}
