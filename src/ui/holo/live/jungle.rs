//! The rainforest for a card that has power to spare: every vein and tuft of
//! moss there, the sun through the roof of the leaves, and light that is
//! followed on its way. It is drawn step by step as the fine reef is.

mod flora;
mod leaf;
mod plan;
mod skins;
pub(super) mod wood;

use std::sync::Arc;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::forest::{brook, rain};
use super::shape::{cross, dot, faces, unit, Shape, PARTS, V3};
use super::sky::program;
use super::stand::Stand;
use super::ultra::bake::{self, Slabs};
use super::ultra::card::{Ids, Shares};
use super::ultra::rays::{Follows, Rays, Thing, LIVES};
use super::ultra::settle::{Film, Settle, Shade, Sheets, Shot};
use super::ultra::skins::SIDE as SKIN;
use super::ultra::tracer::Tracer;
use super::{Frame, Ready, Set, Site};
use plan::{floor, Planted, EYE};
use skins::ROOF;

const AIR: &str = include_str!("jungle/air.glsl");
const COLORS: &str = include_str!("jungle/colors.glsl");
const TURNED: &str = include_str!("ultra/stand.glsl");
const MADE: &str = include_str!("ultra/made.glsl");
const FRAME: &str = include_str!("jungle/frame.glsl");

/// Toward the sun, as in air.glsl.
const SUN: V3 = [-0.2604, 0.5809, 0.7712];
/// The points of the picture from the sun, a side.
const SHADE: i32 = 3072;

/// The forest as rays meet it.
const SLABS: Slabs = Slabs { fine: 0.0022, coarse: 0.0050, least: 1.5, cuts: &[3.4, 4.6, 6.0, 7.6, 9.6, 12.5, 18.0], sun: SUN, mid: [0.0, 9.5, 2.0], dense: 84.0 };

/// What rays.comp is told of each picture.
#[repr(C)]
#[derive(Clone, Copy)]
struct Scene {
    eye: [f32; 4],
    size: [i32; 4],
    air: [f32; 4],
}

pub(super) struct Built {
    planted: Planted,
    soil: Shape,
    block: Vec<u8>,
    skins: Vec<u8>,
    roof: Vec<u8>,
}
keeps!(Built { planted, soil, block, skins, roof });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let planted = s.spawn(plan::grow);
            let skins = s.spawn(skins::sheets);
            let block = s.spawn(clouds::block);
            let roof = s.spawn(skins::roof);
            let soil = Shape::sheet(620, 560, |s, t| {
                let y = 2.6 + 42.0 * (0.25 * t + 0.75 * t.powi(3));
                let s = s * 2.0 - 1.0;
                let x = brook(y) + s * (0.32 + 0.68 * s * s) * (5.0 + 1.35 * y);
                ([x, y, floor(x, y)], faces(floor, x, y, 0.008 + 0.0015 * y), [leaf::SOIL + 0.02, 1.0, 0.0, 0.0])
            });
            let done = "part of the forest";
            Self {
                planted: planted.join().expect(done),
                soil,
                block: block.join().expect(done),
                skins: skins.join().expect(done),
                roof: roof.join().expect(done),
            }
        })
    }

    /// The forest as rays meet it: nothing in it moves.
    fn rays(&self, on: (Shares, Ids)) -> Result<Rays, String> {
        let all = bake::baked(&SLABS, &self.planted.crowd, &self.planted.solid, &self.soil);
        let shapes: Vec<(&Shape, u32)> = all.iter().map(|s| (s, LIVES)).collect();
        let still = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let things: Vec<Thing> = (0..all.len()).map(|shape| Thing { shape, hue: 0, stands: still }).collect();
        let how = Follows {
            code: include_bytes!("jungle/rays.spv"),
            told: size_of::<Scene>(),
            tint: |[named, hue, _, along]| [named.floor() / 32.0, named.fract(), hue, along],
            list: self.roof.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect(),
        };
        Rays::new(on, &shapes, &things, 1, &how)
    }
}

/// The programs, by what they do.
struct Programs {
    above: Program,
    open: Program,
    grow: Program,
    coat: Program,
    guess: Program,
    light: Program,
    beams: Program,
    falls: Program,
}

impl Programs {
    fn new(gl: &Gl) -> Result<Self, String> {
        let page = include_str!("ultra/page.vert");
        let over = |name, parts: &[&str]| program(gl, name, &[page], &[&[AIR, COLORS], parts].concat());
        let grows = [TURNED, include_str!("jungle/grow.vert")];
        Ok(Self {
            above: program(gl, "from the sun", &grows, &[include_str!("jungle/above.frag")])?,
            open: over("open air", &[MADE, include_str!("jungle/open.frag")])?,
            grow: program(gl, "plants", &grows, &[MADE, COLORS, FRAME, include_str!("jungle/first.frag")])?,
            coat: over("coats", &[TURNED, FRAME, include_str!("ultra/skin.glsl"), include_str!("jungle/coat.frag")])?,
            guess: over("guessed light", &[include_str!("jungle/guess.frag")])?,
            light: over("light", &[include_str!("jungle/light.frag")])?,
            beams: over("beams", &[include_str!("jungle/beams.frag")])?,
            falls: program(gl, "rain", &[include_str!("jungle/falls.vert")], &[AIR, include_str!("jungle/falls.frag")])?,
        })
    }

