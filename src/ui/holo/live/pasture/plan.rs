//! What grows where in the pasture: grass as it is rank or grazed, flowers in
//! drifts, all of it close by leaf by leaf and the farther off the more of it
//! in one.

use std::f32::consts::TAU;

use super::super::kept::keeps;
use super::super::meadow::{land, spot, CELLS};
use super::super::mountains::{foothills, mountains};
use super::super::shape::{faces, rough, step, Dice, Shape, POINT, V3};
use super::super::flutter::Seat;
use super::super::stand::{stands, Crowd, Place};
use super::blades::{heads, thatch, tuft, Head, Tuft, HEART, HILL, RANGE, SOIL};
use super::blooms::{dabs, Flower, Grade};

/// How high the ground lies, with what is too small for Medium.
pub(in super::super) fn floor(x: f32, y: f32) -> f32 {
    let near = 1.0 - step(25.0, 70.0, x.hypot(y));
    land(x, y) + near * (0.030 * rough(x * 1.1, y * 1.1, 61, 3, 0.55) - 0.01)
}

fn soft(x: f32, y: f32, wide: f32, seed: u32) -> f32 {
    0.5 + 0.5 * rough(x / wide, y / wide, seed, 3, 0.5)
}

/// How rank the grass is there: low and dense, or high and going to seed.
pub(super) fn rank(x: f32, y: f32) -> f32 {
    step(0.40, 0.66, 0.68 * soft(x, y, 19.0, 3) + 0.32 * soft(x, y, 4.2, 9))
}

/// Which green it is, from blue to yellow.
fn hue(x: f32, y: f32) -> f32 {
    (0.5 + 1.5 * (0.50 * soft(x, y, 62.0, 21) + 0.30 * soft(x, y, 15.0, 27) + 0.20 * soft(x, y, 3.3, 33) - 0.5)).clamp(0.0, 1.0)
}

/// Where the ground dries out first.
fn dry(x: f32, y: f32) -> f32 {
    step(0.52, 0.74, 0.6 * soft(x, y, 34.0, 41) + 0.4 * soft(x, y, 7.0, 47))
}

/// Both of them in two numbers, for Medium's ground.
pub(in super::super) fn grown(x: f32, y: f32) -> [f32; 2] {
    [hue(x, y), 0.16 * rank(x, y) + 0.18 * dry(x, y)]
}

/// Where flowers stand in drifts: white, yellow, red and violet ones. Close
/// by they are where the messages leave the most of the scene to see.
pub(super) fn drifts(x: f32, y: f32) -> [f32; 4] {
    let bell = |at: (f32, f32), r: f32| (-((x - at.0).powi(2) + (y - at.1).powi(2)) / (r * r)).exp();
    let own = |wide: f32, seed: u32, from: f32| step(from, from + 0.17, 0.62 * soft(x, y, wide, seed) + 0.38 * soft(x, y, wide * 0.16, seed + 7));
    let white = own(21.0, 101, 0.50) + 0.9 * bell((3.0, 5.6), 2.2) + 0.8 * bell((-7.5, 13.0), 4.5) + 0.7 * bell((15.0, 30.0), 9.0);
    let yellow = own(24.0, 113, 0.49) + 0.8 * bell((-3.4, 7.0), 2.6) + 0.8 * bell((9.5, 14.0), 5.0);
    let red = own(17.0, 127, 0.54) + 1.0 * bell((-2.3, 4.0), 1.5) + 0.9 * bell((5.0, 9.5), 2.6) + 0.8 * bell((-9.0, 20.0), 5.0);
    let violet = own(18.0, 139, 0.53) + 0.9 * bell((2.5, 3.7), 1.1) + 0.9 * bell((-5.2, 9.0), 2.3) + 0.7 * bell((8.0, 20.0), 5.0);
    [white, yellow, red, violet].map(|v| v.min(1.0))
}

/// Tables of the field for where it is too far off for plants: how rank it
/// is, which green, how dry, and how much of the sun gets there; then what
/// flowers.
pub(super) fn tables(lit: &[f32]) -> [Vec<f32>; 2] {
    let part = CELLS * CELLS / 8;
    std::thread::scope(|s| {
        let jobs: Vec<_> = (0..8)
            .map(|k| {
                s.spawn(move || {
                    let (mut a, mut b) = (Vec::with_capacity(part * 4), Vec::with_capacity(part * 4));
                    for n in k * part..(k + 1) * part {
                        let (x, y) = spot(n);
                        a.extend([rank(x, y), hue(x, y), dry(x, y), lit[n]]);
                        b.extend(drifts(x, y));
                    }
                    (a, b)
                })
            })
            .collect();
        let mut all = [Vec::new(), Vec::new()];
        for (a, b) in jobs.into_iter().map(|j| j.join().expect("a part of the field")) {
            all[0].extend(a);
            all[1].extend(b);
        }
        all
    })
}

