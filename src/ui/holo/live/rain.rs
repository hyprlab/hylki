//! A rainy day behind glass: ranges in the mist, out of focus, and on the
//! pane before them the drops, each with the whole view in it upside down.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::drops::{Pane, MOST};
use super::eye::Eye;
use super::shape::{faces, ridged, rough, Shape, PARTS};
use super::sky::program;
use super::{Frame, Plenty, Ready, Set};

const OVER: &str = include_str!("over.glsl");
const DAY: &str = include_str!("rain.glsl");

/// How many drops a row of their table holds.
const ROW: usize = 1024;
/// How many lines the view behind the glass has; it is out of focus anyway.
const FAR_LINES: i32 = 540;
const SOFT_LINES: i32 = 270;
/// How long one view of it does, in seconds, where there is to be less of
/// everything. The mist hardly moves, but the ranges are the most to draw.
const FAR_LASTS: f32 = 0.08;
/// A pane this new, in seconds, was not seen yet.
const NEW: f32 = 0.3;

pub(super) struct Built {
    ranges: Shape,
    pane: Pane,
    block: Vec<u8>,
}

/// The ranges, one behind the other, each higher than the one before it.
fn ranges() -> Shape {
    let mut all = Shape::default();
    let rows = [
        // How far off, how high at the sides and in the middle, how steep.
        (780.0, 190.0, 6.0, 300.0),
        (1500.0, 460.0, 60.0, 560.0),
        (2700.0, 980.0, 230.0, 980.0),
        (4700.0, 1800.0, 700.0, 1700.0),
        (8200.0, 3000.0, 2100.0, 2900.0),
    ];
    for (n, (far, sides, middle, deep)) in rows.into_iter().enumerate() {
        let seed = 11 + 17 * n as u32;
        let wide = far * 1.55;
        let rise = move |x: f32, y: f32| {
            // The valley winds, so no two ranges part at the same place.
            let off = (x / far + 0.16 * (n as f32 * 2.1).sin()).abs();
            let high = middle + (sides - middle) * (off * 1.5).min(1.2).powf(1.3);
            let v = (y - far) / deep;
            let crests = ridged(x / (deep * 0.62), y / (deep * 0.62), seed, 7);
            let trees = if n < 2 { 9.0 * rough(x / 7.0, y / 7.0, seed + 5, 3, 0.6) } else { 0.0 };
            high * (1.0 - v * v) * (0.42 + 0.95 * crests) + trees - 0.05 * far
        };
        let sheet = Shape::sheet(420, 60, |s, t| {
            let (x, y) = ((s * 2.0 - 1.0) * wide, far + (t * 1.7 - 1.0) * deep);
            ([x, y, rise(x, y)], faces(rise, x, y, deep * 0.01), [n as f32, 0.0, 0.0, 0.0])
        });
        all.put(&sheet, [0.0; 3], 0.0, 1.0);
    }
    all
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let pane = s.spawn(Pane::new);
            Self { ranges: ranges(), pane: pane.join().expect("the pane"), block: block.join().expect("the block") }
        })
    }
}

pub(super) struct Rain {
    block: Table,
    ranges: Mesh,
    square: Mesh,
    dome: Program,
    range: Program,
    blur: Program,
    drop: Program,
    track: Program,
    thread: Program,
    glass: Program,
    pane: Pane,
    /// Two fours a drop, and the rows of the table made of them.
    fours: [Vec<[f32; 4]>; 2],
    rows: Vec<f32>,
    table: Table,
    /// The view, and the same out of focus, with one to blur it by way of.
    far: Option<Canvas>,
    soft: [Option<Canvas>; 2],
    /// The water on the glass, and where drops have wiped it.
    water: Option<Canvas>,
    tracks: Option<Canvas>,
    secs: Option<f32>,
    /// When it first was.
    since: Option<f32>,
    /// How much of everything there is.
    detail: f32,
    /// When the view was last drawn, and at which size.
    looked: Option<(f32, (i32, i32))>,
}

