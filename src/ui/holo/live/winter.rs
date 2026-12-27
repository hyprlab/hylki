//! Woods in deep snow on a short bright day: laden spruces, tall pines and
//! birches, a trail someone has walked, and snow still drifting down.

mod haunts;

use std::f32::consts::TAU;
use std::sync::Arc;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::bare::{beech, birch, boulder, bush, fallen, straw, stump};
use super::clouds::{self, SIDE};
use super::conifers::{pine, spruce, Habit, Seen};
use super::eye::Eye;
use super::flock::any;
use super::joints::Pose;
use super::limbs::limb;
use super::shape::{faces, rough, step, Dice, Shape, PARTS};
use super::sky::program;
use super::stand::{Crowd, Place, Stand};
use super::wildlife::Animal;
use super::{Frame, Ready, Set};

const OVER: &str = include_str!("over.glsl");
const LIGHT: &str = include_str!("winter.glsl");
const KINDS: &str = include_str!("winter.kinds.glsl");
const AIR: &str = concat!(include_str!("winter.glsl"), include_str!("winter.air.glsl"));

/// Toward the sun, as winter.glsl has it.
const SUN: [f32; 3] = [0.4080, 0.8790, 0.2470];
/// What the sun is made to see of it all: corner and size.
const SHADED: [f32; 4] = [-36.0, -17.0, 66.0, 36.0];
const SHADE_SIDE: i32 = 2048;
/// How many pictures the shadows are good for.
const RENEWED: u32 = 8;

/// Where the trail runs.
fn trail(y: f32) -> f32 {
    0.35 + 1.25 * (y * 0.115 + 0.2).sin() + 0.8 * (y * 0.053).sin()
}

/// How high the snow lies, but for what trod on it.
fn ground(x: f32, y: f32) -> f32 {
    let off = (x - trail(y)).abs();
    0.75 * step(0.8, 8.5, off) + 0.012 * y + 0.48 * rough(x * 0.15, y * 0.15, 3, 3, 0.45) * step(0.0, 5.0, off + 1.5) + 0.075 * rough(x * 0.62, y * 0.62, 8, 3, 0.5)
        + 0.016 * rough(x * 1.3 + y * 0.6, y * 3.1 - x * 1.4, 12, 2, 0.5)
}

/// What a walker left at a place: how far the snow is pressed in there, or
/// thrown up beside it.
fn trod(x: f32, y: f32) -> f32 {
    const STRIDE: f32 = 0.64;
    let near = (y / STRIDE).floor();
    let mut deep = 0.0_f32;
    for n in [near - 1.0, near, near + 1.0] {
        let mut dice = Dice::new((n as i32 + 900) as u32);
        let side = if (n as i32).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
        let mid = (n + 0.5) * STRIDE + dice.about(0.05);
        let (dx, dy) = (x - trail(mid) - side * 0.13 - dice.about(0.03), y - mid);
        let (s, c) = (side * 0.12 + dice.about(0.1)).sin_cos();
        let (dx, dy) = (dx * c - dy * s, dx * s + dy * c);
        // Narrower at the heel, and dragged on its way out.
        let wide = 0.080 + 0.022 * step(-0.12, 0.12, dy);
        let d = (dx / wide).hypot(dy / 0.185) + 0.10 * rough(x * 9.0, y * 9.0, 5, 2, 0.5);
        deep = deep.min(-0.155 * step(1.18, 0.62, d) * (0.85 + 0.25 * step(0.1, -0.15, dy)));
        let drag = (dx / 0.055).hypot((dy - 0.27) / 0.17);
        deep = deep.min(-0.045 * step(1.2, 0.3, drag));
        if deep > -0.01 {
            deep += 0.024 * (-((d - 1.36) / 0.20).powi(2)).exp();
        }
    }
    deep
}

fn land(x: f32, y: f32) -> f32 {
    ground(x, y) + if (x - trail(y)).abs() < 0.7 && y < 34.0 { trod(x, y) } else { 0.0 }
}

/// Where something stands: x, y, how it is turned and how large it is.
type Spot = (f32, f32, f32, f32);

