//! How the snow lies in the winter wood: over the banks of a creek that
//! is not quite frozen, in wells about the trees, trodden where someone
//! walked, and pitted where it fell from the boughs.

use super::super::shape::{faces, on, rough, step, Dice, Shape};
use super::feet::Foot;
use super::kinds::{what, GROUND, ICE};

/// Toward the sun, as in air.glsl.
pub(in super::super) const SUN: [f32; 3] = [0.4080, 0.8790, 0.2470];

/// Where the trail runs.
pub(in super::super) fn trail(y: f32) -> f32 {
    0.55 + 1.25 * (y * 0.115 + 0.2).sin() + 0.8 * (y * 0.053).sin()
}

/// Where the creek runs, whose water is at 0, and how wide half of it is.
pub(in super::super) fn creek(y: f32) -> f32 {
    -1.30 - 0.55 * (y * 0.42 + 0.5).sin() - 0.011 * y * y
}

pub(in super::super) fn half(y: f32) -> f32 {
    0.50 + 0.16 * (y * 0.83 + 1.0).sin() + 0.10 * (y * 1.9).sin() + 0.012 * y
}

/// How far a place is from the water's edge: less than nothing in it.
pub(in super::super) fn ashore(x: f32, y: f32) -> f32 {
    // It winds, so the way straight across is longer than the shortest.
    let lean = (creek(y + 0.1) - creek(y - 0.1)) / 0.2;
    ((x - creek(y)).abs() - half(y)) / (1.0 + lean * lean).sqrt() + 0.10 * rough(x * 1.7, y * 1.7, 41, 3, 0.5)
}

/// How high the snow lies, but for what trod on it.
pub(in super::super) fn ground(x: f32, y: f32) -> f32 {
    let off = (x - trail(y)).abs();
    let wide = 0.62 + 0.62 * step(0.8, 8.5, off) + 0.012 * y + 0.44 * rough(x * 0.15, y * 0.15, 3, 3, 0.45) * step(0.0, 5.0, off + 1.5);
    // What the wind made of it: long low swells, and drifts across those.
    let snow = wide + 0.085 * rough(x * 0.62, y * 0.62, 8, 3, 0.5) + 0.020 * rough(x * 1.3 + y * 0.6, y * 3.1 - x * 1.4, 12, 2, 0.5);
    let to = ashore(x, y);
    if to > 2.2 {
        return snow;
    }
    let bed = -0.16 - 0.16 * step(0.0, -0.5, to) + 0.06 * rough(x * 2.3, y * 2.3, 71, 3, 0.55);
    // It bulges out over the edge before it goes down.
    let rises = step(-0.10, 0.30, to).sqrt() * (0.42 + 0.58 * step(0.2, 1.9, to));
    bed + (snow - bed) * rises + 0.05 * (-((to - 0.42) / 0.22).powi(2)).exp()
}

/// What a walker left at a place: how far the snow is pressed in there, or
/// thrown up beside it.
pub(in super::super) fn trod(x: f32, y: f32) -> f32 {
    const STRIDE: f32 = 0.66;
    let near = (y / STRIDE).floor();
    let mut deep = 0.0_f32;
    for n in [near - 1.0, near, near + 1.0] {
        let mut dice = Dice::new((n as i32 + 900) as u32);
        let side = if (n as i32).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
        let mid = (n + 0.5) * STRIDE + dice.about(0.05);
        let (dx, dy) = (x - trail(mid) - side * 0.13 - dice.about(0.03), y - mid);
        let (s, c) = (side * 0.12 + dice.about(0.1)).sin_cos();
        let (dx, dy) = (dx * c - dy * s, dx * s + dy * c);
        // Narrower at the heel, and dragged on its way out.
        let wide = 0.074 + 0.022 * step(-0.12, 0.12, dy);
        let d = (dx / wide).hypot(dy / 0.175) + 0.16 * rough(x * 9.0, y * 9.0, 5, 3, 0.55);
        deep = deep.min(-0.150 * step(1.16, 0.66, d) * (0.85 + 0.25 * step(0.1, -0.15, dy)));
        let drag = (dx / 0.055).hypot((dy - 0.27) / 0.17);
        deep = deep.min(-0.040 * step(1.2, 0.3, drag));
        if deep > -0.01 {
            // Crumbs of the crust it broke lie around.
            deep += (0.020 + 0.022 * rough(x * 21.0, y * 21.0, 9, 2, 0.6)) * (-((d - 1.38) / 0.24).powi(2)).exp();
        }
    }
    deep
}

