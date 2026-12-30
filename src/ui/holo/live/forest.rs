//! A rainforest in soft rain: a brook between walls of leaves, mist in the
//! depth, and everything wet.

use std::f32::consts::TAU;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::jungle::wood;
use super::leaves::{self, Fine, BARK};
use super::shape::{faces, rough, step, Dice, Shape, PARTS, POINT};
use super::sky::program;
use super::sights::{both, upright, From, Sights, Sorted};
use super::stand::{Crowd, Place, Stand};
use super::woods::{liana, log, rock, trunk, vine};
use super::{Frame, Ready, Set, POOR};

const OVER: &str = include_str!("over.glsl");
const WOODS: &str = concat!(include_str!("forest.glsl"), include_str!("shade.glsl"));

/// The part of the forest its shade is kept for: corner and size.
const SHADED: [f32; 4] = [-13.0, 0.0, 26.0, 26.0];
const SHADE_SIDE: i32 = 1024;

/// Where the brook runs.
pub(super) fn brook(y: f32) -> f32 {
    0.55 * (y * 0.36 + 0.4).sin() + 0.05 * y
}

/// How high the ground lies; the brook stands at 0.
pub(super) fn ground(x: f32, y: f32) -> f32 {
    let off = (x - brook(y)).abs();
    let wide = 1.15 + 0.35 * (y * 0.8).sin() - 0.02 * y;
    -0.30 + 0.62 * step(wide * 0.6, wide * 1.9, off) + 0.13 * (off - wide * 1.5).max(0.0) + 0.09 * rough(x * 0.9, y * 0.9, 3, 4, 0.5)
}

/// How hard it rains, where 1 would be a downpour: it comes on, stays a
/// while, and lets up until there are only a few drops.
pub(super) fn rain(secs: f32) -> f32 {
    /// One round of it, in seconds.
    const ROUND: f32 = 150.0;
    const LEAST: f32 = 0.06;
    const MOST: f32 = 0.5;
    let wave = 0.5 + 0.5 * (secs / ROUND * TAU).cos();
    LEAST + (MOST - LEAST) * step(0.12, 0.88, wave)
}

/// Where something stands: x, y, how it is turned and how large it is.
type Spot = (f32, f32, f32, f32);

/// How many of a kind there are besides, and where: from so far to so far
/// off, between so far and so far from the brook, and of which sizes.
struct Many(usize, (f32, f32), (f32, f32), (f32, f32));

struct Planter {
    dice: Dice,
    crowd: Crowd,
}

impl Planter {
    /// What of a kind is put where the eye has it near, then the rest.
    fn some(&mut self, kind: Shape, near: &[Spot], Many(count, (from, to), (least, most), (small, large)): Many) {
        let dice = &mut self.dice;
        let mut all: Vec<Place> = near
            .iter()
            .map(|&(x, y, turn, size)| [[x, y, ground(x, y) - 0.03, turn], [size, x * 7.0 + y, 1.0, 0.0]])
            .collect();
        for n in 0..count {
            let y = from + (to - from) * ((n as f32 + dice.roll()) / count as f32).powf(1.25);
            let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
            let x = brook(y) + side * (dice.between(least, most) + 0.10 * y * dice.roll());
            // Nothing stands right before the eye.
            if y < 5.0 && x.abs() < 0.62 * y + 0.35 && small > 0.3 {
                continue;
            }
            all.push([[x, y, ground(x, y) - 0.03, dice.roll() * TAU], [dice.between(small, large), dice.roll() * 9.0, 1.0, 0.0]]);
        }
        self.crowd.add(kind, all);
    }

    /// Some of a kind only where they are put.
    fn near(&mut self, kind: Shape, near: &[Spot]) {
        self.some(kind, near, Many(0, (0.0, 1.0), (0.0, 1.0), (1.0, 1.0)));
    }

    /// What sits on a tree or hangs from one: x, y, z, turn, size.
    fn high(&mut self, kind: Shape, spots: &[(f32, f32, f32, f32, f32)], hangs: bool) {
        let dice = &mut self.dice;
        let gives = if hangs { 1.0 } else { 0.0 };
        self.crowd.add(kind, spots.iter().map(|&(x, y, z, turn, size)| [[x, y, z, turn], [size, dice.roll() * 9.0, 1.0, gives]]).collect::<Vec<_>>());
    }
}