/// How far to the side of the eye something stands, for its distance, up to
/// which each of the three parts of the field goes: what is seen in a window
/// as most are, in a wide one, and in the widest.
pub(in super::super) const PARTS: [f32; 3] = [0.64, 1.05, 1.90];

fn part_of(x: f32, y: f32) -> Option<usize> {
    let aside = (x.abs() - 0.9).max(0.0) / y.max(0.5);
    PARTS.iter().position(|to| aside <= *to)
}

/// All that grows, and which part of the field each of its kinds is for.
#[derive(Default)]
pub(in super::super) struct Field {
    pub(in super::super) crowd: Crowd,
    pub(in super::super) part: Vec<usize>,
    /// Whether rays stop at it.
    pub(super) solid: Vec<bool>,
    /// The flowers a butterfly can sit on.
    pub(in super::super) seats: Vec<Seat>,
}
keeps!(Field { crowd, part, solid, seats });

/// Leaning as the ground does, in the one number a place has for it.
fn leaned(n: V3) -> f32 {
    let half = |v: f32| (v * 0.5 + 0.5).clamp(0.0, 0.999);
    (half(n[0]) * 1000.0).floor() + half(n[1])
}

/// Where the kinds of a level change over to the next: not on a line.
type Reach = (f32, f32);
const NEAR: Reach = (7.0, 9.5);
const MIDDLE: Reach = (19.0, 25.0);
const FAR: Reach = (56.0, 74.0);
const LAST: f32 = 262.0;

struct Sower {
    dice: Dice,
    /// The places of each kind in each part.
    sown: Vec<[Vec<Place>; 3]>,
}

impl Sower {
    /// Go over the field from `from` to `to`, in steps of `gap`, and let
    /// `pick` say what stands there: which kind, how large it is, how much it
    /// gives way to the wind, and how far it may be turned.
    fn sow(&mut self, gap: f32, from: Reach, to: Reach, mut pick: impl FnMut(&mut Dice, f32, f32) -> Option<(usize, f32, f32, f32)>) {
        let rows = (to.1 / gap) as i32 + 1;
        for j in (1.2 / gap) as i32..rows {
            let y = j as f32 * gap;
            let wide = ((0.9 + PARTS[2] * y).min(168.0) / gap) as i32;
            for i in -wide..=wide {
                let dice = &mut self.dice;
                let (x, y) = ((i as f32 + dice.roll() - 0.5) * gap, y + (dice.roll() - 0.5) * gap);
                let far = x.hypot(y);
                if far < from.0 || far > to.1 || far < from.0 + (from.1 - from.0) * dice.roll() || far > to.0 + (to.1 - to.0) * dice.roll() {
                    continue;
                }
                let (Some(part), Some((kind, size, soft, turn))) = (part_of(x, y), pick(dice, x, y)) else { continue };
                let n = faces(floor, x, y, 0.35);
                // Grass stands up straighter than the slope would have it.
                let lean = leaned([0.55 * n[0] + dice.about(0.06), 0.55 * n[1] + dice.about(0.06), n[2]]);
                let place = [[x, y, floor(x, y), (dice.roll() - 0.5) * turn], [size, (hue(x, y) + dice.about(0.22)).clamp(0.0, 1.0) * 8.9, lean, soft]];
                self.sown[kind][part].push(place);
            }
        }
    }
}

const FLAT: Reach = (0.0, 0.0);

