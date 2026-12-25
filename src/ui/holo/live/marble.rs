//! What stands about in the Vaporwave scene: fluted columns with scrolls,
//! steps, pedestals, a head in marble, and shapes with no use at all.

use std::f32::consts::{PI, TAU};

use super::shape::{add, cross, mix, on, rough, step, sub, times, unit, Curve, Dice, Shape, POINT, V3};

/// What a face is made of, as vapor.kinds.glsl numbers it.
pub(super) const MARBLE: f32 = 30.0;
pub(super) const GOLD: f32 = 31.0;
pub(super) const TILE: f32 = 32.0;
pub(super) const CHROME: f32 = 33.0;
pub(super) const GEM: f32 = 34.0;
pub(super) const GLOSS: f32 = 35.0;
pub(super) const NEON: f32 = 36.0;
/// A frieze of keys, its tint the way along it in keys and up.
pub(super) const KEYS: f32 = 37.0;

const PLAIN: [f32; 4] = [MARBLE, 0.0, 0.0, 1.0];

/// How far a turned thing swells at a place round it and up it, and how
/// open it lies there.
type Carved<'a> = &'a dyn Fn(f32, f32) -> (f32, f32);

/// Turn `line`, of how far out and how high, round the middle. It keeps an
/// edge at both ends and is smooth between them.
fn turned(shape: &mut Shape, line: &[(f32, f32)], sides: usize, kind: f32, carved: Carved) {
    let (first, from) = (shape.len(), shape.order.len());
    for (r, z) in line {
        // The seam is there twice, or its tints would run back over a side.
        for k in 0..=sides {
            let a = TAU * k as f32 / sides as f32;
            let (more, open) = carved(a, *z);
            let r = (r + more).max(0.0);
            shape.point([r * a.cos(), r * a.sin(), *z], [0.0; 3], [kind, 0.0, 0.0, open]);
        }
    }
    let (n, first32) = (sides as u32 + 1, first as u32);
    for i in 0..line.len() as u32 - 1 {
        for k in 0..sides as u32 {
            let a = first32 + i * n + k;
            shape.quad(a, a + 1, a + 1 + n, a + n);
        }
    }
    shape.smooth_from(first, from);
    // Both ends of a ring are one place and face one way.
    for i in 0..line.len() {
        let (a, b) = ((first + i * (sides + 1)) * POINT + 3, (first + i * (sides + 1) + sides) * POINT + 3);
        let n = unit(std::array::from_fn(|c| shape.points[a + c] + shape.points[b + c]));
        for at in [a, b] {
            shape.points[at..at + 3].copy_from_slice(&n);
        }
    }
}

const SMOOTH: Carved = &|_, _| (0.0, 1.0);

/// A half round from one height to another, as thick as it is high.
fn round(r: f32, low: f32, high: f32, out: f32) -> Vec<(f32, f32)> {
    (0..=9).map(|i| i as f32 / 9.0).map(|t| (r + out * (PI * t).sin(), mix(low, high, 0.5 - 0.5 * (PI * t).cos()))).collect()
}

/// A flat face with its own edges.
fn plate(shape: &mut Shape, corners: [V3; 4], tints: [[f32; 4]; 4]) {
    let n = unit(cross(sub(corners[1], corners[0]), sub(corners[3], corners[0])));
    let [a, b, c, d] = std::array::from_fn(|i| shape.point(corners[i], n, tints[i]));
    shape.quad(a, b, c, d);
}

/// A slab with its edges taken off: half as wide and deep as `half`, from
/// one height to another.
pub(super) fn slab(shape: &mut Shape, (x, y): (f32, f32), (wide, deep): (f32, f32), (low, high): (f32, f32), off: f32, tint: [f32; 4]) {
    let ring = |by: f32, z: f32| [[x - wide + by, y - deep + by, z], [x + wide - by, y - deep + by, z], [x + wide - by, y + deep - by, z], [x - wide + by, y + deep - by, z]];
    let rings = [ring(off, low), ring(0.0, low + off), ring(0.0, high - off), ring(off, high)];
    for two in rings.windows(2) {
        for k in 0..4 {
            let n = (k + 1) % 4;
            plate(shape, [two[0][k], two[0][n], two[1][n], two[1][k]], [tint; 4]);
        }
    }
    plate(shape, rings[3], [tint; 4]);
}

