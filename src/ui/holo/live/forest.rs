//! A rainforest in soft rain: a brook between walls of leaves, mist in the
//! depth, and everything wet.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::leaves::kinds;
use super::shape::{faces, rough, step, Dice, Shape, PARTS};
use super::sky::program;
use super::stand::{Crowd, Place, Stand};
use super::{Frame, Ready, Set, POOR};

const OVER: &str = include_str!("over.glsl");
const WOODS: &str = concat!(include_str!("forest.glsl"), include_str!("shade.glsl"));

/// The part of the forest its shade is kept for: corner and size.
const SHADED: [f32; 4] = [-13.0, 0.0, 26.0, 26.0];
const SHADE_SIDE: i32 = 1024;

/// Where the brook runs.
fn brook(y: f32) -> f32 {
    0.55 * (y * 0.36 + 0.4).sin() + 0.05 * y
}

/// How high the ground lies; the brook stands at 0.
fn ground(x: f32, y: f32) -> f32 {
    let off = (x - brook(y)).abs();
    let wide = 1.15 + 0.35 * (y * 0.8).sin() - 0.02 * y;
    -0.30 + 0.62 * step(wide * 0.6, wide * 1.9, off) + 0.13 * (off - wide * 1.5).max(0.0) + 0.09 * rough(x * 0.9, y * 0.9, 3, 4, 0.5)
}

fn plant() -> Crowd {
    let mut dice = Dice::new(41);
    let k = kinds();
    let mut crowd = Crowd::default();
    // What of a kind is put where the eye has it near, then a number of them
    // from so far to so far, so far from the brook.
    let some = |dice: &mut Dice, near: &[(f32, f32, f32, f32)], count: usize, (from, to): (f32, f32), (least, most): (f32, f32), (small, large): (f32, f32)| {
        let mut all: Vec<Place> = near
            .iter()
            .map(|&(x, y, turn, size)| [[x, y, ground(x, y) - 0.03, turn], [size, x * 7.0 + y, 1.0, 0.0]])
            .collect();
        for n in 0..count {
            let y = from + (to - from) * ((n as f32 + dice.roll()) / count as f32).powf(1.25);
            let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
            let x = brook(y) + side * (dice.between(least, most) + 0.10 * y * dice.roll());
            // Nothing stands right before the eye.
            if y < 5.0 && x.abs() < 0.62 * y + 0.35 {
                continue;
            }
            all.push([[x, y, ground(x, y) - 0.03, dice.roll() * TAU], [dice.between(small, large), dice.roll() * 9.0, 1.0, 0.0]]);
        }
        all
    };
    let [ear_a, ear_b, ear_c] = k.ears;
    crowd.add(ear_a, some(&mut dice, &[(-2.35, 3.1, 0.4, 1.0), (2.9, 4.2, 2.4, 1.05)], 18, (4.5, 20.0), (1.9, 6.0), (0.75, 1.2)));
    crowd.add(ear_b, some(&mut dice, &[(1.95, 2.75, 2.0, 0.95), (-1.95, 4.5, 1.0, 0.9)], 22, (4.5, 18.0), (1.6, 4.5), (0.7, 1.2)));
    crowd.add(ear_c, some(&mut dice, &[(3.4, 5.6, 3.3, 1.0)], 12, (6.0, 22.0), (2.6, 7.0), (0.8, 1.25)));
    let [banana_a, banana_b] = k.bananas;
    crowd.add(banana_a, some(&mut dice, &[(-3.3, 4.7, -0.3, 1.05), (4.2, 6.6, 2.7, 1.15)], 9, (7.0, 22.0), (3.0, 7.5), (0.9, 1.4)));
    crowd.add(banana_b, some(&mut dice, &[(3.35, 4.1, 3.0, 0.95), (-4.4, 6.9, 0.2, 1.2)], 9, (8.0, 22.0), (3.0, 7.5), (0.9, 1.4)));
    let [slit_a, slit_b] = k.slits;
    crowd.add(slit_a, some(&mut dice, &[(-1.72, 2.45, 0.6, 0.85), (2.5, 3.5, 1.8, 1.05)], 14, (4.0, 14.0), (1.5, 4.5), (0.8, 1.3)));
    crowd.add(slit_b, some(&mut dice, &[(-2.8, 3.7, 0.0, 1.15)], 14, (4.5, 16.0), (1.7, 5.0), (0.8, 1.3)));
    let [fern_a, fern_b] = k.ferns;
    crowd.add(fern_a, some(&mut dice, &[(-1.55, 3.3, 0.0, 0.62), (1.65, 3.5, 1.0, 0.66)], 34, (4.0, 17.0), (1.35, 5.0), (0.6, 1.3)));
    crowd.add(fern_b, some(&mut dice, &[], 36, (4.5, 19.0), (1.35, 5.5), (0.55, 1.2)));
    crowd.add(k.shrub, some(&mut dice, &[], 60, (6.5, 26.0), (2.4, 9.5), (0.7, 1.9)));
    let [bloom] = k.blooms;
    crowd.add(bloom, some(&mut dice, &[(-1.62, 3.95, 0.0, 0.62), (1.98, 4.6, 1.0, 0.70)], 7, (5.0, 11.0), (1.4, 2.8), (0.55, 0.85)));
    let [trunk_a, trunk_b, trunk_c] = k.trunks;
    crowd.add(trunk_a, some(&mut dice, &[(-3.9, 8.2, 0.0, 1.0), (4.9, 9.6, 1.0, 1.0)], 9, (12.0, 27.0), (2.6, 11.0), (0.7, 1.2)));
    crowd.add(trunk_b, some(&mut dice, &[(2.9, 7.4, 0.0, 1.0), (-2.7, 11.8, 2.0, 1.1)], 16, (12.0, 28.0), (1.9, 11.0), (0.7, 1.4)));
    crowd.add(trunk_c, some(&mut dice, &[(-6.4, 12.5, 0.5, 1.15), (3.8, 15.0, 0.0, 1.1)], 3, (17.0, 27.0), (4.0, 11.0), (0.9, 1.2)));
    let [vine_a, vine_b] = k.vines;
    let mut hang = |many: &[(f32, f32, f32)]| -> Vec<Place> { many.iter().map(|&(x, y, z)| [[x, y, z, dice.roll() * TAU], [1.0, dice.roll() * 9.0, 1.0, 1.0]]).collect() };
    crowd.add(vine_a, hang(&[(-2.9, 5.4, 6.6), (3.5, 6.4, 7.0), (-1.5, 8.6, 7.6), (2.2, 9.4, 8.0), (-5.0, 9.0, 7.8), (5.7, 8.7, 7.7), (0.6, 13.0, 9.6)]));
    crowd.add(vine_b, hang(&[(2.75, 4.9, 5.4), (-3.5, 6.3, 6.6), (1.2, 7.2, 7.2), (-0.7, 10.6, 8.2), (4.3, 7.6, 6.9), (-2.2, 7.4, 7.0)]));
    let [rock_a, rock_b] = k.rocks;
    let stones = |list: &[(f32, f32, f32, f32)]| -> Vec<Place> { list.iter().map(|&(x, y, turn, size)| [[x, y, ground(x, y).max(-0.12), turn], [size, 0.0, 0.0, 0.0]]).collect() };
    crowd.add(rock_a, stones(&[(-0.95, 4.1, 0.4, 0.62), (1.35, 5.3, 1.9, 0.85), (-0.5, 7.4, 2.7, 0.7), (1.5, 9.2, 0.0, 1.1), (-1.35, 3.0, 0.0, 0.5)]));
    crowd.add(rock_b, stones(&[(1.02, 3.6, 0.9, 0.45), (-1.35, 5.9, 0.2, 0.95), (0.75, 6.6, 1.4, 0.5), (-1.0, 9.4, 2.2, 0.9), (0.2, 11.6, 1.0, 0.8)]));
    crowd
}