/// The four sorts of grass, for each of the four levels. Where there is to be
/// less of it, one blade stands for two or three.
fn grasses(level: usize, lean: bool) -> [Tuft; 4] {
    let lawn = Tuft { blades: 40, steps: 5, round: 0.095, high: (0.07, 0.24), wide: (0.0022, 0.0042), bend: 1.0, dry: 0.07, canopy: 0.21 };
    let near = [
        lawn,
        Tuft { high: (0.12, 0.42), wide: (0.0030, 0.0062), bend: 1.15, dry: 0.06, canopy: 0.33, ..lawn },
        Tuft { blades: 34, high: (0.20, 0.64), wide: (0.0034, 0.0070), bend: 1.35, dry: 0.12, canopy: 0.46, ..lawn },
        // Fescue: fine as wire, and in one dense tuft.
        Tuft { blades: 58, round: 0.060, high: (0.14, 0.44), wide: (0.0013, 0.0022), bend: 0.80, dry: 0.22, canopy: 0.33, ..lawn },
    ];
    let as_far = |blades: usize, steps: usize, round: f32, wide: f32, taller: f32| near.map(|t| Tuft { blades, steps, round, wide: (t.wide.0.max(0.0022) * wide, t.wide.1.max(0.0032) * wide), high: (t.high.0 * 1.3, t.high.1 * taller), canopy: t.canopy * taller, ..t });
    if lean {
        return match level {
            0 => as_far(20, 3, 0.115, 1.9, 1.0).map(|t| Tuft { high: (t.high.0 / 1.3, t.high.1), ..t }),
            1 => as_far(19, 2, 0.21, 4.4, 1.0),
            2 => as_far(26, 1, 0.46, 13.0, 0.98),
            _ => as_far(30, 1, 1.35, 22.0, 0.95),
        };
    }
    match level {
        0 => near,
        1 => as_far(36, 3, 0.16, 2.0, 1.0),
        2 => as_far(76, 2, 0.34, 4.6, 0.98),
        _ => as_far(64, 1, 1.05, 12.0, 0.95),
    }
}

/// Which of the four stands there.
fn sort(dice: &mut Dice, x: f32, y: f32) -> usize {
    let (rank, own) = (rank(x, y), dice.roll());
    if own < 0.10 + 0.16 * dry(x, y) {
        3
    } else if dice.roll() < rank {
        if dice.roll() < 0.62 { 2 } else { 1 }
    } else if dice.roll() < 0.42 {
        1
    } else {
        0
    }
}

/// How many plants of a flower stand on a square meter in the midst of a
/// drift, and how likely one is there.
fn flowers(flower: Flower, x: f32, y: f32) -> f32 {
    let [white, yellow, red, violet] = drifts(x, y);
    let rank = rank(x, y);
    let much = match flower {
        Flower::Daisy => 7.5 * white + 0.30,
        Flower::Buttercup => 7.5 * yellow + 0.40,
        Flower::Poppy => 3.8 * red + 0.06,
        Flower::Cornflower => 2.8 * violet * (1.0 - 0.6 * white) + 0.7 * red * white + 0.05,
        Flower::Clover => 4.0 * (1.0 - rank) * (0.25 + 0.75 * violet) + 0.15,
        Flower::Parsley => 1.0 * rank * (1.0 - red) + 0.02,
        Flower::Sage => 2.6 * violet * violet + 0.03,
        Flower::Harebell => 1.8 * white * (1.0 - rank) + 0.5 * yellow * (1.0 - rank) + 0.06,
        Flower::Herbs => 5.0 * (1.0 - 0.6 * rank),
    };
    // Hardly any right before the eye but where they were meant to be.
    much * (0.55 + 0.45 * step(2.5, 4.5, x.hypot(y)))
}

type Job = Box<dyn FnOnce() -> Shape + Send>;

/// How far apart things are sown, each level of them; where flowers go over
/// into simpler ones; and how those near by are made.
struct Sown {
    grass: [f32; 4],
    heads: [f32; 2],
    near: Reach,
    /// From where they are no more than specks.
    specks: Reach,
    dabs: [f32; 2],
    grade: Grade,
    /// How many flowers there are for one of High's.
    many: f32,
}

const FULL: Sown = Sown { grass: [0.105, 0.172, 0.40, 1.30], heads: [0.30, 0.42], near: (11.0, 14.0), specks: (46.0, 60.0), dabs: [0.85, 1.9], grade: Grade::Fine, many: 1.0 };
const LEAN: Sown = Sown { grass: [0.152, 0.282, 0.57, 1.95], heads: [0.46, 0.78], near: (4.4, 6.0), specks: (13.0, 18.0), dabs: [0.95, 2.3], grade: Grade::Plain, many: 1.35 };

