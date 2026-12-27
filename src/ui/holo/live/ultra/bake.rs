//! A crowd of plants as rays meet it: all that stands put together into a few
//! shapes that hardly overlap. Where so many reach through each other a ray
//! would have to look into every one of them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::shape::{cross, dot, unit, Shape, POINT, V3};
use super::super::stand::{stands, Crowd, Place};

/// How a scene is put together.
pub(in super::super) struct Slabs {
    /// How large a thing has to be to make a difference, for each meter it is
    /// away. What is finer is drawn, but not traced. The other is for bark,
    /// which is the first kind and seldom seen in anything.
    pub(in super::super) fine: f32,
    pub(in super::super) coarse: f32,
    /// How large, at any distance.
    pub(in super::super) least: f32,
    /// Where it is cut into slabs, one behind the other.
    pub(in super::super) cuts: &'static [f32],
    /// Toward the sun, the middle of what that shines on, and how many points
    /// of the picture from there are to a meter.
    pub(in super::super) sun: V3,
    pub(in super::super) mid: V3,
    pub(in super::super) dense: f32,
}

/// Add a shape at a place to the slabs, with points that lie closer together
/// than `grain` made into one.
fn put(shape: &Shape, place: &Place, grain: f32, cuts: &[f32], slabs: &mut [Shape]) {
    let m = stands(place);
    let turned = |v: &[f32]| -> V3 { std::array::from_fn(|r| dot([m[4 * r], m[4 * r + 1], m[4 * r + 2]], [v[0], v[1], v[2]])) };
    let hue = (place[1][1] / 9.0).clamp(0.0, 1.0);
    let points = shape.points.as_chunks::<POINT>().0;
    let at: Vec<V3> = points.iter().map(|p| turned(p)).map(|off| std::array::from_fn(|c| off[c] + m[4 * c + 3])).collect();
    let mut known: HashMap<[i32; 3], u32> = HashMap::with_capacity(points.len());
    // The first of those that are one stands for them.
    let one: Vec<u32> = at.iter().enumerate().map(|(n, p)| *known.entry(p.map(|c| (c / grain).floor() as i32)).or_insert(n as u32)).collect();
    // Where each is in each of the slabs, once it is.
    let mut now: Vec<HashMap<u32, u32>> = slabs.iter().map(|_| HashMap::new()).collect();
    for t in shape.order.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| one[i as usize]);
        if a == b || b == c || c == a {
            continue;
        }
        let y = [a, b, c].map(|i| at[i as usize][1]).iter().sum::<f32>() / 3.0;
        let n = cuts.iter().take_while(|cut| y > **cut).count();
        let slab = &mut slabs[n];
        let [a, b, c] = [a, b, c].map(|i| {
            *now[n].entry(i).or_insert_with(|| {
                let p = &points[i as usize];
                slab.point(at[i as usize], unit(turned(&p[3..6])), [p[6], hue, p[8], p[9]])
            })
        });
        slab.face(a, b, c);
    }
}

fn empty(cuts: &[f32]) -> Vec<Shape> {
    vec![Shape::default(); cuts.len() + 1]
}

