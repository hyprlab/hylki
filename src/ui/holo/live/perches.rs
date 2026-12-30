//! Where in a wood an animal can be: places a bird can sit on, found by
//! letting many points down on all that stands there, and open snow to go
//! about on. And how something flies from one place to another past the trees.

use std::f32::consts::TAU;

use super::limbs::{limb_at, Limb};
use super::shape::{add, dot, step, sub, times, unit, Dice, Shape, POINT, V3};
use super::sights::side_by_side;
use super::stand::{Crowd, Place};

/// What a place is to a bird.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum On {
    /// A limb, which it sits across.
    Limb,
    /// One that bears an owl.
    Bough,
    /// The snow on a log, a stump or a spruce.
    Flat,
    /// The snow on the ground.
    Snow,
    /// Somewhere out of sight.
    Away,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub(super) at: V3,
    pub(super) yaw: f32,
    pub(super) on: On,
    /// Which way what it holds on to goes there, from its right foot to its
    /// left.
    pub(super) lies: V3,
}

/// A tree to keep clear of: where it stands, how wide it is at its foot, and
/// how high, or 0 for a bole that goes on up.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tree {
    pub(super) at: [f32; 2],
    pub(super) wide: f32,
    pub(super) high: f32,
}

/// What the animals have to know of a wood.
pub(super) struct Wood<'a> {
    pub(super) crowd: &'a Crowd,
    /// How its shaders turn what stands at a place.
    pub(super) turned: fn(&Place) -> [f32; 12],
    pub(super) ground: fn(f32, f32) -> f32,
    /// Whether the snow is dry land there.
    pub(super) dry: fn(f32, f32) -> bool,
    pub(super) limbs: &'a [Limb],
    /// Those of them an owl comes to.
    pub(super) owls: &'a [usize],
    pub(super) trees: &'a [Tree],
    /// Where the snow is banked up against something, and higher than `ground`
    /// says: the middle, and how far around.
    pub(super) banks: Vec<(f32, f32, f32)>,
    /// Logs and stumps: the middle, how far they go to both sides of it, and
    /// which way.
    pub(super) flats: &'a [(f32, f32, f32, f32)],
}

