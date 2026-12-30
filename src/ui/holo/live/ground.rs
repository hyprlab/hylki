//! How high the reef is at a place, and whether that is bare stone and sand
//! there or something that lives.

use super::kept::keeps;
use super::shape::{mix, unit, Shape, V3};
use super::stand::{stands, Place};

pub(super) type V2 = [f32; 2];

/// What something is that stands there.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Make {
    Stone,
    /// It lives, and is firm.
    Coral,
    /// It gives way, or stings: it is only in the way.
    Soft,
}

/// How high the reef is at a place, with all that is firm on it.
#[derive(Clone)]
pub(super) struct Ground {
    high: Vec<f32>,
    /// The same with what gives way: fans, soft corals and the like.
    tall: Vec<f32>,
    /// The highest of that a hand's breadth around, to find a way quickly.
    about: Vec<f32>,
    /// Two smooth covers over all of it, nowhere lower than what is below: one
    /// for those that swim along, and a steeper one.
    lids: [Vec<f32>; 2],
    /// The same without its edges: how high a body lies on it.
    soft: Vec<f32>,
    /// Whether nothing lives on top there: it is stone or sand.
    bare: Vec<bool>,
    /// How much lives round about: 0 to 1.
    wild: Vec<f32>,
}
keeps!(Ground { high, tall, about, lids, soft, bare, wild });

impl Ground {
    const FROM: V2 = [-8.6, 2.0];
    const CELL: f32 = 0.055;
    const WIDE: usize = 320;
    const DEEP: usize = 230;

    fn place(n: usize) -> V2 {
        [Self::FROM[0] + (n % Self::WIDE) as f32 * Self::CELL, Self::FROM[1] + (n / Self::WIDE) as f32 * Self::CELL]
    }

