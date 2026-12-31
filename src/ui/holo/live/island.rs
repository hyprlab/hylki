//! The beach of the Lagoon theme for a card that has power to spare:
//! a sea of real waves with the reef under it, sand that every foot has left
//! its mark in, and light that is followed on its way. It is drawn step by
//! step as the fine reef is.

mod bushes;
pub(super) mod heaven;
mod palms;
mod plan;
mod skins;
mod waves;

use std::sync::Arc;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Picture, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::lagoon::{self, FIELD, FROM};
use super::garden::CAST;
use super::shape::{cross, dot, unit, Shape, PARTS, V3};
use super::sky::program;
use super::stand::{Crowd, Stand};
use super::ultra::bake::{self, Slabs};
use super::ultra::card::{Ids, Shares};
use super::ultra::rays::{Follows, Rays, Thing, LIVES};
use super::ultra::settle::{Film, Settle, Shade, Sheets, Shot};
use super::ultra::skins::SIDE as SKIN;
use super::ultra::targets::{depths, sheet, Of, Target};
use super::ultra::tracer::Tracer;
use super::{Frame, Ready, Set, Site};
use heaven::Heaven;
use plan::Reef;
use waves::Waves;

const AIR: &str = include_str!("island/air.glsl");
const LIES: &str = include_str!("island/sky.glsl");
pub(super) const HEAVEN: &str = include_str!("island/heaven.glsl");
const NOISE: &str = include_str!("island/noise.glsl");
const SHORE: &str = include_str!("shore.glsl");
const SEA: &str = include_str!("island/sea.glsl");
const SAND: &str = include_str!("island/sand.glsl");
const KINDS: &str = concat!(include_str!("forest.kinds.glsl"), include_str!("island/kinds.glsl"));
const TURNED: &str = include_str!("ultra/stand.glsl");
const MADE: &str = include_str!("ultra/made.glsl");
/// For what does not bring it with the skins.
const BLOCK: &str = "uniform highp sampler3D uBlock;\nuniform float uSecs;\n";

/// Toward the sun, as in air.glsl, and where its light goes once it is in the
/// water.
const SUN: V3 = [0.29066, 0.95071, 0.10800];
const DOWN: V3 = [0.2181, 0.7132, 0.6662];
/// The points of the picture from the sun, a side.
const SHADE: i32 = 3072;
/// The middle of what it shows, and how far that goes across and up: of the
/// beach near by, and of the shore behind it.
const LIT: [(V3, f32, f32); 2] = [([-14.0, 34.0, 4.0], 40.0, 10.5), ([-55.0, 128.0, 5.0], 45.0, 14.0)];

/// The beach as rays meet it.
const SLABS: Slabs = Slabs { fine: 0.0010, coarse: 0.0014, least: 12.0, cuts: &[18.0, 22.0, 26.0, 31.0, 38.0, 48.0, 62.0, 82.0, 115.0, 170.0, 240.0], sun: SUN, mid: LIT[0].0, dense: 32.0 };

/// What rays.comp is told of each picture.
#[repr(C)]
#[derive(Clone, Copy)]
struct Scene {
    eye: [f32; 4],
    size: [i32; 4],
}

pub(super) struct Built {
    plants: Crowd,
    reef: Reef,
    /// The sand, then the hills.
    land: [Shape; 2],
    water: [Shape; 2],
    heights: Vec<f32>,
    block: Vec<u8>,
    skins: Vec<u8>,
}
keeps!(Built { plants, reef, land, water, heights, block, skins });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let plants = s.spawn(plan::plant);
            let reef = s.spawn(plan::reef);
            let skins = s.spawn(skins::sheets);
            let block = s.spawn(clouds::block);
            let hills = s.spawn(plan::hills);
            let heights = s.spawn(plan::heights);
            let water = [plan::water(false), plan::water(true)];
            let done = "part of the island";
            Self {
                land: [plan::sand(), hills.join().expect(done)],
                water,
                plants: plants.join().expect(done),
                reef: reef.join().expect(done),
                heights: heights.join().expect(done),
                block: block.join().expect(done),
                skins: skins.join().expect(done),
            }
        })
    }

    /// The beach as rays meet it, and the hills for the water to mirror.
    fn rays(&self, on: (Shares, Ids)) -> Result<Rays, String> {
        let mut all = bake::baked(&SLABS, &self.plants, &vec![true; self.plants.kinds.len()], &self.land[0]);
        all.push(self.land[1].clone());
        for p in all.last_mut().into_iter().flat_map(|s| s.points.as_chunks_mut::<{ super::shape::POINT }>().0) {
            // Seen from here they lie in their own shade.
            (p[8], p[9]) = (p[7], 0.25);
        }
        let shapes: Vec<(&Shape, u32)> = all.iter().map(|s| (s, LIVES)).collect();
        let still = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let things: Vec<Thing> = (0..all.len()).map(|shape| Thing { shape, hue: 0, stands: still }).collect();
        let how = Follows {
            code: include_bytes!("island/rays.spv"),
            told: size_of::<Scene>(),
            tint: |[kind, hue, which, along]| [(kind + 0.002).floor() / 32.0, which, hue, along],
            list: vec![0],
        };
        Rays::new(on, &shapes, &things, 1, &how)
    }
}

