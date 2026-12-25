//! Space: stars, thin clouds of gas that slowly turn into others and go
//! through the accounts' colors, and dust that goes by. Walking through the
//! stack flies into all this, or back out of it.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::shape::{add, times, Dice, V3};
use super::sky::program;
use super::{Frame, Hues, Ready, Set};

const SPACE: &str = include_str!("space.glsl");

/// How far one sheet of the stack is, in meters, and how far is flown in a
/// second while nobody touches anything.
const SHEET: f32 = 15.0;
const DRIFT: f32 = 1.3;
/// The same for the clouds and the stars, which are so large and so far off
/// that they go by more slowly.
const DEEP_SHEET: f32 = 9.0;

/// A row of the table of stars.
const ROW: usize = 1024;
const STARS: usize = 20 * ROW;
/// The table has whole rows of them, and this many are drawn.
const SPECKS: usize = 1600;
/// How far off the last speck is, as space.stars.vert has it.
const DEEP: f32 = 90.0;

/// How fast the clouds' own time goes.
const CALM: f32 = 1.0 / 3.0;
/// How long the clouds take from one time they are looked at to the next, in
/// seconds of their own, and in how many strips at most that is done.
const STEP: f32 = 0.16;
const STRIPS: i32 = 12;
/// Flying, they are also looked at anew every so many meters, or what is near
/// would not go by as it should.
const STEP_FLOWN: f32 = 1.6;
/// How much more than the window that takes in: flying back, what was past the
/// edges comes in.
const WIDE: f32 = 1.16;

/// Where the light is that falls on the clouds, with the picture from -1 to 1
/// across and up, and how far off: past the corner of a window of any shape.
const LAMP: (f32, f32) = (0.55, 1.75);
const LAMP_FAR: f32 = 66.0;

fn lamp(eye: &Eye) -> V3 {
    let way = add(eye.ahead, add(times(eye.right, LAMP.0 * eye.half.0), times(eye.up, LAMP.1 * eye.half.1)));
    times(way, LAMP_FAR)
}

/// The stars: where each is over a depth of 1, how bright,
/// and how hot.
fn stars() -> Vec<f32> {
    let mut dice = Dice::new(5);
    let mut all = Vec::with_capacity(STARS * 4);
    while all.len() < STARS * 4 {
        let (x, z) = (dice.between(-2.6, 2.6), dice.between(-1.5, 0.35));
        // Most of them are in a band across, as in any galaxy seen from
        // inside.
        let off = z + 0.42 - 0.34 * x + 0.10 * (3.0 * x).sin();
        if dice.roll() > 0.34 + 0.66 * (-off * off / 0.060).exp() {
            continue;
        }
        let bright = dice.roll().powi(8);
        all.extend([x, z, bright, dice.roll()]);
    }
    all
}

