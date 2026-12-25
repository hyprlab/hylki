//! The reef under the water of the Tropical Island theme: heads of rock that
//! rise from the sand, the corals on them, and the shadows they throw.

use std::f32::consts::TAU;

use super::lagoon::{bed, shore};
use super::plants::ball;
use super::shape::{add, dot, mix, rough, step, times, unit, Dice, Shape, POINT, V3};
use super::stand::{Place, Places};

/// What a coral is made like, for the shader: the second of a point's four.
/// The first is how open it lies, the last how young it is there.
const FINGERS: f32 = 0.0;
const MAZE: f32 = 1.0;
const LOBES: f32 = 2.0;
const BRANCHES: f32 = 3.0;
const PLATE: f32 = 4.0;
const WHORL: f32 = 5.0;
const ROCK: f32 = 6.0;

/// Which way the light comes down through the water. It is bent there, so
/// that it falls much steeper than the sun stands.
pub(super) const DOWN: V3 = [0.220, 0.620, 0.753];

/// The part of the bottom the reef is in: as wide as what the eye sees of it
/// at each distance, and finer the nearer.
pub(super) const WEDGE: [f32; 4] = [9.0, 146.0, 0.90, 9.0];
const BEND: f32 = 1.8;

fn into(x: f32, y: f32) -> (f32, f32) {
    let [from, deep, wide, lead] = WEDGE;
    (0.5 + 0.5 * x / (wide * (y + lead)), ((y - from) / deep).max(0.0).powf(1.0 / BEND))
}

fn out_of(u: f32, v: f32) -> (f32, f32) {
    let [from, deep, wide, lead] = WEDGE;
    let y = from + deep * v.powf(BEND);
    ((2.0 * u - 1.0) * wide * (y + lead), y)
}

/// How high rock stands over the sand, or below 0 how far it is to some.
fn rise(x: f32, y: f32, bed: f32) -> f32 {
    let out = (x - shore(y)) * 0.86;
    let bell = |t: f32| (-t * t).exp();
    let mut lie = 1.5 * rough(x * 0.075, y * 0.075, 8, 4, 0.55) + 0.40 * rough(x * 0.34, y * 0.34, 19, 2, 0.5);
    // Where the water is nearest, and seen into the deepest.
    lie += 0.55 * bell((x - 11.0) / 5.0) * bell((y - 22.0) / 3.6) + 0.45 * bell((x - 3.5) / 4.0) * bell((y - 27.0) / 3.0);
    // Toward the beach there are only a few heads left.
    lie -= 0.85 * (1.0 - step(4.0, 15.0, out)) + 0.10;
    if lie < 0.0 {
        return lie;
    }
    let lumps = rough(x * 0.95, y * 0.95, 23, 3, 0.55);
    let high = 0.45 * step(0.0, 0.10, lie) + 1.05 * step(0.08, 0.55, lie) + 0.62 * lumps * step(0.0, 0.2, lie);
    // It grows up toward the light, but not out of the water.
    let room = (-0.72 - bed).max(0.02);
    room * (1.0 - (-high.max(0.0) / room).exp())
}

/// The bottom as the reef makes it, in the wedge.
struct Ground {
    high: Vec<f32>,
}

const SIDE: usize = 420;

impl Ground {
    fn new() -> Self {
        let mut high = vec![0.0; SIDE * SIDE];
        let slab = SIDE.div_ceil(4);
        std::thread::scope(|s| {
            for (w, part) in high.chunks_mut(slab * SIDE).enumerate() {
                s.spawn(move || {
                    for (n, z) in part.iter_mut().enumerate() {
                        let last = (SIDE - 1) as f32;
                        let (x, y) = out_of((n % SIDE) as f32 / last, (n / SIDE + w * slab) as f32 / last);
                        let bed = bed(x, y);
                        let rise = rise(x, y, bed);
                        // Where there is no rock it lies under the sand.
                        *z = bed + if rise > 0.0 { rise - 0.10 } else { -0.10 + 0.6 * rise.max(-0.4) };
                    }
                });
            }
        });
        Self { high }
    }

