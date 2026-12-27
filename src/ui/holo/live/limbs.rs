//! Bare limbs with snow on them, which birds know their places on, and how
//! high something comes to rest that sits down in a wood.

use super::bare::TWIG;
use super::conifers::{what, SNOW};
use super::shape::{add, cross, mix, noise, step, times, unit, Dice, Shape, POINT, V3};
use super::stand::{Crowd, Place};

/// A thing as it is drawn, and as rays meet it.
#[derive(Default)]
pub(super) struct Both {
    pub(super) drawn: Shape,
    pub(super) met: Shape,
}

impl Both {
    /// One that is the same for both.
    pub(super) fn same(shape: Shape) -> Self {
        Self { met: shape.clone(), drawn: shape }
    }

    pub(super) fn tube(&mut self, path: &[V3], radii: &[f32], sides: usize, tint: impl Fn(f32) -> [f32; 4]) {
        self.drawn.tube(path, radii, sides, &tint);
        self.met.tube(path, radii, sides.min(5), tint);
    }
}

pub(super) fn along(path: &[V3], t: f32) -> (V3, V3) {
    let at = t.clamp(0.0, 0.9999) * (path.len() - 1) as f32;
    let (i, part) = (at as usize, at.fract());
    let way: V3 = std::array::from_fn(|c| path[i + 1][c] - path[i][c]);
    (add(path[i], times(way, part)), unit(way))
}

pub(super) fn aside(way: V3) -> V3 {
    unit(cross(way, [0.013, 0.021, 1.0]))
}

pub(super) fn path_long(path: &[V3]) -> f32 {
    path.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]).hypot(w[1][2] - w[0][2])).sum()
}

/// The snow that keeps its balance along a bare limb `r` thick: higher than
/// wide, and gone in places.
pub(super) fn ridge(into: &mut Both, seed: u32, path: &[V3], r: f32, open: f32) {
    let long = path_long(path);
    let build = |shape: &mut Shape, rows: usize, columns: usize| {
        let (first, start) = (shape.len(), shape.order.len());
        for j in 0..rows {
            let t = j as f32 / (rows - 1) as f32;
            let (at, way) = along(path, t);
            let side = aside(way);
            let up = unit(add(cross(side, way), [0.0, 0.0, 0.8]));
            let m = t * long;
            let there = step(0.20, 0.40, 0.7 * noise(m * 4.3, seed as f32, seed) + 0.3 * noise(m * 17.0, seed as f32, seed + 2)) * step(0.0, 0.05, m.min(long - m));
            // Where there is none it draws in under the bark, or it would end
            // like a pipe that was sawn off.
            let whole = there.sqrt();
            let r = r * (1.15 - 0.80 * t);
            let level = (1.0 - way[2] * way[2]).max(0.0).sqrt();
            let high = there * level * (0.7 * r + 0.020 * (r / 0.016).min(1.0)) * (0.35 + 0.85 * noise(m * 14.0, 3.0, seed + 1) + 0.40 * noise(m * 47.0, 5.0, seed + 4));
            let wide = (r * 0.92 + 0.35 * high) * whole * (0.86 + 0.28 * noise(m * 31.0, 9.0, seed + 5));
            for i in 0..columns {
                let a = i as f32 / (columns - 1) as f32 * 2.0 - 1.0;
                let (sin, cos) = (a * 1.75).sin_cos();
                let p = add(at, add(times(side, wide * sin), times(up, (r * 0.45 + (high + 0.25 * r) * cos.max(-0.2)) * whole - 0.15 * r * (1.0 - whole))));
                shape.point(p, [0.0, 0.0, 1.0], [what(SNOW, open), a, 0.5, (high + 0.5 * r).max(0.001)]);
            }
        }
        let n = columns as u32;
        for j in 0..rows as u32 - 1 {
            for i in 0..n - 1 {
                let a = first as u32 + j * n + i;
                shape.quad(a, a + 1, a + n + 1, a + n);
            }
        }
        shape.smooth_from(first, start);
    };
    build(&mut into.drawn, ((long / 0.014) as usize).clamp(8, 180), 9);
    build(&mut into.met, ((long / 0.09) as usize).clamp(4, 30), 4);
}

/// A bare limb the birds know: the way it goes, how thick it is where it
/// starts, and where along it the snow has been trodden off.
pub(super) struct Limb {
    pub(super) way: &'static [V3],
    pub(super) r: f32,
    pub(super) bare: &'static [f32],
}

/// Twigs that leave a limb, and theirs.
fn sprout(into: &mut Both, dice: &mut Dice, at: V3, way: V3, long: f32, r: f32, left: u32) {
    let mut path = vec![at];
    let mut way = way;
    for _ in 0..4 {
        way = unit(add(way, [dice.about(0.20), dice.about(0.20), dice.about(0.16) + 0.05]));
        path.push(add(path[path.len() - 1], times(way, long / 4.0)));
    }
    let radii: Vec<f32> = (0..5).map(|i| r * mix(1.0, 0.35, i as f32 / 4.0)).collect();
    let tint = [what(TWIG, 0.9), 0.0, (r * 40.0).clamp(0.0, 1.0), 0.0];
    into.drawn.tube(&path, &radii, 6, |_| tint);
    into.met.tube(&path, &radii, 3, |_| tint);
    if way[2].abs() < 0.8 {
        ridge(into, (dice.roll() * 9000.0) as u32, &path, r * 0.9, 0.95);
    }
    if left > 0 {
        for n in 0..3 {
            let from = path[1 + n];
            let side = unit(cross(way, [dice.about(1.0), dice.about(1.0), 1.0]));
            let out = unit(add(way, times(side, if n % 2 == 0 { 0.9 } else { -0.9 })));
            let (l, thin) = (long * dice.between(0.45, 0.75), r * 0.55);
            sprout(into, dice, from, out, l, thin, left - 1);
        }
    }
}

