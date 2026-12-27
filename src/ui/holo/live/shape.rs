//! What the scenes are built of: meshes put together point by point, and the
//! noise that makes them uneven. Always the same, run after run.

use std::f32::consts::TAU;

pub(super) type V3 = [f32; 3];

pub(super) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn times(a: V3, by: f32) -> V3 {
    a.map(|c| c * by)
}

pub(super) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(super) fn unit(a: V3) -> V3 {
    times(a, 1.0 / dot(a, a).sqrt().max(1e-9))
}

pub(super) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(super) fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Numbers that look like chance (xorshift).
#[derive(Clone)]
pub(super) struct Dice(u32);

impl Dice {
    pub(super) fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// 0 to 1.
    pub(super) fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub(super) fn between(&mut self, from: f32, to: f32) -> f32 {
        mix(from, to, self.roll())
    }

    /// Around 0, most of it within `wide`.
    pub(super) fn about(&mut self, wide: f32) -> f32 {
        (self.roll() + self.roll() + self.roll() - 1.5) * 1.15 * wide
    }
}

fn hashed(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 13)).wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_215.0
}

/// Soft noise, 0 to 1, a hill or a hollow a unit.
pub(super) fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - i), ease(y - j));
    let (i, j) = (i as i32, j as i32);
    let at = |a, b| hashed(i + a, j + b, seed);
    mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
}

/// The same with finer and finer noise on it, -1 to 1.
pub(super) fn rough(x: f32, y: f32, seed: u32, octaves: u32, keep: f32) -> f32 {
    let (mut sum, mut all, mut part, mut size) = (0.0, 0.0, 1.0, 1.0);
    for o in 0..octaves {
        // Each turned a little, or the grid shows.
        let (s, c) = (0.7 * o as f32).sin_cos();
        let (u, v) = ((x * c - y * s) * size, (x * s + y * c) * size);
        sum += part * (2.0 * noise(u, v, seed + o) - 1.0);
        all += part;
        part *= keep;
        size *= 2.03;
    }
    sum / all
}

/// Crests and gullies, 0 to 1.
pub(super) fn ridged(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut all, mut part, mut size, mut last) = (0.0, 0.0, 1.0, 1.0, 1.0);
    for o in 0..octaves {
        let (s, c) = (0.9 * o as f32 + 0.4).sin_cos();
        let (u, v) = ((x * c - y * s) * size, (x * s + y * c) * size);
        let crest = 1.0 - (2.0 * noise(u, v, seed + o) - 1.0).abs();
        let crest = crest * crest * last;
        sum += part * crest;
        all += part;
        last = (crest * 1.6).clamp(0.0, 1.0);
        part *= 0.5;
        size *= 2.1;
    }
    sum / all
}

/// Some value along something, given at a few places: a curve through them
/// that never swings past them.
pub(super) type Curve = [(f32, f32)];

pub(super) fn on(curve: &Curve, t: f32) -> f32 {
    let last = curve.len() - 1;
    if t <= curve[0].0 {
        return curve[0].1;
    }
    if t >= curve[last].0 {
        return curve[last].1;
    }
    let i = curve.iter().rposition(|p| p.0 <= t).unwrap_or(0).min(last - 1);
    let slope = |k: usize| (curve[k + 1].1 - curve[k].1) / (curve[k + 1].0 - curve[k].0);
    let lean = |k: usize| match k {
        0 => slope(0),
        k if k == last => slope(last - 1),
        k => {
            let (a, b) = (slope(k - 1), slope(k));
            if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
        }
    };
    let ((x0, y0), (x1, y1)) = (curve[i], curve[i + 1]);
    let (wide, s) = (x1 - x0, (t - x0) / (x1 - x0));
    let (s2, s3) = (s * s, s * s * s);
    y0 * (2.0 * s3 - 3.0 * s2 + 1.0) + lean(i) * wide * (s3 - 2.0 * s2 + s) + y1 * (3.0 * s2 - 2.0 * s3) + lean(i + 1) * wide * (s3 - s2)
}

/// How many floats a point has: where it is, which way it faces, and four
/// for its shader to make of what it will.
pub(super) const POINT: usize = 10;
pub(super) const PARTS: [i32; 3] = [3, 3, 4];

#[derive(Clone, Default)]
pub(super) struct Shape {
    pub(super) points: Vec<f32>,
    pub(super) order: Vec<u32>,
}

impl Shape {
    pub(super) fn len(&self) -> usize {
        self.points.len() / POINT
    }

    pub(super) fn point(&mut self, at: V3, faces: V3, tint: [f32; 4]) -> u32 {
        self.points.extend(at);
        self.points.extend(faces);
        self.points.extend(tint);
        self.len() as u32 - 1
    }

    pub(super) fn face(&mut self, a: u32, b: u32, c: u32) {
        self.order.extend([a, b, c]);
    }