/// The tree that fell: where its broken end is, how it is turned, and how
/// long and how thick it is.
pub(super) const FALLEN: (f32, f32, f32) = (1.50, 4.35, 0.36);
pub(super) const FALLEN_SIZE: (f32, f32) = (4.4, 0.27);

/// The middle of it so far along; it lies on the bank.
pub(super) fn in_log(along: f32) -> (f32, f32, f32) {
    let (x, y, turn) = FALLEN;
    let (long, thick) = FALLEN_SIZE;
    let at = |along: f32| (x + along * turn.cos(), y + along * turn.sin());
    let low = |along: f32| ground(at(along).0, at(along).1);
    (at(along).0, at(along).1, low(0.4) + (low(long) - low(0.4)) * along / long + thick * 0.72)
}

/// The large tree on the bank in sight of the eye, with roots that follow the
/// ground there: cut off straight, they would end above the brook.
fn giant(x: f32, y: f32) -> Shape {
    let mut shape = wood::giant(14, (0.68, 3.0, 16.0), (150, 90), |off, on| ground(x + off, y + on) - ground(x, y));
    // The bark is painted here by how far round and how high it is.
    for p in shape.points.as_chunks_mut::<POINT>().0 {
        [p[6], p[7], p[8]] = [BARK, p[8], 0.5];
    }
    shape
}

