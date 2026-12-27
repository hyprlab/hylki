//! Where everything on the island is: the beach and what stands on it as
//! Medium has them, a second, small island in the lagoon, and the hills
//! across the water.

use std::f32::consts::TAU;

use super::super::beach::{litter, screw, shrub};
use super::super::garden::{Garden, WEDGE};
use super::super::lagoon::{bed, shore, FIELD, FROM};
use super::super::leaves;
use super::super::shape::{faces, ridged, rough, step, Dice, Shape, POINT};
use super::super::stand::{Crowd, Place, Places};
use super::super::colony;
use super::bushes::{grass, grown, runners, Growth};
use super::palms::{self, palm};

/// As kinds.glsl has them.
const SAND: f32 = 23.02;
const HILL: f32 = 24.02;

/// The small island: where, and how far it reaches.
const MOTU: ([f32; 2], [f32; 2]) = ([128.0, 262.0], [30.0, 15.0]);

/// How high the land and the bed lie.
pub(super) fn land(x: f32, y: f32) -> f32 {
    let ([a, b], [wide, long]) = MOTU;
    let (u, v) = ((x - a) / wide, (y - b) / long);
    let off = (u * u + v * v).sqrt() + 0.16 * rough(x * 0.045, y * 0.045, 71, 3, 0.5);
    let sea = bed(x, y);
    sea + (1.7 - sea) * step(1.75, 0.35, off)
}

/// The land as the water looks it up, close enough that its edge shows no
/// corners.
pub(super) const CELLS: usize = 2048;

pub(super) fn heights() -> Vec<f32> {
    let part = |c: usize| (c as f32 + 0.5) / CELLS as f32 * FIELD;
    let mut all = vec![0.0; CELLS * CELLS];
    std::thread::scope(|s| {
        for (n, rows) in all.chunks_mut(CELLS * CELLS / 8).enumerate() {
            s.spawn(move || {
                for (m, z) in rows.iter_mut().enumerate() {
                    *z = land(FROM.0 + part(m % CELLS), FROM.1 + part(n * CELLS / 8 + m / CELLS));
                }
            });
        }
    });
    all
}

/// Closer meshed the nearer it is, and where the water ends.
pub(super) fn sand() -> Shape {
    let mut all = Shape::sheet(460, 420, |s, t| {
        let y = -8.0 + 330.0 * t * (0.10 + 0.90 * t);
        let s = s * 2.0 - 1.0;
        let x = shore(y) + s * (0.10 + 0.90 * s * s) * (190.0 + 0.4 * y);
        ([x, y, bed(x, y)], faces(bed, x, y, 0.25), [SAND, shore(y) - x, 0.0, 0.0])
    });
    let ([a, b], [wide, long]) = MOTU;
    let motu = Shape::sheet(130, 80, |s, t| {
        let (x, y) = (a + (s * 2.0 - 1.0) * 1.9 * wide, b + (t * 2.0 - 1.0) * 1.9 * long);
        // As far inland as it is high.
        let z = land(x, y);
        ([x, y, z], faces(land, x, y, 0.8), [SAND, 7.0 * z, 0.0, 0.0])
    });
    all.put(&motu, [0.0; 3], 0.0, 1.0);
    all
}

/// The water, in rows that get wider as they get smaller to the eye.
pub(super) fn water(lean: bool) -> Shape {
    let (across, along) = if lean { (360, 420) } else { (560, 680) };
    Shape::sheet(across, along, |s, t| {
        let y = 6.0 + 66.0 * t + 190.0 * t.powi(4) + 9000.0 * t.powi(14);
        let x = (s * 2.0 - 1.0) * (14.0 + 1.15 * y);
        let runs = (shore(y + 0.5) - shore(y - 0.5)).clamp(-3.0, 3.0);
        ([x, y, 0.0], [0.0, 0.0, 1.0], [(x - shore(y)) * 0.86, runs, 0.0, 0.0])
    })
}

