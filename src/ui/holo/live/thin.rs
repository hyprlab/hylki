//! Shapes of fewer points, for where fewer do: a leaf across the brook takes
//! up as much of the picture as one of its veins does close by.

use super::shape::{add, cross, dot, sub, times, unit, Shape, POINT, V3};

/// So many rounds at most. Each takes away about a third of what can go.
const ROUNDS: usize = 24;
/// A face may turn by so much when one of its points goes.
const TURNS: f32 = 0.35;
/// How far off a point may be colored or lit wrong, in lengths of what is
/// allowed, for all that depends on it.
const OFF: f32 = 3.0;
/// And how far from all that is left it may have been.
const ALONG: f32 = 1.5;
/// A point that is allowed no more than this stays.
const HELD: f32 = 1e-8;
const GONE: u32 = u32::MAX;

/// How far a place is from a few planes: the sum of the squares, as a form.
#[derive(Clone, Copy, Default)]
struct Planes {
    m: [f32; 10],
    weight: f32,
}

impl Planes {
    fn plane(n: V3, at: V3, weight: f32) -> Self {
        let d = -dot(n, at);
        let [a, b, c] = n;
        Self { m: [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * weight), weight }
    }

    fn and(&mut self, other: &Self) {
        for (a, b) in self.m.iter_mut().zip(other.m) {
            *a += b;
        }
        self.weight += other.weight;
    }

    fn off(&self, [x, y, z]: V3) -> f32 {
        let m = &self.m;
        let sum = m[0] * x * x + 2.0 * (m[1] * x * y + m[2] * x * z + m[3] * x) + m[4] * y * y + 2.0 * (m[5] * y * z + m[6] * y) + m[7] * z * z + 2.0 * m[8] * z + m[9];
        (sum.max(0.0) / self.weight.max(1e-20)).sqrt()
    }
}

/// The place on a face that is nearest to `p`, as parts of its corners.
fn nearest_on([a, b, c]: [V3; 3], p: V3) -> V3 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let all = va + vb + vc;
    [va / all, vb / all, vc / all]
}

/// Which faces every point is a corner of.
struct Corners {
    from: Vec<u32>,
    faces: Vec<u32>,
}

impl Corners {
    fn new(points: usize, order: &[u32]) -> Self {
        let mut from = vec![0u32; points + 1];
        for i in order {
            from[*i as usize + 1] += 1;
        }
        for i in 0..points {
            from[i + 1] += from[i];
        }
        let (mut next, mut faces) = (from.clone(), vec![0; order.len()]);
        for (n, i) in order.iter().enumerate() {
            faces[next[*i as usize] as usize] = (n / 3) as u32;
            next[*i as usize] += 1;
        }
        Self { from, faces }
    }

    fn of(&self, point: u32) -> &[u32] {
        &self.faces[self.from[point as usize] as usize..self.from[point as usize + 1] as usize]
    }
}

struct Work<'a> {
    shape: &'a Shape,
    /// Its places, about its own middle, or numbers so small would drown.
    at: Vec<V3>,
    order: Vec<u32>,
    planes: Vec<Planes>,
    /// Whether it lies at a rim, where the shape ends.
    rim: Vec<bool>,
    allowed: Vec<f32>,
}