    /// Of the bottom `bed` and what stands on it: a shape, a place of it, and
    /// what that is.
    pub(super) fn new<'a>(bed: impl Fn(f32, f32) -> f32, stand: impl Iterator<Item = (&'a Shape, &'a Place, Make)>) -> Self {
        let low: Vec<f32> = (0..Self::WIDE * Self::DEEP).map(|n| bed(Self::place(n)[0], Self::place(n)[1])).collect();
        let near: Vec<_> = stand
            .filter(|(_, place, _)| {
                let ([u, v], reach) = (Self::cell([place[0][0], place[0][1]]), 1.5 * place[1][0] / Self::CELL);
                u > -reach && v > -reach && u < Self::WIDE as f32 + reach && v < Self::DEEP as f32 + reach
            })
            .collect();
        // Each takes some of them, one here and one there, and in the end the
        // highest of all counts.
        let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 12);
        let laid = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..hands).map(|h| s.spawn({ let (low, near) = (&low, &near); move || Self::lay(low, near.iter().skip(h).step_by(hands)) })).collect();
            jobs.into_iter().map(|job| job.join().expect("the ground")).collect::<Vec<_>>()
        });
        let (mut high, mut tall, mut bare) = (low.clone(), low, vec![true; Self::WIDE * Self::DEEP]);
        for (firm, top, stone) in laid {
            for n in 0..high.len() {
                high[n] = high[n].max(firm[n]);
                if top[n] > tall[n] {
                    (tall[n], bare[n]) = (top[n], stone[n]);
                }
            }
        }
        let mut soft = high.clone();
        for _ in 0..2 {
            soft = Self::blurred(&soft, 5);
        }
        let mut wild: Vec<f32> = bare.iter().map(|b| f32::from(u8::from(!b))).collect();
        for _ in 0..2 {
            wild = Self::blurred(&wild, 2);
        }
        let most = |of: &[f32], by: i32, (dx, dy): (i32, i32)| -> Vec<f32> {
            let at = |i: i32, j: i32| of[j.clamp(0, Self::DEEP as i32 - 1) as usize * Self::WIDE + i.clamp(0, Self::WIDE as i32 - 1) as usize];
            (0..of.len() as i32).map(|n| (-by..=by).map(|k| at(n % Self::WIDE as i32 + k * dx, n / Self::WIDE as i32 + k * dy)).fold(f32::MIN, f32::max)).collect()
        };
        let about = most(&most(&tall, 4, (1, 0)), 4, (0, 1));
        let lids = [0.75, 1.8].map(|steep| Self::covered(&tall, steep));
        Self { high, tall, about, lids, soft, bare, wild }
    }

    /// How high some of the things reach: those that are firm, and all of
    /// them, and whether that is stone.
    fn lay<'a>(low: &[f32], some: impl Iterator<Item = &'a (&'a Shape, &'a Place, Make)>) -> (Vec<f32>, Vec<f32>, Vec<bool>) {
        let (mut high, mut tall, mut stone) = (low.to_vec(), low.to_vec(), vec![true; low.len()]);
        for (shape, place, make) in some {
            let m = stands(place);
            let points: Vec<V3> = shape
                .points
                .as_chunks::<{ super::shape::POINT }>()
                .0
                .iter()
                .map(|p| std::array::from_fn(|r| m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]))
                .collect();
            for t in shape.order.as_chunks::<3>().0 {
                Self::cover(t.map(|i| points[i as usize]), |n, z| {
                    if z > tall[n] {
                        (tall[n], stone[n]) = (z, *make == Make::Stone);
                    }
                    if *make != Make::Soft {
                        high[n] = high[n].max(z);
                    }
                });
            }
        }
        (high, tall, stone)
    }

    fn cell([x, y]: V2) -> V2 {
        [(x - Self::FROM[0]) / Self::CELL, (y - Self::FROM[1]) / Self::CELL]
    }

    /// Which places a triangle is above, and how high there.
    fn cover(t: [V3; 3], mut lay: impl FnMut(usize, f32)) {
        let [a, b, c] = t.map(|p| Self::cell([p[0], p[1]]));
        let span = |k: usize, most: usize| {
            let (low, up) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            (low.ceil().max(0.0) as usize, (up.floor() + 1.0).clamp(0.0, most as f32) as usize)
        };
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            return;
        }
        for j in span(1, Self::DEEP).0..span(1, Self::DEEP).1 {
            for i in span(0, Self::WIDE).0..span(0, Self::WIDE).1 {
                let (x, y) = (i as f32 - a[0], j as f32 - a[1]);
                let v = (x * (c[1] - a[1]) - y * (c[0] - a[0])) / area;
                let w = (y * (b[0] - a[0]) - x * (b[1] - a[1])) / area;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    let (n, z) = (j * Self::WIDE + i, t[0][2] * (1.0 - v - w) + t[1][2] * v + t[2][2] * w);
                    lay(n, z);
                }
            }
        }
    }

    /// A cover over `tall` that is no steeper than that anywhere.
    fn covered(tall: &[f32], steep: f32) -> Vec<f32> {
        let mut lid = tall.to_vec();
        let (wide, count) = (Self::WIDE as i32, tall.len() as i32);
        // From one corner to the other and back, each as high as those before
        // it let it be low.
        for back in [false, true] {
            for n in 0..count {
                let n = if back { count - 1 - n } else { n };
                let (i, j) = (n % wide, n / wide);
                for (dx, dy, far) in [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, std::f32::consts::SQRT_2), (1, -1, std::f32::consts::SQRT_2)] {
                    let (x, y) = if back { (i - dx, j - dy) } else { (i + dx, j + dy) };
                    if (0..wide).contains(&x) && (0..Self::DEEP as i32).contains(&y) {
                        lid[n as usize] = lid[n as usize].max(lid[(y * wide + x) as usize] - steep * far * Self::CELL);
                    }
                }
            }
        }
        // Rounded where it bends, and as much higher as that may take off.
        let mut lid = Self::blurred(&Self::blurred(&lid, 5), 5);
        lid.iter_mut().for_each(|v| *v += steep * 5.0 * Self::CELL * std::f32::consts::SQRT_2);
        lid
    }

    fn blurred(from: &[f32], by: i32) -> Vec<f32> {
        let pass = |from: &[f32], (dx, dy): (i32, i32)| -> Vec<f32> {
            let at = |i: i32, j: i32| from[j.clamp(0, Self::DEEP as i32 - 1) as usize * Self::WIDE + i.clamp(0, Self::WIDE as i32 - 1) as usize];
            (0..from.len() as i32)
                .map(|n| {
                    let (i, j) = (n % Self::WIDE as i32, n / Self::WIDE as i32);
                    (-by..=by).map(|k| at(i + k * dx, j + k * dy)).sum::<f32>() / (2 * by + 1) as f32
                })
                .collect()
        };
        pass(&pass(from, (1, 0)), (0, 1))
    }

    fn read(of: &[f32], at: V2) -> f32 {
        let [u, v] = Self::cell(at);
        let (u, v) = (u.clamp(0.0, Self::WIDE as f32 - 1.01), v.clamp(0.0, Self::DEEP as f32 - 1.01));
        let (i, j, s, t) = (u as usize, v as usize, u.fract(), v.fract());
        let four = |a: usize, b: usize| of[(j + b) * Self::WIDE + i + a];
        mix(mix(four(0, 0), four(1, 0), s), mix(four(0, 1), four(1, 1), s), t)
    }

    pub(super) fn at(&self, at: V2) -> f32 {
        Self::read(&self.high, at)
    }

    pub(super) fn soft(&self, at: V2) -> f32 {
        Self::read(&self.soft, at)
    }

    /// Which way it faces, by and large.
    pub(super) fn up(&self, [x, y]: V2) -> V3 {
        let by = 0.18;
        unit([self.soft([x - by, y]) - self.soft([x + by, y]), self.soft([x, y - by]) - self.soft([x, y + by]), 2.0 * by])
    }

    /// Whether all is bare as far as `r` around a place.
    pub(super) fn is_bare(&self, [x, y]: V2, r: f32) -> bool {
        let by = (r / Self::CELL).ceil() as i32;
        let [u, v] = Self::cell([x, y]).map(|c| c.round() as i32);
        (-by..=by).flat_map(|j| (-by..=by).map(move |i| (i, j))).filter(|(i, j)| i * i + j * j <= by * by).all(|(i, j)| {
            let (i, j) = (u + i, v + j);
            (0..Self::WIDE as i32).contains(&i) && (0..Self::DEEP as i32).contains(&j) && self.bare[j as usize * Self::WIDE + i as usize]
        })
    }

    /// Which way less lives, and how much less.
    pub(super) fn barer(&self, [x, y]: V2) -> V2 {
        let (by, wild) = (0.08, |at: V2| Self::read(&self.wild, at));
        [(wild([x - by, y]) - wild([x + by, y])) / (2.0 * by), (wild([x, y - by]) - wild([x, y + by])) / (2.0 * by)]
    }

    /// The easiest way from one place to another over the ground, in steps of
    /// `PACE`. `costs` says how hard a place is to cross, if one can at all.
    pub(super) fn way(&self, from: V2, to: V2, costs: impl Fn(V2) -> Option<f32>) -> Option<Vec<V2>> {
        const PACE: f32 = 0.15;
        let (wide, deep) = ((Self::WIDE as f32 * Self::CELL / PACE) as usize, (Self::DEEP as f32 * Self::CELL / PACE) as usize);
        let cell = |at: V2| {
            let [i, j] = [0, 1].map(|c| ((at[c] - Self::FROM[c]) / PACE).round().max(0.0) as usize);
            j.min(deep - 1) * wide + i.min(wide - 1)
        };
        let place = |n: usize| [Self::FROM[0] + (n % wide) as f32 * PACE, Self::FROM[1] + (n / wide) as f32 * PACE];
        let (start, end) = (cell(from), cell(to));
        let mut known: Vec<Option<Option<f32>>> = vec![None; wide * deep];
        let mut best = vec![f32::MAX; wide * deep];
        let mut came = vec![usize::MAX; wide * deep];
        let mut next = std::collections::BinaryHeap::from([(std::cmp::Reverse(0_u32), start)]);
        best[start] = 0.0;
        while let Some((_, n)) = next.pop() {
            if n == end {
                let mut way = vec![to];
                let mut n = came[end];
                while n != usize::MAX && n != start {
                    way.push(place(n));
                    n = came[n];
                }
                way.push(from);
                way.reverse();
                return Some(way);
            }
            let (i, j) = ((n % wide) as i32, (n / wide) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (x, y) = (i + dx, j + dy);
                if x < 0 || y < 0 || x >= wide as i32 || y >= deep as i32 {
                    continue;
                }
                let m = y as usize * wide + x as usize;
                let cost = *known[m].get_or_insert_with(|| costs(place(m)));
                let Some(cost) = cost.or((m == end).then_some(1.0)) else {
                    continue;
                };
                let climbs = (self.at(place(m)) - self.at(place(n))).abs();
                let all = best[n] + ((dx * dx + dy * dy) as f32).sqrt() * PACE * cost + 1.5 * climbs;
                if all < best[m] {
                    (best[m], came[m]) = (all, n);
                    next.push((std::cmp::Reverse((all * 10_000.0) as u32), m));
                }
            }
        }
        None
    }

    /// How high one has to be there to pass over everything with ease.
    pub(super) fn lid(&self, at: V2) -> f32 {
        Self::read(&self.lids[0], at)
    }

    /// The same for one that may go up and down more steeply.
    pub(super) fn steep_lid(&self, at: V2) -> f32 {
        Self::read(&self.lids[1], at)
    }

    /// The highest of everything close by.
    pub(super) fn about(&self, at: V2) -> f32 {
        Self::read(&self.about, at)
    }

    /// The highest of everything as far as `r` around a place: nothing that
    /// swims above that touches anything.
    pub(super) fn crown(&self, at: V2, r: f32) -> f32 {
        let [u, v] = Self::cell(at);
        let by = r / Self::CELL + 0.5;
        let span = |c: f32, most: usize| ((c - by).ceil().clamp(0.0, most as f32 - 1.0) as usize, (c + by).floor().clamp(0.0, most as f32 - 1.0) as usize);
        let ((left, right), (near, far)) = (span(u, Self::WIDE), span(v, Self::DEEP));
        let mut most = f32::MIN;
        for j in near..=far {
            for i in left..=right {
                if (i as f32 - u).hypot(j as f32 - v) <= by.max(0.75) {
                    most = most.max(self.tall[j * Self::WIDE + i]);
                }
            }
        }
        most
    }

    /// The highest of what is firm as far as `r` around a place, more or
    /// less.
    pub(super) fn top(&self, [x, y]: V2, r: f32) -> f32 {
        let around = (0..8).map(|n| (n as f32 * std::f32::consts::FRAC_PI_4).sin_cos());
        around.map(|(s, c)| self.at([x + c * r, y + s * r])).fold(self.at([x, y]), f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::sub;
    use super::*;

    #[test]
    fn it_is_as_high_as_what_stands_on_it() {
        // A ball, 1 across from its middle.
        let ball = Shape::sheet(17, 10, |s, t| {
            let ((sin, cos), (up, out)) = ((std::f32::consts::TAU * s).sin_cos(), ((t - 0.5) * std::f32::consts::PI).sin_cos());
            let p = [cos * out, sin * out, up];
            (p, unit(sub(p, [0.0; 3])), [0.0; 4])
        });
        let place = |x: f32| -> Place { [[x, 6.0, -8.0, 0.0], [0.5, 0.0, 500.0 + 0.5, 0.0]] };
        let (stone, coral) = (place(1.0), place(4.0));
        let ground = Ground::new(|_, _| -9.0, [(&ball, &stone, Make::Stone), (&ball, &coral, Make::Coral)].into_iter());
        assert!((ground.at([1.0, 6.0]) + 7.5).abs() < 0.05, "{}", ground.at([1.0, 6.0]));
        assert!((ground.at([1.0, 7.0]) + 9.0).abs() < 1e-4);
        // Round what cannot be crossed, and over what can.
        let way = |x: f32| ground.way([x - 1.5, 6.0], [x + 1.5, 6.0], |at| ground.is_bare(at, 0.1).then_some(1.0)).expect("a way");
        assert!(way(4.0).iter().all(|at| ground.is_bare(*at, 0.0)) && way(4.0).iter().any(|at| (at[1] - 6.0).abs() > 0.55));
        assert!(ground.barer([3.4, 6.0])[0] < -0.5 && ground.barer([1.0, 6.0])[0].abs() < 0.1);
        assert!(ground.is_bare([1.0, 6.0], 0.8) && !ground.is_bare([4.0, 6.0], 0.1) && !ground.is_bare([3.0, 6.0], 0.8));
    }
}
