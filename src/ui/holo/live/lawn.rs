//! The snow near by as those that go about on it know it: how high it lies,
//! with all that trod on it before them, and where nothing is in their way.
//! That is what stands there, and the edge of every print and pit: nobody
//! that light goes down into those, and none may go over them as if they were
//! not there.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use super::kept::keeps;
use super::perches::{rests, Wood};
use super::shape::V3;
use super::sights::side_by_side;

/// Its near left corner, how many squares it is across and along, and their
/// size.
pub(super) const FIELD: ([f32; 2], (usize, usize), f32) = ([-4.4, 3.4], (368, 400), 0.025);
/// What stands on it is found by every so many of them only.
const EVERY: usize = 2;
/// Something went in where the snow bends by more than this over a square, or
/// goes up or down by more than that over two: a mere slope does neither.
const EDGE: (f32, f32) = (0.008, 0.036);

pub(super) struct Lawn {
    free: Vec<bool>,
    high: Vec<f32>,
}
keeps!(Lawn { free, high });

impl Lawn {
    /// `lies` is how high the snow is that is seen there.
    pub(super) fn new(wood: &Wood, lies: impl Fn(f32, f32) -> f32 + Sync) -> Self {
        let ([left, near], (wide, deep), size) = FIELD;
        let at = |i: usize, j: usize| (left + i as f32 * size, near + j as f32 * size);
        let high = side_by_side(deep, |j| (0..wide).map(|i| at(i, j)).map(|(x, y)| lies(x, y)).collect::<Vec<_>>()).concat();
        let across = wide / EVERY;
        let all: Vec<V3> = (0..across * (deep / EVERY))
            .map(|n| {
                let (x, y) = at(n % across * EVERY, n / across * EVERY);
                [x, y, (wood.ground)(x, y) + 0.45]
            })
            .collect();
        let bare: Vec<bool> = rests(wood, &all).into_iter().zip(&all).map(|(z, p)| z < p[2] - 0.45 + 0.035 && (wood.dry)(p[0], p[1]) && wood.banks.iter().all(|b| (p[0] - b.0).hypot(p[1] - b.1) > b.2)).collect();
        let at = |i: usize, j: usize, (a, b): (i32, i32)| high[(j as i32 + b).clamp(0, deep as i32 - 1) as usize * wide + (i as i32 + a).clamp(0, wide as i32 - 1) as usize];
        let even = |i: usize, j: usize| {
            [(1, 0), (0, 1), (1, 1), (1, -1)].into_iter().all(|(a, b)| {
                let (mid, on, back) = (at(i, j, (0, 0)), at(i, j, (a, b)), at(i, j, (-a, -b)));
                (on + back - 2.0 * mid).abs() < EDGE.0 && (on - back).abs() < EDGE.1
            })
        };
        let free = (0..wide * deep).map(|n| (n % wide, n / wide)).map(|(i, j)| bare[j / EVERY * across + i / EVERY] && even(i, j)).collect();
        Self { free, high }
    }

    /// Whether something `r` large has room there.
    pub(super) fn has_room(&self, [x, y]: [f32; 2], r: f32) -> bool {
        let ([left, near], (wide, deep), size) = FIELD;
        let (i, j, n) = (((x - left) / size).round() as i32, ((y - near) / size).round() as i32, (r / size).ceil() as i32);
        (-n..=n).flat_map(|b| (-n..=n).map(move |a| (a, b))).filter(|(a, b)| a * a + b * b <= n * n).all(|(a, b)| {
            let (i, j) = (i + a, j + b);
            i >= 0 && j >= 0 && (i as usize) < wide && (j as usize) < deep && self.free[j as usize * wide + i as usize]
        })
    }

    /// Whether it can go straight from one place to the other.
    pub(super) fn is_open(&self, a: [f32; 2], b: [f32; 2], r: f32) -> bool {
        let many = ((a[0] - b[0]).hypot(a[1] - b[1]) / 0.04).ceil().max(1.0) as usize;
        (0..=many).all(|n| {
            let t = n as f32 / many as f32;
            self.has_room([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], r)
        })
    }

