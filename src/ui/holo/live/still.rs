//! The part of a scene that stands still, lit once and for all: every point
//! of the picture is followed into the scene, many times over, and what light
//! comes back is added up on plates. That takes long, so it goes on a few
//! lines at a time. What moves is drawn over the plates afterwards.
//!
//! What things are made of is kept apart from the light on them, which is
//! gathered at half the size and smoothed before the two are put together.
//!
//! So that the scene is there soon it comes with quick plates, smaller and of
//! fewer rays, and the good ones take their place later, little by little.

use std::time::Instant;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::eye::Eye;
use super::sky::program;
use super::{Frame, Ready};

/// What every such scene is traced with.
const TRACE: &str = include_str!("trace.glsl");

/// What all the plates may take, in milliseconds. A slower card gets
/// smaller ones, of fewer rays.
const ALL_MS: f32 = 1800.0;
/// What the quick ones may take.
const QUICK_MS: f32 = 480.0;
/// With as little as there is, a card slower than this has no hope.
const HOPELESS_MS: f32 = 6000.0;
/// The smallest the plates get, a side, and the least part of the rays. The
/// second is for a card without hope.
const LEAST: Part = (0.40, 0.12);
const POOR: Part = (0.30, 0.06);
/// What goes on in one frame, before the scene shows and while it does.
const STEP_MS: f32 = 10.0;
const ASIDE_MS: f32 = 7.0;
/// How many pictures it takes the good plates to show through the quick.
const TURNS_IN: u32 = 36;

/// What a scene is traced from.
pub(super) struct Sketch {
    pub(super) source: &'static [&'static str],
    /// How far anything is seen, how often light is thrown on, and how
    /// bright one path that was may be.
    pub(super) most: f32,
    pub(super) turns: u32,
    pub(super) lump: f32,
    /// The rays each point gets, for the things and for each of the lights.
    pub(super) things: u32,
    pub(super) lights: &'static [u32],
    /// How much a difference in light counts as an edge.
    pub(super) keen: f32,
}

/// How large plates are, a side, and how many of the rays they get.
type Part = (f32, f32);

/// How much there can be of plates that would take `all` milliseconds, when
/// they may take `most`: first fewer rays, then a smaller picture as well.
fn part_for(all: f32, most: f32) -> Part {
    let part = (most / all).min(1.0);
    let side = part.powf(0.25).max(LEAST.0);
    (side, (part / (side * side)).clamp(LEAST.1, 1.0))
}

/// How far one set of plates has come.
struct Plates {
    /// The things: what they are made of, which way they face, what they
    /// glow with.
    things: Vec<Canvas>,
    lights: Vec<Canvas>,
    done: Vec<Canvas>,
    eye: Eye,
    /// The window they are for.
    full: (i32, i32),
    part: Part,
    /// 0 for the things, then a light each.
    layer: usize,
    turn: u32,
    line: i32,
}

pub(super) struct Still {
    sketch: &'static Sketch,
    /// For the things and for the lights.
    programs: [Program; 2],
    settle: Program,
    copy: Program,
    square: Mesh,
    shown: Option<Plates>,
    coming: Option<Plates>,
    /// Good plates on their way in over the ones that show, and how many
    /// pictures that has taken.
    turning: Option<(Plates, u32)>,
    /// How many of the layers were tried, and what all the plates take, in
    /// milliseconds.
    tried: usize,
    all: f32,
    /// Milliseconds for a line of the whole width, in each layer.
    line_ms: Vec<f32>,
    quick: Part,
    good: Part,
    /// What the quick ones took so far, in milliseconds.
    took: f32,
    hopeless: bool,
}

impl Still {
    pub(super) fn new(gl: &Gl, name: &str, sketch: &'static Sketch) -> Result<Self, String> {
        let told = format!("#define MOST {:.1}\n#define TURNS {}\n#define LUMP {:.2}\n", sketch.most, sketch.turns, sketch.lump);
        let full = include_str!("../full.vert");
        let traced = |first: &str| program(gl, name, &[full], &[&[first, &told, TRACE], sketch.source].concat());
        Ok(Self {
            sketch,
            programs: [traced("#define SURFACES\n")?, traced("")?],
            settle: program(gl, "settle", &[full], &[include_str!("settle.frag")])?,
            copy: program(gl, "copy", &[full], &[include_str!("copy.frag")])?,
            square: gl.grid(1)?,
            shown: None,
            coming: None,
            turning: None,
            tried: 0,
            all: 0.0,
            line_ms: vec![f32::MAX; 1 + sketch.lights.len()],
            quick: (1.0, 1.0),
            good: (1.0, 1.0),
            took: 0.0,
            hopeless: false,
        })
    }