/// How high each of these would come to rest that is let go of there: on what
/// stands below it, or on the snow.
pub(super) fn rests(wood: &Wood, all: &[V3]) -> Vec<f32> {
    const CELL: f32 = 0.10;
    let mut best: Vec<f32> = all.iter().map(|p| (wood.ground)(p[0], p[1])).collect();
    let cell = |v: f32| (v / CELL).floor() as i32;
    let mut cells = std::collections::HashMap::<(i32, i32), Vec<u32>>::new();
    for (n, p) in all.iter().enumerate() {
        cells.entry((cell(p[0]), cell(p[1]))).or_default().push(n as u32);
    }
    let rim = |c: usize| (all.iter().map(|p| p[c]).fold(f32::MAX, f32::min), all.iter().map(|p| p[c]).fold(f32::MIN, f32::max));
    let (across, along) = (rim(0), rim(1));
    // One flat field of them, so that most faces are done with at a glance.
    let (first, wide, deep) = ((cell(across.0), cell(along.0)), (cell(across.1) - cell(across.0) + 1) as usize, (cell(along.1) - cell(along.0) + 1) as usize);
    let mut field: Vec<Vec<u32>> = vec![Vec::new(); wide * deep];
    for ((x, y), some) in cells {
        field[(y - first.1) as usize * wide + (x - first.0) as usize] = some;
    }
    // What stands near enough, in shares that take about as long.
    const SHARES: usize = 48;
    let mut near: [Vec<(&Shape, [f32; 12])>; SHARES] = std::array::from_fn(|_| Vec::new());
    let mut count = 0;
    for (kind, (from, many)) in wood.crowd.kinds.iter().zip(&wood.crowd.places.runs) {
        let reach = kind.points.as_chunks::<POINT>().0.iter().map(|p| p[0].hypot(p[1])).fold(0.0, f32::max);
        for place in &wood.crowd.places.all[*from as usize..(from + many) as usize] {
            let m = (wood.turned)(place);
            let r = reach * place[1][0];
            if m[3] + r >= across.0 && m[3] - r <= across.1 && m[7] + r >= along.0 && m[7] - r <= along.1 {
                near[count % SHARES].push((kind, m));
                count += 1;
            }
        }
    }
    let on = |(kind, m): &(&Shape, [f32; 12]), best: &mut [f32]| {
        let at: Vec<V3> = kind.points.as_chunks::<POINT>().0.iter().map(|p| std::array::from_fn(|r| m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3])).collect();
        for t in kind.order.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| at[i as usize]);
            let (low, high) = ([0, 1].map(|k: usize| a[k].min(b[k]).min(c[k])), [0, 1].map(|k: usize| a[k].max(b[k]).max(c[k])));
            let xs = (cell(low[0]) - first.0).max(0)..=(cell(high[0]) - first.0).min(wide as i32 - 1);
            let ys = (cell(low[1]) - first.1).max(0)..=(cell(high[1]) - first.1).min(deep as i32 - 1);
            for n in ys.flat_map(|y| xs.clone().map(move |x| (x, y))).flat_map(|(x, y)| &field[y as usize * wide + x as usize]) {
                let [x, y, from] = all[*n as usize];
                let all_ = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                let v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / all_;
                let w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / all_;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    let z = a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w;
                    if z < from && z > best[*n as usize] {
                        best[*n as usize] = z;
                    }
                }
            }
        }
    };
    let found = side_by_side(SHARES, |n| {
        let mut best = best.clone();
        near[n].iter().for_each(|one| on(one, &mut best));
        best
    });
    for some in found {
        best.iter_mut().zip(some).for_each(|(best, z)| *best = best.max(z));
    }
    best
}

/// How many places for an owl are looked at on a bough.
const TRIED: usize = 16;

/// Which of an owl's places have room for it: from its breast to its crown no
/// twig may go through it. On a bough where that is so nowhere, the best one.
/// `spots` has them bough after bough.
fn roomy(wood: &Wood, spots: &[(usize, Spot)]) -> Vec<usize> {
    const TALL: f32 = 0.50;
    let over: Vec<V3> = (0..7).flat_map(|i| (0..7).map(move |k| [i, k].map(|n| 0.032 * (n as f32 - 3.0)))).filter(|p| p[0].hypot(p[1]) < 0.10).map(|[x, y]| [x, y, TALL]).collect();
    let found = rests(wood, &spots.iter().flat_map(|(_, s)| over.iter().map(|p| add(s.at, *p))).collect::<Vec<_>>());
    let mut all: Vec<(usize, usize)> = spots.iter().zip(found.chunks(over.len())).map(|((n, s), z)| (z.iter().filter(|z| **z > s.at[2] + 0.02).count(), *n)).collect();
    all.chunks_mut(TRIED).flat_map(|bough| {
        bough.sort_unstable();
        let free = bough.iter().filter(|(crowded, _)| *crowded == 0).count();
        bough.iter().take(free.max(1)).map(|(_, n)| *n).collect::<Vec<_>>()
    }).collect()
}

/// The snow near by, and where on it nothing stands.
pub(super) struct Lawn {
    free: Vec<bool>,
    ground: fn(f32, f32) -> f32,
}

/// The middle of what it covers, how many squares that is, and their size.
const FIELD: ([f32; 2], (usize, usize), f32) = ([-4.4, 3.4], (184, 200), 0.05);