/// The specks that go by, all round the way that is flown: how far aside,
/// how far off at first, and a number of their own.
fn specks() -> Vec<f32> {
    let mut dice = Dice::new(9);
    (0..SPECKS.next_multiple_of(ROW))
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

/// When and where the clouds are looked at.
#[derive(Clone, Copy, Debug, Default)]
struct Look {
    /// The clouds' own time.
    secs: f32,
    /// How far was flown.
    deep: f32,
}

/// Counts the looks at the clouds, by the time that goes and by the way.
#[derive(Default)]
struct Clock {
    at: f32,
    /// None before the first picture.
    last: Option<Look>,
    /// What a step comes to now.
    pace: Look,
}

impl Clock {
    fn go(&mut self, now: Look) {
        let Some(last) = self.last.replace(now) else {
            // Their time starts anywhere, and no time has gone by to get
            // there: the first looks would be hours apart, and the clouds
            // turn into quite others as soon as they are seen.
            self.pace = Look { secs: STEP, deep: 0.0 };
            return;
        };
        let gone = Look { secs: now.secs - last.secs, deep: now.deep - last.deep };
        // Never past a look that has not been finished.
        let by = (gone.secs.max(0.0) / STEP + gone.deep.abs() / STEP_FLOWN).min(0.5);
        if by > 0.0 {
            self.at += by;
            self.pace = Look { secs: gone.secs / by, deep: gone.deep / by };
        }
    }

    /// Which step it is, and how far into it.
    fn step(&self) -> (f32, f32) {
        (self.at.floor(), self.at.fract())
    }

    /// Where things will be once that step is there.
    fn ahead(&self, step: f32) -> Look {
        let (by, last) = (step - self.at, self.last.unwrap_or_default());
        Look { secs: last.secs + by * self.pace.secs, deep: last.deep + by * self.pace.deep }
    }
}

pub(super) struct Space {
    /// Where its clouds' own time starts, or they would be the same ones in
    /// the same places whenever it is looked at.
    start: f32,
    block: Table,
    stars: Table,
    specks: Table,
    square: Mesh,
    gas: Program,
    even: Program,
    sky: Program,
    star: Program,
    /// The clouds of the step after next, and how many rows of them are there.
    raw: Option<Canvas>,
    rows: i32,
    /// What for, and what the two below are.
    look: Look,
    looks: [Look; 2],
    clock: Clock,
    /// The clouds of this step and the next, evened out.
    clouds: [Option<Canvas>; 2],
    /// What they were taken for, and at which step.
    taken: Option<(((i32, i32), Hues, f32), f32)>,
}

impl Space {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let whole = include_str!("space.all.vert");
        let make = |name: &str, vertex: &str, fragment: &[&str]| program(gl, name, &[vertex], fragment);
        let table = |of: &[f32]| gl.table(ROW as i32, (of.len() / 4 / ROW) as i32, of, Kept::Fours);
        Ok(Self {
            start: gtk::glib::random_double_range(0.0, 3600.0) as f32,
            block: gl.block(SIDE as i32, &built.block)?,
            stars: table(&built.stars)?,
            specks: table(&built.specks)?,
            square: gl.grid(1)?,
            gas: make("space gas", whole, &[SPACE, include_str!("space.gas.frag")])?,
            even: make("even gas", whole, &[include_str!("space.even.frag")])?,
            sky: make("space sky", whole, &[SPACE, include_str!("space.clouds.glsl"), include_str!("space.sky.frag")])?,
            star: make("stars", concat!(include_str!("space.clouds.glsl"), include_str!("space.stars.vert")), &[include_str!("space.stars.frag")])?,
            raw: None,
            rows: 0,
            look: Look::default(),
            looks: [Look::default(); 2],
            clock: Clock::default(),
            clouds: [None, None],
            taken: None,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        u.table("uBlock", 0, self.block)
            .v3("uLamp", lamp(&frame.eye))
            .f("uSecs", self.time(frame))
            .f("uGone", self.gone(frame))
            .f("uDeep", frame.travel * DEEP_SHEET)
            .f("uWide", 1.0)
            .v2("uSize", frame.size.0 as f32, frame.size.1 as f32);
        frame.hues.show(&u);
        u
    }

    /// The clouds' own time.
    fn time(&self, frame: &Frame) -> f32 {
        self.start + frame.secs * CALM
    }

    fn gone(&self, frame: &Frame) -> f32 {
        frame.travel * SHEET + frame.secs * DRIFT
    }

    /// The clouds as they are now. They change all the time but slowly, and
    /// looking through them takes longest of all: so they are looked at a few
    /// times a second, a strip in every picture, and fade from one time to the
    /// next.
    fn take_clouds(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        self.clock.go(Look { secs: self.time(frame), deep: frame.travel * DEEP_SHEET });
        let step = self.clock.step().0;
        let by = if gl.software { 2 } else { 1 };
        let sized = |of: i32| ((of as f32 * WIDE) as i32 / by).max(4);
        let (w, h) = (sized(frame.size.0), sized(frame.size.1));
        let wanted = (frame.size, frame.hues, frame.plenty.detail);
        match self.taken {
            Some((of, last)) if of == wanted && step == last => {}
            Some((of, last)) if of == wanted && step == last + 1.0 => {
                self.look(frame, step + 1.0, h);
                self.clouds.swap(0, 1);
                self.looks.swap(0, 1);
                self.even_out(frame, 1);
            }
            _ => {
                let [was, next] = &mut self.clouds;
                for canvas in [&mut self.raw, was, next] {
                    if canvas.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == (w, h)) {
                        continue;
                    }
                    let new = gl.deep_canvas(w, h)?;
                    if let Some(old) = canvas.replace(new) {
                        gl.drop_canvas(old);
                    }
                }
                for n in 0..2 {
                    self.rows = 0;
                    // Without a card it is one picture, of one time.
                    self.look(frame, step + if gl.software { 0.0 } else { n as f32 }, h);
                    self.even_out(frame, n);
                }
            }
        }
        self.taken = Some((wanted, step));
        if !gl.software {
            let due = (self.clock.step().1 * h as f32) as i32;
            self.look(frame, step + 2.0, due.max(self.rows + h / STRIPS + 1).min(h));
        }
        Ok(())
    }

    /// Look at the clouds of that step, up to that row.
    fn look(&mut self, frame: &Frame, step: f32, rows: i32) {
        let gl = frame.gl;
        let Some(raw) = &self.raw else { return };
        if rows <= self.rows {
            return;
        }
        // All its strips are of one time and place.
        if self.rows == 0 {
            self.look = self.clock.ahead(step);
        }
        let Look { secs, deep } = self.look;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.enable(glow::SCISSOR_TEST);
            gl.raw.scissor(0, self.rows, raw.picture.width, rows - self.rows);
        }
        gl.onto(raw);
        let u = self.with(frame, &self.gas);
        u.f("uSecs", secs).f("uDeep", deep).f("uWide", WIDE).f("uSteps", (16.0 + 44.0 * frame.plenty.detail).round());
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::SCISSOR_TEST) };
        self.rows = rows;
    }

    /// What was looked at becomes one of the two times that are shown.
    fn even_out(&mut self, frame: &Frame, which: usize) {
        let (Some(raw), Some(clouds)) = (&self.raw, &self.clouds[which]) else { return };
        frame.gl.onto(clouds);
        self.with(frame, &self.even).picture("uGas", 1, Some(&raw.picture));
        frame.gl.draw(&self.square);
        self.looks[which] = self.look;
        self.rows = 0;
    }

    fn show_clouds(&self, frame: &Frame, u: &Uniforms) {
        let [was, next] = self.clouds.each_ref().map(|c| c.as_ref().map(|c| &c.picture));
        let since = self.looks.map(|l| frame.travel * DEEP_SHEET - l.deep);
        u.picture("uGas", 1, was)
            .picture("uNext", 2, next)
            .f("uBetween", self.clock.step().1)
            .v2("uSince", since[0], since[1])
            .f("uTaken", WIDE);
    }

    /// The stars, or the specks that go by.
    fn draw_stars(&self, frame: &Frame, near: bool, count: usize) {
        let u = self.with(frame, &self.star);
        self.show_clouds(frame, &u);
        u.table("uStars", 3, if near { self.specks } else { self.stars })
            .f("uSecs", frame.secs)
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

    /// In flight an eighth of the clouds is looked at in every picture.
    fn strain(&mut self, frame: &Frame) {
        let Some(h) = self.raw.as_ref().map(|c| c.picture.height) else { return };
        let step = self.clock.step().0 + 2.0;
        self.look = self.clock.ahead(step);
        self.rows = h * 7 / 16;
        self.look(frame, step, h * 9 / 16);
        self.rows = 0;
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
        self.show_clouds(frame, &self.with(frame, &self.sky));
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE);
        }
        self.draw_stars(frame, false, STARS);
        self.draw_stars(frame, true, SPECKS);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.gas, self.even, self.sky, self.star] {
            gl.drop_program(p);
        }
        for t in [self.block, self.stars, self.specks] {
            gl.drop_table(t);
        }
        for c in self.clouds.into_iter().chain([self.raw]).flatten() {
            gl.drop_canvas(c);
        }
        gl.drop_mesh(self.square);
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::dot;
    use super::*;

    /// Every step is one of time and way ahead, at rest and in flight, and
    /// none is left out.
    #[test]
    fn the_clouds_are_looked_at_in_time() {
        let mut clock = Clock::default();
        let (mut now, mut step) = (Look { secs: 100.0, deep: 0.0 }, None);
        clock.go(now);
        // Wherever their time starts, the first ones are of about then.
        assert_eq!(clock.step(), (0.0, 0.0));
        assert_eq!([0.0, 1.0, 2.0].map(|step| clock.ahead(step).secs), [100.0, 100.0 + STEP, 100.0 + 2.0 * STEP]);
        for frame in 0..900 {
            let speed = if (300..600).contains(&frame) { 0.4 } else { 0.0 };
            now = Look { secs: now.secs + 0.016 * CALM, deep: now.deep - speed };
            clock.go(now);
            let at = clock.step().0;
            assert!(step.is_none_or(|s| at == s || at == s + 1.0));
            step = Some(at);
            let next = clock.ahead(at + 2.0);
            assert!((0.0..=2.01 * STEP).contains(&(next.secs - now.secs)));
            assert!((now.deep - next.deep).abs() <= 2.01 * STEP_FLOWN);
            assert_eq!(next.deep < now.deep, speed > 0.0);
        }
    }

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
        assert!((STARS / 200..STARS / 20).contains(&bright), "{bright}");
    }

    #[test]
    fn the_lamp_stays_out_of_the_picture() {
        for room in [0.55, 1.55, 2.4] {
            let eye = Eye::new([0.0; 3], 0.0, -0.37, 0.87, room);
            let at = lamp(&eye);
            let across = dot(at, eye.right) / dot(at, eye.ahead) / eye.half.0;
            let up = dot(at, eye.up) / dot(at, eye.ahead) / eye.half.1;
            assert!(across.max(up) > 1.3, "{across} {up}");
        }
    }
}
