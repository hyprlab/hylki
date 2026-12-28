//! The birds of the plain winter wood: the same as in the fine one, and lit as
//! everything here is.

use super::super::super::gl::{Gl, Program, Uniforms};
use super::super::birds::{self, Body, Kind};
use super::super::casts::{put, Parts};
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
    pub(super) bodies: Vec<Parts>,
    pub(super) seen: Program,
}

impl Drawn {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let stands = include_str!("../winter.bird.vert");
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            bodies: built.bodies.iter().map(|b| Ok((b.parts.iter().map(mesh).collect::<Result<_, String>>()?, mesh(&b.skin)?))).collect::<Result<_, String>>()?,
            seen: program(gl, "winter birds", &[LIGHT, stands], &[OVER, AIR, include_str!("../winter.bird.frag")])?,
        })
    }

    /// Draw them with the program `u` is of.
    pub(super) fn draw(&self, gl: &Gl, u: &Uniforms, flock: &[Bird], poses: &[Pose]) {
        for (bird, pose) in flock.iter().zip(poses) {
            put(gl, u, &self.bodies[bird.kind as usize], pose);
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_program(self.seen);
        for mesh in self.bodies.into_iter().flat_map(|(parts, skin)| parts.into_iter().chain([skin])) {
            gl.drop_mesh(mesh);
        }
    }
}
