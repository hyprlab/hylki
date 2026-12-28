//! The mountains behind the meadow. They are raised out of noise and then
//! rained on, drop by drop, until water has cut the ridges and gullies one
//! knows mountains by.

use super::shape::{mix, noise, ridged, rough, step, unit, Dice, Shape};

/// So many points across and deep, so many meters between them, from here.
const ACROSS: usize = 760;
const DEEP: usize = 300;
const CELL: f32 = 15.0;
const FROM: (f32, f32) = (-5700.0, 4100.0);

/// How many drops fall, and how far one gets at most.
const DROPS: usize = 70_000;
const REACH: usize = 46;

/// How tall they stand against how they were raised and worn. What grows and
/// lies on them goes by the height they had; the shaders have it too.
const TALL: f32 = 0.62;

fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

/// The mountains as they were folded up, in cells.
fn raised(i: usize, j: usize) -> f32 {
    let (x, y) = (FROM.0 + i as f32 * CELL, FROM.1 + j as f32 * CELL);
    let t = j as f32 / (DEEP - 1) as f32;
    // Bent, or the ridges run too straight.
    let (u, v) = (x + 420.0 * rough(x / 1500.0, y / 1500.0, 3, 3, 0.5), y + 420.0 * rough(x / 1500.0 + 9.0, y / 1500.0, 4, 3, 0.5));
    // One peak stands over the rest, left of the middle.
    let peaks = 0.34
        + 0.80 * bell((x + 620.0) / 760.0) * bell((t - 0.62) / 0.42)
        + 0.44 * bell((x - 1050.0) / 620.0) * bell((t - 0.70) / 0.40)
        + 0.42 * bell((x + 2500.0) / 800.0) * bell((t - 0.66) / 0.40)
        + 0.30 * bell((x - 2900.0) / 900.0)
        + 0.22 * noise(x / 900.0, 0.5, 21);
    let rise = step(0.0, 0.62, t) * (1.0 - step(0.86, 1.0, t));
    // Ridges at two sizes, that run into each other.
    let crests = 0.62 * ridged(u / 1500.0, v / 1500.0, 11, 6) + 0.50 * ridged(v / 720.0 + 0.6 * u / 720.0, u / 820.0, 57, 5) + 0.10 * noise(u / 400.0, v / 400.0, 31);
    1750.0 * peaks * rise * (0.24 + 0.92 * crests) / CELL
}

/// Ribs and buttresses on the bare mass, the higher the bolder.
fn ribbed(mut land: Vec<f32>) -> Vec<f32> {
    for (n, z) in land.iter_mut().enumerate() {
        let (x, y) = ((n % ACROSS) as f32 * CELL, (n / ACROSS) as f32 * CELL);
        let bend = 130.0 * rough(x / 500.0, y / 500.0, 13, 2, 0.5);
        let ribs = ridged((x + bend) / 430.0, (y - bend) / 560.0, 17, 5) - 0.42;
        *z += ribs * 270.0 / CELL * step(8.0, 55.0, *z);
    }
    land
}

/// What is steeper than rock stands comes down on what lies below it.
fn slid(mut land: Vec<f32>, rounds: usize) -> Vec<f32> {
    // Harder rock stands steeper.
    let hold: Vec<f32> = (0..land.len()).map(|n| 0.95 + 0.85 * noise((n % ACROSS) as f32 / 17.0, (n / ACROSS) as f32 / 17.0, 77)).collect();
    for round in 0..rounds {
        for j in 0..DEEP - 1 {
            for i in 0..ACROSS - 1 {
                let n = j * ACROSS + i;
                // Along the grid and across it by turns.
                let others = if round % 2 == 0 { [(n + 1, 1.0), (n + ACROSS, 1.0)] } else { [(n + ACROSS + 1, 1.414), (n + ACROSS, 1.0)] };
                for (other, far) in others {
                    let falls = land[n] - land[other];
                    let over = falls.abs() - hold[n] * far;
                    if over > 0.0 {
                        let moved = 0.42 * over * falls.signum();
                        land[n] -= moved;
                        land[other] += moved;
                    }
                }
            }
        }
    }
    land
}