/// What stands in the woods, and where they are taken already.
struct Grove {
    dice: Dice,
    crowd: Crowd,
    /// What the light has to get past to the ground: x, y, how wide.
    crowns: Vec<(f32, f32, f32)>,
    taken: Vec<(f32, f32, f32)>,
}

impl Grove {
    fn at(&mut self, (x, y, turn, size): Spot, gives: f32) -> Place {
        [[x, y, ground(x, y) - 0.04, turn], [size, x * 7.0 + y, self.dice.roll(), gives]]
    }

    /// Some of a kind where they are put, `wide` and with a shade as wide.
    fn put(&mut self, kind: Shape, spots: &[Spot], wide: f32, gives: f32) {
        for s in spots {
            self.taken.push((s.0, s.1, wide * s.3));
            if wide > 0.5 {
                self.crowns.push((s.0, s.1, wide * s.3));
            }
        }
        let run: Vec<Place> = spots.iter().map(|s| self.at(*s, gives)).collect();
        self.crowd.add(kind, run);
    }

    /// Free places from so far to so far off, `clear` of the trail, with
    /// `wide` around each. Where the sun looks in nothing `tall` is put.
    fn find(&mut self, count: usize, (from, to): (f32, f32), clear: f32, wide: f32, (small, large): (f32, f32), tall: bool) -> Vec<Spot> {
        let mut spots = Vec::new();
        for _ in 0..count * 14 {
            if spots.len() == count {
                break;
            }
            let y = (from * from + (to * to - from * from) * self.dice.roll()).sqrt();
            let x = (self.dice.roll() * 2.0 - 1.0) * (0.95 * y + 4.0);
            let size = self.dice.between(small, large);
            let sunward = (x / y - SUN[0] / SUN[1]).abs() < 0.085 + 0.9 / y;
            if (x - trail(y)).abs() < clear + wide * size * 0.8 || tall && sunward && y < 58.0 {
                continue;
            }
            if self.taken.iter().any(|(a, b, r)| (x - a).hypot(y - b) < (r + wide * size) * 0.78) {
                continue;
            }
            self.taken.push((x, y, wide * size));
            if wide > 0.5 && y < 30.0 {
                self.crowns.push((x, y, wide * size));
            }
            spots.push((x, y, self.dice.roll() * TAU, size));
        }
        spots
    }
}

/// Spruces: a slender old one, a broad one, one that is still young and a
/// little one the snow has nearly covered.
const SLENDER: Habit = Habit { high: 9.5, wide: 1.55, first: 0.75, whorls: 27, each: 6, hangs: 0.85, load: 1.15 };
const BROAD: Habit = Habit { high: 7.0, wide: 1.95, first: 0.30, whorls: 19, each: 7, hangs: 0.62, load: 1.2 };
const YOUNG: Habit = Habit { high: 3.1, wide: 1.05, first: 0.12, whorls: 12, each: 6, hangs: 0.45, load: 1.1 };
const LITTLE: Habit = Habit { high: 1.25, wide: 0.52, first: 0.05, whorls: 7, each: 5, hangs: 0.35, load: 1.25 };

/// Everything that is built of a kind, each on a thread of its own: the
/// near ones are of a hundred thousand faces and more.
fn build(kinds: &[&(dyn Fn() -> Shape + Sync)]) -> Vec<Shape> {
    std::thread::scope(|s| {
        let all: Vec<_> = kinds.iter().map(|kind| s.spawn(kind)).collect();
        all.into_iter().map(|one| one.join().expect("what grows")).collect()
    })
}