    fn at(&self, u: f32, v: f32) -> f32 {
        let last = (SIDE - 1) as f32;
        let (x, y) = ((u * last).clamp(0.0, last - 0.01), (v * last).clamp(0.0, last - 0.01));
        let (i, j) = (x as usize, y as usize);
        let (a, b, n) = (x - i as f32, y - j as f32, j * SIDE + i);
        mix(mix(self.high[n], self.high[n + 1], a), mix(self.high[n + SIDE], self.high[n + SIDE + 1], a), b)
    }

    fn mesh(&self) -> Shape {
        let mut rock = Shape::sheet(SIDE, SIDE, |u, v| {
            let (x, y) = out_of(u, v);
            // The shader leaves it out where it lies under the sand.
            ([x, y, self.at(u, v)], [0.0, 0.0, 1.0], [1.0, ROCK, 0.0, step(-0.03, 0.03, rise(x, y, bed(x, y)))])
        });
        rock.smooth_from(0, 0);
        rock
    }
}

/// How high things are in the shadows' table, across and into the depth.
pub(super) const CAST: (usize, usize) = (1024, 1100);

/// Below which height the light does not come, everywhere in the wedge.
fn shadows(ground: &Ground, places: &[(V3, f32, f32)]) -> Vec<f32> {
    let (wide, long) = CAST;
    let mut top = vec![0.0; wide * long];
    for (n, z) in top.iter_mut().enumerate() {
        *z = ground.at(((n % wide) as f32 + 0.5) / wide as f32, ((n / wide) as f32 + 0.5) / long as f32);
    }
    for &(at, r, high) in places {
        let (_, v0) = into(at[0], at[1] - r);
        let (_, v1) = into(at[0], at[1] + r);
        for j in (v0 * long as f32) as usize..=((v1 * long as f32) as usize).min(long - 1) {
            let (_, y) = out_of(0.5, (j as f32 + 0.5) / long as f32);
            let (u0, u1) = (into(at[0] - r, y).0, into(at[0] + r, y).0);
            for i in (u0.max(0.0) * wide as f32) as usize..=((u1.max(0.0) * wide as f32) as usize).min(wide - 1) {
                let (x, _) = out_of((i as f32 + 0.5) / wide as f32, (j as f32 + 0.5) / long as f32);
                let off = ((x - at[0]).powi(2) + (y - at[1]).powi(2)) / (r * r);
                if off < 1.0 {
                    let z = &mut top[j * wide + i];
                    *z = z.max(at[2] + high * (1.0 - off * off).sqrt());
                }
            }
        }
    }
    // From every place toward the light, for as far as anything reaches.
    let flat = DOWN[0].hypot(DOWN[1]);
    let (ahead, climbs) = ([DOWN[0] / flat, DOWN[1] / flat], DOWN[2] / flat);
    let mut dark = vec![0.0_f32; wide * long];
    let slab = long.div_ceil(4);
    let top = &top;
    std::thread::scope(|s| {
        for (w, part) in dark.chunks_mut(slab * wide).enumerate() {
            s.spawn(move || {
                for (j, row) in part.chunks_mut(wide).enumerate() {
                    let (_, y) = out_of(0.5, ((j + w * slab) as f32 + 0.5) / long as f32);
                    let across = WEDGE[2] * (y + WEDGE[3]);
                    // The rows the way to the light goes through, once.
                    let way: Vec<(f32, usize, f32)> = (1..=11)
                        .map(|k| {
                            let far = 0.05 * 1.36_f32.powi(k);
                            let there = y + far * ahead[1];
                            let row = ((into(0.0, there).1 * long as f32) as usize).min(long - 1);
                            (far, row, WEDGE[2] * (there + WEDGE[3]))
                        })
                        .collect();
                    for (i, low) in row.iter_mut().enumerate() {
                        let x = (2.0 * (i as f32 + 0.5) / wide as f32 - 1.0) * across;
                        *low = -9.0;
                        for &(far, row, half) in &way {
                            let u = 0.5 + 0.5 * (x + far * ahead[0]) / half;
                            let i = ((u.max(0.0) * wide as f32) as usize).min(wide - 1);
                            *low = low.max(top[row * wide + i] - far * climbs);
                        }
                    }
                }
            });
        }
    });
    dark
}