/// A slab whose four sides follow `line`, of how far out and how high.
fn molded(shape: &mut Shape, line: &[(f32, f32)]) {
    for k in 0..4 {
        let (s, c) = (k as f32 * PI / 2.0).sin_cos();
        let to = |a: f32, r: f32, z: f32| [a * c + r * s, a * s - r * c, z];
        let (first, from) = (shape.len(), shape.order.len());
        for (r, z) in line {
            for side in [-1.0, 1.0] {
                shape.point(to(side * r, *r, *z), [0.0; 3], PLAIN);
            }
        }
        for i in 0..line.len() as u32 - 1 {
            let a = first as u32 + i * 2;
            shape.quad(a, a + 1, a + 3, a + 2);
        }
        shape.smooth_from(first, from);
    }
}

/// Swell and hollow, the curve of most moldings: from one place to another.
fn wave((r0, z0): (f32, f32), (r1, z1): (f32, f32)) -> Vec<(f32, f32)> {
    (0..=8).map(|i| i as f32 / 8.0).map(|t| (mix(r0, r1, t * t * (3.0 - 2.0 * t)), mix(z0, z1, t))).collect()
}

/// How many flutes a shaft has.
const FLUTES: usize = 24;
/// Points round one flute, with the narrow ridge between two.
const ROUND: usize = 8;

/// How deep the flutes are at a place, and how much light gets in.
fn flute(a: f32, r: f32) -> (f32, f32) {
    let u = (a / TAU * FLUTES as f32).rem_euclid(1.0) * 2.0 - 1.0;
    let in_ = (1.0 - (u / 0.78).powi(2)).max(0.0).sqrt();
    (-0.40 * TAU * r / FLUTES as f32 * in_, 1.0 - 0.48 * in_)
}

/// How thick a shaft of the first order is `t` of the way up, against its
/// foot: it swells a little before it narrows.
fn swell(t: f32) -> f32 {
    1.0 - 0.15 * t.powf(1.7)
}

/// A fluted shaft from one height to another; `t` says how far up a whole
/// one its ends are.
fn shaft(shape: &mut Shape, r: f32, (low, high): (f32, f32), (from, to): (f32, f32), ends: (bool, bool)) {
    let long = high - low;
    let mut line = Vec::new();
    // Closer together where the flutes run out.
    for i in 0..=6 {
        line.push(0.13 * i as f32 / 6.0);
    }
    for i in 1..12 {
        line.push(mix(0.13, long - 0.13, i as f32 / 12.0));
    }
    for i in (0..=6).rev() {
        line.push(long - 0.13 * i as f32 / 6.0);
    }
    let line: Vec<(f32, f32)> = line.into_iter().map(|z| (r * swell(mix(from, to, z / long)), low + z)).collect();
    turned(shape, &line, FLUTES * ROUND, MARBLE, &|a, z| {
        // They end in a half round, a little short of the shaft.
        let near = |gap: f32, closed: bool| if closed { (1.0 - (1.0 - ((gap - 0.035) / 0.075).clamp(0.0, 1.0)).powi(2)).sqrt() } else { 1.0 };
        let deep = near(z - low, ends.0) * near(high - z, ends.1);
        let (in_, open) = flute(a, r);
        (in_ * deep, mix(1.0, open, deep))
    });
}

