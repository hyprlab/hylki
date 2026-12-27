//! The animals of the plain winter wood: the same as in the fine one, on limbs
//! and stumps of its own, and lit as everything here is.

use std::sync::Arc;

use super::super::super::gl::{Gl, Mesh, Program, Uniforms};
use super::super::birds::FOLDED;
use super::super::joints::Pose;
use super::super::limbs::Limb;
use super::super::perches::{length, Tree, Wood};
use super::super::shape::{sub, Shape, PARTS, V3};
use super::super::sky::program;
use super::super::stand::Crowd;
use super::super::wildlife::{gather, parts, Animal};
use super::{ground, stands, AIR, LIGHT, OVER};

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

/// The trees they have to keep clear of, as the fine wood has them.
const TREES: [Tree; 13] = [
    Tree { at: [-6.9, 10.6], wide: 1.55, high: 9.5 },
    Tree { at: [7.0, 9.6], wide: 1.68, high: 6.0 },
    Tree { at: [-4.35, 7.0], wide: 0.97, high: 2.85 },
    Tree { at: [5.7, 12.4], wide: 1.15, high: 3.4 },
    Tree { at: [-3.05, 5.35], wide: 0.44, high: 1.06 },
    Tree { at: [3.15, 6.1], wide: 0.42, high: 1.0 },
    Tree { at: [4.3, 5.7], wide: 0.31, high: 0.75 },
    Tree { at: [-5.6, 6.1], wide: 0.52, high: 1.25 },
    Tree { at: [-5.0, 9.0], wide: 0.30, high: 0.0 },
    Tree { at: [5.05, 7.6], wide: 0.28, high: 0.0 },
    Tree { at: [-2.75, 9.6], wide: 0.12, high: 0.0 },
    Tree { at: [-2.2, 10.1], wide: 0.10, high: 0.0 },
    Tree { at: [3.6, 10.6], wide: 0.10, high: 0.0 },
];

/// Its log, its stumps and stones.
const FLATS: [(f32, f32, f32, f32); 6] = [(3.95, 8.30, 1.4, 0.32), (2.75, 7.4, 0.10, 0.0), (-3.6, 9.2, 0.08, 0.0), (6.0, 10.4, 0.4, 0.0), (4.85, 8.6, 0.25, 0.0), (-4.9, 5.65, 0.25, 0.0)];

pub(super) struct Built {
    pub(super) animals: Arc<Vec<Animal>>,
    parts: Vec<Vec<Shape>>,
}

impl Built {
    pub(super) fn new(crowd: &Crowd, seed: u32) -> Self {
        let wood = Wood { crowd, turned: stands, ground, dry: |_, _| true, limbs: &LIMBS, owls: &[3, 4], trees: &TREES, flats: &FLATS };
        Self { animals: Arc::new(gather(&wood, seed)), parts: parts() }
    }
}

/// The parts of each kind of animal, on the card.
pub(super) struct Drawn {
    parts: Vec<Vec<Mesh>>,
    pub(super) seen: Program,
    /// How far off they are, from the sun.
    pub(super) far: Program,
    /// Where they were when their shadows were last drawn.
    pub(super) cast: Vec<V3>,
}

impl Drawn {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let stands = include_str!("../winter.bird.vert");
        Ok(Self {
            parts: built.parts.iter().map(|parts| parts.iter().map(|s| gl.large_mesh(&s.points, &s.order, &PARTS)).collect()).collect::<Result<_, _>>()?,
            seen: program(gl, "winter birds", &[LIGHT, stands], &[OVER, AIR, include_str!("../winter.bird.frag")])?,
            far: program(gl, "winter bird shade", &[LIGHT, stands], &[OVER, LIGHT, "#define GROUND\n", include_str!("../winter.far.frag")])?,
            cast: Vec::new(),
        })
    }

    /// Whether one on its feet has left its shadow behind.
    pub(super) fn moved(&self, poses: &[Pose]) -> bool {
        poses.iter().zip(&self.cast).any(|(p, was)| p.parts[FOLDED].is_some() && length(sub(p.mid, *was)) > 0.015)
    }

    /// Draw them with the program `u` is of. The shade is not renewed for
    /// every picture, so what flies is left out of it.
    pub(super) fn draw(&self, gl: &Gl, u: &Uniforms, animals: &[Animal], poses: &[Pose], sitting: bool) {
        for (animal, pose) in animals.iter().zip(poses).filter(|(_, p)| !sitting || p.parts[FOLDED].is_some()) {
            for (mesh, part) in self.parts[animal.kind()].iter().zip(&pose.parts) {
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
