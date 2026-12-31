//! Winter Woods for a card that has power to spare: spruces under real
//! weights of snow, a creek that is not quite frozen, birds that go about
//! their day, and light that is followed on its way. It is drawn step by step
//! as the fine reef is.

mod plan;
mod skins;
mod spruce;
mod twigs;

use std::sync::Arc;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Picture, Program, Table, Uniforms};
use super::birds::{self, Body, Kind};
use super::casts::{Casts, Parts, CASTS};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::flock::{self, Bird};
use super::glade::{self, land};
use super::joints::Pose;
use super::lawn::Lawn;
use super::plumed::is_piece;
use super::shape::{cross, dot, unit, Dice, Shape, PARTS, POINT, V3};
use super::sky::program;
use super::stand::{stands, Crowd, Stand};
use super::treads::{Treads, TREADS};
use super::ultra::bake::{self, Slabs};
use super::ultra::card::{Ids, Shares};
use super::ultra::rays::{Follows, Rays, Thing, LIVES};
use super::ultra::settle::{Film, Settle, Shade, Sheets, Shot};
use super::ultra::skins::SIDE as SKIN;
use super::ultra::tracer::Tracer;
use super::{Frame, Ready, Set, Site};
use glade::feet::banks;
use land::{Snow, SUN};

const AIR: &str = include_str!("firs/air.glsl");
const KINDS: &str = include_str!("firs/kinds.glsl");
const CUT: &str = include_str!("firs/cut.glsl");
const SHADES: &str = include_str!("firs/sun.glsl");
const FRAME: &str = include_str!("jungle/frame.glsl");
const TURNED: &str = include_str!("ultra/stand.glsl");
const MADE: &str = include_str!("ultra/made.glsl");

/// The points of the picture from the sun, a side.
const SHADE: i32 = 3072;
/// The middle of what it shows, and how far that goes across and up: of what
/// is near by, and of the wood behind it.
const LIT: [(V3, f32, f32); 2] = [([0.5, 9.0, 2.2], 10.0, 7.0), ([2.0, 42.0, 7.0], 46.0, 22.0)];

/// The wood as rays meet it.
const SLABS: Slabs = Slabs { fine: 0.0011, coarse: 0.0015, least: 7.0, cuts: &[5.5, 8.0, 11.0, 15.0, 20.0, 26.0, 34.0, 46.0, 62.0, 84.0], sun: SUN, mid: [1.5, 20.0, 5.0], dense: 34.0 };

/// What falls.vert draws: flakes, dust, what the boughs let go of, and then
/// as many crystals on the ground.
const FALLS: i32 = 2860 + 500 + 3 * 330;
const SPARKS: usize = 7 * 1024;

/// What rays.comp is told of each picture.
#[repr(C)]
#[derive(Clone, Copy)]
struct Scene {
    eye: [f32; 4],
    size: [i32; 4],
    air: [f32; 4],
}

pub(super) struct Built {
    drawn: Crowd,
    met: Crowd,
    /// The snow over all of it, then the ice.
    land: [Shape; 2],
    sparks: Vec<f32>,
    banks: Vec<glade::Bank>,
    lawn: Lawn,
    /// Boughs that now and then let go of their snow.
    laden: Vec<V3>,
    birds: Vec<Bird>,
    /// The parts of each kind of them.
    bodies: Vec<Body>,
    block: Vec<u8>,
    skins: Vec<u8>,
    twigs: Vec<u8>,
}
keeps!(Built { drawn, met, banks, lawn, land, sparks, laden, bodies, block, skins, twigs; birds });