/// The foot of a column: a square, two rounds and a hollow between them.
fn foot(shape: &mut Shape, r: f32) {
    slab(shape, (0.0, 0.0), (r * 1.46, r * 1.46), (0.0, 0.13), 0.010, PLAIN);
    turned(shape, &round(r * 1.24, 0.13, 0.245, 0.060), 72, MARBLE, SMOOTH);
    turned(shape, &[(r * 1.24, 0.245), (r * 1.20, 0.262)], 72, MARBLE, SMOOTH);
    let hollow: Vec<(f32, f32)> = (0..=8).map(|i| i as f32 / 8.0).map(|t| (r * mix(1.20, 1.12, t) - 0.045 * (PI * t).sin(), mix(0.262, 0.335, t))).collect();
    turned(shape, &hollow, 72, MARBLE, &|_, _| (0.0, 0.62));
    turned(shape, &round(r * 1.10, 0.335, 0.405, 0.036), 72, MARBLE, SMOOTH);
    turned(shape, &[(r * 1.10, 0.405), (r * 1.06, 0.425), (r, 0.460)], 72, MARBLE, SMOOTH);
}

/// The scrolls and what lies between them, on a shaft `r` wide at its top.
/// It is 0.46 high for a shaft of 0.31.
pub(super) fn capital(shape: &mut Shape, r: f32, z: f32) {
    let k = r / 0.31;
    let bead: Vec<(f32, f32)> = round(r, z, z + 0.035 * k, 0.020 * k);
    turned(shape, &bead, FLUTES * ROUND, MARBLE, &|a, _| {
        // Beads and reels on a string.
        let b = (a * 24.0 / PI).cos();
        (0.006 * k * b, 0.86 + 0.14 * b)
    });
    // Eggs in their shells, with darts between.
    let eggs: Vec<(f32, f32)> = (0..=10).map(|i| i as f32 / 10.0).map(|t| (r + 0.105 * k * (0.5 * PI * t).sin(), z + (0.035 + 0.135 * t) * k)).collect();
    turned(shape, &eggs, 20 * 12, MARBLE, &|a, _| {
        let u = (a / TAU * 20.0).fract() * 2.0 - 1.0;
        let egg = (1.0 - (u / 0.62).powi(2)).max(0.0).sqrt();
        let shell = (1.0 - ((u.abs() - 0.80) / 0.10).powi(2)).max(0.0);
        (0.034 * k * egg + 0.020 * k * shell, 0.45 + 0.55 * egg.max(shell * 0.8))
    });
    let (wide, deep) = (0.360 * k, 0.335 * k);
    let mid = z + 0.115 * k;
    let top = z + 0.300 * k;
    // The cushion: from scroll to scroll, thinner in its middle.
    for side in [-1.0, 1.0] {
        let bolster: Vec<(f32, f32)> = (0..=24)
            .map(|i| i as f32 / 12.0 - 1.0)
            .map(|t| {
                let bands = if t.abs() < 0.16 { 0.012 * (1.0 - (t / 0.16).powi(2)).sqrt() } else { 0.0 };
                ((0.120 + 0.060 * t * t + bands) * k, t * deep * 0.94)
            })
            .collect();
        let mut lying = Shape::default();
        turned(&mut lying, &bolster, 40, MARBLE, SMOOTH);
        for p in lying.points.as_chunks::<POINT>().0 {
            shape.points.extend([p[0] + side * wide, -p[2], p[1] + mid, p[3], -p[5], p[4], p[6], p[7], p[8], 0.85]);
        }
        let base = (shape.len() - lying.len()) as u32;
        shape.order.extend(lying.order.iter().map(|i| i + base));
    }
    for face in [-1.0_f32, 1.0] {
        let y = face * deep;
        // The band between the scrolls, hung a little.
        let (first, from) = (shape.len(), shape.order.len());
        for i in 0..=16 {
            let x = (i as f32 / 8.0 - 1.0) * wide * face;
            let hang = 0.020 * k * (1.0 - (x / wide).powi(2));
            for (z, back) in [(mid + 0.060 * k - hang, 0.0), (top, 0.0)] {
                shape.point([-x, y * (1.0 - back) * 0.94, z], [0.0; 3], [MARBLE, 0.0, 0.0, 0.72]);
            }
        }
        for i in 0..16 {
            let a = first as u32 + i * 2;
            shape.quad(a, a + 1, a + 3, a + 2);
        }
        shape.smooth_from(first, from);
        let line = |up: f32, sag: f32| -> Vec<V3> { (0..=20).map(|i| i as f32 / 10.0 - 1.0).map(|t| [t * wide, y * 0.95, up - sag * (1.0 - t * t)]).collect() };
        shape.tube(&line(top - 0.012 * k, 0.0), &[0.017 * k; 21], 8, |_| PLAIN);
        shape.tube(&line(mid + 0.066 * k, 0.020 * k), &[0.013 * k; 21], 8, |_| PLAIN);
        for side in [-1.0_f32, 1.0] {
            let center = [side * wide, y, mid];
            // The face of the scroll and the rib that winds into its eye.
            let (first, from) = (shape.len(), shape.order.len());
            let hub = shape.point([center[0], y * 0.93, center[2]], [0.0; 3], [MARBLE, 0.0, 0.0, 0.5]);
            for i in 0..40 {
                let (s, c) = (TAU * i as f32 / 40.0).sin_cos();
                shape.point([center[0] + 0.178 * k * c, y * 0.945, center[2] + 0.178 * k * s], [0.0; 3], [MARBLE, 0.0, 0.0, 0.72]);
            }
            for i in 0..40 {
                let (a, b) = (hub + 1 + i, hub + 1 + (i + 1) % 40);
                if face < 0.0 { shape.face(hub, a, b) } else { shape.face(hub, b, a) }
            }
            shape.smooth_from(first, from);
            const TURNS: f32 = 2.75;
            let path: Vec<V3> = (0..=110)
                .map(|i| i as f32 / 110.0)
                .map(|t| {
                    let a = PI / 2.0 - side * TAU * TURNS * t;
                    let r = 0.168 * k * (1.0 - t).powf(1.25).max(0.0) + 0.026 * k;
                    [center[0] + r * a.cos(), y * 0.97, center[2] + r * a.sin()]
                })
                .collect();
            let radii: Vec<f32> = (0..=110).map(|i| mix(0.019, 0.007, (i as f32 / 110.0).powf(0.6)) * k).collect();
            shape.tube(&path, &radii, 8, |_| PLAIN);
            super::plants::ball(shape, [center[0], y * 0.955, center[2]], 0.030 * k, (16, 10), |_, _| 1.0, |_| PLAIN);
        }
    }
    slab(shape, (0.0, 0.0), (0.400 * k, 0.365 * k), (top, top + 0.045 * k), 0.012 * k, PLAIN);
    molded(shape, &wave((0.405 * k, top + 0.045 * k), (0.455 * k, top + 0.105 * k)));
    slab(shape, (0.0, 0.0), (0.460 * k, 0.460 * k), (top + 0.105 * k, top + 0.150 * k), 0.008 * k, PLAIN);
}