/// Sow the field, or for Medium the same field with a tenth of the work in
/// it.
pub(in super::super) fn sow(lean: bool) -> Field {
    let much = if lean { &LEAN } else { &FULL };
    let mut jobs: Vec<(Job, bool)> = Vec::new();
    let mut add = |solid: bool, job: Job| {
        jobs.push((job, solid));
        jobs.len() - 1
    };
    const SEEDS: usize = 3;
    // Three of each sort of grass, at each level.
    let grass: Vec<[[usize; SEEDS]; 4]> = (0..4)
        .map(|level| {
            let sorts = grasses(level, lean);
            std::array::from_fn(|s| std::array::from_fn(|k| add(level < 3, Box::new(move || tuft((100 * level + 10 * s + k + 1) as u32, sorts[s])))))
        })
        .collect();
    let old: [usize; 2] = std::array::from_fn(|k| add(false, Box::new(move || thatch(900 + k as u32, 26, 0.16))));
    const HEADS: [Head; 5] = [Head::Panicle, Head::Spike, Head::Oat, Head::Quaking, Head::Fog];
    let seeds: [[[usize; 2]; 5]; 2] = std::array::from_fn(|far| std::array::from_fn(|h| std::array::from_fn(|k| add(far == 0, Box::new(move || heads((40 + 10 * h + k) as u32, HEADS[h], if lean { 2 - far } else { 3 }, far == 0 && !lean))))));
    let blooms: [[[usize; SEEDS]; 9]; 3] = std::array::from_fn(|far| std::array::from_fn(|f| std::array::from_fn(|k| {
                add(far < 2, Box::new(move || match far {
                    0 => Flower::ALL[f].grown((70 + 10 * f + k) as u32, much.grade),
                    1 => Flower::ALL[f].grown((70 + 10 * f + k) as u32, Grade::Far),
                    _ => Flower::ALL[f].speck((400 + 10 * f + k) as u32),
                }))
            })));
    // Drifts from afar: dabs of their color.
    let drifted: [[usize; 4]; 2] = std::array::from_fn(|far| {
        std::array::from_fn(|c| {
            let flower = [Flower::Daisy, Flower::Buttercup, Flower::Poppy, Flower::Sage][c];
            let kind = flower.petal().unwrap_or_default();
            let (count, round, size) = if far == 0 { (13, 0.62, (0.018, 0.030)) } else { (12, 1.7, (0.026, 0.048)) };
            add(false, Box::new(move || dabs((300 + 10 * far + c) as u32, kind, count, round, size, 0.40)))
        })
    });

    let kinds = jobs.len();
    let jobs_sow = |own: usize| Sower { dice: Dice::new(4711 + own as u32), sown: vec![Default::default(); kinds] };
    let all = std::thread::scope(|s| {
        let mut hands = Vec::new();
        for (level, (gap, from, to)) in [(much.grass[0], FLAT, NEAR), (much.grass[1], NEAR, MIDDLE), (much.grass[2], MIDDLE, FAR), (much.grass[3], FAR, (LAST - 30.0, LAST))].into_iter().enumerate() {
            let (grass, mut sower) = (&grass, jobs_sow(level));
            hands.push(s.spawn(move || {
                sower.sow(gap, from, to, |dice, x, y| {
                    let n = sort(dice, x, y);
                    let kind = grass[level][n][(dice.roll() * SEEDS as f32) as usize % SEEDS];
                    Some((kind, dice.between(0.78, 1.22), 1.0, TAU))
                });
                if level == 0 && !lean {
                    sower.sow(0.30, FLAT, (8.0, 10.0), |dice, _, _| Some((old[(dice.roll() * 2.0) as usize % 2], dice.between(0.8, 1.3), 0.0, TAU)));
                }
                sower
            }));
        }
        for (far, (gap, from, to)) in [(much.heads[0], FLAT, (13.0, 17.0)), (much.heads[1], (13.0, 17.0), if lean { (26.0, 36.0) } else { (48.0, 62.0) })].into_iter().enumerate() {
            let (seeds, mut sower) = (&seeds, jobs_sow(10 + far));
            hands.push(s.spawn(move || {
                sower.sow(gap, from, to, |dice, x, y| {
                    let rank = rank(x, y);
                    let near = step(2.0, 5.0, x.hypot(y));
                    if dice.roll() > (0.10 + 0.62 * rank) * (0.45 + 0.55 * near) {
                        return None;
                    }
                    // Each has places it likes better than the others.
                    let likes = (soft(x, y, 6.0, 71) * 7.0 + 1.6 * dice.roll()) as usize % 5;
                    Some((seeds[far][likes][(dice.roll() * 2.0) as usize % 2], dice.between(0.72, 1.18), 1.15, TAU))
                });
                if far == 0 {
                    // Some stand as high as the eye, to either side of it.
                    sower.sow(0.15, FLAT, (2.6, 3.4), |dice, x, y| {
                        let aside = x.abs() / y;
                        if dice.roll() > 0.60 * step(0.36, 0.62, aside) * step(0.44, 0.60, soft(x, y, 1.1, 83)) {
                            return None;
                        }
                        Some((seeds[0][[0, 2, 4][(dice.roll() * 3.0) as usize % 3]][(dice.roll() * 2.0) as usize % 2], dice.between(1.15, 1.62), 0.95, TAU))
                    });
                }
                sower
            }));
        }
        for (far, (from, to)) in [(FLAT, much.near), (much.near, much.specks), (much.specks, (46.0, 60.0))].into_iter().enumerate() {
            for (f, flower) in Flower::ALL.into_iter().enumerate() {
                // Of the small ones nothing is left that far off but a flicker.
                if far > 0 && flower == Flower::Herbs || far == 2 && (!lean || matches!(flower, Flower::Clover | Flower::Harebell)) {
                    continue;
                }
                let (blooms, mut sower) = (&blooms, jobs_sow(20 + 10 * far + f));
                hands.push(s.spawn(move || {
                    // One of these stands for two when it is farther off.
                    let gap = if far == 0 { 0.36 } else { 0.50 };
                    sower.sow(gap, from, to, |dice, x, y| {
                        if dice.roll() > flowers(flower, x, y) * gap * gap * if far == 0 { much.many } else { 0.62 * much.many } * if lean && flower == Flower::Sage { 1.7 } else { 1.0 } {
                            return None;
                        }
                        let kind = blooms[far][f][(dice.roll() * SEEDS as f32) as usize % SEEDS];
                        Some((kind, dice.between(0.80, 1.15) * if far == 0 { 1.0 } else { 1.12 }, 0.85, 1.7))
                    });
                    sower
                }));
            }
        }
        for (far, (gap, from, to)) in [(much.dabs[0], (26.0, 40.0), (62.0, 80.0)), (much.dabs[1], (60.0, 80.0), (LAST - 40.0, LAST))].into_iter().enumerate() {
            for (c, kind) in drifted[far].into_iter().enumerate() {
                let mut sower = jobs_sow(60 + 10 * far + c);
                hands.push(s.spawn(move || {
                    sower.sow(gap, from, to, |dice, x, y| (dice.roll() < [0.85, 0.42][far] * drifts(x, y)[c] + 0.01).then(|| (kind, dice.between(0.7, 1.3), 0.8, TAU)));
                    sower
                }));
            }
        }
        let shapes: Vec<_> = jobs.into_iter().map(|(job, solid)| (s.spawn(job), solid)).collect();
        let mut sown: Vec<[Vec<Place>; 3]> = vec![Default::default(); shapes.len()];
        for sower in hands.into_iter().map(|h| h.join().expect("a part of the field")) {
            for (all, some) in sown.iter_mut().zip(sower.sown) {
                all.iter_mut().zip(some).for_each(|(a, b)| a.extend(b));
            }
        }
        shapes.into_iter().map(|(job, solid)| (job.join().expect("a plant"), solid)).zip(sown).collect::<Vec<_>>()
    });
    let mut field = Field::default();
    for (kind, ((shape, solid), sown)) in all.into_iter().enumerate() {
        if let Some(f) = blooms[..if lean { 2 } else { 1 }].iter().find_map(|level| level.iter().position(|kinds| kinds.contains(&kind))) {
            field.seats.extend(seats(Flower::ALL[f], &shape, &sown[0]));
        }
        for (part, mut places) in sown.into_iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            if lean {
                // A slow card draws only the first of them: they are to be
                // from all over the field.
                places.sort_by_key(|p| (p[0][3] * 1e6) as i64);
            }
            field.crowd.add(shape.clone(), places);
            field.part.push(part);
            field.solid.push(solid);
        }
    }
    field
}