fn plant() -> Grove {
    use Seen::{Far, Mid, Near, Row};
    let mut g = Grove { dice: Dice::new(77), crowd: Crowd::default(), crowns: Vec::new(), taken: Vec::new() };
    let mut made = build(&[
        &|| spruce(1, SLENDER, Near),
        &|| spruce(2, BROAD, Near),
        &|| spruce(3, YOUNG, Near),
        &|| spruce(4, LITTLE, Near),
        &|| spruce(5, SLENDER, Mid),
        &|| spruce(6, BROAD, Mid),
        &|| spruce(7, YOUNG, Mid),
        &|| spruce(8, Habit { high: 13.0, wide: 1.9, whorls: 24, ..SLENDER }, Far),
        &|| spruce(9, Habit { whorls: 17, ..BROAD }, Far),
        &|| spruce(10, Habit { high: 13.0, wide: 1.9, whorls: 17, each: 5, ..SLENDER }, Row),
        &|| spruce(27, Habit { whorls: 13, each: 5, ..SLENDER }, Row),
        &|| spruce(28, Habit { whorls: 10, each: 5, ..BROAD }, Row),
        &|| pine(11, 21.0, 0.27, Near),
        &|| pine(12, 20.0, 0.21, Mid),
        &|| pine(13, 19.0, 0.20, Far),
        &|| birch(14, 11.0, 0.095, (true, false)),
        &|| birch(15, 9.0, 0.070, (true, false)),
        &|| birch(16, 10.0, 0.080, (false, false)),
        &|| bush(17, 1.35, 13, false),
        &|| bush(18, 0.8, 9, false),
        &|| beech(19, 1.9, false),
        &|| beech(20, 1.3, false),
        &|| straw(21, 26),
        &|| straw(22, 14),
        &|| boulder(23),
        &|| boulder(24),
        &|| fallen(25, 4.6, 0.20),
        &|| stump(26),
        &|| limb(0, &haunts::LIMBS[0]).drawn,
        &|| limb(1, &haunts::LIMBS[1]).drawn,
        &|| limb(2, &haunts::LIMBS[2]).drawn,
        &|| limb(3, &haunts::LIMBS[3]).drawn,
        &|| limb(4, &haunts::LIMBS[4]).drawn,
    ])
    .into_iter();
    let mut next = move || made.next().expect("one for each");
    // Those that frame it all.
    g.put(next(), &[(-6.9, 10.6, 0.4, 1.0)], 1.55, 1.0);
    g.put(next(), &[(7.0, 9.6, 4.0, 0.86)], 1.95, 1.0);
    g.put(next(), &[(-4.35, 7.0, 0.0, 0.92), (5.7, 12.4, 2.2, 1.1)], 1.05, 1.0);
    g.put(next(), &[(-3.05, 5.35, 0.0, 0.85), (3.15, 6.1, 1.0, 0.8), (4.3, 5.7, 2.0, 0.6), (-5.6, 6.1, 3.0, 1.0)], 0.5, 1.0);
    let (mids, fars) = ([next(), next(), next()], [next(), next(), next(), next(), next()]);
    let pines = [next(), next(), next()];
    let birches = [next(), next(), next()];
    let [pine_a, pine_b, pine_c] = pines;
    g.put(pine_a, &[(-5.0, 9.0, 2.6, 1.0), (5.05, 7.6, 1.0, 0.92), (-10.4, 15.2, 2.0, 1.1)], 0.4, 0.0);
    let [birch_a, birch_b, birch_c] = birches;
    g.put(birch_a, &[(-2.75, 9.6, 1.9, 1.0), (8.6, 12.6, 3.0, 1.0)], 0.3, 0.6);
    g.put(birch_b, &[(-2.2, 10.1, 2.0, 1.0), (8.1, 12.0, 1.0, 1.05), (3.6, 10.6, 5.0, 0.9)], 0.3, 0.6);
    let set: [(&[Spot], usize, f32); 3] = [(&[(10.8, 14.6, 2.0, 1.1)], 7, 1.55), (&[(-9.4, 12.6, 1.0, 1.1)], 4, 1.95), (&[(-2.9, 13.5, 4.0, 1.0)], 9, 1.05)];
    for (kind, (near, count, wide)) in mids.into_iter().zip(set) {
        let mut spots = near.to_vec();
        g.taken.extend(near.iter().map(|s| (s.0, s.1, wide * s.3)));
        spots.extend(g.find(count, (14.0, 23.0), 1.9, wide, (0.75, 1.3), wide > 1.2));
        g.put(kind, &spots, wide, 1.0);
    }
    for (kind, count, wide) in [(pine_b, 14, 0.4), (birch_c, 10, 0.3)] {
        let spots = g.find(count, (13.0, 34.0), 1.7, wide, (0.8, 1.2), true);
        g.put(kind, &spots, wide, 0.3);
    }
    for (kind, (count, from, to)) in fars.into_iter().zip([(16, 21.0, 45.0), (20, 21.0, 45.0), (110, 42.0, 90.0), (90, 42.0, 90.0), (50, 40.0, 90.0)]) {
        let spots = g.find(count, (from, to), 1.6, 1.5, (0.7, 1.35), true);
        g.put(kind, &spots, 1.5, 0.0);
    }
    let spots = g.find(60, (30.0, 85.0), 1.6, 0.8, (0.8, 1.15), true);
    g.put(pine_c, &spots, 0.8, 0.0);
    // What stays low.
    let (bush_a, bush_b, beech_a, beech_b) = (next(), next(), next(), next());
    let mut low = |kind, near: &[Spot], count, (from, to), wide, sizes| {
        let mut spots = near.to_vec();
        spots.extend(g.find(count, (from, to), 0.7, wide, sizes, false));
        g.put(kind, &spots, wide, 0.5);
    };
    low(bush_a, &[(4.55, 6.6, 0.0, 0.9), (-6.3, 7.9, 0.0, 1.1)], 14, (9.0, 26.0), 0.45, (0.8, 1.3));
    low(bush_b, &[(-2.45, 4.25, 0.0, 0.8), (2.55, 4.7, 1.0, 0.75)], 24, (7.0, 26.0), 0.3, (0.7, 1.4));
    low(beech_a, &[(3.95, 7.5, 0.0, 1.0), (-7.0, 8.6, 1.0, 0.9)], 7, (10.0, 24.0), 0.45, (0.8, 1.3));
    low(beech_b, &[(-3.7, 5.0, 2.0, 0.85), (6.2, 7.6, 2.0, 1.1)], 9, (8.0, 24.0), 0.4, (0.8, 1.3));
    low(next(), &[(2.05, 3.9, 0.0, 0.85), (-1.9, 3.7, 1.0, 0.8), (3.35, 4.9, 2.0, 1.0), (-4.3, 5.7, 3.0, 1.0)], 26, (5.0, 20.0), 0.12, (0.7, 1.25));
    low(next(), &[(2.3, 4.15, 0.5, 0.9), (-2.15, 3.55, 1.5, 0.8), (-2.8, 4.7, 0.0, 1.0), (2.3, 5.25, 0.0, 0.9)], 40, (5.0, 20.0), 0.10, (0.7, 1.25));
    low(next(), &[(-4.9, 5.65, 0.4, 0.95), (6.0, 10.4, 1.9, 1.5)], 5, (12.0, 30.0), 0.5, (0.7, 1.9));
    low(next(), &[(-4.25, 5.35, 0.9, 0.5), (4.85, 8.6, 0.2, 1.0)], 5, (12.0, 30.0), 0.5, (0.7, 1.9));
    low(next(), &[(3.35, 8.1, 0.32, 1.0), (-7.4, 15.4, 0.10, 1.2)], 0, (16.0, 26.0), 0.5, (0.9, 1.2));
    low(next(), &[(2.75, 7.4, 0.0, 1.0), (-3.6, 9.2, 1.0, 0.9)], 4, (12.0, 26.0), 0.3, (0.9, 1.2));
    // The limbs the birds come to are made where they are.
    for _ in 0..haunts::LIMBS.len() {
        g.crowd.add(next(), [[[0.0; 4], [1.0, 4.0, 0.5, 0.0]]]);
    }
    g
}