    pub(super) fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.order.extend([a, b, c, a, c, d]);
    }

    fn at(&self, i: usize) -> V3 {
        std::array::from_fn(|c| self.points[i * POINT + c])
    }

    /// Let the points from `first` on face as the surface there does.
    pub(super) fn smooth_from(&mut self, first: usize, order_from: usize) {
        let mut faces = vec![[0.0; 3]; self.len() - first];
        for t in self.order[order_from..].as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.at(i as usize));
            let n = cross(sub(b, a), sub(c, a));
            for i in t {
                let sum = &mut faces[*i as usize - first];
                *sum = add(*sum, n);
            }
        }
        for (i, n) in faces.into_iter().enumerate() {
            let n = unit(n);
            let from = (first + i) * POINT + 3;
            self.points[from..from + 3].copy_from_slice(&n);
        }
    }

    /// A grid of `across` by `along` points, each where `at` puts it.
    pub(super) fn sheet(across: usize, along: usize, mut at: impl FnMut(f32, f32) -> (V3, V3, [f32; 4])) -> Self {
        let mut shape = Self::default();
        for j in 0..along {
            for i in 0..across {
                let (p, n, t) = at(i as f32 / (across - 1) as f32, j as f32 / (along - 1) as f32);
                shape.point(p, n, t);
            }
        }
        let w = across as u32;
        for j in 0..along as u32 - 1 {
            for i in 0..w - 1 {
                let a = j * w + i;
                shape.quad(a, a + 1, a + w + 1, a + w);
            }
        }
        shape
    }

    /// A closed body: rings of points from its front, 0, to its back, 1, each
    /// where `at` puts it by how far down that is and an angle round it.
    pub(super) fn loft(&mut self, (rings, sides): (usize, usize), at: impl Fn(f32, f32) -> V3, tint: impl Fn(f32, f32) -> [f32; 4]) {
        let (first, from) = (self.len(), self.order.len());
        for i in 0..=rings {
            for k in 0..sides {
                let (t, a) = (i as f32 / rings as f32, TAU * k as f32 / sides as f32);
                self.point(at(t, a), [0.0, 0.0, 1.0], tint(t, a));
            }
        }
        let n = sides as u32;
        for i in 0..rings as u32 {
            for k in 0..n {
                let (a, b) = (first as u32 + i * n + k, first as u32 + i * n + (k + 1) % n);
                self.quad(a, a + n, b + n, b);
            }
        }
        self.smooth_from(first, from);
    }

    /// A tube along `path`, as thick as `radii` say, closed at its end.
    pub(super) fn tube(&mut self, path: &[V3], radii: &[f32], sides: usize, tint: impl Fn(f32) -> [f32; 4]) {
        let first = self.len() as u32;
        let last = path.len() - 1;
        for (i, (at, r)) in path.iter().zip(radii).enumerate() {
            let ahead = unit(sub(path[(i + 1).min(last)], path[i.saturating_sub(1)]));
            let side = unit(cross(ahead, [0.31, 0.22, 0.92]));
            let other = cross(ahead, side);
            for k in 0..sides {
                let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
                let out = add(times(side, c), times(other, s));
                self.point(add(*at, times(out, *r)), out, tint(i as f32 / last as f32));
            }
        }
        let n = sides as u32;
        for i in 0..last as u32 {
            for k in 0..n {
                let (a, b) = (first + i * n + k, first + i * n + (k + 1) % n);
                self.quad(a, b, b + n, a + n);
            }
        }
        let ahead = unit(sub(path[last], path[last - 1]));
        let tip = self.point(add(path[last], times(ahead, radii[last] * 0.8)), ahead, tint(1.0));
        for k in 0..n {
            let ring = first + last as u32 * n;
            self.face(ring + k, ring + (k + 1) % n, tip);
        }
    }

    /// It drawn out along each of its axes.
    pub(super) fn sized(mut self, by: V3) -> Self {
        for p in self.points.as_chunks_mut::<POINT>().0 {
            let n = unit([p[3] / by[0], p[4] / by[1], p[5] / by[2]]);
            for c in 0..3 {
                (p[c], p[3 + c]) = (p[c] * by[c], n[c]);
            }
        }
        self
    }

    /// Another shape, turned by `turn` about its foot, `size` as large and
    /// put down at `at`.
    pub(super) fn put(&mut self, other: &Shape, at: V3, turn: f32, size: f32) {
        let first = self.len() as u32;
        let (s, c) = turn.sin_cos();
        let round = |v: V3| [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]];
        for p in other.points.as_chunks::<POINT>().0 {
            let place = add(times(round([p[0], p[1], p[2]]), size), at);
            self.point(place, round([p[3], p[4], p[5]]), [p[6], p[7], p[8], p[9]]);
        }
        self.order.extend(other.order.iter().map(|i| i + first));
    }
}

/// Which way the ground `land` faces at a place.
pub(super) fn faces(land: impl Fn(f32, f32) -> f32, x: f32, y: f32, by: f32) -> V3 {
    let (dx, dy) = (land(x + by, y) - land(x - by, y), land(x, y + by) - land(x, y - by));
    unit([-dx, -dy, 2.0 * by])
}
