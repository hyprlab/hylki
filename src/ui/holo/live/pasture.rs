//! The meadow for a card that has power to spare: grass blade by blade, every
//! flower petal by petal, and light that is followed on its way through
//! them. It is drawn step by step as the fine reef is.

mod blades;
mod blooms;
pub(super) mod plan;

use std::sync::Arc;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::casts::{Casts, CASTS};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::flutter::{Drawn, Flutter, Made, MOST, WINGED};
use super::island::{heaven::Heaven, HEAVEN};
use super::meadow::{self, land, spot, sunlit, CELLS, FAR, FROM};
use super::shape::{cross, dot, unit, Shape, PARTS, V3};
use super::sky::program;
use super::stand::Stand;
use super::ultra::bake::{self, Slabs};
use super::ultra::card::{Ids, Shares};
use super::ultra::rays::{Follows, Rays, Thing, LIVES};
use super::ultra::settle::{Film, Settle, Shade, Sheets, Shot};
use super::ultra::targets::{sheet, Of, Target};
use super::ultra::tracer::Tracer;
use super::{Frame, Ready, Set, Site};
use plan::Field;

pub(super) const AIR: &str = include_str!("pasture/air.glsl");
pub(super) const LIES: &str = include_str!("pasture/sky.glsl");
pub(super) const KINDS: &str = include_str!("pasture/kinds.glsl");
pub(super) const WIND: &str = include_str!("pasture/wind.glsl");
const TURNED: &str = include_str!("ultra/stand.glsl");
const MADE: &str = include_str!("ultra/made.glsl");
const FRAME: &str = include_str!("jungle/frame.glsl");

/// Toward the sun, as in air.glsl.
const SUN: V3 = [0.6166, 0.5955, 0.5150];
/// The points of the picture from the sun, a side.
const SHADE: i32 = 3072;
/// The middle of what it shows, and how far that goes across and up: of what
/// is close by, blade by blade, and of the slope behind that.
const LIT: [(V3, f32, f32); 2] = [([0.8, 6.6, 0.4], 9.0, 5.6), ([0.0, 34.0, 1.0], 44.0, 25.0)];

/// The field as rays meet it.
const SLABS: Slabs = Slabs { fine: 0.0009, coarse: 0.0009, least: 2.5, cuts: &[3.2, 4.0, 4.8, 5.8, 7.0, 8.4, 10.0, 12.0, 15.0, 19.0, 25.0, 33.0, 44.0, 58.0], sun: SUN, mid: LIT[0].0, dense: 90.0 };

/// What rays.comp is told of each picture.
#[repr(C)]
#[derive(Clone, Copy)]
struct Scene {
    eye: [f32; 4],
    size: [i32; 4],
}

pub(super) struct Built {
    field: Field,
    soil: Shape,
    range: [Shape; 2],
    tables: [Vec<f32>; 2],
    block: Vec<u8>,
    flies: Made,
}
keeps!(Built { field, soil, range, tables, block, flies });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let field = s.spawn(|| plan::sow(false));
            let block = s.spawn(clouds::block);
            let soil = s.spawn(|| plan::soil((420, 460), |_, _| [0.0, 1.0, 0.0]));
            let range = s.spawn(|| plan::range(1));
            let flies = s.spawn(Made::new);
            let heights: Vec<f32> = (0..CELLS * CELLS).map(spot).map(|(x, y)| land(x, y)).collect();
            let tables = plan::tables(&sunlit(&heights, SUN));
            let done = "part of the pasture";
            Self { field: field.join().expect(done), soil: soil.join().expect(done), range: range.join().expect(done), tables, block: block.join().expect(done), flies: flies.join().expect(done) }
        })
    }

    /// The field as rays meet it.
    fn rays(&self, on: (Shares, Ids)) -> Result<Rays, String> {
        let solid: Vec<bool> = self.field.solid.iter().zip(&self.field.part).map(|(solid, part)| *solid && *part < 2).collect();
        let all = bake::baked(&SLABS, &self.field.crowd, &solid, &self.soil);
        let shapes: Vec<(&Shape, u32)> = all.iter().map(|s| (s, LIVES)).collect();
        let still = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let things: Vec<Thing> = (0..all.len()).map(|shape| Thing { shape, hue: 0, stands: still }).collect();
        let how = Follows {
            code: include_bytes!("pasture/rays.spv"),
            told: size_of::<Scene>(),
            tint: |[named, hue, _, along]| [named.floor() / 32.0, named.fract(), hue, along],
            list: vec![0],
        };
        Rays::new(on, &shapes, &things, 1, &how)
    }
}

