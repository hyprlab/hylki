//! The birds of the plain winter wood: the same as in the fine one, and lit as
//! everything here is.

use super::super::super::gl::{Gl, Mesh, Program, Uniforms};
use super::super::birds::{self, Body, Kind, FOLDED};
use super::super::flock::{gather, Bird};
use super::super::glade::wood;
use super::super::joints::Pose;
use super::super::perches::Lawn;
use super::super::plumed::is_piece;
use super::super::shape::{Shape, PARTS};
use super::super::sky::program;
use super::super::stand::Crowd;
use super::{stands, AIR, LIGHT, OVER};

pub(super) struct Built {
    pub(super) flock: Vec<Bird>,
    bodies: Vec<Body>,
}

impl Built {
    pub(super) fn new(crowd: &Crowd, seed: u32) -> Self {
        let wood = wood(crowd, stands);
        Self { flock: gather(&wood, &Lawn::new(&wood), seed), bodies: Kind::ALL.map(birds::build).to_vec() }
    }
}

/// The parts of each kind of bird, on the card, and the skin of one that
/// has it.
pub(super) struct Drawn {
    bodies: Vec<(Vec<Mesh>, Option<Mesh>)>,
    pub(super) seen: Program,
    /// How far off they are, from the sun.
    pub(super) far: Program,
}

impl Drawn {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let stands = include_str!("../winter.bird.vert");
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            bodies: built.bodies.iter().map(|b| Ok((b.parts.iter().map(mesh).collect::<Result<_, String>>()?, b.skin.as_ref().map(mesh).transpose()?))).collect::<Result<_, String>>()?,
            seen: program(gl, "winter birds", &[LIGHT, stands], &[OVER, AIR, include_str!("../winter.bird.frag")])?,
            far: program(gl, "winter bird shade", &[LIGHT, stands], &[OVER, LIGHT, "#define GROUND\n", include_str!("../winter.far.frag")])?,
        })
    }

    /// Draw them with the program `u` is of. The shade is not renewed for
    /// every picture, so what flies is left out of it.
    pub(super) fn draw(&self, gl: &Gl, u: &Uniforms, flock: &[Bird], poses: &[Pose], sitting: bool) {
        for (bird, pose) in flock.iter().zip(poses).filter(|(_, p)| !sitting || p.parts[FOLDED].is_some()) {
            let (parts, skin) = &self.bodies[bird.kind as usize];
            u.i("uBends", 0);
            for (n, (mesh, part)) in parts.iter().zip(&pose.parts).enumerate() {
                let Some(part) = part.as_ref().filter(|_| skin.is_none() || !is_piece(n)) else { continue };
                u.v4s("uIs", &part.fours());
                gl.draw(mesh);
            }
            if let (Some(mesh), Some(held)) = (skin, &pose.skin) {
                u.i("uBends", 1).v4s("uHeld", held.map(|h| h.fours()).as_flattened());
                gl.draw(mesh);
            }
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_program(self.seen);
        gl.drop_program(self.far);
        for mesh in self.bodies.into_iter().flat_map(|(parts, skin)| parts.into_iter().chain(skin)) {
            gl.drop_mesh(mesh);
        }
    }
}
