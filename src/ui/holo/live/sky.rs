//! The clouds: marched through ray by ray, a strip of the sky at a time, on
//! a map of the whole of it. Two whole maps are on the card, one blending
//! into the other, while the next is being drawn.

use std::time::Instant;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::clouds::SIDE;
use super::shape::V3;
use super::{Frame, Ready};

/// What the sky of a place is like.
#[derive(Clone, Copy)]
pub(super) struct Air {
    /// Toward the sun.
    pub(super) sun: V3,
    /// How far the map goes to either side and up, in radians.
    pub(super) span: (f32, f32),
    pub(super) size: (i32, i32),
    /// What a strip of the map is drawn with, and how long a whole one takes
    /// while the picture moves, in seconds.
    pub(super) march: &'static [&'static str],
    pub(super) lasts: f32,
    /// How much of the light the eye lets in.
    pub(super) exposure: f32,
}

pub(super) struct Sky {
    air: Air,
    block: Table,
    march: Program,
    pub(super) square: Mesh,
    maps: [Canvas; 3],
    /// How much of the third is drawn, and how many are done.
    drawn: f32,
    done: u32,
    /// The moment the third is of: all its strips show the same one.
    secs: f32,
    /// When the last strip was drawn.
    last: Option<f32>,
    /// Whether the card's speed is known, and too low for more than one
    /// map.
    tried: bool,
    hopeless: bool,
}

pub(super) const COMMON: &str = include_str!("common.glsl");

/// What a whole map may take, in milliseconds: a slower card gets smaller
/// ones.
const MAP_MS: f32 = 70.0;
/// The narrowest strip that is worth its while, and the widest that goes with
/// a picture.
const NARROWEST: f32 = 1.0 / 60.0;
const WIDEST: f32 = 1.0 / 30.0;
/// The smallest they get, a side.
const LEAST: f32 = 0.28;
/// A card this slow draws one map and leaves it at that.
const HOPELESS_MS: f32 = 1500.0;

pub(super) fn program(gl: &Gl, name: &str, vertex: &[&str], fragment: &[&str]) -> Result<Program, String> {
    gl.program(&vertex.concat(), &fragment.concat()).map_err(|e| format!("{name}: {e}"))
}

impl Sky {
    pub(super) fn new(gl: &Gl, air: Air, block: &[u8]) -> Result<Self, String> {
        let canvas = || gl.canvas(air.size.0, air.size.1, 0);
        Ok(Self {
            air,
            block: gl.block(SIDE as i32, block)?,
            march: program(gl, "clouds", &[include_str!("../full.vert")], air.march)?,
            square: gl.grid(1)?,
            maps: [canvas()?, canvas()?, canvas()?],
            drawn: 0.0,
            done: 0,
            secs: 0.0,
            last: None,
            tried: false,
            hopeless: false,
        })
    }

    /// Get the next part of the sky ready.
    pub(super) fn ready(&mut self, gl: &Gl, secs: f32) -> Result<Ready, String> {
        if self.try_card(gl, secs)? {
            return Ok(Ready::More);
        }
        if !self.full() {
            self.work(gl, secs, 0.12);
            return Ok(Ready::More);
        }
        Ok(if self.hopeless { Ready::Hopeless } else { Ready::Done })
    }

    /// Whether there is a sky to show.
    fn full(&self) -> bool {
        self.done >= if self.hopeless { 1 } else { 2 }
    }

    /// See how fast the card is, and fit the maps to that. Whether that was
    /// still to be done.
    fn try_card(&mut self, gl: &Gl, secs: f32) -> Result<bool, String> {
        if std::mem::replace(&mut self.tried, true) {
            return Ok(false);
        }
        let mut best = f32::MAX;
        // A card that was idle has to wake up first, and the driver to
        // finish the program.
        for _ in 0..4 {
            // SAFETY: plain calls on the current context.
            unsafe { gl.raw.finish() };
            let from = Instant::now();
            const PART: f32 = 0.01;
            self.drawn = 0.45;
            self.work(gl, secs, PART);
            // SAFETY: as above.
            unsafe { gl.raw.finish() };
            best = best.min(from.elapsed().as_secs_f32() * 1000.0 / PART);
            if best < MAP_MS || best > 10.0 * HOPELESS_MS {
                break;
            }
        }
        self.drawn = 0.0;
        self.hopeless = best > HOPELESS_MS && !super::is_able();
        if best > MAP_MS {
            let by = (MAP_MS / best).sqrt().max(LEAST);
            let size = |side: i32| (side as f32 * by) as i32;
            for map in &mut self.maps {
                let new = gl.canvas(size(self.air.size.0), size(self.air.size.1), 0)?;
                gl.drop_canvas(std::mem::replace(map, new));
            }
        }
        tracing::debug!(target: "hylki::holo", "a map of the clouds takes {best:.0} ms");
        Ok(true)
    }

    /// Draw on at the next map, `part` of it.
    fn work(&mut self, gl: &Gl, secs: f32, part: f32) {
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.disable(glow::BLEND);
        }
        if self.drawn == 0.0 {
            self.secs = secs;
        }
        gl.over(&self.maps[2]);
        let to = (self.drawn + part).min(1.0);
        let u = gl.use_program(&self.march);
        u.v4("uPart", [self.drawn, 0.0, to - self.drawn, 1.0]).f("uSecs", self.secs);
        u.table("uBlock", 0, self.block)
            .v3("uSun", self.air.sun)
            .v2("uSpan", self.air.span.0, self.air.span.1)
            .f("uTurn", self.done as f32);
        gl.draw(&self.square);
        self.drawn = to;
        if to >= 1.0 {
            self.maps.rotate_left(1);
            (self.drawn, self.done) = (0.0, self.done + 1);
        }
    }

    /// The strip that goes with a picture, once enough time has gone by for
    /// one.
    pub(super) fn go_on(&mut self, frame: &Frame) {
        let part = (frame.secs - *self.last.get_or_insert(frame.secs)) / self.air.lasts;
        // One ray takes the card as long as a hundred side by side.
        if !self.hopeless && !(0.0..NARROWEST).contains(&part) {
            self.last = Some(frame.secs);
            self.work(frame.gl, frame.secs, part.clamp(NARROWEST, WIDEST));
        }
    }

    /// What the shaders of a place need of the sky. The place's own pictures
    /// begin at unit 3.
    pub(super) fn show(&self, u: &Uniforms, secs: f32) {
        u.table("uBlock", 0, self.block)
            .picture("uCloudsWas", 1, Some(&self.maps[0].picture))
            .picture("uCloudsNow", 2, Some(&self.maps[1].picture))
            .f("uCloudsMix", if self.hopeless { 1.0 } else { self.drawn })
            .v2("uSpan", self.air.span.0, self.air.span.1)
            .v3("uSun", self.air.sun)
            .f("uExposure", self.air.exposure)
            .f("uSecs", secs);
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_table(self.block);
        gl.drop_program(self.march);
        gl.drop_mesh(self.square);
        for map in self.maps {
            gl.drop_canvas(map);
        }
    }
}