/// The hills across the water: ridges the rain has cut, under trees.
pub(super) fn hills() -> Shape {
    let mut all = Shape::default();
    for (n, (at, size, high)) in
        [((-640.0, 1300.0), (430.0, 210.0), 126.0), ((-430.0, 2400.0), (640.0, 280.0), 226.0), ((1950.0, 3100.0), (560.0, 260.0), 180.0)].into_iter().enumerate()
    {
        let seed = 60 + 20 * n as u32;
        let rise = |x: f32, y: f32| {
            let (u, v) = ((x - at.0) / size.0, (y - at.1) / size.1);
            let body = (1.0 - u * u - v * v).max(-0.25);
            let crests = ridged(x / 330.0, y / 330.0, seed, 6);
            let gullies = ridged(x / 118.0 + 0.5 * v, y / 190.0, seed + 11, 3);
            let up = high * body * (0.40 + 1.0 * crests) + 26.0 * (gullies - 0.4) * step(0.0, 0.35, body);
            // Down at the water it ends in a low foot, not in a wall.
            up + 7.0 * rough(x / 30.0, y / 30.0, seed + 9, 3, 0.6) * body.max(0.0) - 6.0
        };
        // Trees stand on it, each a little higher or lower.
        let woods = |x: f32, y: f32| rise(x, y) + 3.2 * rough(x / 9.0, y / 9.0, seed + 30, 2, 0.6);
        let sheet = Shape::sheet(620, 150, |s, t| {
            let (x, y) = (at.0 + (s * 2.0 - 1.0) * 1.12 * size.0, at.1 + (t * 2.0 - 1.0) * 1.12 * size.1);
            let z = woods(x, y);
            // Less of the sky gets down into a gully.
            let around = [(26.0, 0.0), (-26.0, 0.0), (0.0, 26.0), (0.0, -26.0)].iter().map(|(a, b)| rise(x + a, y + b)).sum::<f32>() / 4.0;
            ([x, y, z], faces(woods, x, y, 2.2), [HILL, (0.72 + (z - around) / 22.0).clamp(0.12, 1.0), 0.0, 0.0])
        });
        all.put(&sheet, [0.0; 3], 0.0, 1.0);
    }
    all
}

/// Upright, as stand.glsl has it.
const UPRIGHT: f32 = 500.5;

/// A plant whose long leaves are not yet straw but at their very tips.
fn fresh(mut shape: Shape) -> Shape {
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        p[9] *= 0.45;
    }
    shape
}

/// Whether a shrub would hide the half of the driftwood that is to be seen:
/// it lies among them, and one looks along their edge.
fn hides(place: &Place) -> bool {
    let [[x, y, ..], [size, ..]] = *place;
    (24.0..38.6).contains(&y) && (x + 1.25 * size - 0.5) / y > -0.487
}