    /// How something `r` large gets from one place to the other: every corner
    /// it has to turn at, the last first, so that the next is always the one
    /// to take off the end. None if that is much farther than straight there.
    pub(super) fn way(&self, a: [f32; 2], b: [f32; 2], r: f32) -> Option<Vec<[f32; 2]>> {
        if !self.has_room(b, r) {
            return None;
        }
        if self.is_open(a, b, r) {
            return Some(vec![b]);
        }
        const STEP: f32 = 0.05;
        let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let most = 1.6 * far(a, b) + 0.10;
        // Steps from where it is, and the shortest way to each of them.
        let at = |(i, j): (i32, i32)| [a[0] + STEP * i as f32, a[1] + STEP * j as f32];
        let order = |v: f32| (v * 1e5) as u32;
        let mut known = HashMap::from([((0, 0), (0.0_f32, (0, 0)))]);
        let mut next = BinaryHeap::from([(Reverse(order(far(a, b))), (0, 0))]);
        let end = loop {
            let (_, is) = next.pop()?;
            if far(at(is), b) < 1.5 * STEP && self.is_open(at(is), b, r) {
                break is;
            }
            let gone = known[&is].0;
            for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let to = (is.0 + i, is.1 + j);
                let long = gone + STEP * (i as f32).hypot(j as f32);
                let all = long + far(at(to), b);
                if all < most && known.get(&to).is_none_or(|(was, _)| long + 1e-4 < *was) && self.has_room(at(to), r) {
                    known.insert(to, (long, is));
                    next.push((Reverse(order(all)), to));
                }
            }
        };
        let mut steps = vec![b, at(end)];
        let mut is = end;
        while is != (0, 0) {
            is = known[&is].1;
            steps.push(at(is));
        }
        steps.reverse();
        // Of all of these only those it cannot do without.
        let (mut corners, mut n) = (Vec::new(), 0);
        while n + 1 < steps.len() {
            n = (n + 2..steps.len()).rev().find(|k| self.is_open(steps[n], steps[*k], r)).unwrap_or(n + 1);
            corners.push(steps[n]);
        }
        corners.reverse();
        Some(corners)
    }

    pub(super) fn high(&self, x: f32, y: f32) -> f32 {
        let ([left, near], (wide, deep), size) = FIELD;
        let (u, v) = (((x - left) / size).clamp(0.0, wide as f32 - 1.001), ((y - near) / size).clamp(0.0, deep as f32 - 1.001));
        let (at, u, v) = (v as usize * wide + u as usize, u.fract(), v.fract());
        let row = |at: usize| self.high[at] + (self.high[at + 1] - self.high[at]) * u;
        row(at) + (row(at + wide) - row(at)) * v
    }
}

#[cfg(test)]
mod tests {
    use super::super::glade::land::{hopped, trail, trod};
    use super::super::{firs, winter};
    use super::*;

    #[test]
    fn a_print_is_in_the_way_and_the_snow_about_it_is_not() {
        for lawn in [firs::lawn(), winter::lawn()] {
            let ([left, near], (wide, deep), size) = FIELD;
            let mut clear = 0;
            for n in 0..wide * deep {
                let (x, y) = (left + (n % wide) as f32 * size, near + (n / wide) as f32 * size);
                if lawn.has_room([x, y], 0.04) {
                    clear += 1;
                    assert!(trod(x, y) + hopped(x, y) > -0.02, "it may stand in the print at {x} {y}");
                }
            }
            let part = clear as f32 / (wide * deep) as f32;
            println!("{part} of it is free");
            assert!(part > 0.15, "{part}");
            // Past the walker's prints there is nearly always a way across the
            // trail.
            let ends = (0..160).map(|n| 3.8 + 0.05 * n as f32).map(|y| [-0.40, 0.40].map(|x| [trail(y) + x, y])).filter(|ends| ends.iter().all(|p| lawn.has_room(*p, 0.055)));
            let (all, over) = ends.fold((0, 0), |(all, over), [a, b]| (all + 1, over + usize::from(lawn.way(a, b, 0.05).is_some())));
            println!("{over} ways over of {all}");
            assert!(all > 30 && over * 10 > all * 8, "{over} of {all}");
        }
    }
}