/// A whole column, `high` with everything.
pub(super) fn column(high: f32) -> Shape {
    let mut shape = Shape::default();
    let r = 0.365;
    foot(&mut shape, r);
    let top = high - 0.46;
    shaft(&mut shape, r, (0.460, top), (0.0, 1.0), (true, true));
    capital(&mut shape, r * swell(1.0), top);
    shape
}

/// One that broke off at about `high`.
pub(super) fn broken(seed: u32, high: f32) -> Shape {
    let mut shape = Shape::default();
    let r = 0.365;
    foot(&mut shape, r);
    let first = shape.len();
    shaft(&mut shape, r, (0.460, high), (0.0, high / 4.0), (true, false));
    // Where it broke: lower on one side, rough all over.
    let gone = |x: f32, y: f32| 0.55 * (x * 1.1 + 0.4 * y) + 0.50 * rough(x * 2.3 + 9.0, y * 2.3, seed, 2, 0.35) + 0.07 * (2.0 * rough(x * 2.0, y * 2.0 + 5.0, seed + 3, 1, 0.5) + x * 5.0).floor();
    for p in shape.points[first * POINT..].as_chunks_mut::<POINT>().0 {
        let t = step(high * 0.45, high, p[2]);
        p[2] += t * gone(p[0], p[1]).min(0.25);
    }
    let (from, order) = (shape.len(), shape.order.len());
    let n = FLUTES * ROUND;
    let rings = 9;
    for i in 0..=rings {
        let t = i as f32 / rings as f32;
        for k in 0..n {
            let a = TAU * k as f32 / n as f32;
            let r = (r * swell(high / 4.0) + flute(a, r).0) * t;
            let (x, y) = (r * a.cos(), r * a.sin());
            shape.point([x, y, high + gone(x, y).min(0.25) + 0.03 * rough(x * 9.0, y * 9.0, seed + 1, 2, 0.5) * (1.0 - t)], [0.0; 3], [MARBLE, 0.6, 0.0, 0.92]);
        }
    }
    for i in 0..rings as u32 {
        for k in 0..n as u32 {
            let (a, b) = (from as u32 + i * n as u32 + k, from as u32 + i * n as u32 + (k + 1) % n as u32);
            shape.quad(a, a + n as u32, b + n as u32, b);
        }
    }
    shape.smooth_from(from, order);
    shape
}