/// The palms, the thicket behind them and what lies before it.
pub(super) fn plant() -> Crowd {
    let mut dice = Dice::new(77);
    let mut jobs: Vec<(Box<dyn FnOnce() -> Shape + Send>, Vec<Place>)> = Vec::new();
    let stand = |x: f32, y: f32, turn: f32, size: f32, time: f32| [[x, y, land(x, y) - 0.03, turn], [size, time, UPRIGHT, 1.0]];
    let near = |seed, high, lean| Box::new(move || palm(seed, high, lean, palms::NEAR));
    jobs.push((near(1, 7.6, 0.44), vec![stand(-10.6, 17.5, 0.22, 1.0, 0.0), stand(-27.0, 47.0, 0.15, 1.05, 2.0)]));
    jobs.push((near(2, 10.0, 0.20), vec![stand(-14.6, 21.5, 0.55, 1.0, 1.1), stand(-25.5, 38.0, -0.3, 1.08, 4.0)]));
    jobs.push((near(3, 9.2, 0.42), vec![stand(-17.4, 29.5, 0.05, 1.0, 2.7), stand(-33.0, 58.0, 0.35, 1.1, 3.3)]));
    for (n, seed) in [4, 5, 9].into_iter().enumerate() {
        let mut run: Vec<Place> = (0..12)
            .map(|i| {
                let y = 60.0 + (i * 3 + n) as f32 * 4.6 + dice.about(4.0);
                // They grow in groups, not in a row.
                let group = (y * 0.11).sin() * 4.0;
                stand(shore(y) - dice.between(6.5, 24.0) + group, y, dice.about(1.3), dice.between(0.78, 1.28), dice.roll() * 6.0)
            })
            .collect();
        // And on the small island, leaning out over the water all round.
        run.extend((0..6).map(|i| {
            let a = (i * 3 + n) as f32 * 2.4;
            let r = dice.between(0.15, 0.85);
            // Most of them stand together at one end of it.
            let (x, y) = (MOTU.0[0] - 5.0 + 0.62 * MOTU.1[0] * r * a.cos() * (0.75 - 0.25 * a.cos()), MOTU.0[1] + 0.62 * MOTU.1[1] * r * a.sin());
            stand(x, y, a + dice.about(0.9), dice.between(0.55, 1.35), dice.roll() * 6.0)
        }));
        let (high, lean) = (8.4 + 1.1 * n as f32, [0.36, 0.17, 0.27][n]);
        jobs.push((Box::new(move || palm(seed, high, lean, palms::FAR)), run));
    }
    // Too low for the wind that bends a palm.
    let low = |x: f32, y: f32, turn: f32, size: f32, time: f32| {
        let mut place = stand(x, y, turn, size, time);
        place[1][3] = 0.35;
        place
    };
    let mut some = |count: usize, (from, to): (f32, f32), (front, deep): (f32, f32), (small, large): (f32, f32)| -> Vec<Place> {
        (0..count)
            .map(|_| {
                let y = dice.between(from, to);
                // Its edge winds in and out.
                let behind = -dice.roll().max(1e-3).ln();
                let back = front + 0.02 * y + 1.6 * (y * 0.31).sin() + 0.9 * (y * 0.83 + 1.0).sin() + deep * behind;
                // What stands in front has the wind and the salt against it.
                let size = small + (large - small) * (0.25 * dice.roll() + 0.75 * (0.6 * behind + 0.35 * dice.roll()).min(1.0));
                low(shore(y) - back, y, dice.roll() * TAU, size, 1.0 + dice.roll() * 8.0)
            })
            .collect()
    };
    // Some stand in front, where a message leaves the most to see.
    let with = |spots: &[(f32, f32, f32, f32)], rest: Vec<Place>| -> Vec<Place> { spots.iter().map(|&(x, y, turn, size)| low(x, y, turn, size, 2.0 + x.abs() % 7.0)).chain(rest).collect() };
    let fine = leaves::Fine(true);
    jobs.push((Box::new(|| shrub(6, 0)), with(&[(-8.0, 14.7, 0.0, 0.80), (-9.6, 19.0, 1.0, 0.95), (-11.6, 23.6, 2.0, 1.1), (-14.4, 29.5, 0.6, 1.2), (-7.4, 13.0, 3.0, 0.7)], some(26, (21.0, 60.0), (7.8, 1.8), (0.65, 1.15)))));
    jobs.push((Box::new(|| shrub(7, 26)), with(&[(-8.9, 16.7, 0.5, 0.80), (-10.7, 21.4, 2.2, 0.95), (-13.1, 26.6, 0.0, 1.1)], some(16, (22.0, 60.0), (8.0, 1.5), (0.75, 1.15)))));
    jobs.push((Box::new(|| shrub(15, 0)), some(22, (17.0, 58.0), (8.6, 1.4), (0.6, 1.25))));
    jobs.push((Box::new(|| fresh(screw(8))), some(7, (25.0, 56.0), (9.0, 2.0), (0.85, 1.3))));
    jobs.push((Box::new(|| leaves::fan(27, 11)), with(&[(-9.9, 18.0, 0.3, 0.95), (-12.3, 24.6, 1.0, 1.2)], some(9, (22.0, 50.0), (8.8, 2.5), (0.8, 1.3)))));
    jobs.push((Box::new(move || leaves::banana(4, 9, fine)), some(5, (27.0, 50.0), (12.0, 3.0), (1.0, 1.5))));
    jobs.push((Box::new(|| leaves::palm(23, 3)), some(10, (23.0, 52.0), (9.5, 3.5), (0.9, 1.4))));
    // The low ones to the front, and what is higher the farther back.
    let bush = |seed: u32, g: Growth| -> Box<dyn FnOnce() -> Shape + Send> { Box::new(move || grown(seed, &g)) };
    // Half-flower: tufts of narrow, light leaves in round cushions.
    let cushion = Growth { wide: 1.35, high: 1.15, clear: 0.0, mounds: 9, tufts: 620, leaves: 15, long: 0.105, broad: 0.21, bent: true };
    // Sea grape: fewer leaves, as large as a hand and as round as a plate.
    let grape = Growth { wide: 1.6, high: 2.1, clear: 0.0, mounds: 10, tufts: 520, leaves: 9, long: 0.165, broad: 0.46, bent: true };
    // Something dark and dense behind, and trees over all of it.
    let dense = Growth { wide: 1.9, high: 2.9, clear: 0.0, mounds: 12, tufts: 900, leaves: 12, long: 0.120, broad: 0.27, bent: true };
    let tree = Growth { wide: 2.7, high: 6.2, clear: 2.3, mounds: 15, tufts: 1100, leaves: 12, long: 0.150, broad: 0.27, bent: true };
    let seen = |mut run: Vec<Place>| {
        run.retain(|place| !hides(place));
        run
    };
    jobs.push((bush(10, cushion), seen(some(34, (17.0, 64.0), (8.2, 1.3), (0.55, 1.25)))));
    jobs.push((bush(11, grape), seen(some(22, (20.0, 66.0), (9.8, 2.2), (0.6, 1.25)))));
    jobs.push((bush(14, dense), seen(some(24, (22.0, 72.0), (12.0, 3.5), (0.8, 1.4)))));
    jobs.push((bush(18, tree), some(18, (26.0, 84.0), (15.0, 6.0), (0.75, 1.3))));
    // Farther off, low in front and trees behind.
    let motu: Vec<Place> = (0..34)
        .map(|i| {
            let (a, r) = (i as f32 * 2.399_96, (i as f32 / 34.0).sqrt());
            low(MOTU.0[0] + 0.66 * MOTU.1[0] * r * a.cos(), MOTU.0[1] + 0.60 * MOTU.1[1] * r * a.sin(), a, 0.9 + 0.6 * (1.0 - r), a % 8.0)
        })
        .collect();
    let far = |g: Growth, tufts: usize, leaves: usize| Growth { tufts, leaves, long: g.long * 1.35, broad: g.broad * 1.15, bent: false, ..g };
    let cushions = some(96, (56.0, 240.0), (8.0, 1.6), (0.6, 1.5));
    jobs.push((bush(12, far(cushion, 420, 10)), cushions.into_iter().chain(motu).collect()));
    jobs.push((bush(19, far(grape, 360, 7)), some(70, (58.0, 240.0), (9.6, 2.4), (0.7, 1.5))));
    jobs.push((bush(13, far(dense, 620, 9)), some(90, (58.0, 240.0), (12.0, 4.5), (0.8, 1.6))));
    jobs.push((bush(20, far(tree, 760, 9)), some(74, (60.0, 240.0), (15.0, 8.0), (0.7, 1.5))));
    // What is not of a kind with the rest breaks up its edge.
    jobs.push((Box::new(|| leaves::fan(29, 9)), some(16, (56.0, 150.0), (9.6, 3.0), (0.9, 1.7))));
    jobs.push((Box::new(|| shrub(16, 0)), some(34, (52.0, 130.0), (7.4, 1.2), (0.7, 1.5))));
    jobs.push((Box::new(|| fresh(screw(17))), some(5, (62.0, 130.0), (10.5, 2.5), (1.0, 1.5))));
    // Out on the sand before them: vines that creep to the water, and grass.
    let mut out = |count: usize, (from, to): (f32, f32), (small, large): (f32, f32)| -> Vec<Place> {
        (0..count)
            .map(|_| {
                let y = from + (to - from) * dice.roll().powf(1.3);
                let x = shore(y) - 7.1 - 0.02 * y - 1.6 * (y * 0.31).sin() - 1.4 * dice.roll();
                low(x, y, dice.about(0.8), dice.between(small, large), 1.0 + 7.0 * dice.roll())
            })
            .collect()
    };
    jobs.push((Box::new(|| runners(21, 16)), out(44, (15.0, 130.0), (0.7, 1.35))));
    jobs.push((Box::new(|| grass(22, 70)), out(90, (15.0, 140.0), (0.6, 1.25))));
    let still = |shape: Box<dyn FnOnce() -> Shape + Send>| (shape, vec![[[0.0; 4], [1.0, 0.0, UPRIGHT, 0.0]]]);
    jobs.push(still(Box::new(|| litter(bed, shore))));
    jobs.push(still(Box::new(|| {
        let mut all = palms::fallen(41, (-8.7, 22.3), -0.60, 3.1, bed);
        all.put(&palms::fallen(43, (-13.6, 33.0), 0.9, 2.8, bed), [0.0; 3], 0.0, 1.0);
        all
    })));

    let (mut shapes, mut runs) = (Vec::new(), Vec::new());
    std::thread::scope(|s| {
        let made: Vec<_> = jobs
            .into_iter()
            .map(|(shape, run)| {
                runs.push(run);
                s.spawn(shape)
            })
            .collect();
        shapes.extend(made.into_iter().map(|m| m.join().expect("a plant")));
    });
    let mut crowd = Crowd::default();
    for (shape, run) in shapes.into_iter().zip(runs) {
        crowd.add(shape, run);
    }
    crowd
}

