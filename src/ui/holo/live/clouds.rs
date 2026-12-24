//! What clouds are carved out of: a block of noise that goes on in every
//! direction. Each point has billows, frayed edges, and two that are only
//! soft, for all that lies in drifts: every one from 0 to 1, a half amid.

use super::shape::{mix, Dice};

pub(super) const SIDE: usize = 64;

/// The points one kind of noise hangs from, `cells` a side.
struct Lattice {
    cells: usize,
    values: Vec<[f32; 3]>,
}

impl Lattice {
    fn new(cells: usize, seed: u32) -> Self {
        let mut dice = Dice::new(seed);
        for _ in 0..8 {
            dice.roll();
        }
        Self { cells, values: (0..cells.pow(3)).map(|_| [dice.roll(), dice.roll(), dice.roll()]).collect() }
    }

    fn at(&self, i: i32, j: i32, k: i32) -> [f32; 3] {
        let n = self.cells as i32;
        let (i, j, k) = (i.rem_euclid(n), j.rem_euclid(n), k.rem_euclid(n));
        self.values[((k * n + j) * n + i) as usize]
    }

    /// Gradient noise at a place 0..1 a side, about -1 to 1.
    fn swell(&self, p: [f32; 3]) -> f32 {
        let p = p.map(|c| c * self.cells as f32);
        let cell = p.map(|c| c.floor() as i32);
        let f = p.map(|c| c - c.floor());
        let e = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
        let corner = |a: usize, b: usize, c: usize| {
            let g = self.at(cell[0] + a as i32, cell[1] + b as i32, cell[2] + c as i32);
            let off = [f[0] - a as f32, f[1] - b as f32, f[2] - c as f32];
            (0..3).map(|i| (g[i] * 2.0 - 1.0) * off[i]).sum::<f32>()
        };
        let line = |b, c| mix(corner(0, b, c), corner(1, b, c), e[0]);
        let plane = |c| mix(line(0, c), line(1, c), e[1]);
        1.5 * mix(plane(0), plane(1), e[2])
    }

    /// 1 at the points of the lattice, less with the way to the nearest.
    fn puffs(&self, p: [f32; 3]) -> f32 {
        let p = p.map(|c| c * self.cells as f32);
        let cell = p.map(|c| c.floor() as i32);
        let f = p.map(|c| c - c.floor());
        let mut near = 4.0_f32;
        for k in -1..=1 {
            for j in -1..=1 {
                for i in -1..=1 {
                    let g = self.at(cell[0] + i, cell[1] + j, cell[2] + k);
                    let off = [i as f32 + g[0] - f[0], j as f32 + g[1] - f[1], k as f32 + g[2] - f[2]];
                    near = near.min(off.iter().map(|o| o * o).sum());
                }
            }
        }
        1.0 - near.sqrt().min(1.0)
    }
}

/// The kinds of noise in one point of the block.
const KINDS: usize = 4;

/// The block, four bytes a point.
pub(super) fn block() -> Vec<u8> {
    let swells = [3, 6, 12, 24].map(|n| Lattice::new(n, n as u32));
    let others = [2, 4, 8, 16].map(|n| Lattice::new(n, 40 + n as u32));
    let puffs = [5, 10, 20, 30].map(|n| Lattice::new(n, 90 + n as u32));
    let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 8);
    let slab = SIDE.div_ceil(workers);
    let mut points = vec![[0.0_f32; KINDS]; SIDE.pow(3)];
    std::thread::scope(|s| {
        for (w, part) in points.chunks_mut(slab * SIDE * SIDE).enumerate() {
            let (swells, others, puffs) = (&swells, &others, &puffs);
            s.spawn(move || {
                for (n, point) in part.iter_mut().enumerate() {
                    let n = n + w * slab * SIDE * SIDE;
                    let at = [n % SIDE, n / SIDE % SIDE, n / SIDE / SIDE].map(|c| (c as f32 + 0.5) / SIDE as f32);
                    let soft = |of: &[Lattice; 4]| of.iter().zip([0.53, 0.27, 0.13, 0.07]).map(|(l, part)| part * l.swell(at)).sum::<f32>();
                    let [a, b, c, d] = [0, 1, 2, 3].map(|i| puffs[i].puffs(at));
                    let swell = soft(swells);
                    *point = [
                        0.55 * swell + 0.60 * a + 0.28 * b + 0.12 * c,
                        0.50 * b + 0.32 * c + 0.18 * d,
                        swell,
                        soft(others),
                    ];
                }
            });
        }
    });
    let mut out = vec![0; KINDS * points.len()];
    for kind in 0..KINDS {
        let (low, high) = most_of(points.iter().map(|p| p[kind]));
        for (n, point) in points.iter().enumerate() {
            out[KINDS * n + kind] = ((point[kind] - low) / (high - low) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Between which two values all lie but a few on either side.
fn most_of(values: impl Iterator<Item = f32>) -> (f32, f32) {
    let mut sorted: Vec<f32> = values.step_by(7).collect();
    sorted.sort_by(f32::total_cmp);
    let few = sorted.len() / 100;
    (sorted[few], sorted[sorted.len() - 1 - few])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_goes_on_in_every_direction() {
        let block = block();
        assert_eq!(block.len(), KINDS * SIDE.pow(3));
        let at = |x: usize, y: usize, z: usize, kind: usize| i32::from(block[KINDS * ((z * SIDE + y) * SIDE + x) + kind]);
        for kind in 0..KINDS {
            // Over the edge no point differs more from the next than inside.
            let step = |a: usize, b: usize| {
                (0..SIDE * SIDE).map(|n| (at(a, n % SIDE, n / SIDE, kind) - at(b, n % SIDE, n / SIDE, kind)).abs()).sum::<i32>()
            };
            let inside = (0..SIDE - 1).map(|x| step(x, x + 1)).max().unwrap();
            assert!(step(SIDE - 1, 0) <= inside * 5 / 4, "{kind}");
            let middle = block.iter().skip(kind).step_by(KINDS).map(|b| f32::from(*b)).sum::<f32>() / SIDE.pow(3) as f32;
            assert!((90.0..165.0).contains(&middle), "{kind} {middle}");
        }
    }
}