/// Where crystals lie that flash in the sun: anywhere on the land, more of
/// them where more of it is seen.
fn sparks(land: &Shape) -> Vec<f32> {
    let mut dice = Dice::new(404);
    let points = land.points.as_chunks::<POINT>().0;
    let faces = land.order.as_chunks::<3>().0;
    let mut all = Vec::with_capacity(SPARKS * 4);
    while all.len() < SPARKS * 4 {
        let [a, b, c] = faces[(dice.roll() * faces.len() as f32) as usize % faces.len()].map(|i| &points[i as usize]);
        // On snow that lies open, and not too far off to be seen.
        if a[1] > 24.0 || a[8] < 0.25 || a[6].fract() < 0.5 {
            continue;
        }
        let (v, w) = (dice.roll() * 0.5, dice.roll() * 0.5);
        all.extend((0..3).map(|k| a[k] + (b[k] - a[k]) * v + (c[k] - a[k]) * w + 0.003 * a[3 + k]));
        all.push(dice.roll());
    }
    all
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let skins = s.spawn(skins::sheets);
            let twigs = s.spawn(twigs::sheets);
            let bodies = s.spawn(|| Kind::ALL.map(birds::build).to_vec());
            let ice = s.spawn(land::ice);
            let planted = plan::plant();
            let lies = Snow::new(&planted.crowns, &planted.feet, true);
            let mut snow = lies.sheet((900, 1060));
            let sparks = sparks(&snow);
            snow.put(&banks(&lies, 6), [0.0; 3], 0.0, 1.0);
            let banks = glade::banked(&planted.feet);
            let wood = glade::wood(&planted.drawn, banks.clone(), stands);
            let (laden, lawn) = (glade::laden(&wood), Lawn::new(&wood, |x, y| lies.lies(x, y)));
            let done = "part of the wood";
            let mut all = Self {
                sparks,
                land: [snow, ice.join().expect(done)],
                birds: Vec::new(),
                banks,
                lawn,
                laden,
                drawn: planted.drawn,
                met: planted.met,
                bodies: bodies.join().expect(done),
                block: block.join().expect(done),
                skins: skins.join().expect(done),
                twigs: twigs.join().expect(done),
            };
            all.let_birds_in();
            all
        })
    }

    /// Who is there, and where each of them goes: another way every time.
    pub(super) fn let_birds_in(&mut self) {
        let wood = glade::wood(&self.drawn, self.banks.clone(), stands);
        self.birds = flock::gather(&wood, &self.lawn, flock::any());
    }

    /// How many shapes the wood is as rays meet it: those of the birds come
    /// after them.
    fn rays(&self, on: (Shares, Ids)) -> Result<Rays, String> {
        let mut all = bake::baked(&SLABS, &self.met, &vec![true; self.met.kinds.len()], &self.land[0]);
        let mut ice = self.land[1].clone();
        for p in ice.points.as_chunks_mut::<POINT>().0 {
            (p[7], p[9]) = (0.7, 0.5);
        }
        all.push(ice);
        let still = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let things: Vec<Thing> = (0..all.len()).map(|shape| Thing { shape, hue: 0, stands: still }).collect();
        // The birds first, so that where each part is does not depend on the
        // wood.
        let first = birds::PARTS * Kind::ALL.len();
        let things: Vec<Thing> = things.into_iter().map(|t| Thing { shape: t.shape + first, ..t }).collect();
        let shapes: Vec<(&Shape, u32)> = self.bodies.iter().flat_map(|b| &b.parts).chain(&all).map(|s| (s, LIVES)).collect();
        let how = Follows {
            code: include_bytes!("firs/rays.spv"),
            told: size_of::<Scene>(),
            tint: |[named, hue, color, along]| {
                let kind = (named + 0.002).floor();
                if kind < birds::DOWN {
                    return [kind / 32.0, hue, 0.0, along];
                }
                let [r, g, b] = birds::unpacked(color);
                [kind / 32.0, r, g, b]
            },
            list: vec![0],
        };
        Rays::new(on, &shapes, &things, birds::PARTS * self.birds.len(), &how)
    }
}

/// The programs, by what they do.
struct Programs {
    above: Program,
    open: Program,
    grow: Program,
    bird: Program,
    coat: Program,
    guess: Program,
    light: Program,
    beams: Program,
    falls: Program,
}

impl Programs {
    fn new(gl: &Gl) -> Result<Self, String> {
        let page = include_str!("ultra/page.vert");
        let over = |name, parts: &[&str]| program(gl, name, &[page], parts);
        let stands = [TURNED, include_str!("firs/first.vert")];
        Ok(Self {
            above: program(gl, "from the sun", &stands, &[KINDS, AIR, CUT, include_str!("firs/above.frag")])?,
            open: over("open air", &[MADE, include_str!("firs/open.frag")])?,
            grow: program(gl, "wood", &stands, &[MADE, KINDS, FRAME, CUT, include_str!("firs/first.frag")])?,
            bird: program(gl, "birds", &[include_str!("firs/bird.vert")], &[MADE, KINDS, include_str!("firs/bird.frag")])?,
            coat: over("coats", &[KINDS, AIR, TURNED, FRAME, TREADS, include_str!("ultra/skin.glsl"), include_str!("firs/coat.frag")])?,
            guess: over("guessed light", &[AIR, SHADES, include_str!("firs/guess.frag")])?,
            light: over("light", &[AIR, CASTS, include_str!("firs/light.frag")])?,
            beams: over("beams", &[AIR, SHADES, include_str!("firs/beams.frag")])?,
            falls: program(gl, "snow", &[AIR, SHADES, include_str!("firs/falls.vert")], &[include_str!("firs/falls.frag")])?,
        })
    }