impl Work<'_> {
    fn face(&self, n: u32) -> [u32; 3] {
        std::array::from_fn(|k| self.order[n as usize * 3 + k])
    }

    /// Twice its size, and the way it faces.
    fn normal(&self, [a, b, c]: [V3; 3]) -> V3 {
        cross(sub(b, a), sub(c, a))
    }

    /// Whether `gone` can be where `stays` is and nobody would see it.
    fn may(&self, corners: &Corners, gone: u32, stays: u32, by: f32) -> bool {
        let (from, to) = (self.at[gone as usize], self.at[stays as usize]);
        let mut nearest: Option<(f32, V3, [u32; 3])> = None;
        for face in corners.of(gone) {
            let now = self.face(*face);
            if now.contains(&stays) {
                continue;
            }
            let was = now.map(|i| self.at[i as usize]);
            let new = now.map(|i| if i == gone { to } else { self.at[i as usize] });
            let (a, b) = (self.normal(was), self.normal(new));
            let (la, lb) = (dot(a, a).sqrt(), dot(b, b).sqrt());
            if lb < 1e-12 || dot(a, b) < TURNS * la * lb {
                return false;
            }
            let parts = nearest_on(new, from);
            let at = (0..3).fold([0.0; 3], |sum, k| add(sum, times(new[k], parts[k])));
            let off = dot(sub(at, from), sub(at, from)).sqrt();
            if nearest.is_none_or(|n| off < n.0) {
                nearest = Some((off, parts, now.map(|i| if i == gone { stays } else { i })));
            }
        }
        // The planes know nothing of how long a thorn is: along it all of
        // them go on. So the point itself must not be missed either.
        let Some((off, parts, face)) = nearest else { return false };
        if off > ALONG * by {
            return false;
        }
        // And what is there now has to look as it did.
        let part = |i: u32, k: usize| self.shape.points[i as usize * POINT + k];
        let wrong: f32 = (3..POINT).map(|k| (parts[0] * part(face[0], k) + parts[1] * part(face[1], k) + parts[2] * part(face[2], k) - part(gone, k)).abs()).sum();
        wrong * dot(sub(to, from), sub(to, from)).sqrt() <= OFF * by
    }

    /// One round: the least missed first, and nothing twice. How many went.
    fn round(&mut self) -> usize {
        let corners = Corners::new(self.at.len(), &self.order);
        let mut can: Vec<(f32, u32, u32)> = Vec::new();
        for face in self.order.as_chunks::<3>().0 {
            for (a, b) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
                // Two faces have an edge, one each way round; the rim's has one.
                let both = self.rim[a as usize] && self.rim[b as usize];
                if a > b && !both {
                    continue;
                }
                let alone = both && corners.of(a).iter().filter(|f| self.face(**f).contains(&b)).count() == 1;
                let mut best: Option<(f32, u32, u32)> = None;
                for (gone, stays) in [(a, b), (b, a)] {
                    if self.allowed[gone as usize] <= HELD || self.rim[gone as usize] && !alone {
                        continue;
                    }
                    let mut planes = self.planes[gone as usize];
                    planes.and(&self.planes[stays as usize]);
                    let off = planes.off(self.at[stays as usize]) / self.allowed[gone as usize];
                    if off <= 1.0 && best.is_none_or(|b| off < b.0) {
                        best = Some((off, gone, stays));
                    }
                }
                can.extend(best);
            }
        }
        can.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let mut held = vec![false; self.at.len()];
        let mut to: Vec<u32> = (0..self.at.len() as u32).collect();
        let mut went = 0;
        for (_, gone, stays) in can {
            if held[gone as usize] || held[stays as usize] || !self.may(&corners, gone, stays, self.allowed[gone as usize]) {
                continue;
            }
            for face in corners.of(gone).iter().chain(corners.of(stays)) {
                for i in self.face(*face) {
                    held[i as usize] = true;
                }
            }
            to[gone as usize] = stays;
            let planes = self.planes[gone as usize];
            self.planes[stays as usize].and(&planes);
            went += 1;
        }
        if went > 0 {
            let faces = self.order.as_chunks::<3>().0.iter().map(|f| f.map(|i| to[i as usize]));
            self.order = faces.filter(|[a, b, c]| a != b && b != c && a != c).flatten().collect();
        }
        went
    }
}

/// `shape` with as few points as will do where it may be off by as much as
/// `by` says of a point and its place, in its own meters. What is left is where it
/// was, and as it was.
pub(super) fn thinned(shape: &Shape, by: impl Fn(usize, V3) -> f32) -> Shape {
    let places: Vec<V3> = shape.points.as_chunks::<POINT>().0.iter().map(|p| [p[0], p[1], p[2]]).collect();
    let allowed: Vec<f32> = places.iter().enumerate().map(|(i, p)| by(i, *p).max(1e-9)).collect();
    let middle = times(places.iter().fold([0.0; 3], |sum, p| add(sum, *p)), 1.0 / places.len().max(1) as f32);
    let at: Vec<V3> = places.iter().map(|p| sub(*p, middle)).collect();
    let mut work = Work { shape, planes: vec![Planes::default(); at.len()], rim: vec![false; at.len()], allowed, at, order: shape.order.clone() };
    work.order = work.order.as_chunks::<3>().0.iter().filter(|[a, b, c]| a != b && b != c && a != c).flatten().copied().collect();
    let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(work.order.len());
    for n in 0..work.order.len() as u32 / 3 {
        let corners = work.face(n);
        let all = corners.map(|i| work.at[i as usize]);
        let normal = work.normal(all);
        let size = dot(normal, normal).sqrt();
        if size < 1e-14 {
            continue;
        }
        let planes = Planes::plane(times(normal, 1.0 / size), all[0], size);
        for (k, i) in corners.into_iter().enumerate() {
            work.planes[i as usize].and(&planes);
            let j = corners[(k + 1) % 3];
            edges.push((i.min(j), i.max(j), n));
        }
    }
    // A rim is held in place by planes that stand on it.
    edges.sort_unstable();
    for same in edges.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        if let [(a, b, face)] = same {
            let (from, to) = (work.at[*a as usize], work.at[*b as usize]);
            let along = sub(to, from);
            let normal = unit(work.normal(work.face(*face).map(|i| work.at[i as usize])));
            let planes = Planes::plane(unit(cross(along, normal)), from, 2.0 * dot(along, along));
            work.planes[*a as usize].and(&planes);
            work.planes[*b as usize].and(&planes);
            (work.rim[*a as usize], work.rim[*b as usize]) = (true, true);
        }
    }
    for _ in 0..ROUNDS {
        let before = work.order.len();
        if work.round() == 0 || work.order.len() as f32 > 0.97 * before as f32 {
            break;
        }
    }
    let mut thin = Shape::default();
    let mut now = vec![GONE; work.at.len()];
    for i in &work.order {
        let new = &mut now[*i as usize];
        if *new == GONE {
            *new = thin.len() as u32;
            thin.points.extend_from_slice(&shape.points[*i as usize * POINT..(*i as usize + 1) * POINT]);
        }
        thin.order.push(*new);
    }
    thin
}