/// The programs, by what they do.
struct Programs {
    above: Program,
    open: Program,
    land: Program,
    sea: Program,
    coat: Program,
    under: Program,
    guess: Program,
    light: Program,
}

impl Programs {
    fn new(gl: &Gl) -> Result<Self, String> {
        let page = include_str!("ultra/page.vert");
        let over = |name, parts: &[&str]| program(gl, name, &[page], parts);
        let stands = [TURNED, KINDS, include_str!("island/first.vert")];
        let skin = include_str!("ultra/skin.glsl");
        Ok(Self {
            above: program(gl, "from the sun", &stands, &[AIR, include_str!("island/above.frag")])?,
            open: over("open air", &[MADE, include_str!("island/open.frag")])?,
            land: program(gl, "land", &stands, &[MADE, KINDS, NOISE, BLOCK, SHORE, SAND, include_str!("island/first.frag")])?,
            sea: program(gl, "sea", &[NOISE, "uniform float uSecs;\n", SHORE, SEA, include_str!("island/sea.vert")], &[MADE, NOISE, "uniform float uSecs;\n", SHORE, SEA, "const float LACE = 0.0;\n", include_str!("island/sea.frag")])?,
            coat: over("coats", &[AIR, KINDS, NOISE, "uniform float uSecs;\n", SHORE, skin, SAND, include_str!("island/coat.frag")])?,
            under: program(gl, "under water", &[include_str!("island/under.vert")], &[AIR, "const float RIPPLE = 2.0;\nconst vec3 TILES = vec3(33.0, 6.5, 1.3);\n", include_str!("island/under.frag")])?,
            guess: over("guessed light", &[AIR, include_str!("island/guess.frag")])?,
            light: over("light", &[AIR, LIES, HEAVEN, include_str!("island/light.frag")])?,
        })
    }

    fn close(self, gl: &Gl) {
        let Self { above, open, land, sea, coat, under, guess, light } = self;
        for p in [above, open, land, sea, coat, under, guess, light] {
            gl.drop_program(p);
        }
    }
}

/// From the world to a picture the sun has of the beach.
fn from_sun((mid, wide, high): (V3, f32, f32)) -> [f32; 16] {
    let side = unit(cross(SUN, [0.0, 0.0, 1.0]));
    let other = cross(side, SUN);
    let deep = 160.0;
    let row = |v: V3, by: f32| [v[0] / by, v[1] / by, v[2] / by, -dot(v, mid) / by];
    // What is nearest to the sun is in front.
    let rows = [row(side, wide), row(other, high), row(SUN.map(|c| -c), deep), [0.0, 0.0, 0.0, 1.0]];
    std::array::from_fn(|n| rows[n % 4][n / 4])
}

/// What lies under the water, as large as the picture.
struct Under {
    picture: Picture,
    depth: glow::Renderbuffer,
    target: Target,
}

impl Under {
    fn new(gl: &Gl, size: (i32, i32)) -> Result<Self, String> {
        let (picture, depth) = (sheet(gl, size, Of::Light)?, depths(gl, size)?);
        Ok(Self { picture, depth, target: Target::new(gl, &[picture], Some(depth))? })
    }

    fn close(self, gl: &Gl) {
        self.target.close(gl);
        gl.drop_picture(self.picture);
        // SAFETY: the name is this context's, and is not used again.
        unsafe { gl.raw.delete_renderbuffer(self.depth) };
    }
}

pub(super) struct Island {
    /// As High has it: no rays, and less looked up for the light.
    lean: bool,
    built: Arc<Built>,
    block: Table,
    skins: Table,
    heights: Table,
    /// Below which height the reef's own shadow lies.
    dark: Table,
    stand: Stand,
    corals: Stand,
    /// The sand, the hills, the reef's rock and the water.
    meshes: [Mesh; 4],
    square: Mesh,
    programs: Programs,
    heaven: Heaven,
    waves: Waves,
    shades: [Shade; 2],
    under: Option<Under>,
    sheets: Option<Sheets>,
    settle: Settle,
    tracer: Tracer,
    secs: Option<f32>,
    taken: u32,
    /// How many pictures the gathered light and the edges go back.
    since: u32,
}

