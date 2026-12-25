//! Bare rock in space: a moon and the boulders that drift about, all of them
//! struck by others for a long time.

use std::f32::consts::{PI, TAU};

use super::shape::{add, dot, mix, step, times, unit, Dice, Shape, V3};

/// Soft noise in three directions, -1 to 1.
fn noise(p: V3, seed: u32) -> f32 {
    let cell = p.map(|c| c.floor() as i32);
    let f = p.map(|c| c - c.floor());
    let e = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let at = |x: i32, y: i32, z: i32| {
        let mut h = (cell[0] + x) as u32;
        for c in [(cell[1] + y) as u32, (cell[2] + z) as u32, seed] {
            h = (h ^ (h >> 15)).wrapping_mul(0x9E37_79B1).wrapping_add(c.wrapping_mul(0x85EB_CA77));
        }
        h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE3D);
        ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 8_388_607.5 - 1.0
    };
    let line = |y, z| mix(at(0, y, z), at(1, y, z), e[0]);
    let plane = |z| mix(line(0, z), line(1, z), e[1]);
    mix(plane(0), plane(1), e[2])
}

/// The same with finer and finer noise on it.
fn rough(p: V3, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut part, mut size) = (0.0, 0.5, 1.0);
    for o in 0..octaves {
        sum += part * noise(times(p, size), seed + o);
        part *= 0.52;
        size *= 2.07;
    }
    sum
}

struct Crater {
    at: V3,
    /// How far it reaches, as a part of the ball's radius.
    wide: f32,
    /// 1 fresh, 0 worn away.
    fresh: f32,
}

fn craters(dice: &mut Dice, count: usize, from: f32, to: f32) -> Vec<Crater> {
    (0..count)
        .map(|_| {
            let (z, a) = (dice.between(-1.0, 1.0), dice.between(0.0, TAU));
            let r = (1.0 - z * z).sqrt();
            // Many small ones for each large one.
            let wide = from * (to / from).powf(dice.roll().powf(3.2));
            Crater { at: [r * a.cos(), r * a.sin(), z], wide, fresh: dice.roll() }
        })
        .collect()
}

/// What they do to a point of the ball: how much higher or lower it lies,
/// and how much of that is a hollow.
fn struck(p: V3, craters: &[Crater]) -> (f32, f32) {
    let (mut high, mut hollow) = (0.0, 0.0);
    for c in craters {
        let near = dot(p, c.at);
        // Farther off than its outer slope reaches.
        let reach = 1.9 * c.wide;
        if near < 1.0 - 0.5 * reach * reach {
            continue;
        }
        let x = (2.0 - 2.0 * near).max(0.0).sqrt() / c.wide;
        let (deep, rim) = (c.wide * mix(0.10, 0.22, c.fresh), c.wide * mix(0.025, 0.065, c.fresh));
        if x < 1.0 {
            // A flat floor, walls, and in the larger ones a hill amid.
            let wall = step(0.30, 1.0, x);
            high += mix(-deep, rim, wall);
            hollow += (1.0 - wall) * mix(0.35, 0.7, c.fresh);
            if c.wide > 0.12 {
                high += 0.45 * deep * (-x * x / 0.018).exp();
            }
        } else {
            high += rim * (-(x - 1.0) * 5.0).exp() * step(1.9, 1.4, x);
        }
    }
    (high, hollow)
}