fn plant() -> Crowd {
    let mut p = Planter { dice: Dice::new(41), crowd: Crowd::default() };
    let (near, far) = (Fine(true), Fine(false));
    // The tall ones that frame it all.
    p.near(leaves::banana(4, 10, near), &[(-3.45, 4.7, -0.3, 1.0), (3.55, 4.4, 3.0, 0.92)]);
    p.some(leaves::banana(5, 9, far), &[(4.6, 7.4, 2.7, 1.2), (-4.9, 8.2, 0.2, 1.25)], Many(8, (10.0, 22.0), (3.4, 8.0), (0.9, 1.4)));
    p.near(leaves::tree_fern(21, 2.6), &[(-2.75, 7.6, 0.6, 1.0), (5.4, 10.5, 2.0, 1.2)]);
    p.some(leaves::tree_fern(22, 1.7), &[(2.75, 6.9, 1.0, 1.0)], Many(8, (10.0, 21.0), (2.6, 7.0), (0.9, 1.5)));
    p.some(leaves::palm(23, 3), &[(-4.3, 6.1, 0.8, 1.15), (4.35, 5.7, 0.0, 1.1)], Many(9, (7.5, 20.0), (2.8, 7.0), (0.8, 1.4)));
    p.near(leaves::heliconia(24, near), &[(2.95, 5.2, 2.6, 1.05)]);
    p.some(leaves::heliconia(25, far), &[(-3.35, 6.4, 5.4, 1.1)], Many(7, (8.0, 18.0), (2.2, 5.5), (0.8, 1.25)));
    p.some(leaves::ginger(26, 10), &[(-2.95, 4.0, 0.2, 0.95), (3.9, 6.6, 1.2, 1.15)], Many(12, (6.5, 18.0), (2.2, 6.0), (0.8, 1.3)));
    // Broad leaves at the height of the eye and below.
    p.near(leaves::ear(1, 9, 1.35, near), &[(-2.45, 3.15, 0.4, 0.92)]);
    p.near(leaves::ear(2, 8, 1.05, near), &[(2.05, 2.75, 2.0, 0.90), (-1.95, 4.7, 1.0, 0.85)]);
    p.some(leaves::ear(3, 9, 1.5, far), &[(3.6, 6.1, 3.3, 1.0)], Many(26, (6.0, 21.0), (1.9, 6.5), (0.6, 1.25)));
    p.near(leaves::slit(6, 11, near), &[(-1.80, 2.55, 0.6, 0.80), (2.55, 3.6, 1.8, 1.0)]);
    p.some(leaves::slit(7, 11, far), &[(-3.0, 5.2, 0.0, 1.1)], Many(20, (5.5, 16.0), (1.7, 5.0), (0.8, 1.3)));
    p.some(leaves::fan(27, 9), &[(-2.25, 5.6, 0.3, 0.95), (2.45, 5.9, 2.0, 0.85)], Many(12, (7.0, 18.0), (1.8, 5.5), (0.8, 1.4)));
    p.near(leaves::nest(28, 22), &[(2.35, 4.25, 0.0, 0.62), (-1.62, 5.4, 1.0, 0.7), (-2.7, 3.55, 0.6, 0.66)]);
    // Ferns and what stays low.
    p.near(leaves::fern(8, 15, near), &[(-1.62, 3.35, 0.0, 0.66), (1.62, 3.5, 1.0, 0.62), (-2.2, 2.55, 2.0, 0.55)]);
    p.some(leaves::fern(9, 13, far), &[], Many(46, (4.6, 18.0), (1.30, 5.0), (0.5, 1.25)));
    p.near(leaves::tuft(29, 18, false, near), &[(-1.48, 2.75, 0.0, 0.72), (1.85, 3.9, 1.4, 0.80)]);
    p.some(leaves::tuft(30, 15, false, far), &[], Many(15, (4.6, 13.0), (1.35, 3.6), (0.7, 1.3)));
    p.near(leaves::tuft(31, 16, true, near), &[(1.50, 2.75, 0.9, 0.70), (-1.72, 4.05, 0.0, 0.85)]);
    p.some(leaves::tuft(32, 14, true, far), &[], Many(13, (4.6, 12.0), (1.35, 3.2), (0.7, 1.2)));
    p.some(leaves::strap(11, 26), &[(-1.50, 4.5, 0.0, 0.72), (2.02, 4.75, 1.0, 0.80), (1.36, 3.12, 0.4, 0.46)], Many(9, (5.0, 12.0), (1.4, 3.0), (0.55, 0.95)));
    p.some(leaves::shrub(10, false), &[], Many(34, (6.0, 25.0), (2.4, 9.0), (0.7, 1.7)));
    p.some(leaves::shrub(33, true), &[(-3.9, 5.3, 0.0, 1.0), (3.2, 7.6, 0.0, 1.1)], Many(30, (6.5, 26.0), (2.2, 9.5), (0.7, 1.8)));
    p.some(leaves::grass(34, 46), &[(-1.20, 2.9, 0.0, 0.6), (1.22, 3.35, 0.0, 0.6), (-0.98, 4.6, 0.0, 0.7), (1.28, 4.5, 0.0, 0.7)], Many(80, (3.4, 14.0), (0.85, 3.2), (0.28, 0.95)));
    p.some(leaves::creeper(35, 90, 0.052), &[(-1.25, 3.2, 0.0, 0.9), (1.28, 2.95, 0.0, 0.9), (-1.35, 3.8, 1.0, 1.0), (1.42, 3.7, 1.0, 1.0)], Many(70, (3.2, 13.0), (0.95, 3.4), (0.29, 1.4)));
    p.some(leaves::creeper(36, 60, 0.085), &[(-1.75, 3.0, 0.0, 0.8)], Many(50, (3.6, 14.0), (1.2, 4.0), (0.29, 1.4)));
    // Trees, and what hangs between them.
    p.near(trunk(12, 0.42, 2.5, near), &[(-3.9, 8.2, 0.0, 1.0), (4.9, 9.6, 1.0, 1.0)]);
    p.some(trunk(42, 0.42, 2.5, far), &[], Many(8, (12.0, 27.0), (2.6, 11.0), (0.7, 1.2)));
    p.near(trunk(13, 0.26, 2.0, near), &[(2.9, 7.9, 0.0, 1.0)]);
    p.some(trunk(43, 0.26, 2.0, far), &[(-2.7, 11.8, 2.0, 1.1)], Many(14, (12.0, 28.0), (1.9, 11.0), (0.7, 1.4)));
    p.some(trunk(14, 0.62, 3.0, far), &[(-6.4, 12.5, 0.5, 1.15)], Many(3, (17.0, 27.0), (4.0, 11.0), (0.9, 1.2)));
    p.near(giant(3.8, 15.0), &[(3.8, 15.0, 0.0, 1.0)]);
    p.high(vine(15, 5.5, 0.85), &[(-2.9, 5.4, 6.6, 0.0, 1.0), (3.5, 6.4, 7.0, 1.0, 1.0), (-1.5, 8.6, 7.6, 2.0, 1.0), (5.7, 8.7, 7.7, 3.0, 1.0), (0.6, 13.0, 9.6, 4.0, 1.0)], true);
    p.high(vine(16, 4.0, 0.45), &[(2.75, 4.9, 5.4, 0.0, 1.0), (-3.5, 6.3, 6.6, 1.0, 1.0), (1.2, 7.2, 7.2, 2.0, 1.0), (-0.7, 10.6, 8.2, 3.0, 1.0), (4.3, 7.6, 6.9, 4.0, 1.0)], true);
    p.high(vine(17, 4.6, 0.0), &[(-2.1, 7.0, 7.0, 0.0, 1.0), (2.2, 9.4, 8.0, 2.0, 1.0), (-4.4, 7.4, 6.6, 1.0, 1.0), (1.75, 6.0, 6.3, 0.5, 1.0)], true);
    p.high(liana(18, ([-3.7, 8.0, 4.9], [2.9, 7.8, 6.3]), 1.5), &[(0.0, 0.0, 0.0, 0.0, 1.0)], true);
    p.high(liana(19, ([-3.4, 11.4, 9.9], [4.9, 9.6, 3.9]), 0.8), &[(0.0, 0.0, 0.0, 0.0, 1.0)], true);
    p.high(leaves::bough(37), &[(-4.1, 4.4, 3.95, -0.25, 1.0), (4.2, 4.6, 4.05, 3.45, 1.0), (-4.3, 7.0, 5.0, 0.15, 1.2), (4.6, 7.5, 5.3, 2.85, 1.25)], true);
    // The fallen tree and its garden, then those on the trunks.
    let (long, thick) = FALLEN_SIZE;
    let ((x, y, z), (_, _, end)) = (in_log(0.0), in_log(long));
    p.high(log(20, long, thick, (end - z) / long), &[(x, y, z, FALLEN.2, 1.0)], true);
    let garden = |along: f32, size: f32, turn: f32| {
        let (x, y, z) = in_log(along);
        (x, y, z + FALLEN_SIZE.1 * 0.88, turn, size)
    };
    p.high(leaves::fern(38, 11, near), &[garden(0.75, 0.36, 0.0), garden(1.9, 0.5, 2.0), garden(2.6, 0.42, 1.0)], false);
    p.high(leaves::strap(39, 24), &[garden(1.3, 0.62, 0.0), (-3.62, 7.72, 2.5, 0.0, 0.9), (2.72, 7.55, 3.1, 1.0, 0.8), (4.65, 9.0, 3.4, 0.0, 1.0)], false);
    p.high(leaves::nest(40, 20), &[(-3.58, 7.70, 3.55, 0.4, 0.95), (3.05, 7.55, 2.35, 2.0, 0.75), (4.55, 9.05, 4.6, 1.0, 1.1)], false);
    p.high(leaves::orchid(41), &[garden(0.42, 0.85, 0.3), (-3.55, 7.68, 1.85, 0.2, 1.15), (2.75, 7.50, 1.75, -0.2, 1.1)], false);
    let [rock_a, rock_b] = [rock(17), rock(18)];
    let stones = |list: &[Spot]| -> Vec<Place> { list.iter().map(|&(x, y, turn, size)| [[x, y, ground(x, y).max(-0.12), turn], [size, 0.0, 0.0, 0.0]]).collect() };
    p.crowd.add(rock_a, stones(&[(-0.95, 4.1, 0.4, 0.62), (1.35, 5.3, 1.9, 0.85), (-0.5, 7.4, 2.7, 0.7), (1.5, 9.2, 0.0, 1.1), (-1.15, 2.95, 0.0, 0.5), (0.72, 4.6, 0.9, 0.24), (-0.62, 3.45, 2.2, 0.20)]));
    p.crowd.add(rock_b, stones(&[(1.02, 3.6, 0.9, 0.45), (-1.05, 6.5, 0.2, 0.7), (0.75, 6.6, 1.4, 0.5), (-1.0, 9.4, 2.2, 0.9), (0.2, 11.6, 1.0, 0.8), (0.88, 3.05, 1.3, 0.17), (-0.70, 4.75, 0.3, 0.26)]));
    p.crowd
}