/// Let it rain on `land`. Also how much each place has been worn, above 0,
/// or been filled up with what came from there.
fn weathered(raw: Vec<f32>) -> (Vec<f32>, Vec<f32>) {
    let mut land = raw.clone();
    let mut worn = vec![0.0_f32; land.len()];
    let mut dice = Dice::new(5);
    let slope = |land: &[f32], x: f32, y: f32| {
        let (i, j) = (x as usize, y as usize);
        let (u, v, n) = (x.fract(), y.fract(), j * ACROSS + i);
        let [a, b, c, d] = [land[n], land[n + 1], land[n + ACROSS], land[n + ACROSS + 1]];
        (mix(mix(a, b, u), mix(c, d, u), v), mix(b - a, d - c, v), mix(c - a, d - b, u))
    };
    for _ in 0..DROPS {
        let (mut x, mut y) = (dice.between(1.0, ACROSS as f32 - 2.01), dice.between(1.0, DEEP as f32 - 2.01));
        let (mut dx, mut dy, mut fast, mut water, mut load) = (0.0_f32, 0.0_f32, 1.0_f32, 1.0_f32, 0.0_f32);
        for _ in 0..REACH {
            let (high, gx, gy) = slope(&land, x, y);
            dx = dx * 0.30 - gx * 0.70;
            dy = dy * 0.30 - gy * 0.70;
            let long = dx.hypot(dy);
            if long < 1e-5 {
                break;
            }
            (dx, dy) = (dx / long, dy / long);
            let (was_x, was_y) = (x, y);
            (x, y) = (x + dx, y + dy);
            if x < 1.0 || y < 1.0 || x > ACROSS as f32 - 2.01 || y > DEEP as f32 - 2.01 {
                break;
            }
            let falls = slope(&land, x, y).0 - high;
            let holds = (-falls).max(0.01) * fast * water * 3.4;
            let (i, j) = (was_x as usize, was_y as usize);
            let (u, v, n) = (was_x.fract(), was_y.fract(), j * ACROSS + i);
            let near = [(n, (1.0 - u) * (1.0 - v)), (n + 1, u * (1.0 - v)), (n + ACROSS, (1.0 - u) * v), (n + ACROSS + 1, u * v)];
            if load > holds || falls > 0.0 {
                let left = if falls > 0.0 { falls.min(load) } else { (load - holds) * 0.28 };
                load -= left;
                for (at, part) in near {
                    land[at] += left * part;
                    worn[at] -= left * part;
                }
            } else {
                // Never deeper than the next step down.
                let taken = ((holds - load) * 0.30).min(-falls);
                load += taken;
                for (at, part) in near {
                    land[at] -= taken * part;
                    worn[at] += taken * part;
                }
            }
            fast = (fast * fast - falls * 4.0).max(0.0).sqrt().min(7.0);
            water *= 0.985;
        }
    }
    // One drop cuts a groove as narrow as the grid: run together they are
    // valleys.
    for _ in 0..2 {
        worn = (0..land.len())
            .map(|n| {
                let (i, j) = (n % ACROSS, n / ACROSS);
                let at = |a: usize, b: usize| worn[b.min(DEEP - 1) * ACROSS + a.min(ACROSS - 1)];
                0.40 * at(i, j) + 0.15 * (at(i + 1, j) + at(i.saturating_sub(1), j) + at(i, j + 1) + at(i, j.saturating_sub(1)))
            })
            .collect();
    }
    for (z, (was, worn)) in land.iter_mut().zip(raw.iter().zip(&worn)) {
        *z = was - worn;
    }
    (land, worn)
}