impl Island {
    pub(super) fn new(gl: &Gl, built: &Arc<Built>, lean: bool) -> Result<Self, String> {
        if gl.software {
            return Err("there is no card".into());
        }
        let version = gl.raw.version();
        if (version.major, version.minor) < (3, 2) {
            return Err("this OpenGL draws on no floats".into());
        }
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            lean,
            block: gl.block(SIDE as i32, &built.block)?,
            skins: gl.sheets(SKIN as i32, &built.skins)?,
            heights: gl.table(plan::CELLS as i32, plan::CELLS as i32, &built.heights, Kept::Smooth)?,
            dark: gl.table(CAST.0 as i32, CAST.1 as i32, &built.reef.dark, Kept::Smooth)?,
            stand: Stand::new(gl, &built.plants)?,
            corals: Stand::new(gl, &built.reef.crowd)?,
            meshes: [mesh(&built.land[0])?, mesh(&built.land[1])?, mesh(&built.reef.rock)?, mesh(&built.water[usize::from(lean)])?],
            square: gl.grid(1)?,
            programs: Programs::new(gl)?,
            heaven: Heaven::new(gl, &[AIR, LIES, HEAVEN, include_str!("island/clouds.frag")])?,
            waves: Waves::new(gl, lean)?,
            shades: [Shade::new(gl, SHADE)?, Shade::new(gl, SHADE)?],
            under: None,
            sheets: None,
            settle: Settle::new(gl, &Film { vivid: 1.06, bright: 1.05, crisp: 0.70, flows: true, grows: false })?,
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

    /// How the land lies, for a program that is in use.
    fn lies(&self, u: &Uniforms, at: u32) {
        u.table("uBed", at, self.heights).v3("uField", [FROM.0, FROM.1, FIELD]).table("uBlock", at + 1, self.block);
    }

    /// The bed and the reef on it, in the light that gets down there.
    fn draw_under(&self, shot: &Shot, under: &Under) {
        let gl = shot.frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        under.target.onto(gl, 64.0);
        let u = shot.with(&self.programs.under);
        self.corals.show(&u, 0);
        u.table("uBlock", 1, self.block)
            .table("uSkins", 2, self.skins)
            .picture("uNet", 3, Some(self.waves.net()))
            .table("uDark", 4, self.dark)
            .v4("uWedge", plan::wedge())
            .v3("uDown", DOWN)
            .f("uPixel", 2.0 * shot.frame.eye.half.1 / shot.frame.size.1 as f32)
            .i("uFirst", -1);
        gl.draw(&self.meshes[2]);
        gl.draw(&self.meshes[0]);
        self.corals.draw(gl, &u, 1.0);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
    }

    /// What is where: the first pass, and what it is of.
    fn draw_first(&self, shot: &Shot, sheets: &Sheets) {
        let gl = shot.frame.gl;
        sheets.first.onto(gl, 0.0);
        shot.with(&self.programs.open);
        gl.draw(&self.square);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.land);
        self.stand.show(&u, 0);
        self.lies(&u, 1);
        self.stand.draw(gl, &u, 1.0);
        u.i("uFirst", -1);
        gl.draw(&self.meshes[0]);
        gl.draw(&self.meshes[1]);
        let u = shot.with(&self.programs.sea);
        self.lies(&u, 0);
        self.waves.show(&u, 2);
        u.table("uSkins", 5, self.skins);
        gl.draw(&self.meshes[3]);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.coat);
        for (unit, (name, picture)) in [("uBase", sheets.which[0]), ("uFaces", sheets.which[1]), ("uFolded", sheets.glow), ("uPlace", sheets.place)].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.stand.show(&u, 4);
        self.lies(&u, 5);
        u.table("uSkins", 7, self.skins);
        sheets.coat.fill(gl, &self.square);
    }

    /// What of the sun and of all that is around gets to each point.
    fn find_light(&mut self, shot: &Shot, suns: &[[f32; 16]; 2]) -> Result<(), String> {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        let (w, h) = frame.size;
        if let Some(rays) = &mut self.tracer.rays {
            let [x, y, z] = frame.eye.at;
            let scene = Scene { eye: [x, y, z, 0.0], size: [w, h, (self.taken % 65_536) as i32, 1] };
            return rays.trace(gl, &scene, std::iter::empty());
        }
        let Some(sheets) = &self.sheets else { return Ok(()) };
        if let Some(guess) = &sheets.guess {
            let u = shot.flat(&self.programs.guess);
            u.picture("uPlace", 0, Some(&sheets.place))
                .picture("uFaces", 1, Some(&sheets.glow))
                .picture("uShade", 2, Some(&self.shades[0].picture))
                .picture("uShadeFar", 4, Some(&self.shades[1].picture))
                .picture("uWas", 3, Some(&sheets.held[1 - shot.now()]))
                .matrix("uFromSun", &suns[0])
                .matrix("uFromSunFar", &suns[1])
                .i("uMany", if self.lean { 2 } else { 4 });
            guess.fill(gl, &self.square);
        }
        Ok(())
    }

    /// Only the leaves move, and little: the shadows are drawn once.
    fn draw_shade(&self, shot: &Shot, shade: &Shade, sun: &[f32; 16]) {
        let gl = shot.frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        shade.target.onto(gl, -1000.0);
        let u = shot.flat(&self.programs.above);
        u.matrix("uSee", sun);
        self.stand.show(&u, 0);
        self.stand.draw(gl, &u, 1.0);
        u.i("uFirst", -1);
        gl.draw(&self.meshes[0]);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
    }
}