/// Where winter.vert puts the thing at a place, in three rows.
fn stands([at, how]: &Place) -> [f32; 12] {
    let ((sin, cos), size) = (at[3].sin_cos(), how[0]);
    [cos * size, -sin * size, 0.0, at[0], sin * size, cos * size, 0.0, at[1], 0.0, 0.0, size, at[2]]
}

/// The snow on the ground: closer points where the trail is and where the
/// eye is.
fn snow(crowns: &[(f32, f32, f32)]) -> Shape {
    const FAR: f32 = 110.0;
    const FIRST: f32 = 1.4;
    // Which crowns are near a row is asked once for all of it.
    let (mut row, mut over) = (f32::NAN, Vec::new());
    Shape::sheet(210, 640, |s, t| {
        let y = FIRST * (FAR / FIRST).powf(t);
        let s = s * 2.0 - 1.0;
        let c = trail(y) * step(80.0, 40.0, y);
        let x = c + (4.5 + 1.15 * y) * (0.12 * s + 0.88 * s * s * s);
        if y != row {
            row = y;
            over = crowns.iter().filter(|c| (c.1 - y).abs() < c.2 * 1.6).copied().collect();
        }
        // Less snow gets under a crown, and less light.
        let (mut open, mut low) = (1.0_f32, 0.0_f32);
        for (a, b, r) in &over {
            let d = (x - a).hypot(y - b) / r;
            open *= 1.0 - 0.62 * step(1.15, 0.25, d);
            low = low.max(0.20 * r.min(1.4) * step(0.95, 0.15, d));
        }
        let tread = if (x - trail(y)).abs() < 0.7 && y < 34.0 { trod(x, y) } else { 0.0 };
        let z = ground(x, y) + tread - low;
        // How much sun gets down into a tread.
        let mut sun = 1.0_f32;
        if (x - trail(y)).abs() < 0.6 && y < 24.0 {
            for k in 1..=7 {
                let way = 0.045 * k as f32;
                let above = land(x + SUN[0] * way, y + SUN[1] * way) - (land(x, y) + SUN[2] * way);
                sun = sun.min(1.0 - step(-0.006, 0.022, above));
            }
        }
        ([x, y, z], faces(land, x, y, (y * 0.0022).max(0.008)), [(-tread / 0.155).clamp(0.0, 1.0), sun, open, 0.0])
    })
}