    fn rays_of(&self, layer: usize, part: Part) -> u32 {
        let rays = if layer == 0 { self.sketch.things } else { self.sketch.lights[layer - 1] };
        ((rays as f32 * part.1).round() as u32).max(2)
    }

    fn start(&self, frame: &Frame, part: Part) -> Result<Plates, String> {
        let gl = frame.gl;
        let size = |side: i32| ((side as f32 * part.0) as i32).max(8);
        let (w, h) = (size(frame.full.0), size(frame.full.1));
        let clean = |count: usize, w: i32, h: i32| {
            (0..count).map(|_| gl.deep_canvas(w, h).inspect(|c| gl.onto(c))).collect::<Result<Vec<_>, _>>()
        };
        Ok(Plates {
            things: clean(3, w, h)?,
            lights: clean(self.sketch.lights.len(), (w / 2).max(4), (h / 2).max(4))?,
            done: Vec::new(),
            eye: frame.eye,
            full: frame.full,
            part,
            layer: 0,
            turn: 0,
            line: 0,
        })
    }

    /// Follow one ray for each point of some lines.
    fn trace(&self, gl: &Gl, block: Table, plates: &Plates, lines: i32) {
        let canvas = if plates.layer == 0 { &plates.things[0] } else { &plates.lights[plates.layer - 1] };
        let (w, h) = (canvas.picture.width as f32, canvas.picture.height as f32);
        if plates.layer == 0 {
            gl.over_all(&plates.things);
        } else {
            gl.over(canvas);
        }
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE);
        }
        let u = gl.use_program(&self.programs[plates.layer.min(1)]);
        plates.eye.show(&u, false);
        u.v4("uPart", [0.0, plates.line as f32 / h, 1.0, lines as f32 / h])
            .table("uBlock", 0, block)
            .v2("uSize", w, h)
            .i("uLayer", plates.layer as i32 - 1)
            .i("uTurn", plates.turn as i32)
            .f("uShare", 1.0 / self.rays_of(plates.layer, plates.part) as f32);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
    }

    /// Smooth the lights and put them on the things, which are done with
    /// then.
    fn settle(&self, gl: &Gl, plates: &mut Plates) -> Result<(), String> {
        let small = plates.lights.first().map(|c| (c.picture.width, c.picture.height)).unwrap_or((4, 4));
        let mut other = gl.deep_canvas(small.0, small.1)?;
        let size = plates.things[0].picture;
        for (n, mut light) in std::mem::take(&mut plates.lights).into_iter().enumerate() {
            let pass = |from: &Canvas, onto: &Canvas, step: i32| {
                gl.over(onto);
                let u = gl.use_program(&self.settle);
                u.v4("uPart", [0.0, 0.0, 1.0, 1.0])
                    .picture("uLight", 0, Some(&from.picture))
                    .picture("uBase", 1, Some(&plates.things[0].picture))
                    .picture("uFaces", 2, Some(&plates.things[1].picture))
                    .picture("uGlow", 3, Some(&plates.things[2].picture))
                    .v2("uDot", 1.0 / small.0 as f32, 1.0 / small.1 as f32)
                    .f("uKeen", self.sketch.keen)
                    .i("uFirst", [1, 0, 2][n.min(2)])
                    .i("uStep", step);
                gl.draw(&self.square);
            };
            for step in [1, 2, 4] {
                pass(&light, &other, step);
                std::mem::swap(&mut light, &mut other);
            }
            let done = gl.deep_canvas(size.width, size.height)?;
            pass(&light, &done, 0);
            plates.done.push(done);
            gl.drop_canvas(light);
        }
        gl.drop_canvas(other);
        for canvas in plates.things.drain(..) {
            gl.drop_canvas(canvas);
        }
        Ok(())
    }

    /// See how fast the card is at `layer`, and after the last settle how
    /// much there will be.
    fn try_card(&mut self, frame: &Frame, block: Table, layer: usize) -> Result<(), String> {
        const LINES: i32 = 6;
        let gl = frame.gl;
        let mut plates = self.start(frame, (1.0, 1.0))?;
        plates.layer = layer;
        let high = if layer == 0 { &plates.things[0] } else { &plates.lights[layer - 1] }.picture.height;
        plates.line = high / 3;
        let mut best = f32::MAX;
        // A card that was idle has to wake up, and the driver to finish.
        for n in 0..6 {
            // SAFETY: plain calls on the current context.
            unsafe { gl.raw.finish() };
            let from = Instant::now();
            self.trace(gl, block, &plates, LINES);
            // SAFETY: as above.
            unsafe { gl.raw.finish() };
            best = best.min(from.elapsed().as_secs_f32() * 1000.0 / LINES as f32);
            if n > 0 && best * LINES as f32 > 40.0 {
                break;
            }
        }
        self.line_ms[layer] = best;
        self.all += best * self.rays_of(layer, (1.0, 1.0)) as f32 * high as f32;
        plates.close(gl);
        if layer + 1 < self.line_ms.len() {
            return Ok(());
        }
        let all = self.all;
        (self.quick, self.good) = (part_for(all, QUICK_MS), part_for(all, ALL_MS));
        let least = all * self.quick.0 * self.quick.0 * self.quick.1;
        self.hopeless = least > HOPELESS_MS;
        if least > ALL_MS * 0.5 {
            // The good ones would take a minute, or be no better.
            self.good = self.quick;
        }
        if self.hopeless {
            (self.quick, self.good) = (POOR, POOR);
        }
        tracing::debug!(target: "hylki::holo", "the plates take {all:.0} ms: {:?}, then {:?}", self.quick, self.good);
        Ok(())
    }

    /// Go on for about `ms`. Whether the plates that show are the ones for
    /// this window.
    fn go_on(&mut self, frame: &Frame, block: Table, ms: f32) -> Result<bool, String> {
        let gl = frame.gl;
        let there = self.shown.as_ref().filter(|p| p.full == frame.full).map(|p| p.part);
        if there == Some(self.good) {
            if let Some(old) = self.coming.take() {
                old.close(gl);
            }
            return Ok(true);
        }
        let part = if there.is_some() { self.good } else { self.quick };
        if self.coming.as_ref().is_none_or(|p| (p.full, p.part) != (frame.full, part)) {
            let new = self.start(frame, part)?;
            if let Some(old) = self.coming.replace(new) {
                old.close(gl);
            }
        }
        let Some(mut plates) = self.coming.take() else { return Ok(there.is_some()) };
        let layers = self.line_ms.len();
        let mut left = ms;
        while left > 0.0 && plates.layer < layers {
            let high = if plates.layer == 0 { &plates.things[0] } else { &plates.lights[plates.layer - 1] }.picture.height;
            let each = (self.line_ms[plates.layer] * plates.part.0).max(1e-4);
            let lines = ((left / each) as i32).clamp(1, high - plates.line);
            self.trace(gl, block, &plates, lines);
            left -= lines as f32 * each;
            plates.line += lines;
            if plates.line == high {
                (plates.line, plates.turn) = (0, plates.turn + 1);
            }
            if plates.turn == self.rays_of(plates.layer, plates.part) {
                (plates.turn, plates.layer) = (0, plates.layer + 1);
            }
        }
        if plates.layer < layers {
            self.coming = Some(plates);
            return Ok(there.is_some());
        }
        self.settle(gl, &mut plates)?;
        if there.is_some() {
            self.lay_out(gl, &plates)?;
            self.turning = Some((plates, 0));
            return Ok(true);
        }
        if let Some(old) = self.shown.replace(plates) {
            old.close(gl);
        }
        Ok(true)
    }

    fn copy(&self, gl: &Gl, from: &Canvas, onto: &Canvas) {
        gl.over(onto);
        gl.use_program(&self.copy).v4("uPart", [0.0, 0.0, 1.0, 1.0]).picture("uFrom", 0, Some(&from.picture));
        gl.draw(&self.square);
    }

    /// The plates that show at the size of `new`, to be drawn over.
    fn lay_out(&mut self, gl: &Gl, new: &Plates) -> Result<(), String> {
        let Some(mut shown) = self.shown.take() else { return Ok(()) };
        for (n, to) in new.done.iter().enumerate() {
            let large = gl.deep_canvas(to.picture.width, to.picture.height)?;
            self.copy(gl, &shown.done[n], &large);
            gl.drop_canvas(std::mem::replace(&mut shown.done[n], large));
        }
        self.shown = Some(shown);
        Ok(())
    }

    /// Let the good plates through a little more. Whether any are coming in.
    fn turn_in(&mut self, frame: &Frame) -> bool {
        let gl = frame.gl;
        let Some((new, mut turn)) = self.turning.take() else { return false };
        if new.full != frame.full {
            new.close(gl);
            return false;
        }
        turn += 1;
        if let Some(shown) = self.shown.as_ref().filter(|_| turn < TURNS_IN) {
            // Each time that part of what is left, so all in even steps.
            let part = 1.0 / (TURNS_IN + 1 - turn) as f32;
            // SAFETY: plain state on the current context.
            unsafe {
                gl.raw.enable(glow::BLEND);
                gl.raw.blend_color(0.0, 0.0, 0.0, part);
                gl.raw.blend_func(glow::CONSTANT_ALPHA, glow::ONE_MINUS_CONSTANT_ALPHA);
            }
            for (from, onto) in new.done.iter().zip(&shown.done) {
                self.copy(gl, from, onto);
            }
            // SAFETY: as above.
            unsafe { gl.raw.disable(glow::BLEND) };
            self.turning = Some((new, turn));
        } else if let Some(old) = self.shown.replace(new) {
            old.close(gl);
        }
        true
    }

    pub(super) fn ready(&mut self, frame: &Frame, block: Table) -> Result<Ready, String> {
        if self.tried < self.line_ms.len() {
            self.tried += 1;
            self.try_card(frame, block, self.tried - 1)?;
            return Ok(Ready::More);
        }
        let enough = if self.hopeless { Ready::Hopeless } else { Ready::Done };
        if self.shown.as_ref().is_some_and(|p| p.full == frame.full) {
            return Ok(enough);
        }
        // SAFETY: plain calls on the current context.
        unsafe { frame.gl.raw.finish() };
        let from = Instant::now();
        let done = self.go_on(frame, block, STEP_MS)?;
        // SAFETY: as above.
        unsafe { frame.gl.raw.finish() };
        let ms = from.elapsed().as_secs_f32() * 1000.0;
        self.took += ms;
        // A card at work is much faster than one that was just woken.
        if !done {
            let off = (ms / STEP_MS).clamp(0.4, 2.0).sqrt();
            self.line_ms.iter_mut().for_each(|line| *line *= off);
        }
        if done && self.good != self.quick {
            let all = self.took / (self.quick.0 * self.quick.0 * self.quick.1);
            self.good = part_for(all, ALL_MS);
            tracing::debug!(target: "hylki::holo", "the quick plates took {:.0} ms, the good ones are {:?}", self.took, self.good);
        }
        Ok(if done { enough } else { Ready::More })
    }

    /// The work that goes with a picture: the good plates after the quick,
    /// and all of them again once the window has another size.
    pub(super) fn aside(&mut self, frame: &Frame, block: Table) -> Result<(), String> {
        // SAFETY: plain state on the current context.
        unsafe { frame.gl.raw.disable(glow::DEPTH_TEST) };
        if self.turn_in(frame) {
            return Ok(());
        }
        self.go_on(frame, block, ASIDE_MS).map(|_| ())
    }

    pub(super) fn busy(&self) -> bool {
        self.coming.is_some() || self.turning.is_some()
    }

    /// Hand the plates to a program, from unit `from` on: the first has the
    /// way to things with it, the second where there are none, the third the
    /// scene's mark.
    pub(super) fn show(&self, u: &Uniforms, from: u32, eye: &Eye) {
        const NAMES: [&str; 4] = ["uPlateA", "uPlateB", "uPlateC", "uPlateD"];
        let Some(plates) = &self.shown else { return };
        for (n, canvas) in plates.done.iter().enumerate() {
            u.picture(NAMES[n], from + n as u32, Some(&canvas.picture));
        }
        // Until there are new ones the old are laid where they belong.
        u.v2("uFit", eye.half.0 / plates.eye.half.0, eye.half.1 / plates.eye.half.1);
    }

    pub(super) fn close(self, gl: &Gl) {
        for program in self.programs.into_iter().chain([self.settle, self.copy]) {
            gl.drop_program(program);
        }
        gl.drop_mesh(self.square);
        for plates in [self.shown, self.coming, self.turning.map(|t| t.0)].into_iter().flatten() {
            plates.close(gl);
        }
    }
}

impl Plates {
    fn close(self, gl: &Gl) {
        for canvas in self.things.into_iter().chain(self.lights).chain(self.done) {
            gl.drop_canvas(canvas);
        }
    }
}