/// The programs, by what they do.
struct Programs {
    gusts: Program,
    above: Program,
    open: Program,
    grow: Program,
    flies: Program,
    coat: Program,
    guess: Program,
    light: Program,
}

impl Programs {
    fn new(gl: &Gl) -> Result<Self, String> {
        let page = include_str!("ultra/page.vert");
        let over = |name, parts: &[&str]| program(gl, name, &[page], parts);
        let grows = [TURNED, WIND, include_str!("pasture/first.vert")];
        Ok(Self {
            gusts: over("gusts", &[WIND, include_str!("pasture/gusts.frag")])?,
            above: program(gl, "from the sun", &grows, &[AIR, include_str!("pasture/above.frag")])?,
            open: over("open air", &[MADE, include_str!("pasture/open.frag")])?,
            grow: program(gl, "plants", &grows, &[MADE, KINDS, FRAME, include_str!("pasture/first.frag")])?,
            flies: program(gl, "butterflies", &[WIND, WINGED, include_str!("pasture/flies.vert")], &[MADE, KINDS, include_str!("pasture/flies.frag")])?,
            coat: over("coats", &[AIR, KINDS, TURNED, FRAME, include_str!("ultra/skin.glsl"), include_str!("pasture/coat.frag")])?,
            guess: over("guessed light", &[AIR, include_str!("pasture/guess.frag")])?,
            light: over("light", &[AIR, KINDS, LIES, HEAVEN, CASTS, include_str!("pasture/light.frag")])?,
        })
    }

    fn close(self, gl: &Gl) {
        let Self { gusts, above, open, grow, flies, coat, guess, light } = self;
        for p in [gusts, above, open, grow, flies, coat, guess, light] {
            gl.drop_program(p);
        }
    }
}

/// From the world to a picture the sun has of the field.
fn from_sun((mid, wide, high): (V3, f32, f32)) -> [f32; 16] {
    let side = unit(cross(SUN, [0.0, 0.0, 1.0]));
    let other = cross(side, SUN);
    let deep = 160.0;
    let row = |v: V3, by: f32| [v[0] / by, v[1] / by, v[2] / by, -dot(v, mid) / by];
    // What is nearest to the sun is in front.
    let rows = [row(side, wide), row(other, high), row(SUN.map(|c| -c), deep), [0.0, 0.0, 0.0, 1.0]];
    std::array::from_fn(|n| rows[n % 4][n / 4])
}

/// The points of the picture of the gusts, a side.
const GUSTS: i32 = 256;

pub(super) struct Pasture {
    /// As High has it: no rays, and less looked up for the light.
    lean: bool,
    built: Arc<Built>,
    block: Table,
    /// What the ground is like, and what flowers on it.
    tables: [Table; 2],
    flutter: Flutter,
    flies: Drawn,
    casts: Casts,
    stand: Stand,
    /// The ground, the mountains and the hills before them.
    meshes: [Mesh; 3],
    square: Mesh,
    programs: Programs,
    heaven: Heaven,
    gusts: (super::super::gl::Picture, Target),
    shades: [Shade; 2],
    sheets: Option<Sheets>,
    settle: Settle,
    tracer: Tracer,
    secs: Option<f32>,
    taken: u32,
    /// How many pictures the gathered light and the edges go back.
    since: u32,
}