pub(super) struct Built {
    sorted: Sorted,
    /// The same for the shade and for the brook to mirror.
    rough: Crowd,
    ground: Shape,
    water: Shape,
    block: Vec<u8>,
}
keeps!(Built { sorted, rough, ground, water, block });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let crowd = s.spawn(plant);
            let soil = Shape::sheet(150, 150, |s, t| {
                let y = 1.0 + 33.0 * t * t.sqrt();
                let s = s * 2.0 - 1.0;
                let x = brook(y) + s * (0.25 + 0.75 * s * s) * (5.0 + 0.9 * y);
                ([x, y, ground(x, y)], faces(ground, x, y, 0.05), [0.0; 4])
            });
            let water = Shape::sheet(20, 60, |s, t| {
                let y = 1.0 + 25.0 * t;
                ([brook(y) + (s * 2.0 - 1.0) * 2.6, y, 0.0], [0.0, 0.0, 1.0], [0.0; 4])
            });
            let crowd = crowd.join().expect("the plants");
            let from = From::new(&eye(1.0));
            // A point of the shade is so many meters.
            let (sorted, rough) = both(&crowd, from, upright, SHADED[2] / SHADE_SIDE as f32);
            Self { sorted, rough, ground: from.ground(&soil), water, block: block.join().expect("the block") }
        })
    }
}