/// The range, as a mesh. For the shader: how steep and hollow it is, how it
/// was worn, and that it is no foothill. Of the points there are, each
/// `every`th a side.
pub(super) fn mountains(every: usize) -> Shape {
    let (land, worn) = weathered(ribbed(slid((0..ACROSS * DEEP).map(|n| raised(n % ACROSS, n / ACROSS)).collect(), 7)));
    let land = slid(land, 2);
    let get = |i: usize, j: usize| land[j.min(DEEP - 1) * ACROSS + i.min(ACROSS - 1)];
    Shape::sheet(ACROSS.div_ceil(every), DEEP.div_ceil(every), |s, t| {
        let (i, j) = ((s * (ACROSS - 1) as f32).round() as usize, (t * (DEEP - 1) as f32).round() as usize);
        let near = |i: usize, j: usize| get(i, j) / every as f32;
        let (left, right, front, back) = (near(i.saturating_sub(every), j), near(i + every, j), near(i, j.saturating_sub(every)), near(i, j + every));
        // Against what lies round it, some way off.
        let r = 5;
        let round = (get(i.saturating_sub(r), j) + get(i + r, j) + get(i, j.saturating_sub(r)) + get(i, j + r)) / 4.0;
        let hollow = (0.5 + (round - get(i, j)) * 0.11).clamp(0.0, 1.0);
        let wear = (0.5 + 0.35 * worn[j * ACROSS + i]).clamp(0.0, 1.0);
        ([FROM.0 + i as f32 * CELL, FROM.1 + j as f32 * CELL, get(i, j) * CELL * TALL - 45.0], unit([left - right, front - back, 2.0 / TALL]), [hollow, wear, 0.0, 0.0])
    })
}

/// The hills before them, under grass, with fewer points likewise.
pub(super) fn foothills(every: usize) -> Shape {
    let rise = |x: f32, y: f32| {
        let t = (y - 1500.0) / 2900.0;
        let long = 0.5 + 0.5 * rough(x / 1100.0, y / 800.0, 71, 3, 0.45);
        let hills = step(0.0, 0.25, t) * (150.0 + 250.0 * t) * long + 16.0 * rough(x / 160.0, y / 160.0, 75, 3, 0.5) * step(0.0, 0.2, t);
        // Lower where the mountains are to be seen.
        TALL * hills * (1.0 - 0.35 * bell((x + 200.0) / 1500.0)) - 32.0
    };
    Shape::sheet(560 / every, 260 / every, |s, t| {
        let y = 1500.0 + 2900.0 * t * (0.6 + 0.4 * t);
        let x = (2.0 * s - 1.0) * y * 0.95;
        ([x, y, rise(x, y)], super::shape::faces(rise, x, y, 7.0), [0.5, 0.5, 1.0, 0.0])
    })
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn rain_wears_mountains_but_does_not_level_them() {
        let raw: Vec<f32> = (0..ACROSS * DEEP).map(|n| raised(n % ACROSS, n / ACROSS)).collect();
        let high = |land: &[f32]| land.iter().copied().fold(0.0, f32::max);
        let before = high(&raw);
        let (land, worn) = weathered(raw);
        assert!(land.iter().all(|z| z.is_finite()));
        assert!(high(&land) > 0.75 * before && high(&land) <= 1.02 * before, "{} {before}", high(&land));
        assert!(worn.iter().any(|w| *w > 0.2) && worn.iter().any(|w| *w < -0.2));
    }

    #[test]
    fn what_slides_is_less_steep_and_none_of_it_is_lost() {
        let raw: Vec<f32> = (0..ACROSS * DEEP).map(|n| raised(n % ACROSS, n / ACROSS)).collect();
        let steep = |land: &[f32]| land.chunks(ACROSS).flat_map(|row| row.windows(2)).filter(|w| (w[0] - w[1]).abs() > 1.9).count();
        let all = |land: &[f32]| land.iter().map(|z| f64::from(*z)).sum::<f64>();
        let (before, mass) = (steep(&raw), all(&raw));
        let settled = slid(raw, 14);
        assert!(steep(&settled) * 2 < before, "{} {before}", steep(&settled));
        assert!((all(&settled) / mass - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_shader_knows_how_tall_they_are() {
        assert!([include_str!("meadow/ground.frag"), include_str!("pasture/coat.frag")].iter().all(|s| s.contains(&format!("const float TALL = {TALL:?};"))));
    }

    #[test]
    fn the_hills_are_lower_than_the_mountains() {
        let top = |s: &Shape| s.points.as_chunks::<POINT>().0.iter().map(|p| p[2]).fold(0.0, f32::max);
        assert!(top(&foothills(1)) < 0.45 * top(&mountains(1)));
    }
}
