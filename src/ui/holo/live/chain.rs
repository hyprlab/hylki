//! What bends like a rope: a way through the water that something long can
//! follow with all its length, and what rays meet in place of it.

use super::shape::{add, cross, dot, mix, sub, times, unit, V3};

/// A smooth way through some places, by how far along it one is.
#[derive(Clone)]
pub(super) struct Track {
    points: Vec<V3>,
    /// How far along each of them is.
    along: Vec<f32>,
}

fn far(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

impl Track {
    /// Through all of `places`. `lifts` may move a place on the way: to keep
    /// it clear of the ground, say.
    pub(super) fn new(places: &[V3], lifts: impl Fn(V3) -> V3) -> Self {
        const STEPS: usize = 24;
        let last = places.len() - 1;
        let mut points = Vec::with_capacity(last * STEPS + 1);
        for n in 0..last {
            let (b, c) = (places[n], places[n + 1]);
            let a = if n > 0 { places[n - 1] } else { sub(times(b, 2.0), c) };
            let d = if n + 1 < last { places[n + 2] } else { sub(times(c, 2.0), b) };
            // Knots as far apart as the root of the distance: so it neither
            // loops nor cuts a corner where two places are close together.
            let t1 = far(a, b).sqrt().max(1e-3);
            let t2 = t1 + far(b, c).sqrt().max(1e-3);
            let t3 = t2 + far(c, d).sqrt().max(1e-3);
            for k in 0..STEPS {
                let t = mix(t1, t2, k as f32 / STEPS as f32);
                let on = |p: V3, q: V3, from: f32, to: f32| add(times(p, (to - t) / (to - from)), times(q, (t - from) / (to - from)));
                let (p, q, r) = (on(a, b, 0.0, t1), on(b, c, t1, t2), on(c, d, t2, t3));
                points.push(on(on(p, q, 0.0, t2), on(q, r, t1, t3), t1, t2));
            }
        }
        points.push(places[last]);
        let all = Self::of(points);
        let parts = (all.long() / 0.04).ceil().max(2.0);
        let mut points: Vec<V3> = (0..=parts as usize).map(|n| all.at(n as f32 / parts * all.long())).collect();
        let end = points.len() - 1;
        for p in &mut points[1..end] {
            *p = lifts(*p);
        }
        // What was lifted must not leave a step.
        for _ in 0..24 {
            let was = points.clone();
            for n in 1..end {
                points[n] = add(times(was[n], 0.5), times(add(was[n - 1], was[n + 1]), 0.25));
            }
        }
        // Nor may it bend tighter than something with a spine can: there it
        // is drawn out until it does not.
        for _ in 0..400 {
            let was = points.clone();
            let mut tight = false;
            for n in 1..end {
                let (a, b) = (unit(sub(was[n], was[n - 1])), unit(sub(was[n + 1], was[n])));
                if dot(a, b) < 0.996 {
                    tight = true;
                    for k in n.saturating_sub(4).max(1)..(n + 5).min(end) {
                        points[k] = add(times(was[k], 0.5), times(add(was[k - 1], was[k + 1]), 0.25));
                    }
                }
            }
            if !tight {
                break;
            }
        }
        Self::of(points)
    }

    fn of(points: Vec<V3>) -> Self {
        let mut along = vec![0.0; points.len()];
        for n in 1..points.len() {
            along[n] = along[n - 1] + far(points[n], points[n - 1]);
        }
        Self { points, along }
    }

    pub(super) fn long(&self) -> f32 {
        self.along[self.along.len() - 1]
    }

    /// Where one is so far along it.
    pub(super) fn at(&self, d: f32) -> V3 {
        let n = self.along.partition_point(|a| *a <= d).clamp(1, self.points.len() - 1);
        let (from, to) = (self.along[n - 1], self.along[n]);
        let t = ((d - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
        add(times(self.points[n - 1], 1.0 - t), times(self.points[n], t))
    }

    /// Which way it runs there.
    pub(super) fn way(&self, d: f32) -> V3 {
        let d = d.clamp(0.0, self.long());
        unit(sub(self.at(d + 0.06), self.at(d - 0.06)))
    }

    /// How far along the nearest place to `p` is, among those from `from` to
    /// `to`.
    pub(super) fn nearest(&self, p: V3, from: f32, to: f32) -> f32 {
        let among = self.along.iter().zip(&self.points).filter(|(d, _)| (from..=to).contains(*d));
        among.min_by(|a, b| far(*a.1, p).total_cmp(&far(*b.1, p))).map_or(from, |(d, _)| *d)
    }
}

/// How a pipe from 0 to 1 along x and 1 thick has to stand to reach from one
/// place to another: three rows, each a turn and a place.
pub(super) fn pipe(a: V3, b: V3, r: f32) -> [f32; 12] {
    let way = sub(b, a);
    let ahead = unit(way);
    let side = unit(cross(ahead, if ahead[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    let other = cross(ahead, side);
    std::array::from_fn(|n| match n % 4 {
        0 => way[n / 4],
        1 => side[n / 4] * r,
        2 => other[n / 4] * r,
        _ => a[n / 4],
    })
}

/// A table for the card with two lines of `row` fours.
pub(super) struct Fours<'a> {
    pub(super) values: &'a mut [f32],
    pub(super) row: usize,
}

impl Fours<'_> {
    pub(super) fn put(&mut self, column: usize, line: usize, v: V3, w: f32) {
        self.values[4 * (line * self.row + column)..][..4].copy_from_slice(&[v[0], v[1], v[2], w]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_goes_through_its_places_without_a_bend() {
        let places = [[0.0, 0.0, -9.0], [0.0, 0.1, -7.0], [0.6, 0.6, -6.4], [2.0, 1.5, -6.0], [1.0, 3.0, -7.0], [0.1, 0.2, -6.6], [0.0, 0.0, -9.0]];
        let track = Track::new(&places, |p| p);
        assert!(places.iter().all(|p| far(track.at(track.nearest(*p, 0.0, track.long())), *p) < 0.30));
        let mut d = 0.0;
        while d < track.long() - 0.1 {
            assert!(dot(track.way(d), track.way(d + 0.05)) > 0.94, "{d}");
            assert!((far(track.at(d), track.at(d + 0.05)) - 0.05).abs() < 0.004, "{d}");
            d += 0.05;
        }
    }
}
