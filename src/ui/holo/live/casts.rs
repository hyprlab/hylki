//! The shadows of what flies, as they are at this very moment. Wood and field
//! stand still and their shadows are kept from picture to picture; those of
//! birds and butterflies are drawn anew for each, wing by wing.

use glow::HasContext;

use super::super::gl::{Gl, Mesh, Picture, Program, Uniforms};
use super::flock::Bird;
use super::joints::Pose;
use super::plumed::is_piece;
use super::sky::program;

/// The parts of a kind of bird on the card, and its skin.
pub(super) type Parts = (Vec<Mesh>, Mesh);

/// How many there is room for, and how many points the square of a bird has.
const MOST: usize = 8;
const TILE: i32 = 512;
/// How far a square goes from the middle of its bird, in lengths of its trunk:
/// past the tips of its wings.
const WIDE: f32 = 2.6;

/// What a shader needs to know of them, after its SUN.
pub(super) const CASTS: &str = include_str!("casts.glsl");

/// Draw a bird with the program `u` is of.
pub(super) fn put(gl: &Gl, u: &Uniforms, (parts, skin): &Parts, pose: &Pose) {
    u.i("uBends", 0);
    for (n, (mesh, part)) in parts.iter().zip(&pose.parts).enumerate() {
        let Some(part) = part.as_ref().filter(|_| !is_piece(n)) else { continue };
        u.v4s("uIs", &part.fours());
        gl.draw(mesh);
    }
    if let Some(held) = &pose.skin {
        u.i("uBends", 1).v4s("uHeld", held.map(|h| h.fours()).as_flattened());
        gl.draw(skin);
    }
}

/// Where the squares of these are.
fn squares(poses: &[Pose]) -> [[f32; 4]; MOST] {
    let mut all = [[0.0; 4]; MOST];
    for (one, pose) in all.iter_mut().zip(poses) {
        *one = [pose.mid[0], pose.mid[1], pose.mid[2], WIDE * pose.wide];
    }
    all
}

pub(super) struct Casts {
    /// How far off the sun all is, and nothing else.
    picture: Picture,
    frame: glow::Framebuffer,
    program: Program,
    birds: [[f32; 4]; MOST],
    /// The points of a square, a side.
    tile: i32,
}

impl Casts {
    /// `air` has the SUN.
    pub(super) fn new(gl: &Gl, air: &str) -> Result<Self, String> {
        Self::of(gl, &[air, CASTS, include_str!("casts.vert")], TILE)
    }

    /// The same for what `vert` draws, on squares of `tile` points.
    pub(super) fn of(gl: &Gl, vert: &[&str], tile: i32) -> Result<Self, String> {
        let program = program(gl, "shadows of what flies", vert, &["void main() {}\n"])?;
        let (width, height) = (4 * tile, MOST as i32 / 4 * tile);
        // SAFETY: plain calls on the current context.
        let (id, frame) = unsafe {
            let id = gl.raw.create_texture()?;
            gl.raw.bind_texture(glow::TEXTURE_2D, Some(id));
            let none = glow::PixelUnpackData::Slice(None);
            gl.raw.tex_image_2d(glow::TEXTURE_2D, 0, glow::DEPTH_COMPONENT24 as i32, width, height, 0, glow::DEPTH_COMPONENT, glow::UNSIGNED_INT, none);
            for (name, value) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.raw.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            let frame = gl.raw.create_framebuffer()?;
            gl.raw.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            gl.raw.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(id), 0);
            gl.raw.draw_buffers(&[glow::NONE]);
            gl.raw.read_buffer(glow::NONE);
            let status = gl.raw.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("no shadows of birds ({status:#x})"));
            }
            (id, frame)
        };
        Ok(Self { picture: Picture { id, width, height }, frame, program, birds: [[0.0; 4]; MOST], tile })
    }

    /// Draw them as they are now. Goes on with whatever is drawn on next.
    pub(super) fn draw(&mut self, gl: &Gl, bodies: &[Parts], flock: &[Bird], poses: &[Pose]) {
        self.draw_each(gl, squares(poses), |u, n| put(gl, u, &bodies[flock[n].kind as usize], &poses[n]));
    }

    /// The same for anything: where the squares are, and what draws the one
    /// that belongs on each.
    pub(super) fn draw_each(&mut self, gl: &Gl, squares: [[f32; 4]; MOST], put: impl Fn(&Uniforms, usize)) {
        self.birds = squares;
        let tile = self.tile;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            gl.raw.enable(glow::DEPTH_TEST);
            gl.raw.clear(glow::DEPTH_BUFFER_BIT);
        }
        let u = gl.use_program(&self.program);
        u.v4s("uBirds", &self.birds);
        for n in (0..MOST).filter(|n| self.birds[*n][3] > 0.0) {
            // SAFETY: as above.
            unsafe { gl.raw.viewport(n as i32 % 4 * tile, n as i32 / 4 * tile, tile, tile) };
            u.i("uWhich", n as i32);
            put(&u, n);
        }
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
    }

    /// For a program that is in use and has CASTS; not `there`, it has none.
    pub(super) fn show(&self, u: &Uniforms, at: u32, there: bool) {
        u.picture("uCasts", at, Some(&self.picture)).i("uTile", self.tile).v4s("uBirds", if there { &self.birds } else { &[[0.0; 4]; MOST] });
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_program(self.program);
        gl.drop_picture(self.picture);
        // SAFETY: the name is this context's, and is not used again.
        unsafe { gl.raw.delete_framebuffer(self.frame) };
    }
}

#[cfg(test)]
mod tests {
    use super::super::birds::{build, Kind};
    use super::super::shape::{dot, sub, POINT};
    use super::super::{firs, winter};
    use super::*;

    #[test]
    fn every_bird_fits_on_its_square() {
        assert!(CASTS.contains(&format!("CAST_WIDE = {WIDE:.1};")));
        let bodies = Kind::ALL.map(build);
        for flock in [firs::flock(5), winter::flock(5)] {
            assert!(flock.len() <= MOST);
            for (n, bird) in flock.iter().enumerate() {
                for pose in (0..400).map(|k| bird.pose(k as f32 * 1.73)).filter(|p| p.wide > 0.0) {
                    let all = bodies[bird.kind as usize].parts.iter().zip(&pose.parts).filter_map(|(s, p)| Some((s, p.as_ref()?)));
                    for (shape, part) in all {
                        for p in shape.points.as_chunks::<POINT>().0.iter().step_by(97) {
                            let off = sub(part.place([p[0], p[1], p[2]]), pose.mid);
                            let far = dot(off, off).sqrt() / pose.wide;
                            assert!(far < WIDE, "{n} {:?}: {far}", bird.kind);
                        }
                    }
                }
            }
        }
    }
}