impl Set for Island {
    fn eye(&self, room: f32) -> Eye {
        lagoon::eye(room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        // It does not wait for the rays, as the reef does not.
        self.choose(frame.gl, frame.rays && !self.lean);
        // SAFETY: plain state on the current context.
        unsafe {
            frame.gl.raw.disable(glow::BLEND);
            frame.gl.raw.disable(glow::DEPTH_TEST);
        }
        Ok(if self.heaven.ready(frame.gl, &self.square, self.block, frame.secs) { Ready::Done } else { Ready::More })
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
            if let Some(under) = self.under.replace(Under::new(gl, frame.size)?) {
                under.close(gl);
            }
        }
        let shot = Shot::new(frame, self.secs, self.taken, self.since);
        let suns = LIT.map(from_sun);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.disable(glow::DEPTH_TEST);
        }
        if self.taken == 0 {
            for (shade, sun) in self.shades.iter().zip(&suns) {
                self.draw_shade(&shot, shade, sun);
            }
        }
        self.heaven.go_on(gl, &self.square, self.block, frame.secs);
        self.waves.go_on(gl, &self.square, frame.secs);
        if let (Some(sheets), Some(under)) = (&self.sheets, &self.under) {
            self.draw_under(&shot, under);
            self.draw_first(&shot, sheets);
        }
        self.find_light(&shot, &suns)?;
        let (Some(s), Some(under)) = (&self.sheets, &self.under) else { return Ok(()) };
        let on = self.settle.gather(&shot, s, &self.square, self.lean);
        let u = shot.with(&self.programs.light);
        let all = [("uBase", s.base), ("uFaces", s.faces), ("uPlace", s.place), ("uSunNow", s.soft[on][0]), ("uLightNow", s.soft[on][1]), ("uUnder", under.picture)];
        for (unit, (name, picture)) in all.into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.heaven.show(&u, 6, frame.secs);
        u.table("uBlock", 8, self.block);
        s.lights.fill(gl, &self.square);
        self.settle.resolve(&shot, s, &self.square);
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
        self.lean.then_some(Site::Lagoon)
    }

    fn close(self: Box<Self>, gl: &Gl) {
        if let Some(sheets) = self.sheets {
            sheets.close(gl);
        }
        if let Some(under) = self.under {
            under.close(gl);
        }
        self.tracer.close(gl);
        self.settle.close(gl);
        self.programs.close(gl);
        self.heaven.close(gl);
        self.waves.close(gl);
        for shade in self.shades {
            shade.close(gl);
        }
        self.stand.close(gl);
        self.corals.close(gl);
        for m in self.meshes.into_iter().chain([self.square]) {
            gl.drop_mesh(m);
        }
        for t in [self.block, self.skins, self.heights, self.dark] {
            gl.drop_table(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ultra::rays::{sum, TRACING};
    use super::*;

    /// As the one in ultra/rays.rs.
    #[test]
    fn the_compiled_shader_is_up_to_date() {
        assert_eq!(sum(&[TRACING, AIR, KINDS, include_str!("island/colors.glsl"), include_str!("island/rays.comp")]), include_str!("island/rays.sum").trim());
    }

    /// The light is bent as water bends it.
    #[test]
    fn the_sun_goes_steeper_down_in_the_water() {
        assert!((dot(DOWN, DOWN) - 1.0).abs() < 1e-2 && (dot(SUN, SUN) - 1.0).abs() < 1e-3);
        assert!((SUN[0].hypot(SUN[1]) / DOWN[0].hypot(DOWN[1]) - 1.333).abs() < 0.01);
    }
}