/// A smooth way through a limb's points.
fn through(way: &[V3], t: f32) -> V3 {
    let last = way.len() - 1;
    let at = t.clamp(0.0, 0.9999) * last as f32;
    let (i, f) = (at as usize, at.fract());
    let p = |k: i32| way[(i as i32 + k).clamp(0, last as i32) as usize];
    std::array::from_fn(|c| {
        let (a, b, d, e) = (p(-1)[c], p(0)[c], p(1)[c], p(2)[c]);
        b + 0.5 * f * (d - a + f * (2.0 * a - 5.0 * b + 4.0 * d - e + f * (3.0 * (b - d) + e - a)))
    })
}

/// The `n`th limb of a wood, with its twigs and what snow is left on it.
pub(super) fn limb(n: usize, Limb { way, r, bare }: &Limb) -> Both {
    let (mut into, mut dice) = (Both::default(), Dice::new(400 + n as u32));
    let crooked = |t: f32| {
        let k = n as f32 * 7.0;
        add(through(way, t), [0.0, 0.03 * (noise(t * 6.0, k, 5) - 0.5), 0.05 * (noise(t * 7.0, k + 3.0, 6) - 0.5)])
    };
    let path: Vec<V3> = (0..=40).map(|i| crooked(i as f32 / 40.0)).collect();
    let thick = |t: f32| r * (1.0 - 0.72 * t) * (0.92 + 0.22 * noise(t * 23.0, n as f32, 7));
    let radii: Vec<f32> = (0..=40).map(|i| thick(i as f32 / 40.0)).collect();
    let tint = [what(TWIG, 0.9), 0.0, 0.8, 0.0];
    into.drawn.tube(&path, &radii, 12, |_| tint);
    into.met.tube(&path, &radii, 5, |_| tint);
    // The snow lies from one trodden place to the next.
    let mut from = 0.02;
    for to in bare.iter().map(|b| b - 0.045).chain([1.0]) {
        if to - from > 0.04 {
            let some: Vec<V3> = (0..=16).map(|i| crooked(mix(from, to, i as f32 / 16.0))).collect();
            ridge(&mut into, 40 + n as u32, &some, thick(0.5 * (from + to)), 0.95);
        }
        from = to + 0.09;
    }
    for k in 0..9 {
        let t = 0.14 + 0.84 * (k as f32 + 0.5 * dice.roll()) / 9.0;
        if bare.iter().any(|b| (b - t).abs() < 0.05) {
            continue;
        }
        let (at, next) = (crooked(t), crooked((t + 0.04).min(1.0)));
        let ahead = unit(std::array::from_fn(|c| next[c] - at[c]));
        let side = unit(cross(ahead, [0.0, 0.0, 1.0]));
        let out = unit(add(add(times(ahead, 0.8), times(side, if k % 2 == 0 { 0.7 } else { -0.7 })), [0.0, 0.0, dice.between(-0.25, 0.55)]));
        let long = dice.between(0.25, 0.50) * (1.2 - 0.6 * t);
        sprout(&mut into, &mut dice, at, out, long, thick(t) * 0.42, 1);
    }
    into
}

/// How high something would come to rest that is let go of at a place: on
/// what stands there, each `turned` as its shaders have it, or on the `land`.
pub(super) fn lands_on(crowd: &Crowd, turned: fn(&Place) -> [f32; 12], land: impl Fn(f32, f32) -> f32, [x, y, from]: V3) -> f32 {
    let mut best = land(x, y);
    for (kind, (first, count)) in crowd.kinds.iter().zip(&crowd.places.runs) {
        for place in &crowd.places.all[*first as usize..(first + count) as usize] {
            if (place[0][0] - x).hypot(place[0][1] - y) > 6.0 && place[0][0] != 0.0 {
                continue;
            }
            let m = turned(place);
            let at = |i: u32| -> V3 {
                let p = &kind.points[i as usize * POINT..];
                std::array::from_fn(|r| m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3])
            };
            for t in kind.order.as_chunks::<3>().0 {
                let a = at(t[0]);
                if (a[0] - x).abs() > 0.6 || (a[1] - y).abs() > 0.6 || a[2] > from + 0.6 {
                    continue;
                }
                let (b, c) = (at(t[1]), at(t[2]));
                let all = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                let v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / all;
                let w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / all;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    let z = a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w;
                    if z < from && z > best {
                        best = z;
                    }
                }
            }
        }
    }
    best
}

/// Where a bird's feet are on a limb, and which way that goes there.
pub(super) fn on_limb(limb: &Limb, which: usize) -> (V3, V3) {
    let t = limb.bare[which];
    let (at, next) = (through(limb.way, t), through(limb.way, (t + 0.05).min(1.0)));
    (at, unit(std::array::from_fn(|c| next[c] - at[c])))
}
