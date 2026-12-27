//! The skin of the sea: three tiles of waves, each a sum of those that fit on
//! it, drawn anew for every picture, and the net of light they throw on the
//! bed.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::super::gl::{Gl, Mesh, Picture, Program, Uniforms};
use super::super::shape::Dice;
use super::super::sky::program;
use super::super::ultra::targets::{sheet, soften, Of, Target};

/// How large each is in meters, as in sea.glsl, how short and how long its
/// waves are in parts of it, and how steep all of them together.
const TILES: [(f32, (f32, f32), f32); 3] = [(33.0, (1.0, 8.0), 0.040), (6.5, (2.0, 12.0), 0.058), (1.3, (2.0, 13.0), 0.072)];
/// Waves to a tile, as in waves.frag.
const MANY: usize = 34;
/// Which way the wind blows: in over the reef, and a little along the beach.
const WIND: [f32; 2] = [-0.80, -0.60];
/// How deep the net is laid out.
const DEEP: f32 = 1.5;

/// One wave: how many of it there are across the tile and along it, how high,
/// how fast it turns and where it begins.
#[derive(Clone, Copy, Debug)]
struct Wave {
    many: [f32; 2],
    high: f32,
    fast: f32,
    from: f32,
}

fn waves() -> Vec<Wave> {
    let mut dice = Dice::new(5);
    let mut all = Vec::new();
    for (size, (short, long), steep) in TILES {
        let mut some: Vec<Wave> = Vec::new();
        while some.len() < MANY {
            // As many short ones as long ones, by how much shorter they get.
            let many = short * (long / short).powf(dice.roll());
            let off = dice.about(1.05);
            let (s, c) = off.sin_cos();
            let way = [WIND[0] * c - WIND[1] * s, WIND[1] * c + WIND[0] * s];
            let whole = way.map(|w| (w * many).round());
            let n = whole[0].hypot(whole[1]);
            // Whole ones only, or the tile would not go on at its edge.
            if n < 0.5 || some.iter().any(|w| w.many == whole) {
                continue;
            }
            let k = TAU * n / size;
            // Short ones feel that water holds together.
            let fast = (9.81 * k + 7.4e-5 * k.powi(3)).sqrt();
            let slant = 1.0 / n * dice.between(0.5, 1.3) * off.cos().max(0.15).powi(2);
            some.push(Wave { many: whole, high: slant, fast, from: dice.roll() * TAU });
        }
        let all_of = some.iter().map(|w| 0.5 * (TAU * w.many[0].hypot(w.many[1]) * w.high).powi(2)).sum::<f32>().sqrt();
        some.iter_mut().for_each(|w| w.high *= steep / all_of);
        all.extend(some);
    }
    all
}

pub(super) struct Waves {
    waves: Vec<Wave>,
    tile: Program,
    net: Program,
    fine: Mesh,
    tiles: [Picture; 3],
    on: Target,
    light: Picture,
    gather: Target,
}

impl Waves {
    pub(super) fn new(gl: &Gl, lean: bool) -> Result<Self, String> {
        let side = if lean { 256 } else { 512 };
        let picture = || -> Result<Picture, String> {
            let p = sheet(gl, (side, side), Of::Tile)?;
            // Seen as low as this, a tile is all squeezed one way.
            // SAFETY: the picture is still bound; a card that does not know
            // the name leaves it at that.
            unsafe {
                if gl.raw.supported_extensions().contains("GL_EXT_texture_filter_anisotropic") {
                    gl.raw.tex_parameter_f32(glow::TEXTURE_2D, glow::TEXTURE_MAX_ANISOTROPY_EXT, 8.0);
                }
            }
            Ok(p)
        };
        let tiles = [picture()?, picture()?, picture()?];
        let light = picture()?;
        Ok(Self {
            waves: waves(),
            tile: program(gl, "waves", &["in vec2 aPos;\nout vec2 vUv;\nvoid main() {\n    vUv = aPos;\n    gl_Position = vec4(aPos * 2.0 - 1.0, 0.0, 1.0);\n}\n"], &[include_str!("waves.frag")])?,
            net: program(gl, "net of light", &[include_str!("net.vert")], &[include_str!("net.frag")])?,
            fine: gl.grid(if lean { 160 } else { 250 })?,
            on: Target::new(gl, &tiles, None)?,
            tiles,
            gather: Target::new(gl, &[light], None)?,
            light,
        })
    }

    /// All of it as it is at that moment.
    pub(super) fn go_on(&self, gl: &Gl, square: &Mesh, secs: f32) {
        let now: Vec<[f32; 4]> = self.waves.iter().map(|w| [w.many[0], w.many[1], w.high, (w.from - w.fast * secs).rem_euclid(TAU)]).collect();
        gl.use_program(&self.tile).v4s("uWaves", &now);
        self.on.fill(gl, square);
        self.tiles.iter().for_each(|p| soften(gl, *p));
        self.gather.onto(gl, 0.0);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE);
        }
        let u = gl.use_program(&self.net);
        u.picture("uWaves1", 0, Some(&self.tiles[1])).picture("uWaves2", 1, Some(&self.tiles[2])).f("uDeep", 0.85 * DEEP / TILES[1].0);
        gl.draw(&self.fine);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        soften(gl, self.light);
    }

    /// The tiles, in three units from `at` on.
    pub(super) fn show(&self, u: &Uniforms, at: u32) {
        for (n, name) in ["uWaves0", "uWaves1", "uWaves2"].into_iter().enumerate() {
            u.picture(name, at + n as u32, Some(&self.tiles[n]));
        }
    }

    pub(super) fn net(&self) -> &Picture {
        &self.light
    }

    pub(super) fn close(self, gl: &Gl) {
        for p in [self.tile, self.net] {
            gl.drop_program(p);
        }
        gl.drop_mesh(self.fine);
        for t in [self.on, self.gather] {
            t.close(gl);
        }
        for p in self.tiles.into_iter().chain([self.light]) {
            gl.drop_picture(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wave_fits_on_its_tile_and_goes_with_the_wind() {
        let all = waves();
        assert_eq!(all.len(), 3 * MANY);
        for w in &all {
            assert!(w.many.iter().all(|m| m.fract() == 0.0) && w.high > 0.0, "{w:?}");
            assert!(w.many[0] * WIND[0] + w.many[1] * WIND[1] > -0.35 * w.many[0].hypot(w.many[1]), "{w:?}");
        }
    }

    #[test]
    fn the_last_tile_fits_on_the_one_before() {
        assert!((TILES[1].0 / TILES[2].0 - 5.0).abs() < 1e-4);
    }
}