/// One branch and those that part from it.
fn branch(shape: &mut Shape, dice: &mut Dice, at: V3, way: V3, (long, r): (f32, f32), left: u32) {
    let bent = unit(add(way, [dice.about(0.28), dice.about(0.28), 0.16 + dice.about(0.15)]));
    let mid = add(at, times(way, long * 0.5));
    let end = add(mid, times(bent, long * 0.5));
    // The tips are the young part, and the palest.
    let from = [1.0, 0.62, 0.34][left as usize];
    shape.tube(&[at, mid, end], &[r, r * 0.88, r * 0.66], 4, |t| [from * (0.62 + 0.38 * t), BRANCHES, 0.0, if left == 0 { t * t } else { 0.0 }]);
    if left > 0 {
        for _ in 0..2 + usize::from(dice.roll() > 0.55) {
            let turn = unit(add(bent, [dice.about(0.95), dice.about(0.95), dice.about(0.45)]));
            let from = if dice.roll() > 0.4 { end } else { mid };
            branch(shape, dice, from, turn, (long * 0.74, r * 0.78), left - 1);
        }
    }
}

/// Staghorn: a thicket of branches, wider than high.
fn staghorn(seed: u32, stems: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for i in 0..stems {
        let r = 0.34 * ((i as f32 + 0.5) / stems as f32).sqrt();
        let (s, c) = (2.4 * i as f32 + dice.about(0.4)).sin_cos();
        let lean = 0.35 + 1.9 * r;
        let way = unit([c * lean + dice.about(0.3), s * lean + dice.about(0.3), 0.75]);
        branch(&mut shape, &mut dice, [r * c, r * s, -0.05], way, (0.23, 0.021), 2);
    }
    shape
}

/// A cushion of stout fingers that end in a dome.
fn cushion(seed: u32, count: usize, (wide, high): (f32, f32), r: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    ball(&mut shape, [0.0; 3], 1.0, (12, 6), |v, _| 0.62 / ((v[0].hypot(v[1]) / wide).powi(2) + (v[2] / high).powi(2)).sqrt(), |_| [0.22, BRANCHES, 0.0, 0.0]);
    for i in 0..count {
        let q = ((i as f32 + 0.5) / count as f32).sqrt();
        let (s, c) = (2.399_963 * i as f32 + dice.about(0.12)).sin_cos();
        let tall = (1.0 - 0.86 * q * q).sqrt() * dice.between(0.90, 1.06);
        let end = [wide * q * c, wide * q * s, high * tall];
        let from = times(end, 0.45);
        let mid = add(times(add(from, end), 0.5), [dice.about(0.012), dice.about(0.012), 0.0]);
        let r = r * dice.between(0.8, 1.15);
        shape.tube(&[from, mid, end], &[r * 0.85, r, r * 0.82], 5, |t| [0.20 + 0.80 * t, BRANCHES, 0.0, t.powi(3)]);
    }
    shape
}

/// A plate on a stalk, set all over with short twigs.
fn table(seed: u32, tiers: usize) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for tier in 0..tiers {
        let (wide, up) = if tier == 0 { (0.66, 0.30) } else { (0.42, 0.45) };
        let (ox, oy) = if tier == 0 { (0.0, 0.0) } else { (0.16, 0.13) };
        shape.tube(&[[ox, oy, -0.1], [ox, oy, up * 0.5], [ox, oy, up]], &[0.13, 0.08, 0.15], 7, |_| [0.25, PLATE, 0.0, 0.0]);
        let k = seed as f32 * 2.3 + tier as f32;
        // Not round: it has grown farther where there was room.
        let edge = |a: f32| 1.0 + 0.13 * (2.0 * a + k).sin() + 0.08 * (5.0 * a + 2.0 * k).sin() + 0.045 * (11.0 * a + k).sin();
        let lies = |r: f32, a: f32| up + 0.10 * r * r + 0.025 * (3.0 * a + k).sin() * r;
        let (rings, sides) = (6_u32, 34_u32);
        let (first, from) = (shape.len(), shape.order.len());
        for ring in 0..rings {
            for n in 0..sides {
                let (a, t) = (TAU * n as f32 / sides as f32, ring as f32 / (rings - 1) as f32);
                let (r, (s, c)) = (0.04 + 0.96 * t, a.sin_cos());
                let d = wide * r * edge(a);
                shape.point([ox + d * c, oy + d * s, lies(r, a)], [0.0, 0.0, 1.0], [0.60 + 0.35 * t, PLATE, r, t.powi(8)]);
            }
        }
        for ring in 0..rings - 1 {
            for n in 0..sides {
                let (a, b) = (first as u32 + ring * sides + n, first as u32 + ring * sides + (n + 1) % sides);
                shape.quad(a, b, b + sides, a + sides);
            }
        }
        shape.smooth_from(first, from);
        let twigs = if tier == 0 { 250 } else { 120 };
        for i in 0..twigs {
            let r = ((i as f32 + 0.5) / twigs as f32).sqrt();
            let a = 2.399_963 * i as f32 + dice.about(0.1);
            let (s, c) = a.sin_cos();
            let d = wide * r * edge(a) * 0.985;
            let at = [ox + d * c, oy + d * s, lies(r, a) - 0.004];
            // At the rim they point outward.
            let lean = 0.25 + 1.5 * r.powi(4);
            let way = unit([c * lean + dice.about(0.35), s * lean + dice.about(0.35), 1.0]);
            shape.tube(&[at, add(at, times(way, dice.between(0.028, 0.055)))], &[0.015, 0.009], 4, |t| [0.55 + 0.45 * t, PLATE, r, 0.75 * t + 0.25 * r.powi(8)]);
        }
    }
    shape
}