    fn close(self, gl: &Gl) {
        let Self { above, open, grow, coat, guess, light, beams, falls } = self;
        for p in [above, open, grow, coat, guess, light, beams, falls] {
            gl.drop_program(p);
        }
    }
}

/// From the world to the picture the sun has of the forest.
fn from_sun() -> [f32; 16] {
    let side = unit(cross(SUN, [0.0, 1.0, 0.0]));
    let other = cross(side, SUN);
    let mid = [0.0, 9.5, 2.0];
    let (wide, high, deep) = (11.5, 11.5, 40.0);
    let row = |v: V3, by: f32| [v[0] / by, v[1] / by, v[2] / by, -dot(v, mid) / by];
    // What is nearest to the sun is in front.
    let rows = [row(side, wide), row(other, high), row(SUN.map(|c| -c), deep), [0.0, 0.0, 0.0, 1.0]];
    std::array::from_fn(|n| rows[n % 4][n / 4])
}

/// How bright the sun is behind the clouds it rains from.
fn bright(rain: f32) -> f32 {
    1.0 - 1.45 * rain
}

pub(super) struct Jungle {
    /// As High has it: no rays, and less looked up for the light.
    lean: bool,
    built: Arc<Built>,
    block: Table,
    skins: Table,
    roof: Table,
    stand: Stand,
    soil: Mesh,
    square: Mesh,
    programs: Programs,
    shade: Shade,
    sheets: Option<Sheets>,
    settle: Settle,
    tracer: Tracer,
    secs: Option<f32>,
    taken: u32,
    /// How many pictures the gathered light and the edges go back.
    since: u32,
}

impl Jungle {
    pub(super) fn new(gl: &Gl, built: &Arc<Built>, lean: bool) -> Result<Self, String> {
        if gl.software {
            return Err("there is no card".into());
        }
        let version = gl.raw.version();
        if (version.major, version.minor) < (3, 2) {
            return Err("this OpenGL draws on no floats".into());
        }
        let roof: Vec<u8> = built.roof.iter().flat_map(|v| [*v; 4]).collect();
        Ok(Self {
            lean,
            block: gl.block(SIDE as i32, &built.block)?,
            skins: gl.sheets(SKIN as i32, &built.skins)?,
            roof: gl.sheets(ROOF as i32, &roof)?,
            stand: Stand::new(gl, &built.planted.crowd)?,
            soil: gl.large_mesh(&built.soil.points, &built.soil.order, &PARTS)?,
            square: gl.grid(1)?,
            programs: Programs::new(gl)?,
            shade: Shade::new(gl, SHADE)?,
            sheets: None,
            settle: Settle::new(gl, &Film { vivid: 1.10, bright: 1.30, crisp: 0.80, flows: false, grows: false })?,
            tracer: Tracer::default(),
            secs: None,
            taken: 0,
            since: 0,
            built: built.clone(),
        })
    }

    /// Trace rays or do without, as the settings have it and the card can.
    fn choose(&mut self, gl: &Gl, wanted: bool) {
        let built = &self.built;
        let build = || {
            let built = built.clone();
            move |on| built.rays(on)
        };
        self.tracer.choose(gl, &mut self.sheets, wanted, build);
    }

    /// What the weather is, for a program that is in use.
    fn weather(frame: &Frame, u: &Uniforms) {
        let rain = rain(frame.secs);
        u.f("uRain", rain).f("uBright", bright(rain));
    }

    /// What is where: the first pass, and what it is of.
    fn draw_first(&self, shot: &Shot, sheets: &Sheets) {
        let gl = shot.frame.gl;
        sheets.first.onto(gl, 0.0);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        shot.with(&self.programs.open);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.grow);
        Self::weather(shot.frame, &u);
        self.stand.show(&u, 0);
        self.stand.draw(gl, &u, 1.0);
        u.i("uFirst", -1);
        gl.draw(&self.soil);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.coat);
        Self::weather(shot.frame, &u);
        for (unit, (name, picture)) in [("uBase", sheets.which[0]), ("uFaces", sheets.which[1]), ("uFolded", sheets.glow), ("uPlace", sheets.place)].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.stand.show(&u, 4);
        u.table("uBlock", 5, self.block).table("uSkins", 6, self.skins);
        sheets.coat.fill(gl, &self.square);
    }

    /// What of the sun and of all that is around gets to each point.
    fn find_light(&mut self, shot: &Shot, sun: &[f32; 16]) -> Result<(), String> {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        let (w, h) = frame.size;
        if let Some(rays) = &mut self.tracer.rays {
            let [x, y, z] = frame.eye.at;
            let rain = rain(frame.secs);
            let scene = Scene { eye: [x, y, z, 0.0], size: [w, h, (self.taken % 65_536) as i32, 1], air: [bright(rain), frame.secs, rain, 0.0] };
            return rays.trace(gl, &scene, std::iter::empty());
        }
        let Some(sheets) = &self.sheets else { return Ok(()) };
        if let Some(guess) = &sheets.guess {
            let u = shot.flat(&self.programs.guess);
            Self::weather(frame, &u);
            u.picture("uPlace", 0, Some(&sheets.place))
                .picture("uFaces", 1, Some(&sheets.glow))
                .picture("uBase", 2, Some(&sheets.base))
                .picture("uShade", 3, Some(&self.shade.picture))
                .picture("uWas", 4, Some(&sheets.held[1 - shot.now()]))
                .table("uRoof", 5, self.roof)
                .matrix("uFromSun", sun)
                .i("uMany", if self.lean { 2 } else { 4 });
            guess.fill(gl, &self.square);
        }
        Ok(())
    }
}