/// Where the corals nearest the eye end, which are built finer.
const CLOSE: f32 = 34.0;

/// What of the reef's own list each of the finer corals takes the place of.
const FINER: [usize; 11] = [colony::TABLE, colony::TABLES, colony::KNOBS, colony::KNOBS, colony::BRAIN, colony::STAGHORN, colony::STAGHORN + 1, colony::CUSHION, colony::CUSHION + 1, colony::ROSE, colony::SOFT];

/// The reef under the water: Medium's, with finer corals near by.
pub(super) struct Reef {
    pub(super) crowd: Crowd,
    pub(super) rock: Shape,
    pub(super) dark: Vec<f32>,
}

pub(super) fn reef() -> Reef {
    let (garden, finer) = std::thread::scope(|s| {
        let garden = s.spawn(Garden::new);
        let finer = colony::kinds(false);
        (garden.join().expect("the reef"), finer)
    });
    let mut crowd = Crowd { kinds: Vec::new(), places: Places::default() };
    for (n, (shape, (first, count))) in garden.shapes.into_iter().zip(&garden.places.runs).enumerate() {
        let run = &garden.places.all[*first as usize..(first + count) as usize];
        let (near, far): (Vec<Place>, Vec<Place>) = run.iter().partition(|[at, _]| n < FINER.len() && at[1] < CLOSE);
        if let Some(kind) = FINER.get(n).filter(|_| !near.is_empty()) {
            let mut fine = finer[*kind].shape.clone();
            for p in fine.points.as_chunks_mut::<POINT>().0 {
                p[7] = made(p[7]);
            }
            crowd.add(fine, near);
        }
        crowd.add(shape, far);
    }
    Reef { crowd, rock: garden.rock, dark: garden.dark }
}

