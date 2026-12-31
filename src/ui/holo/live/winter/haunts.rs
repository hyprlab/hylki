//! The birds of the plain winter wood: the same as in the fine one, and lit as
//! everything here is.

use super::super::kept::keeps;
use super::super::super::gl::{Gl, Program, Uniforms};
use super::super::birds::{self, Body, Kind};
use super::super::casts::{put, Parts};
use super::super::flock::{gather, Bird};
use super::super::joints::Pose;
use super::super::lawn::Lawn;
use super::super::perches::Wood;
use super::super::shape::{Shape, PARTS};
use super::super::sights::side_by_side;
use super::super::sky::program;
use super::super::thin::thinned;
use super::{AIR, LIGHT, OVER};

pub(super) struct Built {
    pub(super) flock: Vec<Bird>,
    bodies: Vec<Body>,
}
keeps!(Built { bodies; flock });

impl Built {
    /// `by` is how far off a feather may be, seen from as near as they come.
    pub(super) fn new(by: f32) -> Self {
        let mut bodies = Kind::ALL.map(birds::build).to_vec();
        let mut all: Vec<&mut Shape> = bodies.iter_mut().flat_map(|b| b.parts.iter_mut().chain([&mut b.skin])).collect();
        let thin = side_by_side(all.len(), |n| thinned(&*all[n], |_, _| by));
        for (shape, thin) in all.iter_mut().zip(thin) {
            **shape = thin;
        }
        Self { flock: Vec::new(), bodies }
    }

    /// Who is there, and where each of them goes.
    pub(super) fn let_in(&mut self, wood: &Wood, lawn: &Lawn, seed: u32) {
        self.flock = gather(wood, lawn, seed);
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