/// Where on the flowers of a kind one can sit: what is highest of each.
fn seats(flower: Flower, shape: &Shape, sown: &[Place]) -> Vec<Seat> {
    // Poppies have nothing to drink, bells hang.
    let (Some(petal), false) = (flower.petal(), matches!(flower, Flower::Poppy | Flower::Harebell | Flower::Sage)) else { return Vec::new() };
    let points = shape.points.as_chunks::<POINT>().0;
    let of = |kind: f32| points.iter().filter(move |p| p[6].floor() == kind).map(|p| [p[0], p[1], p[2]]);
    let high = |all: &mut dyn Iterator<Item = V3>| all.max_by(|a, b| a[2].total_cmp(&b[2]));
    let Some(top) = high(&mut of(HEART)).or_else(|| high(&mut of(petal))) else { return Vec::new() };
    sown.iter()
        .filter(|[at, _]| at[1] > 1.9 && at[0].hypot(at[1]) < 14.0)
        .map(|place| {
            let rows = stands(place);
            let at: V3 = std::array::from_fn(|r| rows[4 * r] * top[0] + rows[4 * r + 1] * top[1] + rows[4 * r + 2] * top[2] + rows[4 * r + 3]);
            Seat { at, foot: [place[0][0], place[0][1], place[0][2]], own: place[1][1], gives: place[1][3] }
        })
        // Those that are lost in the grass are of no use.
        .filter(|s| s.at[2] - s.foot[2] > 0.26)
        .collect()
}

