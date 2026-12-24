//! A harbor by night: towers across the water with all their lights on,
//! searchlights over them and boats going by.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::city::{city, ferry, junk};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::shape::{Shape, PARTS};
use super::sky::program;
use super::{Frame, Ready, Set, POOR};

const OVER: &str = include_str!("over.glsl");
const NIGHT: &str = include_str!("harbor.glsl");

pub(super) struct Built {
    /// The city, the water, and the boats.
    shapes: [Shape; 4],
    block: Vec<u8>,
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let water = Shape::sheet(110, 170, |s, t| {
                let y = 2.0 + 90.0 * t + 1000.0 * t.powi(3);
                let x = (s * 2.0 - 1.0) * (30.0 + 1.8 * y);
                ([x, y, 0.0], [0.0, 0.0, 1.0], [0.0; 4])
            });
            Self { shapes: [city(), water, junk(), ferry()], block: block.join().expect("the block") }
        })
    }
}

/// A boat's way: how far off, how far to a side it goes before it turns up
/// again, how fast, and how far along it is at first.
struct Way {
    mesh: usize,
    off: f32,
    side: f32,
    speed: f32,
    at: f32,
}

const WAYS: [Way; 4] = [
    Way { mesh: 2, off: 172.0, side: 260.0, speed: 1.6, at: 78.0 },
    Way { mesh: 3, off: 335.0, side: 420.0, speed: -4.2, at: 250.0 },
    Way { mesh: 3, off: 520.0, side: 620.0, speed: 4.8, at: 260.0 },
    Way { mesh: 2, off: 455.0, side: 560.0, speed: -1.9, at: 900.0 },
];

impl Way {
    /// Where the boat is and which way it heads, once it has gone so long.
    fn place(&self, secs: f32) -> [f32; 4] {
        let along = (self.at + secs * self.speed.abs()).rem_euclid(2.0 * self.side) - self.side;
        let ahead = self.speed.signum();
        [along * ahead, self.off, ahead, 0.10 * (secs * 0.7 + self.off).sin()]
    }
}

pub(super) struct Harbor {
    block: Table,
    meshes: Vec<Mesh>,
    square: Mesh,
    dome: Program,
    walls: Program,
    water: Program,
    beams: Program,
    mirror: Option<Canvas>,
}

impl Harbor {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let over = |name, vertex: &str, fragment: &str| program(gl, name, &[vertex], &[OVER, NIGHT, fragment]);
        let sees = include_str!("sky.vert");
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            meshes: built.shapes.iter().map(|s| gl.large_mesh(&s.points, &s.order, &PARTS)).collect::<Result<_, _>>()?,
            square: gl.grid(1)?,
            dome: over("night", sees, include_str!("harbor.sky.frag"))?,
            walls: over("walls", include_str!("harbor.vert"), include_str!("harbor.frag"))?,
            water: over("harbor", include_str!("harbor.vert"), include_str!("harbor.water.frag"))?,
            beams: over("searchlights", sees, include_str!("harbor.beams.frag"))?,
            mirror: None,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32), mirrored: bool) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, mirrored);
        u.table("uBlock", 0, self.block)
            .f("uSecs", frame.secs)
            .f("uExposure", 1.0)
            .v2("uSize", size.0 as f32, size.1 as f32)
            .v4("uMove", [0.0, 0.0, 1.0, 0.0]);
        u
    }

    fn draw_city(&self, frame: &Frame, size: (i32, i32), mirrored: bool) {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.dome, size, mirrored).f("uDown", if mirrored { -1.0 } else { 1.0 });
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = self.with(frame, &self.walls, size, mirrored);
        gl.draw(&self.meshes[0]);
        for way in &WAYS {
            u.v4("uMove", way.place(frame.secs));
            gl.draw(&self.meshes[way.mesh]);
        }
    }
}

impl Set for Harbor {
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.0, 0.0, 13.0], 0.0, 0.125, 40.0_f32.to_radians(), room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::BLEND) };
        let half = ((frame.size.0 / 2).max(4), (frame.size.1 / 2).max(4));
        super::fit(gl, &mut self.mirror, half.0, half.1, if frame.plenty.detail > POOR.detail { 4 } else { 1 })?;
        let Some(mirror) = &self.mirror else { return Ok(()) };
        gl.onto(mirror);
        self.draw_city(frame, half, true);
        gl.settle(mirror);

        gl.onto(picture);
        self.draw_city(frame, frame.size, false);
        self.with(frame, &self.water, frame.size, false).picture("uPlateA", 1, Some(&mirror.picture));
        gl.draw(&self.meshes[1]);
        // Light in the air lies over it all.
        // SAFETY: as above.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_COLOR);
        }
        self.with(frame, &self.beams, frame.size, false);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.dome, self.walls, self.water, self.beams] {
            gl.drop_program(p);
        }
        for m in self.meshes.into_iter().chain([self.square]) {
            gl.drop_mesh(m);
        }
        gl.drop_table(self.block);
        if let Some(c) = self.mirror {
            gl.drop_canvas(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boats_turn_up_out_of_sight() {
        for way in &WAYS {
            // Wider than the widest window sees at that distance.
            assert!(way.side > way.off * 0.364 * 1.8, "{}", way.off);
            for secs in 0..2000 {
                let [x, y, ahead, _] = way.place(secs as f32);
                assert!(x.abs() <= way.side && y == way.off && ahead.abs() == 1.0);
            }
        }
    }
}