/// A head that has grown in lobes, or nearly smooth and drawn into a maze.
fn head(seed: u32, flat: f32, lobes: usize, how: f32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    let k = seed as f32 * 3.7;
    let knobs: Vec<(V3, f32)> = (0..lobes)
        .map(|i| {
            let z = 1.0 - 1.35 * (i as f32 + 0.5) / lobes as f32;
            let (s, c) = (2.399_963 * i as f32 + dice.about(0.5)).sin_cos();
            let flat = (1.0 - z * z).sqrt();
            ([flat * c, flat * s, z], dice.between(0.7, 1.25))
        })
        .collect();
    // How far out of the furrows a place on it is.
    let knob = |v: V3| knobs.iter().map(|(at, r)| (1.0 - (1.0 - dot(*at, v)) * lobes as f32 * 0.42 / (r * r)).max(0.0).sqrt() * r).fold(0.0, f32::max).min(1.0);
    let uneven = |v: V3| 0.16 * rough(v[0] * 1.7 + k, v[1] * 1.7 + v[2] * 1.3, seed, 3, 0.5);
    let cells = if lobes > 0 { (52, 28) } else { (34, 18) };
    ball(&mut shape, [0.0; 3], 0.5, cells, |v, _| 0.84 + uneven(v) + if lobes > 0 { 0.24 * knob(v) } else { 0.14 }, |t| [0.30 + 0.70 * step(0.25, 0.75, t), how, 0.0, 0.0]);
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        if lobes > 0 {
            let open = knob(unit([p[0], p[1], p[2]]));
            p[6] *= 0.28 + 0.72 * open;
            p[9] = 0.6 * open * open;
        }
        p[2] = p[2] * flat + 0.12;
    }
    shape
}

/// Thin leaves of coral about each other, like a rose.
fn rose(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for leaf in 0..11 {
        let n = leaf as f32 / 10.0;
        let (turn, wide) = (2.4 * leaf as f32 + dice.about(0.3), mix(0.85, 1.25, n));
        let (inner, outer) = (0.03 + 0.17 * n, mix(0.17, 0.50, n));
        let k = dice.roll() * TAU;
        let sheet = Shape::sheet(15, 6, |s, t| {
            let a = turn + (s - 0.5) * 2.0 * wide;
            // Its edge runs in waves, and it is widest amid.
            let edge = (1.0 - (2.0 * s - 1.0).powi(4)) * (1.0 + 0.10 * (9.0 * s + k).sin());
            let r = mix(inner, inner + (outer - inner) * (0.35 + 0.65 * edge), t);
            let z = 0.04 + (0.30 - 0.17 * n) * t.powf(0.8) + 0.030 * t * (13.0 * s + k).sin();
            ([r * a.cos(), r * a.sin(), z], [0.0, 0.0, 1.0], [0.24 + 0.72 * t, WHORL, t, t.powi(6)])
        });
        shape.put(&sheet, [0.0; 3], 0.0, 1.0);
    }
    shape.smooth_from(0, 0);
    shape
}