    fn close(self, gl: &Gl) {
        let Self { above, open, grow, bird, coat, guess, light, beams, falls } = self;
        for p in [above, open, grow, bird, coat, guess, light, beams, falls] {
            gl.drop_program(p);
        }
    }
}

/// From the world to a picture the sun has of the wood.
fn from_sun((mid, wide, high): (V3, f32, f32)) -> [f32; 16] {
    let side = unit(cross(SUN, [0.0, 0.0, 1.0]));
    let other = cross(side, SUN);
    let deep = 160.0;
    let row = |v: V3, by: f32| [v[0] / by, v[1] / by, v[2] / by, -dot(v, mid) / by];
    // What is nearest to the sun is in front.
    let rows = [row(side, wide), row(other, high), row(SUN.map(|c| -c), deep), [0.0, 0.0, 0.0, 1.0]];
    std::array::from_fn(|n| rows[n % 4][n / 4])
}

/// Thin clouds come and go before the sun.
pub(super) fn bright(secs: f32) -> f32 {
    0.90 + 0.16 * (secs * 0.045).sin() + 0.06 * (secs * 0.113 + 1.0).sin()
}

/// The boughs that let go of their snow, one after another with a while
/// between them, and the limbs a bird left last: from where, since when, and
/// how much.
fn sheds(built: &Built, secs: f32) -> ([[f32; 4]; 3], V3) {
    const EVERY: f32 = 17.0;
    let turn = (secs / EVERY).floor();
    let mut dice = Dice::new(turn as u32 + 31);
    let [x, y, z] = built.laden[(dice.roll() * built.laden.len() as f32) as usize % built.laden.len()];
    let mut all = [[x, y, z, (secs - turn * EVERY - 9.0 * dice.roll()).rem_euclid(EVERY)], [0.0, 0.0, 0.0, 99.0], [0.0, 0.0, 0.0, 99.0]];
    let mut loads = [1.0, 0.0, 0.0];
    // In places that stay theirs, or one would jump to the other's.
    for (n, bird) in built.birds.iter().enumerate() {
        if let Some((at, since)) = bird.shook(secs).filter(|(_, since)| *since < all[1 + n % 2][3]) {
            all[1 + n % 2] = [at[0], at[1], at[2] - 0.01, since];
            loads[1 + n % 2] = if bird.kind == Kind::Owl { 0.45 } else { 0.18 };
        }
    }
    (all, loads)
}

pub(super) struct Firs {
    /// As High has it: no rays, and less looked up for the light.
    lean: bool,
    built: Arc<Built>,
    block: Table,
    skins: Table,
    twigs: Table,
    sparks: Table,
    stand: Stand,
    land: [Mesh; 2],
    /// The parts of each kind of bird, and the skin of one that has it.
    birds: Vec<Parts>,
    casts: Casts,
    treads: Treads,
    square: Mesh,
    programs: Programs,
    shades: [Shade; 2],
    sheets: Option<Sheets>,
    settle: Settle,
    tracer: Tracer,
    secs: Option<f32>,
    taken: u32,
    /// How many pictures the gathered light and the edges go back.
    since: u32,
}

impl Firs {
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
            twigs: gl.sheets(twigs::SIDE as i32, &built.twigs)?,
            sparks: gl.table(1024, (SPARKS / 1024) as i32, &built.sparks, Kept::Fours)?,
            stand: Stand::new(gl, &built.drawn)?,
            land: [mesh(&built.land[0])?, mesh(&built.land[1])?],
            birds: built.bodies.iter().map(|b| Ok((b.parts.iter().map(mesh).collect::<Result<_, String>>()?, mesh(&b.skin)?))).collect::<Result<_, String>>()?,
            casts: Casts::new(gl, AIR)?,
            treads: Treads::new(gl, &built.birds)?,
            square: gl.grid(1)?,
            programs: Programs::new(gl)?,
            shades: [Shade::new(gl, SHADE)?, Shade::new(gl, SHADE)?],
            sheets: None,
            settle: Settle::new(gl, &Film { vivid: 1.08, bright: 0.95, crisp: 0.75, flows: false, grows: false })?,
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