/// A drum of a column that rolled away, lying along x.
pub(super) fn drum(long: f32) -> Shape {
    let r = 0.36;
    let mut up = Shape::default();
    shaft(&mut up, r, (0.0, long), (0.2, 0.5), (false, false));
    let around = |a: f32, _: f32| flute(a, r);
    turned(&mut up, &[(r * swell(0.5), long), (r * 0.80, long + 0.004), (r * 0.78, long - 0.012), (0.0, long - 0.012)], FLUTES * ROUND, MARBLE, &around);
    turned(&mut up, &[(0.0, 0.0), (r * swell(0.2), 0.0)], FLUTES * ROUND, MARBLE, &around);
    let mut shape = Shape { points: Vec::with_capacity(up.points.len()), order: up.order };
    for p in up.points.as_chunks::<POINT>().0 {
        shape.point([p[2] - long / 2.0, p[1], r - p[0]], [p[5], p[4], -p[3]], [p[6], p[7], p[8], p[9]]);
    }
    shape
}

/// A frieze of keys round a square block, `half` as wide, that much of it
/// high.
fn keys(shape: &mut Shape, (x, y): (f32, f32), (wide, deep): (f32, f32), (low, high): (f32, f32)) {
    let c = [[x - wide, y - deep], [x + wide, y - deep], [x + wide, y + deep], [x - wide, y + deep]];
    for k in 0..4 {
        let (a, b) = (c[k], c[(k + 1) % 4]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        // As many as fit, whole.
        let many = (long / (high - low) / 1.05).round().max(1.0);
        plate(
            shape,
            [[a[0], a[1], low], [b[0], b[1], low], [b[0], b[1], high], [a[0], a[1], high]],
            [[KEYS, 0.0, 0.0, 1.0], [KEYS, many, 0.0, 1.0], [KEYS, many, 1.0, 1.0], [KEYS, 0.0, 1.0, 1.0]],
        );
    }
}

/// What a bust stands on, `high`: a square block with its moldings, keys
/// round its neck, and a step of tiles.
pub(super) fn pedestal(high: f32) -> Shape {
    let mut shape = Shape::default();
    let tile = [TILE, 0.0, 0.0, 1.0];
    slab(&mut shape, (0.0, 0.0), (0.86, 0.86), (0.0, 0.12), 0.010, tile);
    slab(&mut shape, (0.0, 0.0), (0.66, 0.66), (0.12, 0.24), 0.010, tile);
    slab(&mut shape, (0.0, 0.0), (0.52, 0.52), (0.24, 0.36), 0.010, PLAIN);
    molded(&mut shape, &round(0.475, 0.36, 0.43, 0.032));
    molded(&mut shape, &wave((0.475, 0.43), (0.405, 0.50)));
    let (low, neck) = (0.50, high - 0.32);
    // The block, with a panel let into each side.
    for k in 0..4 {
        let (s, c) = (k as f32 * PI / 2.0).sin_cos();
        let to = |a: f32, r: f32, z: f32| [a * c + r * s, a * s - r * c, z];
        let ring = |a: f32, r: f32, by: f32| [to(-a, r, low + by), to(a, r, low + by), to(a, r, neck - by), to(-a, r, neck - by)];
        let rings = [ring(0.400, 0.400, 0.0), ring(0.325, 0.400, 0.075), ring(0.305, 0.378, 0.095)];
        for two in rings.windows(2) {
            for i in 0..4 {
                let n = (i + 1) % 4;
                plate(&mut shape, [two[0][i], two[0][n], two[1][n], two[1][i]], [PLAIN; 4]);
            }
        }
        plate(&mut shape, rings[2], [[MARBLE, 0.0, 0.0, 0.90]; 4]);
    }
    keys(&mut shape, (0.0, 0.0), (0.402, 0.402), (neck, neck + 0.12));
    molded(&mut shape, &wave((0.405, neck + 0.12), (0.475, neck + 0.19)));
    molded(&mut shape, &[(0.475, neck + 0.19), (0.475, neck + 0.20)]);
    slab(&mut shape, (0.0, 0.0), (0.50, 0.50), (neck + 0.20, high), 0.012, PLAIN);
    shape
}

/// Three steps of tiles with keys along the uppermost.
pub(super) fn steps(wide: f32, deep: f32) -> Shape {
    let mut shape = Shape::default();
    for i in 0..3 {
        let (in_, low) = (0.32 * i as f32, 0.16 * i as f32);
        slab(&mut shape, (0.0, 0.0), (wide - in_, deep - in_), (low, low + 0.16), 0.012, [TILE, 0.0, 0.0, 1.0]);
    }
    shape
}

/// A stone cut long, with six sides to a half and a belt between them.
pub(super) fn gem() -> Shape {
    let mut shape = Shape::default();
    const N: usize = 7;
    let ring = |r: f32, z: f32, turn: f32| -> Vec<V3> {
        (0..N).map(|k| TAU * (k as f32 + turn) / N as f32).map(|a| [r * a.cos(), r * a.sin(), z]).collect()
    };
    let rings = [ring(0.17, -1.02, 0.5), ring(0.56, -0.14, 0.0), ring(0.60, 0.10, 0.5), ring(0.30, 0.86, 0.0)];
    let mut dice = Dice::new(5);
    let mut cut = |a: V3, b: V3, c: V3| {
        let n = unit(cross(sub(b, a), sub(c, a)));
        let tall = |p: V3, q: V3, r: V3| {
            let along = unit(sub(r, q));
            let off = sub(p, q);
            let by = add(off, times(along, -super::shape::dot(off, along)));
            super::shape::dot(by, by).sqrt()
        };
        // How far it is to each of the three edges.
        let which = GEM + 0.9 * dice.roll();
        let i = shape.point(a, n, [which, tall(a, b, c), 0.0, 0.0]);
        shape.point(b, n, [which, 0.0, tall(b, c, a), 0.0]);
        shape.point(c, n, [which, 0.0, 0.0, tall(c, a, b)]);
        shape.face(i, i + 1, i + 2);
    };
    for two in 0..3 {
        let (low, high) = (&rings[two], &rings[two + 1]);
        for k in 0..N {
            let n = (k + 1) % N;
            // Every other ring is turned by half a side.
            if two % 2 == 0 {
                cut(low[k], high[n], high[k]);
                cut(low[k], low[n], high[n]);
            } else {
                cut(low[k], low[n], high[k]);
                cut(low[n], high[n], high[k]);
            }
        }
    }
    for k in 0..N {
        let n = (k + 1) % N;
        cut([0.0, 0.0, -1.22], rings[0][n], rings[0][k]);
        cut([0.0, 0.0, 1.08], rings[3][k], rings[3][n]);
    }
    shape
}

/// A ring as thick as it likes, standing up, seen through its middle from
/// the front.
pub(super) fn ring(r: f32, thick: f32, (around, sides): (usize, usize), kind: f32) -> Shape {
    let mut shape = Shape::default();
    for i in 0..=around {
        let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
        for k in 0..=sides {
            let (u, v) = (TAU * k as f32 / sides as f32).sin_cos();
            let out = [v * c, u, v * s];
            shape.point([(r + thick * v) * c, thick * u, (r + thick * v) * s], out, [kind, i as f32 / around as f32, k as f32 / sides as f32, 1.0]);
        }
    }
    let n = sides as u32 + 1;
    for i in 0..around as u32 {
        for k in 0..sides as u32 {
            let a = i * n + k;
            shape.quad(a, a + 1, a + n + 1, a + n);
        }
    }
    shape
}

/// A line that could not make up its mind, standing up. No bend of it is
/// tighter than it is thick, or it would run into itself.
pub(super) fn squiggle() -> Shape {
    let mut shape = Shape::default();
    let path: Vec<V3> = (0..=120).map(|i| i as f32 / 120.0).map(|t| [0.24 * (TAU * 2.0 * t).sin(), 0.0, 1.9 * (t - 0.5)]).collect();
    super::plants::ball(&mut shape, path[0], 0.075, (24, 16), |_, _| 1.0, |_| [GLOSS + 0.6, 0.0, 0.0, 1.0]);
    shape.tube(&path, &[0.075; 121], 24, |t| [GLOSS + 0.6, t, 0.0, 1.0]);
    super::plants::ball(&mut shape, path[120], 0.075, (24, 16), |_, _| 1.0, |_| [GLOSS + 0.6, 1.0, 0.0, 1.0]);
    shape
}

/// The head, which tools/gen-holo-bust.py made: a woman of no name, with a
/// gilt wreath. She stands on nothing and looks toward -y.
pub(super) fn bust(size: f32) -> Shape {
    const FILE: &[u8] = include_bytes!("../../../../data/holo/bust.mesh");
    read(FILE, size).expect("the bust that was built in")
}

fn read(file: &[u8], size: f32) -> Option<Shape> {
    let rest = file.strip_prefix(b"BUST")?;
    let (head, rest) = rest.split_at_checked(12)?;
    let word = |i: usize| <[u8; 4]>::try_from(&head[i..i + 4]).ok();
    let (points, corners) = (u32::from_le_bytes(word(0)?) as usize, u32::from_le_bytes(word(4)?) as usize);
    let size = f32::from_le_bytes(word(8)?) * size / 32767.0;
    let (places, order) = rest.split_at_checked(points.checked_mul(11)?)?;
    if order.len() != corners.checked_mul(2)? {
        return None;
    }
    let mut shape = Shape::default();
    for p in places.as_chunks::<11>().0 {
        let place = |i: usize| f32::from(i16::from_le_bytes([p[i], p[i + 1]])) * size;
        let way = |i: usize| f32::from(p[i] as i8) / 127.0;
        let kind = if p[10] == 0 { MARBLE + 0.3 } else { GOLD };
        shape.point([place(0), place(2), place(4)], [way(6), way(7), way(8)], [kind, 0.0, 0.0, f32::from(p[9]) / 255.0]);
    }
    shape.order = order.as_chunks::<2>().0.iter().map(|c| u32::from(u16::from_le_bytes(*c))).collect();
    shape.order.iter().all(|i| (*i as usize) < points).then_some(shape)
}

/// How high the hills are that far aside.
const RISE: &Curve = &[(0.0, 0.0), (6.0, 0.10), (18.0, 0.55), (40.0, 1.0), (90.0, 0.8)];

/// The hills to both sides and across the far end, of flat faces. Their
/// tints are how far it is to the three edges, and a number of their own.
pub(super) fn hills() -> Shape {
    const CELL: f32 = 5.0;
    let mut shape = Shape::default();
    let high = |i: i32, j: i32| -> f32 {
        let (x, y) = (i as f32 * CELL, j as f32 * CELL);
        let off = (x.abs() - 15.0).max((y - 150.0) * 0.7);
        if off <= 0.0 {
            return 0.0;
        }
        let mut dice = Dice::new(((i + 400) * 977 + j * 13 + 77) as u32);
        let big = super::shape::ridged(x * 0.021 + 3.3, y * 0.021, 5, 3).powf(1.5);
        // The nearest stay low, so that they do not wall it in.
        let far = 0.55 + 0.45 * step(20.0, 90.0, y);
        // The sun is to be seen between them.
        let gap = 1.0 - 0.62 * (-((x / y.max(8.0) - 0.52) / 0.20).powi(2)).exp();
        on(RISE, off) * gap * far * (3.0 + 30.0 * big + 5.5 * dice.roll()) * (1.0 - 0.35 * step(150.0, 230.0, y)) + 9.0 * step(160.0, 215.0, y)
    };
    let spot = |i: i32, j: i32| [i as f32 * CELL, j as f32 * CELL, high(i, j)];
    let mut dice = Dice::new(9);
    for j in -3..52 {
        for i in -34..34 {
            let corners = [spot(i, j), spot(i + 1, j), spot(i + 1, j + 1), spot(i, j + 1)];
            for t in [[0, 1, 2], [0, 2, 3]] {
                let [a, b, c] = t.map(|k: usize| corners[k]);
                if a[2] + b[2] + c[2] <= 0.0 {
                    continue;
                }
                let n = cross(sub(b, a), sub(c, a));
                let twice = super::shape::dot(n, n).sqrt();
                let tall = |p: V3, q: V3| twice / super::shape::dot(sub(q, p), sub(q, p)).sqrt();
                let own = dice.roll();
                let n = unit(n);
                let at = shape.point(a, n, [tall(b, c), 0.0, 0.0, own]);
                shape.point(b, n, [0.0, tall(c, a), 0.0, own]);
                shape.point(c, n, [0.0, 0.0, tall(a, b), own]);
                shape.face(at, at + 1, at + 2);
            }
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::shape::dot;
    use super::*;

    #[test]
    fn everything_faces_somewhere() {
        let all = [column(4.15), broken(3, 1.6), drum(1.1), pedestal(1.5), steps(2.6, 1.5), gem(), ring(1.0, 0.3, (48, 16), GLOSS), squiggle(), bust(4.5), hills()];
        for (n, shape) in all.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                let faces = [p[3], p[4], p[5]];
                assert!((dot(faces, faces).sqrt() - 1.0).abs() < 0.03, "{n}: {p:?}");
            }
            // Most faces are the way their points say they are.
            let at = |i: u32| -> [f32; 6] { std::array::from_fn(|c| shape.points[i as usize * POINT + c]) };
            let wrong = shape.order.as_chunks::<3>().0.iter().filter(|t| {
                let [a, b, c] = t.map(at);
                let place = |p: [f32; 6]| [p[0], p[1], p[2]];
                dot(cross(sub(place(b), place(a)), sub(place(c), place(a))), [a[3], a[4], a[5]]) < -1e-7
            });
            let wrong = wrong.count() as f32 / (shape.order.len() / 3) as f32;
            assert!(wrong < 0.03, "{n}: {wrong}");
        }
    }

    #[test]
    fn a_bust_that_is_cut_short_is_none() {
        let whole = include_bytes!("../../../../data/holo/bust.mesh");
        assert!(read(whole, 1.0).is_some_and(|s| s.len() > 20_000));
        assert!(read(&whole[..whole.len() - 7], 1.0).is_none());
        assert!(read(b"BUST", 1.0).is_none());
        assert!(read(b"", 1.0).is_none());
    }

    #[test]
    fn the_way_between_the_hills_is_free() {
        for p in hills().points.as_chunks::<POINT>().0 {
            assert!(p[0].abs() >= 14.9 || p[1] > 149.0 || p[2] == 0.0, "{p:?}");
        }
    }
}