fn eye(room: f32) -> Eye {
    Eye::new([0.1, 0.0, 1.55], 0.0, 0.075, 52.0_f32.to_radians(), room)
}

pub(super) struct Forest {
    block: Table,
    sights: Sights,
    rough: Stand,
    ground: Mesh,
    water: Mesh,
    square: Mesh,
    dome: Program,
    leaf: Program,
    /// Where they are, which is found out first.
    cover: Program,
    /// The same leaves seen from above, for how high they are.
    above: Program,
    soil: Program,
    brook: Program,
    air: Program,
    shade: Canvas,
    mirror: Option<Canvas>,
    taken: u32,
}

impl Forest {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let over = |name, vertex: &str, fragment: &str| program(gl, name, &[vertex], &[OVER, WOODS, fragment]);
        let (sees, stands, grows) = (include_str!("sky.vert"), include_str!("solid.vert"), concat!(include_str!("forest.kinds.glsl"), include_str!("forest.vert")));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            sights: Sights::new(gl, &built.sorted)?,
            rough: Stand::new(gl, &built.rough)?,
            ground: mesh(&built.ground)?,
            water: mesh(&built.water)?,
            square: gl.grid(1)?,
            dome: over("forest mist", sees, include_str!("forest.mist.frag"))?,
            leaf: over("forest leaves", grows, concat!(include_str!("forest.kinds.glsl"), include_str!("forest.leaf.frag")))?,
            cover: over("forest cover", grows, concat!(include_str!("forest.kinds.glsl"), include_str!("forest.cover.frag")))?,
            above: over("forest shade", grows, include_str!("forest.above.frag"))?,
            soil: over("forest soil", stands, include_str!("forest.soil.frag"))?,
            brook: over("brook", stands, include_str!("forest.brook.frag"))?,
            air: over("forest rain", sees, include_str!("forest.rain.frag"))?,
            shade: gl.canvas(SHADE_SIDE, SHADE_SIDE, 1)?,
            mirror: None,
            taken: 0,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32), mirrored: bool) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, mirrored);
        u.table("uBlock", 0, self.block)
            .picture("uShade", 1, Some(&self.shade.picture))
            .v4("uShaded", SHADED)
            .f("uSecs", frame.secs)
            .f("uRain", rain(frame.secs))
            .f("uExposure", 1.0)
            .f("uFlat", 0.0)
            .f("uDown", if mirrored { -1.0 } else { 1.0 })
            .v2("uSize", size.0 as f32, size.1 as f32);
        u
    }

    fn draw_woods(&self, frame: &Frame, size: (i32, i32), mirrored: bool) {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.dome, size, mirrored);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        // Where they are first, then the light on what is seen of them: one
        // looks through a dozen leaves here, all but the first in vain.
        for (program, first) in [(&self.cover, true), (&self.leaf, false)] {
            // SAFETY: as above.
            unsafe {
                gl.raw.color_mask(!first, !first, !first, !first);
                gl.raw.depth_func(if first { glow::LESS } else { glow::EQUAL });
            }
            let u = self.with(frame, program, size, mirrored);
            if mirrored {
                // The brook shows little of them.
                self.rough.show(&u, 2);
                self.rough.draw(gl, &u, frame.plenty.detail * 0.4);
            } else {
                self.sights.show(&u, 2);
                self.sights.draw(gl, &u, frame.plenty.detail);
            }
        }
        // SAFETY: as above.
        unsafe { gl.raw.depth_func(glow::LESS) };
        self.with(frame, &self.soil, size, mirrored);
        gl.draw(&self.ground);
    }
}