    /// Nothing but the birds and the tips of the boughs moves: these shadows
    /// are drawn once, and those of the birds are in casts.rs.
    fn draw_shade(&self, shot: &Shot, shade: &Shade, sun: &[f32; 16]) {
        let gl = shot.frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        shade.target.onto(gl, -1000.0);
        let u = shot.flat(&self.programs.above);
        u.matrix("uSee", sun).table("uTwigs", 1, self.twigs);
        self.stand.show(&u, 0);
        self.stand.draw(gl, &u, 1.0);
        u.i("uFirst", -1);
        gl.draw(&self.land[0]);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
    }

    /// What is where: the first pass, and what it is of.
    fn draw_first(&self, shot: &Shot, sheets: &Sheets, poses: &[Pose]) {
        let gl = shot.frame.gl;
        sheets.first.onto(gl, 0.0);
        shot.with(&self.programs.open);
        gl.draw(&self.square);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.grow);
        u.table("uTwigs", 1, self.twigs);
        self.stand.show(&u, 0);
        u.i("uFirst", -1);
        self.land.iter().for_each(|m| gl.draw(m));
        self.stand.draw(gl, &u, 1.0);
        let u = shot.with(&self.programs.bird);
        for (bird, pose) in self.built.birds.iter().zip(poses) {
            let before = bird.pose(shot.before);
            let (parts, skin) = &self.birds[bird.kind as usize];
            u.i("uBends", 0);
            for (n, ((mesh, is), was)) in parts.iter().zip(&pose.parts).zip(&before.parts).enumerate() {
                let Some(is) = is.as_ref().filter(|_| !is_piece(n)) else { continue };
                u.v4s("uIs", &is.fours()).v4s("uWas", &was.as_ref().unwrap_or(is).fours());
                gl.draw(mesh);
            }
            if let Some(held) = &pose.skin {
                let was = before.skin.as_ref().unwrap_or(held);
                u.i("uBends", 1).v4s("uHeld", held.map(|h| h.fours()).as_flattened()).v4s("uHeldWas", was.map(|h| h.fours()).as_flattened());
                gl.draw(skin);
            }
        }
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.coat);
        for (unit, (name, picture)) in [("uBase", sheets.which[0]), ("uFaces", sheets.which[1]), ("uFolded", sheets.glow), ("uPlace", sheets.place)].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.stand.show(&u, 4);
        u.table("uBlock", 5, self.block).table("uSkins", 6, self.skins).table("uTwigs", 7, self.twigs);
        self.treads.show(&u, 8, shot.frame.secs);
        sheets.coat.fill(gl, &self.square);
    }

    /// What the sun sees, for a program that is in use.
    fn sunlit(&self, u: &Uniforms, at: u32, suns: &[[f32; 16]; 2]) {
        u.picture("uShade", at, Some(&self.shades[0].picture)).picture("uShadeFar", at + 1, Some(&self.shades[1].picture)).matrix("uFromSun", &suns[0]).matrix("uFromSunFar", &suns[1]);
    }

    /// What of the sun and of all that is around gets to each point.
    fn find_light(&mut self, shot: &Shot, suns: &[[f32; 16]; 2], poses: &[Pose]) -> Result<(), String> {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        let (w, h) = frame.size;
        if let Some(rays) = &mut self.tracer.rays {
            let [x, y, z] = frame.eye.at;
            let scene = Scene { eye: [x, y, z, 0.0], size: [w, h, (self.taken % 65_536) as i32, 1], air: [bright(frame.secs), frame.secs, 0.0, 0.0] };
            let moving = self.built.birds.iter().zip(poses).flat_map(|(bird, pose)| {
                let first = bird.kind as usize * birds::PARTS;
                pose.parts.iter().enumerate().filter_map(move |(n, part)| part.as_ref().map(|p| Thing { shape: first + n, hue: 0, stands: p.rows() }))
            });
            return rays.trace(gl, &scene, moving);
        }
        let Some(sheets) = &self.sheets else { return Ok(()) };
        if let Some(guess) = &sheets.guess {
            let u = shot.flat(&self.programs.guess);
            u.picture("uPlace", 0, Some(&sheets.place))
                .picture("uFaces", 1, Some(&sheets.glow))
                .picture("uWas", 2, Some(&sheets.held[1 - shot.now()]))
                .f("uBright", bright(frame.secs))
                .i("uMany", if self.lean { 2 } else { 4 });
            self.sunlit(&u, 3, suns);
            guess.fill(gl, &self.square);
        }
        Ok(())
    }

    /// What falls, over all that is lit.
    fn draw_falls(&self, shot: &Shot, sheets: &Sheets, suns: &[[f32; 16]; 2]) {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        let u = shot.flat(&self.programs.falls);
        let (from, loads) = sheds(&self.built, frame.secs);
        u.picture("uPlace", 0, Some(&sheets.place)).table("uSparks", 1, self.sparks).f("uBright", bright(frame.secs)).v4s("uSheds", &from).v3("uLoads", loads);
        self.sunlit(&u, 2, suns);
        gl.draw_strips(&self.square, 4, FALLS + SPARKS as i32);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
    }
}