/// Soft fingers that sway in the water.
fn fingers(seed: u32) -> Shape {
    let (mut dice, mut shape) = (Dice::new(seed), Shape::default());
    for _ in 0..34 {
        let (s, c) = (TAU * dice.roll()).sin_cos();
        let r = 0.24 * dice.roll().sqrt();
        let mut path = vec![[r * c, r * s, -0.02]];
        let tall = dice.between(0.055, 0.085);
        for _ in 0..4 {
            path.push(add(path[path.len() - 1], [c * 0.10 * r + dice.about(0.022), s * 0.10 * r + dice.about(0.022), tall]));
        }
        shape.tube(&path, &[0.022, 0.020, 0.018, 0.016, 0.013], 5, |t| [0.25 + 0.75 * t, FINGERS, 0.0, 0.7 * t * t]);
    }
    shape
}

/// A loose stone, or a head too far off to see more of.
fn lump(seed: u32, cells: (usize, usize), flat: f32, how: f32) -> Shape {
    let mut shape = Shape::default();
    let k = seed as f32 * 5.1;
    ball(&mut shape, [0.0; 3], 0.5, cells, |v, _| 1.0 + 0.55 * rough(v[0] * 1.9 + k, v[1] * 1.9 - v[2] * 1.4, seed, 3, 0.6), |t| [0.35 + 0.65 * t, how, 0.0, 0.3 * t]);
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        p[2] = p[2] * flat + 0.05;
    }
    shape
}

/// One kind: its shape, how far it reaches and how high, how much it gives
/// way, how often there is one, how large they are, and its colors.
struct Kind {
    shape: Shape,
    reach: f32,
    high: f32,
    soft: f32,
    often: f32,
    sizes: (f32, f32),
    hues: &'static [u8],
}

const TAN: u8 = 0;
const OLIVE: u8 = 1;
const LAVENDER: u8 = 2;
const PINK: u8 = 3;
const BLUE: u8 = 4;
const RUST: u8 = 5;
const CREAM: u8 = 6;
const STONE: u8 = 7;

/// How many of the kinds, from the first on, are for near by; then come
/// those for far off, and last the stones.
const NEAR: usize = 11;
const FAR: usize = 3;

fn kinds() -> Vec<Kind> {
    let kind = |shape: Shape, soft, often, sizes, hues| {
        let (reach, high) = shape.points.as_chunks::<POINT>().0.iter().fold((0.0_f32, 0.0_f32), |(r, h), p| (r.max(p[0].hypot(p[1])), h.max(p[2])));
        Kind { shape, reach, high, soft, often, sizes, hues }
    };
    vec![
        kind(table(6, 1), 0.0, 0.9, (0.65, 1.50), &[TAN, OLIVE, TAN, CREAM]),
        kind(table(7, 2), 0.0, 0.7, (0.70, 1.40), &[TAN, OLIVE, LAVENDER]),
        kind(head(4, 0.78, 26, LOBES), 0.0, 0.6, (0.60, 1.90), &[OLIVE, TAN, TAN, LAVENDER]),
        kind(head(5, 0.72, 40, LOBES), 0.0, 0.5, (0.60, 1.70), &[TAN, CREAM, OLIVE, TAN]),
        kind(head(8, 0.80, 0, MAZE), 0.0, 0.7, (0.35, 1.05), &[OLIVE, TAN, CREAM, TAN]),
        kind(staghorn(3, 13), 0.0, 2.6, (0.75, 1.55), &[TAN, BLUE, CREAM, TAN, LAVENDER]),
        kind(staghorn(14, 11), 0.0, 2.4, (0.75, 1.55), &[TAN, OLIVE, TAN, PINK]),
        kind(cushion(9, 74, (0.38, 0.30), 0.027), 0.0, 1.9, (0.50, 1.25), &[PINK, LAVENDER, TAN, RUST, CREAM]),
        kind(cushion(12, 46, (0.30, 0.30), 0.036), 0.0, 1.5, (0.50, 1.20), &[CREAM, PINK, BLUE, OLIVE, TAN]),
        kind(rose(10), 0.0, 1.7, (0.65, 1.60), &[OLIVE, RUST, TAN, LAVENDER, TAN]),
        kind(fingers(11), 1.0, 0.7, (0.75, 1.30), &[CREAM, PINK, OLIVE, TAN]),
        kind(lump(15, (16, 9), 0.62, LOBES), 0.0, 0.8, (0.8, 2.4), &[TAN, OLIVE, CREAM, LAVENDER, TAN]),
        kind(lump(16, (18, 8), 0.34, PLATE), 0.0, 1.0, (1.1, 2.6), &[TAN, OLIVE, TAN, RUST]),
        kind(cushion(17, 30, (0.42, 0.30), 0.050), 0.0, 1.6, (0.9, 2.2), &[PINK, TAN, LAVENDER, CREAM, TAN, BLUE]),
        kind(lump(21, (10, 7), 0.66, ROCK), 0.0, 1.0, (0.10, 0.42), &[STONE]),
        kind(lump(22, (10, 7), 0.52, ROCK), 0.0, 1.0, (0.10, 0.50), &[STONE]),
    ]
}

