//! Space: a planet with rings and a moon, clouds of gas in the accounts'
//! colors with a star behind them, and rocks and dust that go by, the faster
//! the faster the stack is walked through.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::rocks::{boulder, moon, KINDS};
use super::shape::{add, times, unit, Dice, V3};
use super::sky::program;
use super::stand::{Crowd, Place, Stand};
use super::{Frame, Ready, Set};

const SPACE: &str = include_str!("space.glsl");
const BALL: &str = include_str!("space.kinds.glsl");

/// How far one sheet of the stack is, in meters, and how far is flown in a
/// second while nobody touches anything.
const SHEET: f32 = 15.0;
const DRIFT: f32 = 0.55;
/// The clouds are much farther off, and go by that much slower.
const FAR_OFF: f32 = 0.085;

/// A row of the table of stars.
const ROW: usize = 1024;
const STARS: usize = 7 * ROW;
const SPECKS: usize = ROW;
/// How far off the last speck is, as space.stars.vert has it, and the last
/// rock, as space.rock.vert has it.
const DEEP: f32 = 90.0;
const ROCKS_DEEP: f32 = 150.0;

/// Where things are in the picture, -1 to 1 across and up, how far off, and
/// how large they are in half pictures' heights. They stand beside the paper
/// in a window of any shape.
struct Spot {
    at: (f32, f32),
    far: f32,
    size: f32,
}

const STAR: Spot = Spot { at: (0.70, 0.70), far: 74.0, size: 0.0 };
const PLANET: Spot = Spot { at: (-0.835, -0.05), far: 95.0, size: 0.295 };
const MOON: Spot = Spot { at: (0.83, -0.79), far: 60.0, size: 0.135 };
/// Which way the planet's pole points.
const AXIS: V3 = [0.44, 0.04, 0.90];

impl Spot {
    fn stands(&self, eye: &Eye) -> V3 {
        let way = add(eye.ahead, add(times(eye.right, self.at.0 * eye.half.0), times(eye.up, self.at.1 * eye.half.1)));
        times(way, self.far)
    }

    /// And how large it is there.
    fn four(&self, eye: &Eye) -> [f32; 4] {
        let [x, y, z] = self.stands(eye);
        [x, y, z, self.size * eye.half.1 * self.far]
    }
}

/// The stars that stand still: where each is over a depth of 1, how bright,
/// and how hot.
fn stars() -> Vec<f32> {
    let mut dice = Dice::new(5);
    let mut all = Vec::with_capacity(STARS * 4);
    while all.len() < STARS * 4 {
        let (x, z) = (dice.between(-2.6, 2.6), dice.between(-1.5, 0.35));
        // Most of them are in a band across, as in any galaxy seen from
        // inside.
        let off = z + 0.42 - 0.34 * x + 0.10 * (3.0 * x).sin();
        if dice.roll() > 0.20 + 0.80 * (-off * off / 0.045).exp() {
            continue;
        }
        let bright = dice.roll().powi(9);
        all.extend([x, z, bright, dice.roll()]);
    }
    all
}

/// The specks that go by, all round the way that is flown: how far aside,
/// how far off at first, and a number of their own.
fn specks() -> Vec<f32> {
    let mut dice = Dice::new(9);
    (0..SPECKS)
        .flat_map(|_| {
            let (a, r) = (dice.between(0.0, TAU), dice.between(1.6, 34.0));
            [r * a.cos(), r * a.sin() - 4.0, dice.between(0.0, DEEP), dice.roll()]
        })
        .collect()
}

/// The moon first, then the boulders.
fn set_up() -> Crowd {
    let mut crowd = Crowd::default();
    std::thread::scope(|s| {
        let rocks: Vec<_> = (0..KINDS).map(|kind| s.spawn(move || boulder(kind))).collect();
        crowd.add(moon(), [[[0.0; 4]; 2]]);
        let mut dice = Dice::new(77);
        for (kind, rock) in rocks.into_iter().enumerate() {
            let run: Vec<Place> = (0..9)
                .map(|n| {
                    // Never where they would fly into the eye. Most are below
                    // the way flown, which is where the picture looks.
                    let (a, r) = (dice.between(-0.92, 0.15) * std::f32::consts::PI * 1.08, dice.between(5.5, 40.0));
                    let y = (n as f32 + dice.roll()) / 9.0 * ROCKS_DEEP;
                    let size = 0.22 + 1.7 * dice.roll().powi(3) * (r / 18.0).min(1.4);
                    let turn = TAU / dice.between(18.0, 70.0) * if (n + kind) % 2 == 0 { 1.0 } else { -1.0 };
                    [[r * a.cos(), y, r * a.sin(), size], [dice.between(0.0, 3.1), dice.between(0.0, TAU), dice.between(0.0, TAU), turn]]
                })
                .collect();
            crowd.add(rock.join().expect("a boulder"), run);
        }
    });
    crowd
}