impl Set for Jungle {
    fn eye(&self, room: f32) -> Eye {
        Eye::new(EYE, 0.0, 0.075, 52.0_f32.to_radians(), room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        // It does not wait for the rays, as the reef does not.
        self.choose(frame.gl, frame.rays && !self.lean);
        Ok(Ready::Done)
    }

    fn heavier(&self) -> f32 {
        // It saves most of what the light is guessed with.
        1.0 + 0.2 * (self.tracer.heavier() - 1.0)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.choose(gl, frame.rays && !self.lean);
        if self.tracer.fit(gl, &mut self.sheets, frame.size)? {
            self.since = 0;
        }
        let shot = Shot::new(frame, self.secs, self.taken, self.since);
        let sun = from_sun();
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.disable(glow::DEPTH_TEST);
        }
        if self.taken == 0 {
            // It only sways: its shadow does not need to be drawn again.
            // SAFETY: as above.
            unsafe { gl.raw.enable(glow::DEPTH_TEST) };
            self.shade.target.onto(gl, -1000.0);
            let u = shot.flat(&self.programs.above);
            u.matrix("uSee", &sun);
            self.stand.show(&u, 0);
            let solid = &self.built.planted.solid;
            self.stand.draw_some(gl, &u, 1.0, |n| solid[n]);
            u.i("uFirst", -1);
            gl.draw(&self.soil);
            // SAFETY: as above.
            unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        }
        if let Some(sheets) = &self.sheets {
            self.draw_first(&shot, sheets);
        }
        self.find_light(&shot, &sun)?;
        let Some(s) = &self.sheets else { return Ok(()) };
        let on = self.settle.gather(&shot, s, &self.square, self.lean);

        let u = shot.with(&self.programs.light);
        Self::weather(frame, &u);
        for (unit, (name, picture)) in [("uBase", s.base), ("uFaces", s.faces), ("uPlace", s.place), ("uSunNow", s.soft[on][0]), ("uLightNow", s.soft[on][1])].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        s.lights.fill(gl, &self.square);
        let u = shot.with(&self.programs.beams);
        Self::weather(frame, &u);
        u.picture("uPlace", 0, Some(&s.place)).picture("uShade", 1, Some(&self.shade.picture)).table("uRoof", 2, self.roof).table("uBlock", 3, self.block).matrix("uFromSun", &sun);
        s.beam.fill(gl, &self.square);
        self.settle.add(&shot, s, &self.square, &s.beams);
        self.settle.resolve(&shot, s, &self.square);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        let u = shot.flat(&self.programs.falls);
        Self::weather(frame, &u);
        u.picture("uPlace", 0, Some(&s.place)).table("uRoof", 1, self.roof);
        gl.draw_strips(&self.square, 4, 1260);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        self.settle.finish(&shot, s, &self.square, picture);
        self.secs = Some(frame.secs);
        self.taken = self.taken.wrapping_add(1);
        self.since += 1;
        Ok(())
    }

    fn is_fine(&self) -> bool {
        true
    }

    fn lighter(&self) -> Option<Site> {
        self.lean.then_some(Site::Forest)
    }

    fn close(self: Box<Self>, gl: &Gl) {
        if let Some(sheets) = self.sheets {
            sheets.close(gl);
        }
        self.tracer.close(gl);
        self.settle.close(gl);
        self.programs.close(gl);
        self.shade.close(gl);
        self.stand.close(gl);
        for m in [self.soil, self.square] {
            gl.drop_mesh(m);
        }
        for t in [self.block, self.skins, self.roof] {
            gl.drop_table(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ultra::rays::{sum, TRACING};

    /// As the one in ultra/rays.rs.
    #[test]
    fn the_compiled_shader_is_up_to_date() {
        assert_eq!(sum(&[TRACING, super::AIR, super::COLORS, include_str!("jungle/rays.comp")]), include_str!("jungle/rays.sum").trim());
    }
}