pub(super) struct Built {
    crowd: Crowd,
    ground: Shape,
    wildlife: haunts::Built,
    block: Vec<u8>,
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let grove = plant();
            let land = snow(&grove.crowns);
            let wildlife = haunts::Built::new(&grove.crowd, any());
            Self { crowd: grove.crowd, ground: land, wildlife, block: block.join().expect("the block") }
        })
    }
}

pub(super) struct Winter {
    block: Table,
    stand: Stand,
    ground: Mesh,
    square: Mesh,
    dome: Program,
    tree: Program,
    snow: Program,
    /// The same without light: how far off all is, from the sun or the eye.
    far: Program,
    level: Program,
    cover: Program,
    air: Program,
    animals: Arc<Vec<Animal>>,
    drawn: haunts::Drawn,
    shade: Canvas,
    depth: Option<Canvas>,
    taken: u32,
}

/// Boughs that now and then let go of their snow, on the side of their
/// trees that is seen.
const LADEN: [[f32; 3]; 5] = [[-5.9, 9.1, 5.4], [6.4, 7.9, 4.4], [-3.7, 6.0, 2.6], [5.2, 11.2, 3.4], [-6.6, 8.9, 3.6]];

/// Which of them does, and since when; one after another, with a while
/// between them.
fn sheds(secs: f32) -> [f32; 4] {
    const EVERY: f32 = 13.0;
    let turn = (secs / EVERY).floor();
    let mut dice = Dice::new(turn as u32 + 31);
    let [x, y, z] = LADEN[(dice.roll() * LADEN.len() as f32) as usize % LADEN.len()];
    [x + dice.about(0.3), y, z + dice.about(0.4), (secs - turn * EVERY - 6.0 * dice.roll()).rem_euclid(EVERY)]
}