/// All of the crowd that is `solid`, in slabs, then the soil.
pub(in super::super) fn baked(how: &Slabs, crowd: &Crowd, solid: &[bool], soil: &Shape) -> Vec<Shape> {
    let jobs: Vec<(&Shape, &Place)> = crowd
        .kinds
        .iter()
        .zip(&crowd.places.runs)
        .zip(solid)
        .filter(|(_, solid)| **solid)
        .flat_map(|((shape, (first, count)), _)| crowd.places.all[*first as usize..(first + count) as usize].iter().map(move |p| (shape, p)))
        .collect();
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 12);
    let mut all = empty(how.cuts);
    let parts: Vec<Vec<Shape>> = std::thread::scope(|s| {
        let work = || {
            let mut mine = empty(how.cuts);
            while let Some((shape, place)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let grain = if shape.points[6] < 1.0 { how.coarse } else { how.fine };
                put(shape, place, grain * place[0][1].max(how.least), how.cuts, &mut mine);
            }
            mine
        };
        let hands: Vec<_> = (0..workers).map(|_| s.spawn(work)).collect();
        hands.into_iter().map(|h| h.join().expect("part of a crowd")).collect()
    });
    for part in &parts {
        for (whole, some) in all.iter_mut().zip(part) {
            whole.put(some, [0.0; 3], 0.0, 1.0);
        }
    }
    let mut ground = empty(how.cuts);
    put(soil, &[[0.0; 4], [1.0, 0.0, 500.5, 0.0]], 0.022, how.cuts, &mut ground);
    let mut below = Shape::default();
    ground.iter().for_each(|some| below.put(some, [0.0; 3], 0.0, 1.0));
    all.push(below);
    all.retain(|s| !s.order.is_empty());
    sunned(how, &mut all);
    all
}

/// Points of the picture from the sun a side.
const SIDE: usize = 2048;

/// Find out once and for all where the sun gets to what a ray may meet, in
/// place of the fourth number of its points: that saves a ray for each.
fn sunned(how: &Slabs, shapes: &mut [Shape]) {
    let (sun, mid) = (how.sun, how.mid);
    let side = unit(cross(sun, [0.0, 1.0, 0.0]));
    let other = cross(side, sun);
    let seen = |p: &[f32]| -> V3 {
        let off = [p[0] - mid[0], p[1] - mid[1], p[2] - mid[2]];
        [dot(off, side) * how.dense + SIDE as f32 / 2.0, dot(off, other) * how.dense + SIDE as f32 / 2.0, dot(off, sun)]
    };
    let maps: Vec<Vec<f32>> = std::thread::scope(|s| {
        let hands: Vec<_> = shapes.iter().map(|shape| s.spawn(|| heights(shape, &seen))).collect();
        hands.into_iter().map(|h| h.join().expect("a shadow")).collect()
    });
    let highest = |x: f32, y: f32| {
        let (x, y) = (x as usize, y as usize);
        if x < SIDE && y < SIDE { maps.iter().map(|m| m[y * SIDE + x]).fold(f32::MIN, f32::max) } else { f32::MIN }
    };
    std::thread::scope(|s| {
        for shape in shapes {
            s.spawn(|| {
                for p in shape.points.as_chunks_mut::<POINT>().0 {
                    let [x, y, up] = seen(&p[..3]);
                    let free = [(0.0, 0.0), (2.0, 1.0), (-1.0, 2.0), (-2.0, -1.0), (1.0, -2.0)].iter().filter(|(dx, dy)| highest(x + dx, y + dy) < up + 0.05).count();
                    p[9] = free as f32 / 5.0;
                }
            });
        }
    });
}

/// How far toward the sun a shape reaches at each point of its picture.
fn heights(shape: &Shape, seen: &impl Fn(&[f32]) -> V3) -> Vec<f32> {
    let mut map = vec![f32::MIN; SIDE * SIDE];
    let points: Vec<V3> = shape.points.as_chunks::<POINT>().0.iter().map(|p| seen(&p[..3])).collect();
    for t in shape.order.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let least = |k: usize| a[k].min(b[k]).min(c[k]);
        let most = |k: usize| a[k].max(b[k]).max(c[k]);
        if least(0) < 0.0 || least(1) < 0.0 || most(0) >= SIDE as f32 - 1.0 || most(1) >= SIDE as f32 - 1.0 {
            continue;
        }
        let all = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        for y in least(1) as usize..=most(1) as usize {
            for x in least(0) as usize..=most(0) as usize {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let v = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / all;
                let w = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / all;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    let up = a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w;
                    let here = &mut map[y * SIDE + x];
                    *here = here.max(up);
                }
            }
        }
        // What is smaller than a point counts as one.
        let here = &mut map[a[1] as usize * SIDE + a[0] as usize];
        *here = here.max(a[2]);
    }
    map
}