impl Lawn {
    pub(super) fn new(wood: &Wood) -> Self {
        let ([left, near], (wide, deep), size) = FIELD;
        let all: Vec<V3> = (0..wide * deep)
            .map(|n| {
                let (x, y) = (left + (n % wide) as f32 * size, near + (n / wide) as f32 * size);
                [x, y, (wood.ground)(x, y) + 0.45]
            })
            .collect();
        let free = rests(wood, &all).into_iter().zip(&all).map(|(z, p)| z < p[2] - 0.45 + 0.035 && (wood.dry)(p[0], p[1]) && wood.banks.iter().all(|b| (p[0] - b.0).hypot(p[1] - b.1) > b.2)).collect();
        Self { free, ground: wood.ground }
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
        let many = ((a[0] - b[0]).hypot(a[1] - b[1]) / 0.08).ceil().max(1.0) as usize;
        (0..=many).all(|n| {
            let t = n as f32 / many as f32;
            self.has_room([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], r)
        })
    }

    pub(super) fn high(&self, x: f32, y: f32) -> f32 {
        (self.ground)(x, y)
    }
}

/// All the places a wood has for birds: every part of its limbs, boughs of
/// the spruces near by, the tops of the little ones, logs, stumps, and the
/// open snow.
pub(super) fn perches(wood: &Wood, lawn: &Lawn, dice: &mut Dice) -> Vec<Spot> {
    let mut spots = Vec::new();
    for (n, limb) in wood.limbs.iter().enumerate() {
        let owls = wood.owls.contains(&n);
        let (from, to, many) = if owls { (0.22, 0.58, TRIED) } else { (0.26, 0.92, 9) };
        for k in 0..many {
            let (at, way) = limb_at(n, limb, from + (to - from) * (k as f32 + 0.8 * dice.roll()) / many as f32);
            // Across it, one way or the other.
            let turned = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
            let yaw = way[1].atan2(way[0]) + turned * dice.between(1.15, 1.75);
            spots.push(Spot { at: [at[0], at[1], at[2] + 0.12], yaw, on: if owls { On::Bough } else { On::Limb }, lies: times(way, -turned) });
        }
    }
    let flat = |at: V3, yaw: f32| Spot { at, yaw, on: On::Flat, lies: [-yaw.sin(), yaw.cos(), 0.0] };
    let bare = spots.len();
    for t in wood.trees.iter().filter(|t| t.high > 0.0) {
        let foot = (wood.ground)(t.at[0], t.at[1]);
        if t.high < 4.0 {
            spots.push(flat([t.at[0], t.at[1], foot + t.high + 0.5], dice.roll() * TAU));
        }
        for _ in 0..if t.high < 1.5 { 5 } else { 22 } {
            // On the side the eye sees, and rather its rim.
            let up = dice.between(0.30, 0.85) * t.high.min(5.5);
            let r = t.wide * (1.0 - up / t.high) * dice.between(0.55, 0.92);
            let a = (-t.at[1]).atan2(-t.at[0]) + dice.about(1.2);
            let (x, y) = (t.at[0] + r * a.cos(), t.at[1] + r * a.sin());
            spots.push(flat([x, y, foot + up + 0.25], a + dice.about(1.1)));
        }
    }
    for &(x, y, half, way) in wood.flats {
        for _ in 0..(half * 9.0) as usize + 4 {
            let at = half * (dice.roll() * 2.0 - 1.0);
            let (x, y) = (x + at * way.cos(), y + at * way.sin());
            spots.push(flat([x, y, (wood.ground)(x, y) + 1.4], dice.roll() * TAU));
        }
    }
    // Let all of them down on what is there, and a hand to each side of it
    // too: where that is much lower or higher nothing can sit.
    let around = |s: &Spot, k: usize| {
        let by = [[0.0, 0.0], [0.035, 0.0], [-0.035, 0.0], [0.0, 0.035], [0.0, -0.035]][k];
        [s.at[0] + by[0], s.at[1] + by[1], s.at[2]]
    };
    let asked: Vec<V3> = spots.iter().flat_map(|s| (0..5).map(move |k| around(s, k))).collect();
    let found = rests(wood, &asked);
    let roomy = roomy(wood, &spots.iter().copied().enumerate().filter(|(_, s)| s.on == On::Bough).collect::<Vec<_>>());
    let mut good: Vec<Spot> = Vec::new();
    for (n, mut spot) in spots.into_iter().enumerate() {
        let z = &found[5 * n..5 * n + 5];
        if n >= bare {
            let (low, high) = (z.iter().copied().fold(f32::MAX, f32::min), z.iter().copied().fold(f32::MIN, f32::max));
            if high - low > 0.045 || z[0] < (wood.ground)(spot.at[0], spot.at[1]) + 0.12 {
                continue;
            }
        } else if z[0] < spot.at[2] - 0.30 || spot.on == On::Bough && !roomy.contains(&n) {
            continue;
        }
        // It sinks in a little.
        spot.at[2] = z[0] - 0.004;
        good.push(spot);
    }
    let mut left = 46;
    for _ in 0..2000 {
        // Rather where more of it is seen.
        let (x, y) = (dice.between(-3.6, 4.0), dice.between(4.3, 12.0));
        if left > 0 && x.abs() < 0.62 * y && lawn.has_room([x, y], 0.12) {
            good.push(Spot { at: [x, y, (wood.ground)(x, y)], yaw: dice.roll() * TAU, on: On::Snow, lies: [0.0; 3] });
            left -= 1;
        }
    }
    good
}

