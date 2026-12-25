//! Space: clouds of gas in the accounts' colors with a star behind them, and
//! dust that goes by, the faster the faster the stack is walked through.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::shape::{add, times, Dice, V3};
use super::sky::program;
use super::{Frame, Ready, Set};

const SPACE: &str = include_str!("space.glsl");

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
/// How far off the last speck is, as space.stars.vert has it.
const DEEP: f32 = 90.0;

/// Where the star is in the picture, -1 to 1 across and up, and how far off:
/// beside the paper in a window of any shape.
const STAR: (f32, f32) = (0.70, 0.70);
const STAR_FAR: f32 = 74.0;

fn star(eye: &Eye) -> V3 {
    let way = add(eye.ahead, add(times(eye.right, STAR.0 * eye.half.0), times(eye.up, STAR.1 * eye.half.1)));
    times(way, STAR_FAR)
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

pub(super) struct Built {
    block: Vec<u8>,
    stars: Vec<f32>,
    specks: Vec<f32>,
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            Self { stars: stars(), specks: specks(), block: block.join().expect("the block") }
        })
    }
}

pub(super) struct Space {
    block: Table,
    stars: Table,
    specks: Table,
    square: Mesh,
    gas: Program,
    even: Program,
    beams: Program,
    sky: Program,
    star: Program,
    glow: Program,
    /// The clouds as they were looked at, and evened out.
    raw: Option<Canvas>,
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
            square: gl.grid(1)?,
            gas: make("space gas", whole, &[SPACE, include_str!("space.gas.frag")])?,
            even: make("even gas", whole, &[include_str!("space.even.frag")])?,
            beams: make("space beams", whole, &[SPACE, include_str!("space.beams.frag")])?,
            sky: make("space sky", whole, &[SPACE, include_str!("space.sky.frag")])?,
            star: make("stars", include_str!("space.stars.vert"), &[include_str!("space.stars.frag")])?,
            glow: make("space glow", whole, &[SPACE, include_str!("space.glow.frag")])?,
            raw: None,
            clouds: None,
            shafts: None,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        u.table("uBlock", 0, self.block)
            .v3("uStar", star(&frame.eye))
            .f("uSecs", frame.secs)
            .f("uGone", self.gone(frame))
            .v2("uSize", frame.size.0 as f32, frame.size.1 as f32);
        frame.hues.show(&u);
        u
    }

    fn gone(&self, frame: &Frame) -> f32 {
        frame.travel * SHEET + frame.secs * DRIFT
    }

    /// The clouds and the beams between them, on canvases of their own that
    /// are smaller than the picture.
    fn take_clouds(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        let part = |by: i32| ((frame.size.0 / by).max(4), (frame.size.1 / by).max(4));
        for (canvas, by) in [(&mut self.raw, 2), (&mut self.clouds, 2), (&mut self.shafts, 4)] {
            let (w, h) = part(by);
            if canvas.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == (w, h)) {
                continue;
            }
            let new = gl.deep_canvas(w, h)?;
            if let Some(old) = canvas.replace(new) {
                gl.drop_canvas(old);
            }
        }
        let (Some(raw), Some(clouds), Some(shafts)) = (&self.raw, &self.clouds, &self.shafts) else { return Ok(()) };
        gl.onto(raw);
        let u = self.with(frame, &self.gas);
        u.f("uGone", self.gone(frame) * FAR_OFF).f("uSteps", (16.0 + 44.0 * frame.plenty.detail).round());
        gl.draw(&self.square);

        gl.onto(clouds);
        self.with(frame, &self.even).picture("uGas", 1, Some(&raw.picture));
        gl.draw(&self.square);

        gl.onto(shafts);
        let u = self.with(frame, &self.beams);
        u.picture("uGas", 1, Some(&clouds.picture))
            .v2("uSun", STAR.0 * 0.5 + 0.5, STAR.1 * 0.5 + 0.5)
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

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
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
        self.with(frame, &self.glow).picture("uBeams", 1, self.shafts.as_ref().map(|c| &c.picture));
        gl.draw(&self.square);
        self.draw_stars(frame, true, SPECKS);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.gas, self.even, self.beams, self.sky, self.star, self.glow] {
            gl.drop_program(p);
        }
        for t in [self.block, self.stars, self.specks] {
            gl.drop_table(t);
        }
        for c in [self.raw, self.clouds, self.shafts].into_iter().flatten() {
            gl.drop_canvas(c);
        }
        gl.drop_mesh(self.square);
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::dot;
    use super::*;

    #[test]
    fn the_shader_goes_as_deep() {
        assert!(include_str!("space.stars.vert").contains(&format!("DEEP = {DEEP:.1};")));
    }

    #[test]
    fn nothing_flies_into_the_eye() {
        assert!(specks().as_chunks::<4>().0.iter().all(|s| s[0].hypot(s[1] + 4.0) > 1.5));
    }

    #[test]
    fn most_stars_are_faint() {
        let all = stars();
        assert_eq!(all.len(), STARS * 4);
        let bright = all.as_chunks::<4>().0.iter().filter(|s| s[2] > 0.8).count();
        assert!((20..400).contains(&bright), "{bright}");
    }

    #[test]
    fn the_star_stays_in_the_picture() {
        for room in [0.55, 1.55, 2.4] {
            let eye = Eye::new([0.0; 3], 0.0, -0.37, 0.87, room);
            let at = star(&eye);
            let across = dot(at, eye.right) / dot(at, eye.ahead) / eye.half.0;
            assert!((across - STAR.0).abs() < 1e-3);
        }
    }
}