/// A ball of `around` by `up` points, each as far out as `land` says, with
/// how light it is there, how much it lies in the open, and its ice.
fn ball(around: usize, up: usize, whole: f32, land: impl Fn(V3) -> (f32, [f32; 3]) + Sync) -> Shape {
    let mut shape = Shape::default();
    let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 8);
    let rows: Vec<usize> = (0..=up).collect();
    std::thread::scope(|s| {
        let land = &land;
        let parts: Vec<_> = rows
            .chunks(up / workers + 1)
            .map(|rows| {
                s.spawn(move || {
                    let mut part = Vec::new();
                    for j in rows {
                        let (ring, z) = (PI * *j as f32 / up as f32).sin_cos();
                        for i in 0..around {
                            let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
                            let out = [ring * c, ring * s, -z];
                            part.push((out, land(out)));
                        }
                    }
                    part
                })
            })
            .collect();
        for part in parts {
            for (out, (far, [light, open, ice])) in part.join().expect("a part of the ball") {
                shape.point(times(out, far), out, [light, open, ice, whole]);
            }
        }
    });
    let n = around as u32;
    for j in 0..up as u32 {
        for i in 0..n {
            let (a, b) = (j * n + i, j * n + (i + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    shape.smooth_from(0, 0);
    // The points at a pole are all in one place, and most of their faces have
    // no size.
    for (from, faces) in [(0, [0.0, 0.0, -1.0]), (up * around, [0.0, 0.0, 1.0])] {
        for i in from..from + around {
            shape.points[i * super::shape::POINT + 3..][..3].copy_from_slice(&faces);
        }
    }
    shape
}

/// The moon, 1 in radius.
pub(super) fn moon() -> Shape {
    let mut dice = Dice::new(41);
    let mut all = craters(&mut dice, 760, 0.016, 0.30);
    // One that is young and seen from here, with rays thrown out all round.
    let young = unit([-0.42, -0.80, 0.30]);
    all.push(Crater { at: young, wide: 0.135, fresh: 1.0 });
    ball(320, 160, 1.0, |p| {
        let (high, hollow) = struck(p, &all);
        // The dark plains ran full long ago, and lie lower and smoother.
        let plain = step(0.02, 0.20, rough(times(p, 1.5), 7, 4));
        let far = (2.0 - 2.0 * dot(p, young)).max(0.0).sqrt();
        let way = add(p, times(young, -dot(p, young)));
        let ray = step(0.10, 0.55, noise(times(unit(way), 5.5), 23)) * (-far * 2.3).exp() * step(0.10, 0.18, far);
        let light = 0.62 - 0.44 * plain + 0.30 * rough(times(p, 6.0), 11, 4) + 0.75 * ray + 0.35 * (-(far / 0.14).powi(4)).exp();
        let up = high * (1.0 - 0.55 * plain) + 0.030 * rough(times(p, 3.0), 3, 6) * (1.0 - 0.7 * plain) - 0.012 * plain;
        (1.0 + up, [light.clamp(0.0, 1.0), (1.0 - hollow).clamp(0.0, 1.0), 0.0])
    })
}

/// How many kinds of boulder there are.
pub(super) const KINDS: u32 = 5;

/// A boulder, about 1 in radius: longer one way than the other, broken off
/// flat here and there.
pub(super) fn boulder(kind: u32) -> Shape {
    let seed = 100 + 17 * kind;
    let mut dice = Dice::new(seed);
    let long = [dice.between(0.95, 1.35), dice.between(0.70, 0.95), dice.between(0.58, 0.85)];
    let all = craters(&mut dice, 46, 0.07, 0.55);
    let cuts: Vec<(V3, f32)> = (0..7)
        .map(|_| (unit([dice.about(1.0), dice.about(1.0), dice.about(1.0)]), dice.between(0.72, 0.95)))
        .collect();
    // Two of the kinds have ice in their cracks.
    let icy = kind % 3 == 1;
    ball(80, 40, 0.0, |p| {
        let mut far = 1.0 / dot(p, [p[0] / (long[0] * long[0]), p[1] / (long[1] * long[1]), p[2] / (long[2] * long[2])]).sqrt();
        far *= 1.0 + 0.34 * rough(times(p, 1.3), seed, 3);
        for (way, off) in &cuts {
            let toward = dot(p, *way);
            if toward > 0.05 {
                // Flat, but not as a knife leaves it.
                let flat = off / toward * (1.0 + 0.05 * rough(times(p, 5.0), seed + 5, 3));
                far = if far > flat { mix(far, flat, 0.85) } else { far };
            }
        }
        let (high, hollow) = struck(p, &all);
        let fine = rough(times(p, 4.2), seed + 9, 5);
        far += 0.9 * high + 0.085 * fine;
        let vein = 1.0 - (6.0 * rough(times(p, 1.8), seed + 31, 4)).abs();
        let ice = if icy { step(0.35, 0.9, vein) * 0.9 } else { 0.0 };
        let light = 0.45 + 0.55 * rough(times(p, 2.6), seed + 3, 4) + 0.25 * fine;
        (far, [light.clamp(0.0, 1.0), (1.0 - 0.9 * hollow + 0.5 * fine).clamp(0.0, 1.0), ice])
    })
}

#[cfg(test)]
mod tests {
    use super::super::shape::{cross, sub, POINT};
    use super::*;

    #[test]
    fn rocks_are_whole_and_face_outward() {
        for shape in (0..KINDS).map(boulder).chain([moon()]) {
            assert!(shape.points.iter().all(|v| v.is_finite()));
            let spot = |i: u32| -> V3 { std::array::from_fn(|c| shape.points[i as usize * POINT + c]) };
            for p in shape.points.as_chunks::<POINT>().0 {
                let r = dot([p[0], p[1], p[2]], [p[0], p[1], p[2]]).sqrt();
                assert!((0.3..1.9).contains(&r), "{r}");
                let n = dot([p[3], p[4], p[5]], [p[3], p[4], p[5]]).sqrt();
                assert!((n - 1.0).abs() < 1e-3, "{n}");
            }
            let wrong = shape.order.as_chunks::<3>().0.iter().filter(|t| {
                let [a, b, c] = [spot(t[0]), spot(t[1]), spot(t[2])];
                dot(cross(sub(b, a), sub(c, a)), a) < -1e-7
            });
            assert!(wrong.count() * 100 < shape.order.len() / 3);
        }
    }

    #[test]
    fn a_crater_has_a_floor_and_a_rim() {
        let one = [Crater { at: [0.0, 0.0, 1.0], wide: 0.2, fresh: 1.0 }];
        let at = |x: f32| struck(unit([x, 0.0, 1.0]), &one);
        assert!(at(0.08).0 < -0.02 && at(0.08).1 > 0.5);
        assert!(at(0.205).0 > 0.008 && at(0.205).1 < 0.1);
        assert_eq!(at(0.6), (0.0, 0.0));
    }
}