/// What stands where, so that no two are in one place.
#[derive(Default)]
pub(super) struct Taken {
    cells: std::collections::HashMap<(i32, i32), Vec<(f32, f32, f32)>>,
}

impl Taken {
    const CELL: f32 = 1.6;

    /// Whether so large a thing has room there; if so it is then taken.
    pub(super) fn take(&mut self, x: f32, y: f32, r: f32, close: f32) -> bool {
        let (i, j) = ((x / Self::CELL).floor() as i32, (y / Self::CELL).floor() as i32);
        let near = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, j + b)));
        let free = near.filter_map(|cell| self.cells.get(&cell)).flatten().all(|(a, b, q)| (a - x).hypot(b - y) > close * (r + q));
        if free {
            self.cells.entry((i, j)).or_default().push((x, y, r));
        }
        free
    }
}

/// The reef, as it goes onto the card.
pub(super) struct Garden {
    pub(super) rock: Shape,
    pub(super) shapes: Vec<Shape>,
    pub(super) places: Places,
    pub(super) dark: Vec<f32>,
}

impl Garden {
    pub(super) fn new() -> Self {
        let kinds = kinds();
        let ground = Ground::new();
        let (found, blocks) = settle(&kinds, &ground);
        let mut places = Places::default();
        for mut run in found {
            // A slow card draws only the first of them: mostly near ones, but
            // not one part of the reef whole and the next bare.
            let turn = |[at, how]: &Place| at[1] * (0.5 + how[1].fract());
            run.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
            places.add(run);
        }
        Self { rock: ground.mesh(), shapes: kinds.into_iter().map(|k| k.shape).collect(), places, dark: shadows(&ground, &blocks) }
    }
}

type Settled = (Vec<Vec<Place>>, Vec<(V3, f32, f32)>);