impl Set for Forest {
    fn eye(&self, room: f32) -> Eye {
        eye(room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.sights.look(gl, &frame.eye);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.enable(glow::DEPTH_TEST);
        }
        if self.taken.is_multiple_of(6) {
            gl.onto(&self.shade);
            let u = self.with(frame, &self.above, (SHADE_SIDE, SHADE_SIDE), false);
            u.f("uFlat", 1.0);
            self.rough.show(&u, 2);
            self.rough.draw(gl, &u, frame.plenty.detail);
            gl.settle(&self.shade);
        }
        self.taken = self.taken.wrapping_add(1);
        let half = ((frame.size.0 / 2).max(4), (frame.size.1 / 2).max(4));
        super::fit(gl, &mut self.mirror, half.0, half.1, 1)?;
        let Some(mirror) = &self.mirror else { return Ok(()) };
        gl.onto(mirror);
        if frame.plenty.detail > POOR.detail {
            self.draw_woods(frame, half, true);
        }
        gl.settle(mirror);

        gl.onto(picture);
        self.draw_woods(frame, frame.size, false);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.with(frame, &self.brook, frame.size, false).picture("uPlateA", 3, Some(&mirror.picture));
        gl.draw(&self.water);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.air, frame.size, false);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.dome, self.leaf, self.cover, self.above, self.soil, self.brook, self.air] {
            gl.drop_program(p);
        }
        for m in [self.ground, self.water, self.square] {
            gl.drop_mesh(m);
        }
        self.sights.close(gl);
        self.rough.close(gl);
        gl.drop_table(self.block);
        for c in [Some(self.shade), self.mirror].into_iter().flatten() {
            gl.drop_canvas(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rain_lets_up_and_comes_back() {
        let all: Vec<f32> = (0..300).map(|s| rain(s as f32)).collect();
        assert!(all.iter().all(|r| (0.05..=0.5).contains(r)));
        for hard in [true, false] {
            // For a good while each time, and never at a jump.
            let count = all.iter().filter(|r| if hard { **r > 0.45 } else { **r < 0.08 }).count();
            assert!((40..160).contains(&count), "{hard} {count}");
        }
        assert!(all.windows(2).all(|w| (w[0] - w[1]).abs() < 0.04));
    }

    #[test]
    fn all_that_grows_is_whole() {
        for (n, shape) in plant().kinds.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<{ super::super::shape::POINT }>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                assert!((0.0..=19.0).contains(&p[6]) && (0.0..=1.0).contains(&p[8]) && (0.0..=1.0).contains(&p[9]), "{n}: {p:?}");
            }
        }
    }

    #[test]
    fn the_brook_is_free_and_leaves_stand_beside_it() {
        for y in [2.0, 6.0, 12.0, 20.0] {
            assert!(ground(brook(y), y) < -0.1 && ground(brook(y) + 4.0, y) > 0.1, "{y}");
        }
        let crowd = plant();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        assert!(crowd.places.all.len() > 250);
        // And none of it is right before the eye.
        for (n, (kind, (first, count))) in crowd.kinds.iter().zip(&crowd.places.runs).enumerate() {
            for [at, how] in &crowd.places.all[*first as usize..(first + count) as usize] {
                let (sin, cos) = at[3].sin_cos();
                for p in kind.points.as_chunks::<{ super::super::shape::POINT }>().0 {
                    let x = at[0] + how[0] * (p[0] * cos - p[1] * sin);
                    let y = at[1] + how[0] * (p[0] * sin + p[1] * cos);
                    let z = at[2] + how[0] * p[2];
                    assert!(y > 2.2 || x.abs() > 0.45 || !(0.9..2.2).contains(&z), "{n}: {x} {y} {z}");
                }
            }
        }
    }
}