pub(super) fn length(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// How a flight bends to keep clear of the trees: aside, up, and how far it
/// comes in from below.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bend {
    pub(super) aside: f32,
    pub(super) up: f32,
    pub(super) below: f32,
    /// The way it sets out and the way it arrives, besides that to the place.
    pub(super) leaves: V3,
    pub(super) comes: V3,
}

/// Where a flight is at `t` of its way, 0 to 1.
pub(super) fn flown(a: V3, b: V3, bend: Bend, t: f32) -> V3 {
    let way = sub(b, a);
    let side = unit([-way[1], way[0], 1e-5]);
    let arch = 4.0 * t * (1.0 - t);
    let low = 28.9 * t * t * t * (1.0 - t) * (1.0 - t);
    let bows = sub(times(bend.leaves, t * (1.0 - t).powi(3)), times(bend.comes, t * t * t * (1.0 - t)));
    add(add(add(a, times(way, t)), bows), add(times(side, bend.aside * arch), [0.0, 0.0, bend.up * arch - bend.below * low]))
}

/// How long that way is, and how fast it goes by at its start and at its end
/// for each part of it that is flown.
pub(super) fn far(a: V3, b: V3, bend: Bend) -> (f32, f32, f32) {
    let at = |n: usize| flown(a, b, bend, n as f32 / 32.0);
    let each = |n: usize| length(sub(at(n + 1), at(n))).max(1e-3);
    ((0..32).map(each).sum(), 32.0 * each(0), 32.0 * each(31))
}

/// Whether it keeps clear of the trees, the snow and the eye.
pub(super) fn is_clear(a: V3, b: V3, bend: Bend, ground: fn(f32, f32) -> f32, trees: &[Tree], half: f32) -> bool {
    (1..40).all(|i| {
        let t = i as f32 / 40.0;
        let p = flown(a, b, bend, t);
        let near = step(0.0, 0.14, t.min(1.0 - t));
        let free = trees.iter().all(|tree| {
            let far = (p[0] - tree.at[0]).hypot(p[1] - tree.at[1]);
            let up = p[2] - ground(tree.at[0], tree.at[1]);
            let r = if tree.high > 0.0 { 0.80 * tree.wide * (1.0 - up / tree.high) } else { tree.wide };
            r <= 0.0 || far > (r + half) * near
        });
        free && (near < 0.9 || p[2] > ground(p[0], p[1]) + 0.16) && p[0].hypot(p[1]) > 1.9
    })
}

/// The way across from the right foot to the left, if it stands freely.
pub(super) fn across(spot: &Spot) -> V3 {
    if spot.on == On::Snow || dot(spot.lies, spot.lies) < 0.1 { [-spot.yaw.sin(), spot.yaw.cos(), 0.0] } else { spot.lies }
}