/// The ground as a sheet, closer meshed the nearer it is, and
/// what each point is to be known by.
pub(in super::super) fn soil((across, along): (usize, usize), known: impl Fn(f32, f32) -> [f32; 3]) -> Shape {
    Shape::sheet(across, along, |s, t| {
        let y = -4.0 + 1604.0 * t * (0.010 + 0.990 * t * t);
        let s = s * 2.0 - 1.0;
        let x = 460.0 * s * (0.10 + 0.90 * s * s) * (0.12 + y.max(0.0) / 330.0);
        let [a, b, c] = known(x, y);
        ([x, y, floor(x, y) - 0.01], faces(floor, x, y, 0.12 + 0.004 * y.max(0.0)), [SOIL + 0.02, a, b, c])
    })
}

/// The mountains and the hills before them, for these shaders.
pub(in super::super) fn range(every: usize) -> [Shape; 2] {
    let of = |mut shape: Shape, kind: f32| {
        for p in shape.points.as_chunks_mut::<POINT>().0 {
            let [hollow, wear] = [p[6], p[7]];
            (p[6], p[7], p[8], p[9]) = (kind + 0.02, hollow, wear, 0.0);
        }
        shape
    };
    std::thread::scope(|s| {
        let far = s.spawn(move || of(mountains(every), RANGE));
        let near = of(foothills(every), HILL);
        [far.join().expect("the mountains"), near]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_grows_everywhere_and_not_too_much_of_it() {
        let faces = [(false, 5_000_000..17_000_000), (true, 500_000..1_700_000)].map(|(lean, wanted)| {
            let field = sow(lean);
            assert_eq!(field.crowd.kinds.len(), field.part.len());
            assert!(field.seats.len() > 150, "{}", field.seats.len());
            let runs = &field.crowd.places.runs;
            let of = |part: usize| field.crowd.kinds.iter().zip(runs).zip(&field.part).filter(|(_, p)| **p == part).map(|((s, (_, many)), _)| s.order.len() / 3 * *many as usize).sum::<usize>();
            let first = of(0);
            eprintln!("{first} {} {} in {} places", of(1), of(2), field.crowd.places.all.len());
            assert!(wanted.contains(&first), "{first}");
            // Every one stands on the ground.
            for [[x, y, z, _], [size, hue, _, soft]] in field.crowd.places.all.iter().step_by(97) {
                assert!((floor(*x, *y) - z).abs() < 1e-3 && *size > 0.5 && (0.0..9.0).contains(hue) && (0.0..=2.0).contains(soft));
            }
            first
        });
        // Medium is the same field with about a tenth of the work in it.
        assert!(faces[1] * 9 < faces[0], "{faces:?}");
    }

    #[test]
    fn there_are_drifts_and_there_is_only_grass() {
        let mut much = [0.0; 4];
        for n in (0..CELLS * CELLS).step_by(37) {
            let (x, y) = spot(n);
            for (sum, d) in much.iter_mut().zip(drifts(x, y)) {
                *sum += d;
            }
        }
        let all = (CELLS * CELLS).div_ceil(37) as f32;
        assert!(much.iter().all(|m| (0.08..0.60).contains(&(m / all))), "{:?}", much.map(|m| m / all));
    }
}