pub(super) struct Built {
    crowd: Crowd,
    block: Vec<u8>,
    stars: Vec<f32>,
    specks: Vec<f32>,
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            Self { crowd: set_up(), stars: stars(), specks: specks(), block: block.join().expect("the block") }
        })
    }
}

pub(super) struct Space {
    block: Table,
    stars: Table,
    specks: Table,
    stand: Stand,
    square: Mesh,
    paint: Program,
    gas: Program,
    beams: Program,
    sky: Program,
    star: Program,
    planet: Program,
    rock: Program,
    glow: Program,
    /// The planet all the way round, and its rings from the inner edge to
    /// the outer.
    face: Canvas,
    ring: Canvas,
    painted: bool,
    clouds: Option<Canvas>,
    shafts: Option<Canvas>,
}

impl Space {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let whole = include_str!("space.all.vert");
        let make = |name: &str, vertex: &str, fragment: &[&str]| program(gl, name, &[vertex], fragment);
        let table = |of: &[f32]| gl.table(ROW as i32, (of.len() / 4 / ROW) as i32, of, Kept::Fours);
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            stars: table(&built.stars)?,
            specks: table(&built.specks)?,
            stand: Stand::new(gl, &built.crowd)?,
            square: gl.grid(1)?,
            paint: make("planet's face", whole, &[SPACE, BALL, include_str!("space.paint.frag")])?,
            gas: make("space gas", whole, &[SPACE, include_str!("space.gas.frag")])?,
            beams: make("space beams", whole, &[SPACE, include_str!("space.beams.frag")])?,
            sky: make("space sky", whole, &[SPACE, include_str!("space.sky.frag")])?,
            star: make("stars", include_str!("space.stars.vert"), &[include_str!("space.stars.frag")])?,
            planet: make("planet", whole, &[SPACE, BALL, include_str!("space.planet.frag")])?,
            rock: make("space rocks", include_str!("space.rock.vert"), &[SPACE, include_str!("space.rock.frag")])?,
            glow: make("space glow", whole, &[SPACE, include_str!("space.glow.frag")])?,
            face: gl.canvas(2048, 1024, 0)?,
            ring: gl.canvas(2048, 4, 0)?,
            painted: false,
            clouds: None,
            shafts: None,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        u.table("uBlock", 0, self.block)
            .v3("uStar", STAR.stands(&frame.eye))
            .f("uSecs", frame.secs)
            .f("uGone", self.gone(frame))
            .f("uPixel", 2.0 * frame.eye.half.1 / frame.size.1 as f32)
            .v2("uSize", frame.size.0 as f32, frame.size.1 as f32);
        frame.hues.show(&u);
        u
    }

    fn gone(&self, frame: &Frame) -> f32 {
        frame.travel * SHEET + frame.secs * DRIFT
    }

    /// Paint the planet, once.
    fn paint_planet(&mut self, frame: &Frame) {
        let gl = frame.gl;
        for (canvas, rings) in [(&self.face, 0.0), (&self.ring, 1.0)] {
            gl.onto(canvas);
            self.with(frame, &self.paint).f("uRings", rings);
            gl.draw(&self.square);
            gl.settle(canvas);
        }
        gl.go_round(&self.face);
        self.painted = true;
    }

    /// The clouds and the beams between them, on canvases of their own that
    /// are smaller than the picture.
    fn take_clouds(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        let part = |by: i32| ((frame.size.0 / by).max(4), (frame.size.1 / by).max(4));
        for (canvas, by) in [(&mut self.clouds, 2), (&mut self.shafts, 4)] {
            let (w, h) = part(by);
            if canvas.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == (w, h)) {
                continue;
            }
            let new = gl.deep_canvas(w, h)?;
            if let Some(old) = canvas.replace(new) {
                gl.drop_canvas(old);
            }
        }
        let (Some(clouds), Some(shafts)) = (&self.clouds, &self.shafts) else { return Ok(()) };
        gl.onto(clouds);
        let u = self.with(frame, &self.gas);
        u.f("uGone", self.gone(frame) * FAR_OFF).f("uSteps", (18.0 + 26.0 * frame.plenty.detail).round());
        gl.draw(&self.square);

        gl.onto(shafts);
        let u = self.with(frame, &self.beams);
        u.picture("uGas", 1, Some(&clouds.picture))
            .v2("uSun", STAR.at.0 * 0.5 + 0.5, STAR.at.1 * 0.5 + 0.5)
            .f("uWide", frame.eye.half.0 / frame.eye.half.1);
        gl.draw(&self.square);
        Ok(())
    }

    /// The stars, or the specks that go by.
    fn draw_stars(&self, frame: &Frame, near: bool, count: usize) {
        let u = self.with(frame, &self.star);
        u.table("uStars", 1, if near { self.specks } else { self.stars })
            .picture("uGas", 2, self.clouds.as_ref().map(|c| &c.picture))
            .f("uNear", f32::from(u8::from(near)))
            .f("uTrail", 0.012 + 3.4 * frame.rush)
            .f("uRush", frame.rush);
        frame.gl.draw_strips(&self.square, 4, (count as f32 * frame.plenty.detail.max(0.35)) as i32);
    }
}