pub(super) struct Built {
    crowd: Crowd,
    ground: Shape,
    water: Shape,
    block: Vec<u8>,
}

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
            Self { crowd: crowd.join().expect("the plants"), ground: soil, water, block: block.join().expect("the block") }
        })
    }
}

pub(super) struct Forest {
    block: Table,
    stand: Stand,
    ground: Mesh,
    water: Mesh,
    square: Mesh,
    dome: Program,
    leaf: Program,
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
        let (sees, stands, grows) = (include_str!("sky.vert"), include_str!("solid.vert"), include_str!("forest.vert"));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            stand: Stand::new(gl, &built.crowd)?,
            ground: mesh(&built.ground)?,
            water: mesh(&built.water)?,
            square: gl.grid(1)?,
            dome: over("forest mist", sees, include_str!("forest.mist.frag"))?,
            leaf: over("forest leaves", grows, include_str!("forest.leaf.frag"))?,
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
        let u = self.with(frame, &self.leaf, size, mirrored);
        self.stand.show(&u, 2);
        self.stand.draw(gl, &u, frame.plenty.detail);
        self.with(frame, &self.soil, size, mirrored);
        gl.draw(&self.ground);
    }
}

impl Set for Forest {
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.1, 0.0, 1.55], 0.0, 0.075, 52.0_f32.to_radians(), room)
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
        if self.taken.is_multiple_of(6) {
            gl.onto(&self.shade);
            let u = self.with(frame, &self.above, (SHADE_SIDE, SHADE_SIDE), false);
            u.f("uFlat", 1.0);
            self.stand.show(&u, 2);
            self.stand.draw(gl, &u, frame.plenty.detail);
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
        for p in [self.dome, self.leaf, self.above, self.soil, self.brook, self.air] {
            gl.drop_program(p);
        }
        for m in [self.ground, self.water, self.square] {
            gl.drop_mesh(m);
        }
        self.stand.close(gl);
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
    fn the_brook_is_free_and_leaves_stand_beside_it() {
        for y in [2.0, 6.0, 12.0, 20.0] {
            assert!(ground(brook(y), y) < -0.1 && ground(brook(y) + 4.0, y) > 0.1, "{y}");
        }
        let crowd = plant();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        assert!(crowd.places.all.len() > 250);
        // None but stones stands where the eye does.
        assert!(crowd.places.all.iter().all(|[at, how]| how[2] == 0.0 || at[1] > 2.0));
    }
}
