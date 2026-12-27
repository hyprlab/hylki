//! The birds of the plain winter wood: the same as in the fine one, on limbs
//! and stumps of its own, and lit as everything here is.

use super::super::super::gl::{Gl, Mesh, Program, Uniforms};
use super::super::birds::{self, Kind, FOLDED};
use super::super::flock::{away, gather, Bird, Haunts, Plan, Pose};
use super::super::limbs::Limb;
use super::super::shape::{Shape, PARTS, V3};
use super::super::sky::program;
use super::{ground, AIR, LIGHT, OVER};

pub(super) const LIMBS: [Limb; 5] = [
    // In from the left, close by.
    Limb { way: &[[-2.62, 2.48, 2.83], [-2.13, 2.52, 2.92], [-1.65, 2.59, 2.93], [-1.25, 2.70, 2.85], [-0.95, 2.79, 2.74]], r: 0.019, bare: &[0.56, 0.80] },
    // Off the pine on the right.
    Limb { way: &[[5.00, 7.55, 3.05], [4.35, 7.20, 3.34], [3.62, 6.90, 3.42], [2.95, 6.75, 3.30], [2.45, 6.70, 3.12]], r: 0.030, bare: &[0.40, 0.72] },
    // Off the birch on the left.
    Limb { way: &[[-2.74, 9.55, 2.75], [-2.05, 9.15, 3.10], [-1.35, 8.90, 3.22], [-0.70, 8.80, 3.12]], r: 0.022, bare: &[0.45, 0.78] },
    // The owl's, close to the one bole and to the other.
    Limb { way: &[[-4.95, 8.95, 4.60], [-4.35, 8.62, 4.78], [-3.72, 8.45, 4.82], [-3.15, 8.38, 4.70]], r: 0.050, bare: &[0.34] },
    Limb { way: &[[5.05, 7.65, 4.45], [4.45, 7.85, 4.66], [3.85, 8.00, 4.70], [3.30, 8.10, 4.58]], r: 0.046, bare: &[0.36] },
];

/// What each of them does. `rests` tells how high a place lies.
fn plans(rests: &dyn Fn(V3) -> f32) -> Vec<Plan> {
    let h = Haunts { limbs: &LIMBS, ground, rests };
    vec![
        Plan { kind: Kind::Cardinal, stays: vec![(h.limb(0, 0, true), 38.0), (h.flat(2.75, 7.40, 3.0, 3.4), 24.0), (h.snow(0.55, 5.05, 2.6), 24.0), (h.limb(1, 1, false), 31.0), (h.limb(0, 0, false), 44.0)] },
        Plan { kind: Kind::Cardinal, stays: vec![(h.limb(1, 0, false), 34.0), (h.limb(2, 0, true), 41.0), (h.snow(-0.35, 6.60, 0.4), 26.0), (h.limb(2, 0, false), 33.0)] },
        Plan { kind: Kind::Hen, stays: vec![(h.limb(0, 1, true), 36.0), (h.snow(0.10, 7.20, 5.2), 23.0), (h.limb(2, 1, true), 31.0), (h.limb(0, 1, false), 28.0)] },
        // A pair on the log, that now and then comes down to feed.
        Plan { kind: Kind::Dove, stays: vec![(h.flat(3.74, 8.23, 3.0, 4.4), 95.0), (h.snow(0.40, 5.75, 3.4), 48.0), (h.flat(3.74, 8.23, 3.0, 3.6), 80.0), (h.snow(-0.55, 8.10, 5.6), 40.0)] },
        Plan { kind: Kind::Dove, stays: vec![(h.flat(4.02, 8.32, 3.0, 4.9), 97.0), (h.snow(0.15, 6.20, 0.3), 45.0), (h.flat(4.02, 8.32, 3.0, 4.3), 79.0), (h.snow(0.05, 8.60, 4.4), 42.0)] },
        Plan { kind: Kind::Dove, stays: vec![(h.snow(-0.45, 5.35, 0.8), 57.0), (h.flat(-3.60, 9.20, 3.0, 5.4), 71.0), (h.snow(0.35, 6.95, 2.2), 52.0), (h.flat(-3.60, 9.20, 3.0, 4.6), 64.0)] },
        // The owl: a while by the one bole, long gone, a while by the other.
        Plan { kind: Kind::Owl, stays: vec![(h.limb(3, 0, false), 105.0), (away(-26.0, 24.0, 7.5), 95.0), (h.limb(4, 0, false), 88.0), (away(27.0, 27.0, 8.0), 130.0)] },
    ]
}

/// The boles they have to keep clear of: x, y and how thick.
pub(super) const BOLES: [(V3, f32); 5] = [([-5.0, 9.0, 0.0], 0.30), ([5.05, 7.6, 0.0], 0.28), ([-2.75, 9.6, 0.0], 0.12), ([-2.2, 10.1, 0.0], 0.10), ([3.6, 10.6, 0.0], 0.10)];

pub(super) struct Built {
    pub(super) flock: Vec<Bird>,
    parts: Vec<Vec<Shape>>,
}

impl Built {
    pub(super) fn new(rests: &dyn Fn(V3) -> f32) -> Self {
        Self { flock: gather(plans(rests), ground, &BOLES), parts: Kind::ALL.map(birds::build).to_vec() }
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