#[cfg(test)]
mod tests {
    use super::super::shape::Shape;
    use super::*;

    fn ball(rings: usize, sides: usize) -> Shape {
        let mut shape = Shape::default();
        shape.loft((rings, sides), |t, a| {
            let (s, c) = (t * std::f32::consts::PI).sin_cos();
            [s * a.cos(), s * a.sin(), c]
        }, |_, _| [1.0, 0.0, 0.0, 0.0]);
        shape
    }

    #[test]
    fn a_flat_sheet_needs_hardly_any_points() {
        let sheet = Shape::sheet(40, 40, |s, t| ([s, t, 0.0], [0.0, 0.0, 1.0], [0.0; 4]));
        let thin = thinned(&sheet, |_, _| 0.001);
        assert!(thin.order.len() < sheet.order.len() / 40, "{}", thin.order.len() / 3);
        // It is still as large.
        let size: f32 = thin.order.as_chunks::<3>().0.iter().map(|f| {
            let [a, b, c] = f.map(|i| [0, 1, 2].map(|k| thin.points[i as usize * POINT + k]));
            let n = cross(sub(b, a), sub(c, a));
            0.5 * n[2]
        }).sum();
        assert!((size - 1.0).abs() < 1e-3, "{size}");
    }

    #[test]
    fn what_is_left_is_no_farther_off_than_allowed() {
        let whole = ball(60, 80);
        let mut last = whole.order.len();
        for by in [0.002, 0.01, 0.04] {
            let thin = thinned(&whole, |_, _| by);
            assert!(thin.order.len() < last, "{by}: {}", thin.order.len() / 3);
            last = thin.order.len();
            for f in thin.order.as_chunks::<3>().0 {
                let [a, b, c] = f.map(|i| [0, 1, 2].map(|k| thin.points[i as usize * POINT + k]));
                let middle = times(add(add(a, b), c), 1.0 / 3.0);
                assert!(1.0 - dot(middle, middle).sqrt() < 4.0 * by, "{by}: {middle:?}");
            }
        }
    }

    #[test]
    fn a_thorn_stays_as_long_as_it_was() {
        let mut thorn = Shape::default();
        let path: Vec<V3> = (0..9).map(|n| [0.0, 0.0, 0.02 * n as f32]).collect();
        let radii: Vec<f32> = (0..9).map(|n| 0.002 * (1.0 - n as f32 / 9.0)).collect();
        thorn.tube(&path, &radii, 5, |_| [0.0; 4]);
        let thin = thinned(&thorn, |_, _| 0.004);
        let high = thin.points.as_chunks::<POINT>().0.iter().map(|p| p[2]).fold(0.0, f32::max);
        assert!(high > 0.15 && thin.order.len() < thorn.order.len() / 2, "{high} {}", thin.order.len() / 3);
    }

    #[test]
    fn it_stays_finer_where_less_is_allowed() {
        let sheet = Shape::sheet(80, 80, |s, t| ([s, t, 0.05 * (s * 30.0).sin() * (t * 30.0).sin()], [0.0, 0.0, 1.0], [0.0; 4]));
        let thin = thinned(&sheet, |_, p| if p[0] < 0.5 { 0.0005 } else { 0.02 });
        let left = thin.points.as_chunks::<POINT>().0.iter().filter(|p| p[0] < 0.5).count();
        assert!(left > 2 * (thin.len() - left), "{left} of {}", thin.len());
    }

    #[test]
    fn colors_are_kept_on_what_is_flat() {
        let sheet = Shape::sheet(50, 50, |s, t| ([s, t, 0.0], [0.0, 0.0, 1.0], [if s > 0.5 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]));
        let thin = thinned(&sheet, |_, _| 0.002);
        for f in thin.order.as_chunks::<3>().0 {
            let p = f.map(|i| &thin.points[i as usize * POINT..][..POINT]);
            let (least, most) = p.iter().fold((9.0_f32, 0.0_f32), |(a, b), p| (a.min(p[6]), b.max(p[6])));
            let wide = p.iter().map(|q| q[0]).fold(0.0, f32::max) - p.iter().map(|q| q[0]).fold(1.0, f32::min);
            assert!(least == most || wide < 0.08, "{wide}");
        }
    }
}
