//! The birds of the plain winter wood: the same as in the fine one, and lit as
//! everything here is.

use super::super::super::gl::{Gl, Mesh, Program, Uniforms};
use super::super::birds::{self, Kind, FOLDED};
use super::super::flock::{gather, Bird};
use super::super::glade::wood;
use super::super::joints::Pose;
use super::super::perches::Lawn;
use super::super::shape::{Shape, PARTS};
use super::super::sky::program;
use super::super::stand::Crowd;
use super::{stands, AIR, LIGHT, OVER};

pub(super) struct Built {
    pub(super) flock: Vec<Bird>,
    parts: Vec<Vec<Shape>>,
}

impl Built {
    pub(super) fn new(crowd: &Crowd, seed: u32) -> Self {
        let wood = wood(crowd, stands);
        Self { flock: gather(&wood, &Lawn::new(&wood), seed), parts: Kind::ALL.map(birds::build).to_vec() }
    }
}

/// The parts of each kind of bird, on the card.
pub(super) struct Drawn {
    parts: Vec<Vec<Mesh>>,
    pub(super) seen: Program,
    /// How far off they are, from the sun.
    pub(super) far: Program,
}

impl Drawn {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let stands = include_str!("../winter.bird.vert");
        Ok(Self {
            parts: built.parts.iter().map(|parts| parts.iter().map(|s| gl.large_mesh(&s.points, &s.order, &PARTS)).collect()).collect::<Result<_, _>>()?,
            seen: program(gl, "winter birds", &[LIGHT, stands], &[OVER, AIR, include_str!("../winter.bird.frag")])?,
            far: program(gl, "winter bird shade", &[LIGHT, stands], &[OVER, LIGHT, "#define GROUND\n", include_str!("../winter.far.frag")])?,
        })
    }

    /// Draw them with the program `u` is of. The shade is not renewed for
    /// every picture, so what flies is left out of it.
    pub(super) fn draw(&self, gl: &Gl, u: &Uniforms, flock: &[Bird], poses: &[Pose], sitting: bool) {
        for (bird, pose) in flock.iter().zip(poses).filter(|(_, p)| !sitting || p.parts[FOLDED].is_some()) {
            for (mesh, part) in self.parts[bird.kind as usize].iter().zip(&pose.parts) {
                let Some(rows) = part.as_ref().map(|p| p.rows()) else { continue };
                let rows: [[f32; 4]; 3] = std::array::from_fn(|n| std::array::from_fn(|c| rows[4 * n + c]));
                u.v4s("uIs", &rows);
                gl.draw(mesh);
            }
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_program(self.seen);
        gl.drop_program(self.far);
        for mesh in self.parts.into_iter().flatten() {
            gl.drop_mesh(mesh);
        }
    }
}