impl Rain {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let over = |name, vertex: &str, fragment: &str| program(gl, name, &[vertex], &[OVER, DAY, fragment]);
        let (sees, full, lies) = (include_str!("sky.vert"), include_str!("../full.vert"), include_str!("drop.vert"));
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            ranges: gl.large_mesh(&built.ranges.points, &built.ranges.order, &PARTS)?,
            square: gl.grid(1)?,
            dome: over("rain sky", sees, include_str!("rain.sky.frag"))?,
            range: program(gl, "ranges", &[include_str!("solid.vert")], &[OVER, DAY, include_str!("rain.range.frag")])?,
            blur: program(gl, "blur", &[full], &[include_str!("blur.frag")])?,
            drop: program(gl, "drop", &[lies], &[include_str!("drop.frag")])?,
            track: program(gl, "track", &[lies], &[include_str!("track.frag")])?,
            thread: program(gl, "thread", &[include_str!("thread.vert")], &[include_str!("thread.frag")])?,
            glass: over("glass", sees, include_str!("glass.frag"))?,
            pane: built.pane.clone(),
            fours: [Vec::new(), Vec::new()],
            rows: Vec::new(),
            table: gl.table(ROW as i32, (2 * MOST / ROW) as i32, &vec![0.0; 8 * MOST], Kept::Fours)?,
            far: None,
            soft: [None, None],
            water: None,
            tracks: None,
            secs: None,
            since: None,
            detail: 1.0,
            looked: None,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32)) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        u.table("uBlock", 0, self.block).f("uSecs", frame.secs).f("uExposure", 1.0).v2("uSize", size.0 as f32, size.1 as f32);
        u
    }

    /// The view as it is, and out of focus.
    fn look_out(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        let sparing = frame.plenty.detail < 1.0;
        if sparing && self.looked.is_some_and(|(at, size)| size == frame.size && (0.0..FAR_LASTS).contains(&(frame.secs - at))) {
            return Ok(());
        }
        self.looked = Some((frame.secs, frame.size));
        let wide = |lines: i32| ((lines * frame.size.0 / frame.size.1).max(8), lines);
        let (sharp, soft) = (wide(FAR_LINES.min(frame.size.1)), wide(SOFT_LINES.min(frame.size.1)));
        super::fit(gl, &mut self.far, sharp.0, sharp.1, 4)?;
        for canvas in &mut self.soft {
            super::fit(gl, canvas, soft.0, soft.1, 0)?;
        }
        let (Some(far), [Some(one), Some(other)]) = (&self.far, &self.soft) else { return Ok(()) };
        gl.onto(far);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.dome, sharp);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.with(frame, &self.range, sharp);
        gl.draw(&self.ranges);
        gl.settle(far);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let pass = |from: &Canvas, onto: &Canvas, way: (f32, f32)| {
            gl.over(onto);
            let u = gl.use_program(&self.blur);
            let by = 1.0 / from.picture.height as f32;
            let room = from.picture.height as f32 / from.picture.width as f32;
            u.v4("uPart", [0.0, 0.0, 1.0, 1.0]).picture("uFrom", 0, Some(&from.picture)).v2("uWay", way.0 * by * room, way.1 * by);
            gl.draw(&self.square);
        };
        pass(far, one, (2.2, 0.0));
        pass(one, other, (0.0, 1.1));
        pass(other, one, (0.7, 0.0));
        pass(one, other, (0.0, 0.7));
        Ok(())
    }

    /// The water on the glass.
    fn wet(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        let (w, h) = frame.size;
        let gone = self.secs.map_or(0.0, |was| (frame.secs - was).clamp(0.0, 0.2));
        self.secs = Some(frame.secs);
        let since = *self.since.get_or_insert(frame.secs);
        if std::mem::replace(&mut self.detail, frame.plenty.detail) != frame.plenty.detail {
            self.pane.hold(self.detail, frame.secs - since < NEW);
        }
        self.pane.go_on(gone);
        let [first, second] = &mut self.fours;
        let [running, drops, all] = self.pane.fours(first, second);
        // A row of the one, then the same row of the other.
        self.rows.clear();
        for (a, b) in first.chunks(ROW).zip(second.chunks(ROW)) {
            for part in [a, b] {
                self.rows.extend(part.iter().flatten());
                self.rows.resize(self.rows.len().next_multiple_of(4 * ROW), 0.0);
            }
        }
        if all > 0 {
            gl.change_table(self.table, ROW as i32, (self.rows.len() / (4 * ROW)) as i32, &self.rows);
        }
        let deep = |canvas: &mut Option<Canvas>, w: i32, h: i32| -> Result<(), String> {
            if canvas.as_ref().is_none_or(|c| (c.picture.width, c.picture.height) != (w, h)) {
                let new = gl.deep_canvas(w, h)?;
                gl.onto(&new);
                if let Some(old) = canvas.replace(new) {
                    gl.drop_canvas(old);
                }
            }
            Ok(())
        };
        deep(&mut self.water, w, h)?;
        deep(&mut self.tracks, (w / 3).max(4), (h / 3).max(4))?;
        let (Some(water), Some(tracks)) = (&self.water, &self.tracks) else { return Ok(()) };
        let draw = |program: &Program, count: i32, fades: f32| {
            let u = gl.use_program(program);
            u.table("uDrops", 0, self.table).f("uRoom", w as f32 / h as f32).f("uLine", 1.0 / h as f32).f("uFades", fades);
            gl.draw_many(&self.square, count);
        };
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.enable(glow::BLEND);
            // What was wiped mists over again.
            gl.over(tracks);
            gl.raw.blend_func(glow::ZERO, glow::ONE_MINUS_SRC_ALPHA);
        }
        draw(&self.track, 1, 1.0 - (-gone / 7.0).exp());
        // SAFETY: as above.
        unsafe { gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA) };
        if running > 0 {
            draw(&self.track, running, 0.0);
        }
        gl.onto(water);
        // SAFETY: as above.
        unsafe { gl.raw.blend_func(glow::ONE, glow::ONE) };
        draw(&self.drop, drops, 0.0);
        if all > drops {
            // SAFETY: as above.
            unsafe { gl.raw.blend_equation(glow::MAX) };
            let u = gl.use_program(&self.thread);
            u.table("uDrops", 0, self.table).f("uRoom", w as f32 / h as f32).f("uLine", 1.0 / h as f32).f("uFirst", drops as f32);
            gl.draw_many(&self.square, all - drops);
        }
        // SAFETY: as above.
        unsafe {
            gl.raw.blend_equation(glow::FUNC_ADD);
            gl.raw.disable(glow::BLEND);
        }
        Ok(())
    }
}