impl Set for Firs {
    fn eye(&self, room: f32) -> Eye {
        glade::eye(room)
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
        let suns = LIT.map(from_sun);
        let poses: Vec<Pose> = self.built.birds.iter().map(|b| b.pose(frame.secs)).collect();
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
        self.casts.draw(gl, &self.birds, &self.built.birds, &poses);
        if let Some(sheets) = &self.sheets {
            self.draw_first(&shot, sheets, &poses);
        }
        self.find_light(&shot, &suns, &poses)?;
        let Some(s) = &self.sheets else { return Ok(()) };
        let on = self.settle.gather(&shot, s, &self.square, self.lean);

        let u = shot.with(&self.programs.light);
        let all: [(&'static str, Picture); 5] = [("uBase", s.base), ("uFaces", s.faces), ("uPlace", s.place), ("uSunNow", s.soft[on][0]), ("uLightNow", s.soft[on][1])];
        for (unit, (name, picture)) in all.into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        u.table("uBlock", 5, self.block).f("uBright", bright(frame.secs));
        self.casts.show(&u, 6, true);
        s.lights.fill(gl, &self.square);
        let u = shot.with(&self.programs.beams);
        u.picture("uPlace", 0, Some(&s.place)).table("uBlock", 1, self.block).f("uBright", bright(frame.secs));
        self.sunlit(&u, 2, &suns);
        s.beam.fill(gl, &self.square);
        self.settle.add(&shot, s, &self.square, &s.beams);
        self.settle.resolve(&shot, s, &self.square);
        self.draw_falls(&shot, s, &suns);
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
        self.lean.then_some(Site::Snowfall)
    }

    fn close(self: Box<Self>, gl: &Gl) {
        if let Some(sheets) = self.sheets {
            sheets.close(gl);
        }
        self.tracer.close(gl);
        self.settle.close(gl);
        self.programs.close(gl);
        self.casts.close(gl);
        self.treads.close(gl);
        for shade in self.shades {
            shade.close(gl);
        }
        self.stand.close(gl);
        for m in self.birds.into_iter().flat_map(|(parts, skin)| parts.into_iter().chain([skin])).chain(self.land).chain([self.square]) {
            gl.drop_mesh(m);
        }
        for t in [self.block, self.skins, self.twigs, self.sparks] {
            gl.drop_table(t);
        }
    }
}

/// The snow they go about on.
#[cfg(test)]
pub(super) fn lawn() -> Lawn {
    let planted = plan::plant();
    let lies = Snow::new(&planted.crowns, &planted.feet, true);
    Lawn::new(&glade::wood(&planted.drawn, glade::banked(&planted.feet), stands), |x, y| lies.lies(x, y))
}

/// The birds here.
#[cfg(test)]
pub(super) fn flock(seed: u32) -> Vec<Bird> {
    let planted = plan::plant();
    flock::gather(&glade::wood(&planted.drawn, glade::banked(&planted.feet), stands), &lawn(), seed)
}

#[cfg(test)]
mod tests {
    use super::super::ultra::rays::{sum, TRACING};
    use super::*;

    /// As the one in ultra/rays.rs.
    #[test]
    fn the_compiled_shader_is_up_to_date() {
        assert_eq!(sum(&[TRACING, KINDS, AIR, include_str!("firs/rays.comp")]), include_str!("firs/rays.sum").trim());
    }

    #[test]
    fn the_sun_is_one_way_off() {
        assert!((dot(SUN, SUN) - 1.0).abs() < 1e-3);
    }
}