/// What a coral is made like, from colony.rs's numbers to garden.rs's.
fn made(how: f32) -> f32 {
    match how {
        colony::MAZE => 1.0,
        colony::LOBES => 2.0,
        colony::BRANCH => 3.0,
        colony::PLATE => 4.0,
        colony::LEAF => 5.0,
        colony::ROCK => 6.0,
        _ => 0.0,
    }
}

/// How far the reef's table of shadows goes.
pub(super) fn wedge() -> [f32; 4] {
    WEDGE
}

#[cfg(test)]
mod tests {
    use super::super::super::lagoon::eye;
    use super::*;

    #[test]
    fn what_stands_there_stands_on_land() {
        let crowd = plant();
        let places = &crowd.places;
        assert_eq!(crowd.kinds.len(), places.runs.len());
        let all: usize = crowd.kinds.iter().zip(&places.runs).map(|(s, (_, n))| s.order.len() / 3 * *n as usize).sum();
        assert!(all < 24_000_000, "{all}");
        let [x, y, _] = eye(1.6).at;
        for [at, how] in places.all.iter().filter(|[_, how]| how[3] > 0.0) {
            assert!(at[2] > 0.2, "{at:?}");
            assert!((at[0] - x).hypot(at[1] - y) > 6.0 && (0.0..=9.0).contains(&how[1]), "{at:?} {how:?}");
        }
    }

    #[test]
    fn the_small_island_is_in_the_lagoon() {
        let [x, y] = MOTU.0;
        assert!(land(x, y) > 1.2 && land(x + 80.0, y) < -0.5);
        assert!(x + 2.0 * MOTU.1[0] < FROM.0 + FIELD && y + 2.0 * MOTU.1[1] < FROM.1 + FIELD);
        // The beach is as Medium has it.
        for y in [12.0, 40.0, 90.0] {
            assert_eq!(land(shore(y) - 3.0, y), bed(shore(y) - 3.0, y));
        }
    }

    #[test]
    fn the_reef_has_a_shape_for_every_run() {
        let reef = reef();
        assert_eq!(reef.crowd.kinds.len(), reef.crowd.places.runs.len());
        let all: usize = reef.crowd.kinds.iter().zip(&reef.crowd.places.runs).map(|(s, (_, n))| s.order.len() / 3 * *n as usize).sum();
        assert!(all < 24_000_000, "{all}");
    }
}