impl Winter {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let (sees, stands) = (include_str!("sky.vert"), include_str!("solid.vert"));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let far = include_str!("winter.far.frag");
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            stand: Stand::new(gl, &built.crowd)?,
            ground: mesh(&built.ground)?,
            square: gl.grid(1)?,
            dome: program(gl, "winter sky", &[sees], &[OVER, AIR, include_str!("winter.dome.frag")])?,
            tree: program(gl, "winter trees", &[LIGHT, include_str!("winter.vert")], &[OVER, AIR, KINDS, include_str!("winter.tree.frag")])?,
            snow: program(gl, "winter snow", &[stands], &[OVER, AIR, include_str!("winter.ground.frag")])?,
            far: program(gl, "winter shade", &[LIGHT, include_str!("winter.vert")], &[OVER, LIGHT, KINDS, far])?,
            level: program(gl, "winter ground", &[stands], &[OVER, LIGHT, "#define GROUND\n", far])?,
            cover: program(gl, "winter cover", &[LIGHT, include_str!("winter.vert")], &[OVER, KINDS, include_str!("winter.cover.frag")])?,
            air: program(gl, "winter air", &[sees], &[OVER, AIR, include_str!("winter.air.frag")])?,
            animals: built.wildlife.animals.clone(),
            drawn: haunts::Drawn::new(gl, &built.wildlife)?,
            shade: gl.canvas(SHADE_SIDE, SHADE_SIDE, 1)?,
            depth: None,
            taken: 0,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32)) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        // Thin clouds come and go before the sun.
        let bright = 0.86 + 0.20 * (frame.secs * 0.045).sin() + 0.08 * (frame.secs * 0.113 + 1.0).sin();
        u.table("uBlock", 0, self.block)
            .picture("uShade", 1, Some(&self.shade.picture))
            .v4("uShaded", SHADED)
            .f("uSecs", frame.secs)
            .f("uBright", bright)
            .f("uExposure", 0.95)
            .f("uFlat", 0.0)
            .v2("uSize", size.0 as f32, size.1 as f32);
        u
    }
}

impl Set for Winter {
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.0, 0.0, 1.75 + ground(0.0, 0.0)], 0.0, 5.5_f32.to_radians(), 47.0_f32.to_radians(), room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.enable(glow::DEPTH_TEST);
        }
        let detail = frame.plenty.detail;
        let poses: Vec<Pose> = self.animals.iter().map(|a| a.pose(frame.secs)).collect();
        // The boughs hardly move. What runs over the snow takes its shadow
        // along.
        let runs = self.taken.is_multiple_of(2) && self.drawn.moved(&poses);
        if runs || self.taken.is_multiple_of(RENEWED) {
            self.drawn.cast = poses.iter().map(|p| p.mid).collect();
            gl.onto(&self.shade);
            let u = self.with(frame, &self.far, (SHADE_SIDE, SHADE_SIDE));
            u.f("uFlat", 1.0);
            self.stand.show(&u, 2);
            self.stand.draw(gl, &u, detail);
            let u = self.with(frame, &self.drawn.far, (SHADE_SIDE, SHADE_SIDE));
            u.f("uFlat", 1.0);
            self.drawn.draw(gl, &u, &self.animals, &poses, true);
            gl.settle(&self.shade);
        }
        let half = ((frame.size.0 / 2).max(4), (frame.size.1 / 2).max(4));
        let fits = self.depth.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == half);
        super::fit(gl, &mut self.depth, half.0, half.1, 1)?;
        let Some(depth) = &self.depth else { return Ok(()) };
        if !fits || self.taken % RENEWED == RENEWED / 2 {
            gl.onto(depth);
            let u = self.with(frame, &self.far, half);
            self.stand.show(&u, 2);
            self.stand.draw(gl, &u, detail);
            self.with(frame, &self.level, half);
            gl.draw(&self.ground);
            gl.settle(depth);
        }
        self.taken = self.taken.wrapping_add(1);

        gl.onto(picture);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.dome, frame.size);
        gl.draw(&self.square);
        // Their depth first, so that light is reckoned only for what is seen.
        // SAFETY: as above. How much a needle covers of a point says how many
        // of its samples it gets, so its edges are as smooth as a mesh's.
        unsafe {
            gl.raw.enable(glow::DEPTH_TEST);
            gl.raw.enable(glow::SAMPLE_ALPHA_TO_COVERAGE);
            gl.raw.color_mask(false, false, false, false);
        }
        let u = self.with(frame, &self.cover, frame.size);
        self.stand.show(&u, 2);
        self.stand.draw(gl, &u, detail);
        // SAFETY: as above.
        unsafe {
            gl.raw.color_mask(true, true, true, true);
            gl.raw.disable(glow::SAMPLE_ALPHA_TO_COVERAGE);
            // Needles were cut out just now, and what is hidden is not even
            // looked at.
            gl.raw.depth_func(glow::EQUAL);
        }
        let u = self.with(frame, &self.tree, frame.size);
        self.stand.show(&u, 2);
        self.stand.draw(gl, &u, detail);
        // SAFETY: as above.
        unsafe { gl.raw.depth_func(glow::LESS) };
        self.with(frame, &self.snow, frame.size);
        gl.draw(&self.ground);
        let u = self.with(frame, &self.drawn.seen, frame.size);
        self.drawn.draw(gl, &u, &self.animals, &poses, false);
        // SAFETY: as above.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.with(frame, &self.air, frame.size).picture("uFar", 3, Some(&depth.picture)).v4("uSheds", sheds(frame.secs));
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.dome, self.tree, self.snow, self.far, self.level, self.cover, self.air] {
            gl.drop_program(p);
        }
        for m in [self.ground, self.square] {
            gl.drop_mesh(m);
        }
        self.stand.close(gl);
        self.drawn.close(gl);
        gl.drop_table(self.block);
        for c in [Some(self.shade), self.depth].into_iter().flatten() {
            gl.drop_canvas(c);
        }
    }
}