/// Where a hare went, from the trees on the right down to the creek: four
/// feet at a time, the long ones ahead.
pub(in super::super) fn hopped(x: f32, y: f32) -> f32 {
    const LEAP: f32 = 0.86;
    let (from, way) = ([5.4_f32, 7.1_f32], [-0.948_f32, -0.318_f32]);
    let (dx, dy) = (x - from[0], y - from[1]);
    let (on, off) = (dx * way[0] + dy * way[1], dx * way[1] - dy * way[0]);
    if !(-0.4..6.6).contains(&on) || off.abs() > 0.75 {
        return 0.0;
    }
    let mut deep = 0.0_f32;
    let near = (on / LEAP).floor();
    for n in [near - 1.0, near, near + 1.0] {
        let mut dice = Dice::new((n as i32 + 300) as u32);
        let (mid, bend) = ((n + 0.5) * LEAP + dice.about(0.05), 0.22 * (n * 0.8).sin());
        for (a, b, long, wide) in [(-0.10, 0.02, 0.030, 0.022), (-0.02, -0.02, 0.030, 0.022), (0.14, 0.055, 0.062, 0.026), (0.15, -0.055, 0.062, 0.026)] {
            let d = ((on - mid - a - dice.about(0.01)) / long).hypot((off - bend - b) / wide);
            deep = deep.min(-0.055 * step(1.25, 0.55, d));
        }
    }
    deep
}

/// Pits where lumps came down from the boughs, each with what made it still
/// lying there.
pub(in super::super) struct Pits(Vec<[f32; 4]>);

impl Pits {
    pub(in super::super) fn under(crowns: &[(f32, f32, f32)]) -> Self {
        let mut dice = Dice::new(5150);
        let mut all = Vec::new();
        for (x, y, r) in crowns.iter().filter(|c| c.1 < 24.0) {
            for _ in 0..(14.0 + 16.0 * r) as usize {
                let (a, out) = (dice.roll() * std::f32::consts::TAU, r * (0.55 + 0.75 * dice.roll()));
                let (px, py) = (x + out * a.cos(), y + out * a.sin());
                if ashore(px, py) > 0.45 {
                    let size = dice.between(0.025, 0.10) * (0.6 + 0.6 * dice.roll());
                    all.push([px, py, size, dice.between(0.25, 0.75) * size]);
                }
            }
        }
        all.sort_by(|a, b| a[1].total_cmp(&b[1]));
        Self(all)
    }

    /// Those that can reach a row at `y`.
    fn row(&self, y: f32) -> &[[f32; 4]] {
        let from = self.0.partition_point(|p| p[1] < y - 0.22);
        &self.0[from..self.0.partition_point(|p| p[1] < y + 0.22)]
    }

    fn at(row: &[[f32; 4]], x: f32, y: f32) -> f32 {
        let mut sum = 0.0;
        for [px, py, size, deep] in row {
            let d = (x - px).hypot(y - py) / size;
            if d < 2.0 {
                sum += deep * (0.75 * step(0.55, 0.0, d) - step(1.25, 0.70, d) + 0.32 * (-((d - 1.35) / 0.25).powi(2)).exp());
            }
        }
        sum
    }
}

/// How deep the snow is hollowed about what stands in it, and how open to the
/// sky it lies there.
fn well(crowns: &[(f32, f32, f32)], x: f32, y: f32) -> (f32, f32) {
    let (mut open, mut low) = (1.0_f32, 0.0_f32);
    for (a, b, r) in crowns {
        let d = (x - a).hypot(y - b) / r;
        open *= 1.0 - 0.62 * step(1.15, 0.25, d);
        low = low.max(0.22 * r.min(1.4) * step(0.95, 0.15, d));
    }
    (open, low)
}

/// How far the land reaches, and where it starts before the eye.
const FAR: f32 = 120.0;
const FIRST: f32 = 1.5;

/// The snow with all that fell, trod and grew there.
pub(in super::super) struct Snow<'a> {
    crowns: &'a [(f32, f32, f32)],
    pub(super) feet: &'a [Foot],
    pits: Pits,
}

impl<'a> Snow<'a> {
    /// `pitted`, if its points are close enough together for the pits.
    pub(in super::super) fn new(crowns: &'a [(f32, f32, f32)], feet: &'a [Foot], pitted: bool) -> Self {
        Self { crowns, feet, pits: Pits::under(if pitted { crowns } else { &[] }) }
    }

    /// How high it lies, but for the banks in feet.rs.
    pub(in super::super) fn lies(&self, x: f32, y: f32) -> f32 {
        lies(self.crowns, self.pits.row(y), x, y)
    }

    /// How much of the sky it sees there.
    pub(super) fn open(&self, x: f32, y: f32) -> f32 {
        well(self.crowns, x, y).0
    }