impl Set for Space {
    /// It looks down a little from the way it flies: the stack goes off to
    /// the top of the window, and so do the stars.
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.0; 3], 0.0, -21.5_f32.to_radians(), 50.0_f32.to_radians(), room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        if self.painted {
            return Ok(Ready::Done);
        }
        // SAFETY: plain state on the current context.
        unsafe {
            frame.gl.raw.disable(glow::BLEND);
            frame.gl.raw.disable(glow::DEPTH_TEST);
        }
        self.paint_planet(frame);
        Ok(Ready::More)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.disable(glow::DEPTH_TEST);
        }
        self.take_clouds(frame)?;

        gl.onto(picture);
        self.with(frame, &self.sky).picture("uGas", 1, self.clouds.as_ref().map(|c| &c.picture));
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE);
        }
        self.draw_stars(frame, false, STARS);
        // SAFETY: as above.
        unsafe { gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA) };
        let u = self.with(frame, &self.planet);
        u.picture("uFace", 1, Some(&self.face.picture))
            .picture("uRing", 2, Some(&self.ring.picture))
            .v4("uBall", PLANET.four(&frame.eye))
            .v3("uAxis", unit(AXIS));
        gl.draw(&self.square);

        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = self.with(frame, &self.rock);
        self.stand.show(&u, 1);
        u.v4("uMoon", MOON.four(&frame.eye));
        self.stand.draw_one(gl, &u, 0);
        u.v4("uMoon", [0.0; 4]);
        for kind in 1..=KINDS as usize {
            self.stand.draw_one(gl, &u, kind);
        }
        // SAFETY: as above.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.blend_func(glow::ONE, glow::ONE);
        }
        self.with(frame, &self.glow).picture("uBeams", 1, self.shafts.as_ref().map(|c| &c.picture));
        gl.draw(&self.square);
        self.draw_stars(frame, true, SPECKS);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.paint, self.gas, self.beams, self.sky, self.star, self.planet, self.rock, self.glow] {
            gl.drop_program(p);
        }
        for t in [self.block, self.stars, self.specks] {
            gl.drop_table(t);
        }
        for c in [Some(self.face), Some(self.ring), self.clouds, self.shafts].into_iter().flatten() {
            gl.drop_canvas(c);
        }
        gl.drop_mesh(self.square);
        self.stand.close(gl);
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::dot;
    use super::*;

    #[test]
    fn the_shaders_go_as_deep() {
        assert!(include_str!("space.stars.vert").contains(&format!("DEEP = {DEEP:.1};")));
        assert!(include_str!("space.rock.vert").contains(&format!("DEEP = {ROCKS_DEEP:.1};")));
    }

    #[test]
    fn nothing_flies_into_the_eye() {
        let crowd = set_up();
        assert_eq!(crowd.kinds.len(), 1 + KINDS as usize);
        // The first is the moon, which stands where it is.
        for [at, _] in &crowd.places.all[1..] {
            assert!(at[0].hypot(at[2]) > 2.0 * at[3] + 2.0, "{at:?}");
            assert!((0.0..=ROCKS_DEEP).contains(&at[1]));
        }
        assert!(specks().as_chunks::<4>().0.iter().all(|s| s[0].hypot(s[1] + 4.0) > 1.5));
    }

    #[test]
    fn most_stars_are_faint() {
        let all = stars();
        assert_eq!(all.len(), STARS * 4);
        let bright = all.as_chunks::<4>().0.iter().filter(|s| s[2] > 0.8).count();
        assert!((20..400).contains(&bright), "{bright}");
    }

    /// Beside the paper, clear of the arrows, in a window of any shape.
    #[test]
    fn the_planet_and_the_moon_stay_in_the_picture() {
        for room in [0.55, 1.55, 2.4] {
            let eye = Eye::new([0.0; 3], 0.0, -0.37, 0.87, room);
            for spot in [&PLANET, &MOON, &STAR] {
                let at = spot.stands(&eye);
                let deep = dot(at, eye.ahead);
                let across = dot(at, eye.right) / deep / eye.half.0;
                assert!((across - spot.at.0).abs() < 1e-3 && across.abs() < 1.0);
            }
        }
    }
}