/// The animals here.
#[cfg(test)]
pub(super) fn animals(seed: u32) -> Arc<Vec<Animal>> {
    haunts::Built::new(&plant().crowd, seed).animals
}

#[cfg(test)]
mod tests {
    use super::super::shape::{dot, POINT};
    use super::*;

    #[test]
    fn all_that_stands_in_the_woods_is_whole() {
        let grove = plant();
        assert_eq!(grove.crowd.kinds.len(), grove.crowd.places.runs.len());
        for (n, shape) in grove.crowd.kinds.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                // What it is, and behind the point how open it lies.
                assert!((0.0..10.0).contains(&p[6]) && p[6].fract() < 0.91 && p[7].abs() < 1.2, "{n}: {p:?}");
            }
        }
        // What a card has to draw of it, in faces.
        let faces: usize = grove.crowd.kinds.iter().zip(&grove.crowd.places.runs).map(|(k, r)| k.order.len() / 3 * r.1 as usize).sum();
        assert!((1_000_000..2_600_000).contains(&faces), "{faces}");
    }

    #[test]
    fn the_trail_and_the_eye_are_free() {
        let grove = plant();
        assert!(grove.crowd.places.all.len() > 400);
        // But for the limbs, which reach over them.
        let stands = grove.crowd.kinds.len() - haunts::LIMBS.len();
        for (kind, (first, count)) in grove.crowd.kinds[..stands].iter().zip(&grove.crowd.places.runs) {
            for [at, how] in &grove.crowd.places.all[*first as usize..(first + count) as usize] {
                assert!((at[0] - trail(at[1])).abs() > 0.6, "{at:?}");
                if at[1] > 9.0 {
                    continue;
                }
                let (sin, cos) = at[3].sin_cos();
                for p in kind.points.as_chunks::<POINT>().0 {
                    let x = at[0] + how[0] * (p[0] * cos - p[1] * sin);
                    let y = at[1] + how[0] * (p[0] * sin + p[1] * cos);
                    assert!(y > 2.4 || x.abs() > 1.2, "{x} {y}");
                }
            }
        }
    }

    #[test]
    fn a_walker_pressed_the_snow_in() {
        let deepest = (0..400).map(|n| (0..40).map(|k| trod(trail(3.0 + n as f32 * 0.01) - 0.4 + k as f32 * 0.02, 3.0 + n as f32 * 0.01)).fold(0.0, f32::min)).fold(0.0, f32::min);
        assert!((-0.20..-0.10).contains(&deepest), "{deepest}");
        assert!(trod(trail(9.0) + 2.0, 9.0).abs() < 1e-3);
        let whole = snow(&[(3.0, 9.0, 1.5)]);
        assert!(whole.points.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn the_shaders_have_the_same_sun() {
        assert!((dot(SUN, SUN) - 1.0).abs() < 1e-3);
        assert!(LIGHT.contains("SUN = vec3(0.4080, 0.8790, 0.2470)"));
    }

    #[test]
    fn one_bough_after_another_lets_go() {
        let all: Vec<[f32; 4]> = (0..600).map(|s| sheds(s as f32 * 0.5)).collect();
        assert!(all.iter().all(|s| (0.0..13.0).contains(&s[3])));
        let from: std::collections::HashSet<i32> = all.iter().map(|s| (s[1] * 10.0) as i32).collect();
        assert!(from.len() >= 4, "{from:?}");
    }
}