/// Give every coral its place: the large ones first, the small ones where
/// room is left between them. Also what each hides from the light.
fn settle(kinds: &[Kind], ground: &Ground) -> Settled {
    let mut dice = Dice::new(31);
    let mut found: Vec<Vec<Place>> = kinds.iter().map(|_| Vec::new()).collect();
    let mut blocks = Vec::new();
    let mut taken = Taken::default();
    let mut lay = |count: usize, (from, to): (f32, f32), (small, large): (f32, f32), some: std::ops::Range<usize>, close: f32| {
        let all: f32 = kinds[some.clone()].iter().map(|k| k.often).sum();
        let stones = some.start >= NEAR + FAR;
        for _ in 0..count {
            let y = dice.between(from * from, to * to).sqrt();
            let x = dice.between(-0.88, 0.88) * (y + WEDGE[3]);
            // The same kinds keep together, and so do their colors.
            let keeps = 0.5 + 0.9 * rough(x * 0.21, y * 0.21, 41, 2, 0.5) + dice.about(0.22);
            let mut left = keeps.rem_euclid(1.0) * all;
            let mut kind = some.start;
            while kind + 1 < some.end && left > kinds[kind].often {
                left -= kinds[kind].often;
                kind += 1;
            }
            let k = &kinds[kind];
            let hue = 0.5 + 0.8 * rough(x * 0.30 + 9.0 * kind as f32, y * 0.30, 53, 2, 0.5) + dice.about(0.35);
            let hue = f32::from(k.hues[(hue.rem_euclid(1.0) * k.hues.len() as f32) as usize % k.hues.len()]);
            let (turn, tone, part) = (dice.roll() * TAU, dice.roll() * 0.98, dice.between(small, large));
            let bed = bed(x, y);
            let rise = rise(x, y, bed);
            let mut size = mix(k.sizes.0, k.sizes.1, part);
            if stones {
                // Broken off, on the sand about the heads.
                if !(-0.16..0.10).contains(&rise) || (x - shore(y)) * 0.86 < 5.5 || dice.roll() < -rise * 5.0 {
                    continue;
                }
                size *= 1.0 + 2.0 * rise;
            } else if rise < 0.12 {
                continue;
            }
            let (u, v) = into(x, y);
            let z = if stones { bed.max(ground.at(u, v)) } else { ground.at(u, v) - 0.05 };
            // Under water, all of it, also between two waves.
            size = size.min((-0.34 - z) / k.high);
            if size < 0.5 * k.sizes.0 || !taken.take(x, y, size * k.reach, close) {
                continue;
            }
            found[kind].push([[x, y, z, turn], [size, hue + tone, 0.0, k.soft]]);
            blocks.push(([x, y, z], size * k.reach * 0.92, size * k.high * 0.86));
        }
    };
    let far = NEAR..NEAR + FAR;
    lay(2600, (10.0, 50.0), (0.65, 1.0), 0..5, 0.90);
    lay(20000, (10.0, 50.0), (0.35, 1.0), 0..NEAR, 0.72);
    lay(50000, (10.0, 50.0), (0.0, 0.45), 4..NEAR, 0.58);
    lay(12000, (49.0, 150.0), (0.0, 1.0), far, 0.66);
    lay(12000, (10.0, 48.0), (0.0, 1.0), NEAR + FAR..kinds.len(), 0.80);
    (found, blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_coral_is_whole() {
        let kinds = kinds();
        assert!(kinds.len() > NEAR + FAR);
        for (n, kind) in kinds.iter().enumerate() {
            let shape = &kind.shape;
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            assert!(kind.reach < Taken::CELL / 1.5 && kind.hues.iter().all(|h| *h <= STONE), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()) && (0.0..=1.0).contains(&p[6]) && (0.0..=1.0).contains(&p[9]), "{n}: {p:?}");
                assert!((dot([p[3], p[4], p[5]], [p[3], p[4], p[5]]) - 1.0).abs() < 0.1, "{n}: {p:?}");
            }
        }
    }

    #[test]
    fn the_reef_stays_under_water_and_off_the_beach() {
        let kinds = kinds();
        let ground = Ground::new();
        let (found, blocks) = settle(&kinds, &ground);
        assert!(found.iter().all(|run| !run.is_empty()), "{:?}", found.iter().map(Vec::len).collect::<Vec<_>>());
        for (run, kind) in found.iter().zip(&kinds) {
            assert!(run.iter().all(|[at, how]| at[2] + how[0] * kind.high < -0.3 && at[0] > shore(at[1]) + 4.0));
        }
        assert_eq!(blocks.len(), found.iter().map(Vec::len).sum::<usize>());
        assert_eq!(shadows(&ground, &blocks).len(), CAST.0 * CAST.1);
    }

    #[test]
    fn the_wedge_is_the_same_both_ways() {
        for (u, v) in [(0.1, 0.2), (0.5, 0.5), (0.9, 0.95)] {
            let (x, y) = out_of(u, v);
            let (a, b) = into(x, y);
            assert!((a - u).abs() < 1e-3 && (b - v).abs() < 1e-3);
        }
    }

    #[test]
    fn a_head_throws_its_shadow_away_from_the_sun() {
        let ground = Ground { high: vec![-2.0; SIDE * SIDE] };
        let dark = shadows(&ground, &[([5.0, 20.0, -2.0], 0.5, 1.0)]);
        let at = |x: f32, y: f32| {
            let (u, v) = into(x, y);
            dark[(v * CAST.1 as f32) as usize * CAST.0 + (u * CAST.0 as f32) as usize]
        };
        assert!(at(4.8, 19.3) > -1.9 && at(5.2, 20.9) < -2.0, "{} {}", at(4.8, 19.3), at(5.2, 20.9));
    }
}