impl Pasture {
    pub(super) fn new(gl: &Gl, built: &Arc<Built>, lean: bool) -> Result<Self, String> {
        if gl.software {
            return Err("there is no card".into());
        }
        let version = gl.raw.version();
        if (version.major, version.minor) < (3, 2) {
            return Err("this OpenGL draws on no floats".into());
        }
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let table = |values: &[f32]| gl.table(CELLS as i32, CELLS as i32, values, Kept::Fours);
        let gusts = sheet(gl, (GUSTS, GUSTS), Of::Tile)?;
        Ok(Self {
            lean,
            block: gl.block(SIDE as i32, &built.block)?,
            tables: [table(&built.tables[0])?, table(&built.tables[1])?],
            flutter: Flutter::new(MOST, built.field.seats.clone(), plan::floor, meadow::eye(1.6).at),
            flies: Drawn::new(gl, &built.flies)?,
            casts: Casts::of(gl, &[AIR, CASTS, WINGED, include_str!("pasture/shadow.vert")], 192)?,
            stand: Stand::new(gl, &built.field.crowd)?,
            meshes: [mesh(&built.soil)?, mesh(&built.range[0])?, mesh(&built.range[1])?],
            square: gl.grid(1)?,
            programs: Programs::new(gl)?,
            heaven: Heaven::new(gl, &[AIR, LIES, HEAVEN, include_str!("pasture/clouds.frag")])?,
            gusts: (gusts, Target::new(gl, &[gusts], None)?),
            shades: [Shade::new(gl, SHADE)?, Shade::new(gl, SHADE)?],
            sheets: None,
            settle: Settle::new(gl, &Film { vivid: 1.10, bright: 1.22, crisp: 0.70, flows: false, grows: true })?,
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

    /// The gusts as they are and as they were.
    fn blow(&self, shot: &Shot) {
        let gl = shot.frame.gl;
        shot.flat(&self.programs.gusts).table("uBlock", 0, self.block);
        self.gusts.1.fill(gl, &self.square);
        super::ultra::targets::soften(gl, self.gusts.0);
    }

    /// All that grows, as far as it is seen in a window that takes in so much
    /// to either side, or is to throw a shadow.
    fn draw_field(&self, gl: &Gl, u: &Uniforms, wide: f32, wanted: impl Fn(usize) -> bool) {
        let part = &self.built.field.part;
        let last = plan::PARTS.iter().position(|to| wide <= *to).unwrap_or(plan::PARTS.len());
        self.stand.show(u, 0);
        u.picture("uGusts", 1, Some(&self.gusts.0));
        self.stand.draw_some(gl, u, 1.0, |n| part[n] <= last && wanted(n));
        u.i("uFirst", -1);
        gl.draw(&self.meshes[0]);
    }

    /// What is where: the first pass, and what it is of.
    fn draw_first(&self, shot: &Shot, sheets: &Sheets) {
        let gl = shot.frame.gl;
        sheets.first.onto(gl, 0.0);
        shot.with(&self.programs.open);
        gl.draw(&self.square);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.grow);
        self.draw_field(gl, &u, shot.frame.eye.half.0, |_| true);
        gl.draw(&self.meshes[1]);
        gl.draw(&self.meshes[2]);
        let u = shot.with(&self.programs.flies);
        u.picture("uGusts", 0, Some(&self.gusts.0));
        for (one, held) in self.flutter.all.iter().zip(&self.flutter.held) {
            self.flies.put(gl, &u, one, held);
        }
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.coat);
        for (unit, (name, picture)) in [("uBase", sheets.which[0]), ("uFaces", sheets.which[1]), ("uFolded", sheets.glow), ("uPlace", sheets.place)].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.stand.show(&u, 4);
        u.table("uBlock", 5, self.block);
        self.lies(&u, 6);
        u.table("uWings", 8, self.flies.sheets);
        sheets.coat.fill(gl, &self.square);
    }

    /// What the ground is like, for a program that is in use.
    fn lies(&self, u: &Uniforms, at: u32) {
        u.table("uField", at, self.tables[0]).table("uDrifts", at + 1, self.tables[1]).v3("uLies", [FROM.0, FROM.1, FAR]);
    }

    /// What of the sun and of all that is around gets to each point.
    fn find_light(&mut self, shot: &Shot, suns: &[[f32; 16]; 2]) -> Result<(), String> {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        let (w, h) = frame.size;
        if let Some(rays) = &mut self.tracer.rays {
            let [x, y, z] = frame.eye.at;
            let scene = Scene { eye: [x, y, z, frame.secs], size: [w, h, (self.taken % 65_536) as i32, 1] };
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
                .picture("uCoats", 5, Some(&sheets.faces))
                .matrix("uFromSun", &suns[0])
                .matrix("uFromSunFar", &suns[1])
                .i("uMany", if self.lean { 2 } else { 4 });
            guess.fill(gl, &self.square);
        }
        Ok(())
    }

    /// The grass only sways: its shadow is drawn once.
    fn draw_shade(&self, shot: &Shot, shade: &Shade, sun: &[f32; 16]) {
        let gl = shot.frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        shade.target.onto(gl, -1000.0);
        let u = shot.flat(&self.programs.above);
        u.matrix("uSee", sun);
        self.draw_field(gl, &u, f32::MAX, |_| true);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
    }
}

impl Set for Pasture {
    fn eye(&self, room: f32) -> Eye {
        meadow::eye(room)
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
        }
        let shot = Shot::new(frame, self.secs, self.taken, self.since);
        let suns = LIT.map(from_sun);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.disable(glow::DEPTH_TEST);
        }
        self.blow(&shot);
        if self.taken == 0 {
            for (shade, sun) in self.shades.iter().zip(&suns) {
                self.draw_shade(&shot, shade, sun);
            }
        }
        self.flutter.go_on(frame.secs);
        let (flutter, flies) = (&self.flutter, &self.flies);
        self.casts.draw_each(gl, flutter.near(), |u, n| flies.put(gl, u, &flutter.all[n], &flutter.held[n]));
        self.heaven.go_on(gl, &self.square, self.block, frame.secs);
        if let Some(sheets) = &self.sheets {
            self.draw_first(&shot, sheets);
        }
        self.find_light(&shot, &suns)?;
        let Some(s) = &self.sheets else { return Ok(()) };
        let on = self.settle.gather(&shot, s, &self.square, self.lean);
        let u = shot.with(&self.programs.light);
        for (unit, (name, picture)) in [("uBase", s.base), ("uFaces", s.faces), ("uPlace", s.place), ("uSunNow", s.soft[on][0]), ("uLightNow", s.soft[on][1])].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.heaven.show(&u, 5, frame.secs);
        self.casts.show(&u, 8, true);
        u.table("uField", 7, self.tables[0]).v3("uLies", [FROM.0, FROM.1, FAR]);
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
        self.lean.then_some(Site::Meadow)
    }

    fn close(self: Box<Self>, gl: &Gl) {
        if let Some(sheets) = self.sheets {
            sheets.close(gl);
        }
        self.tracer.close(gl);
        self.settle.close(gl);
        self.programs.close(gl);
        self.heaven.close(gl);
        self.gusts.1.close(gl);
        gl.drop_picture(self.gusts.0);
        for shade in self.shades {
            shade.close(gl);
        }
        self.stand.close(gl);
        self.flies.close(gl);
        self.casts.close(gl);
        for m in self.meshes.into_iter().chain([self.square]) {
            gl.drop_mesh(m);
        }
        for t in self.tables.into_iter().chain([self.block]) {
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
        assert_eq!(sum(&[TRACING, AIR, KINDS, include_str!("pasture/rays.comp")]), include_str!("pasture/rays.sum").trim());
    }

    #[test]
    fn both_know_where_the_sun_is() {
        assert!(AIR.contains(&format!("const vec3 SUN = vec3({:.4}, {:.4}, {:.4});", SUN[0], SUN[1], SUN[2])));
        assert!((dot(SUN, SUN) - 1.0).abs() < 1e-3);
        for (one, two) in meadow::sun().iter().zip(SUN) {
            assert!((one - two).abs() < 1e-3);
        }
    }
}