impl Set for Rain {
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.0, 0.0, 95.0], 0.0, 0.085, 34.0_f32.to_radians(), room)
    }

    fn samples(&self, plenty: &Plenty) -> i32 {
        // The picture is one pane, with no edge in it to smooth.
        if plenty.detail < 1.0 { 0 } else { plenty.samples() }
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        self.look_out(frame)?;
        self.wet(frame)?;
        let gl = frame.gl;
        gl.over(picture);
        let u = self.with(frame, &self.glass, frame.size);
        u.picture("uPlateA", 1, self.far.as_ref().map(|c| &c.picture))
            .picture("uPlateB", 2, self.soft[1].as_ref().map(|c| &c.picture))
            .picture("uPlateC", 3, self.water.as_ref().map(|c| &c.picture))
            .picture("uPlateD", 4, self.tracks.as_ref().map(|c| &c.picture));
        gl.draw(&self.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.dome, self.range, self.blur, self.drop, self.track, self.thread, self.glass] {
            gl.drop_program(p);
        }
        gl.drop_mesh(self.ranges);
        gl.drop_mesh(self.square);
        gl.drop_table(self.block);
        gl.drop_table(self.table);
        for c in self.soft.into_iter().chain([self.far, self.water, self.tracks]).flatten() {
            gl.drop_canvas(c);
        }
    }
}