    /// All of it, with the bed of the creek, of so many points across and
    /// along. They are the closer together the nearer they are.
    pub(in super::super) fn sheet(&self, (across, along): (usize, usize)) -> Shape {
        let rows: Vec<usize> = (0..along).collect();
        let row = |j: usize| -> Vec<([f32; 3], [f32; 3], [f32; 4])> {
            // More than half of the rows where the treads are close to the eye, or
            // their walls would come out as combs.
            let y = FIRST * (FAR / FIRST).powf(on(&[(0.0, 0.0), (0.10, 0.17), (0.66, 0.49), (1.0, 1.0)], j as f32 / (along - 1) as f32));
            let near: Vec<_> = self.crowns.iter().filter(|c| (c.1 - y).abs() < c.2 * 1.6).copied().collect();
            let feet: Vec<_> = self.feet.iter().map(|f| (f, f.around())).filter(|(_, c)| (c.1 - y).abs() < c.2).collect();
            let pits = self.pits.row(y);
            let mid = 0.5 * (trail(y) + creek(y)) * step(60.0, 20.0, y);
            let fine = (y * 0.0022).max(0.007);
            (0..across)
                .map(|i| {
                    let s = i as f32 / (across - 1) as f32 * 2.0 - 1.0;
                    let x = mid + (4.5 + 1.15 * y) * (0.30 * s + 0.70 * s * s * s);
                    let (open, _) = well(&near, x, y);
                    let tread = if y < 34.0 && (x - trail(y)).abs() < 0.7 { trod(x, y) } else { 0.0 } + hopped(x, y);
                    let under = feet.iter().filter(|(_, c)| (c.0 - x).hypot(c.1 - y) < c.2).map(|(f, _)| f.sinks(x, y)).fold(0.0, f32::max);
                    let at = [x, y, lies(&near, pits, x, y) - under];
                    (at, faces(|x, y| lies(&near, pits, x, y), x, y, fine), [what(GROUND, open), (-tread / 0.15).clamp(0.0, 1.0), ashore(x, y).clamp(-1.0, 3.0), 0.0])
                })
                .collect()
        };
        let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 12);
        let parts: Vec<Vec<_>> = std::thread::scope(|s| {
            let row = &row;
            let hands: Vec<_> = rows.chunks(along.div_ceil(workers)).map(|some| s.spawn(move || some.iter().flat_map(|j| row(*j)).collect())).collect();
            hands.into_iter().map(|h| h.join().expect("part of the land")).collect()
        });
        let mut next = parts.into_iter().flatten();
        Shape::sheet(across, along, |_, _| next.next().expect("a point for each"))
    }
}

/// How high the snow lies by these trees and with these pits.
fn lies(crowns: &[(f32, f32, f32)], pits: &[[f32; 4]], x: f32, y: f32) -> f32 {
    let mut z = ground(x, y) - well(crowns, x, y).1 * step(0.3, 1.2, ashore(x, y));
    if y < 26.0 {
        if (x - trail(y)).abs() < 0.7 {
            z += trod(x, y);
        }
        z += Pits::at(pits, x, y) + hopped(x, y);
    }
    z
}

/// Shelves of ice along both banks, thin and ragged toward the water.
pub(in super::super) fn ice() -> Shape {
    let mut all = Shape::default();
    for side in [-1.0_f32, 1.0] {
        let shelf = Shape::sheet(14, 420, |s, t| {
            let y = 2.0 + 30.0 * t.powf(1.6);
            let wide = 0.05 + 0.34 * step(0.30, 0.75, 0.5 + 0.5 * rough(y * 0.9, 3.0 * side, 91, 3, 0.55)) + 0.07 * rough(y * 5.0, side, 93, 3, 0.6);
            let edge = creek(y) + side * (half(y) + 0.32 - s * (0.32 + wide.max(0.0)));
            // Thinner to its edge, and a little lower there.
            let z = 0.012 + 0.016 * (1.0 - s) + 0.004 * rough(edge * 6.0, y * 6.0, 95, 2, 0.5);
            ([edge, y, z], [0.0, 0.0, 1.0], [what(ICE, 1.0), s, (wide * 2.0).clamp(0.0, 1.0), y])
        });
        all.put(&shelf, [0.0; 3], 0.0, 1.0);
    }
    all.smooth_from(0, 0);
    // The one that runs the other way round has its back up.
    for p in all.points.as_chunks_mut::<{ super::super::shape::POINT }>().0 {
        if p[5] < 0.0 {
            (p[3], p[4], p[5]) = (-p[3], -p[4], -p[5]);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_creek_lies_under_its_water() {
        for j in 0..160 {
            let y = 2.0 + j as f32 * 0.3;
            for i in 0..200 {
                let x = (i as f32 - 100.0) * 0.012 * (y + 3.0);
                let (z, to) = (ground(x, y), ashore(x, y));
                assert!(to < 0.35 || z > 0.10, "{x} {y}: {z}, {to} ashore");
                assert!(to > -0.12 || z < -0.02, "{x} {y}: {z}, {to} ashore");
            }
        }
    }

    #[test]
    fn a_walker_pressed_the_snow_in() {
        let deepest = (0..400).map(|n| (0..40).map(|k| trod(trail(3.0 + n as f32 * 0.01) - 0.4 + k as f32 * 0.02, 3.0 + n as f32 * 0.01)).fold(0.0, f32::min)).fold(0.0, f32::min);
        assert!((-0.20..-0.10).contains(&deepest), "{deepest}");
        assert!(trod(trail(9.0) + 2.0, 9.0).abs() < 1e-3);
    }

    #[test]
    fn the_trail_keeps_clear_of_the_creek() {
        assert!((0..300).map(|n| 1.0 + n as f32 * 0.1).all(|y| ashore(trail(y), y) > 0.6));
    }

    #[test]
    fn it_is_whole() {
        let land = Snow::new(&[(3.0, 9.0, 1.5)], &[], true).sheet((90, 106));
        assert!(land.points.iter().all(|v| v.is_finite()));
        assert!(ice().points.iter().all(|v| v.is_finite()));
    }
}
