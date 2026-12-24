//! The places that are scenes: built of meshes, lit and moved on the card
//! anew for every picture, and seen by an eye that really walks through
//! them. x goes to the right, y into the depth and z up, in meters.

mod clouds;
mod eye;
mod lagoon;
mod meadow;
mod plants;
mod shape;
mod sky;

use std::time::Instant;

use glow::HasContext;

use super::gl::{Canvas, Gl, Uniforms};
use eye::Eye;

/// What a scene is built of, put together off the main thread.
pub(super) struct Built(Parts);

enum Parts {
    Meadow(meadow::Built),
    Lagoon(lagoon::Built),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Site {
    Meadow,
    Lagoon,
}

impl Site {
    /// Takes a while.
    pub(super) fn build(self) -> Built {
        Built(match self {
            Site::Meadow => Parts::Meadow(meadow::Built::new()),
            Site::Lagoon => Parts::Lagoon(lagoon::Built::new()),
        })
    }
}

/// What a picture is taken for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moment {
    /// The window's own pixels.
    pub(super) size: (i32, i32),
    /// Where the room's clock stands, 0 to 1 a round.
    pub(super) time: f32,
    /// How many messages have been walked past.
    pub(super) travel: f32,
}

/// How long one round of the room's clock is, in seconds.
pub(super) const ROUND: f32 = 600.0;

/// How much of everything there is, so that a slow card keeps up.
#[derive(Clone, Copy, Debug)]
struct Plenty {
    /// Of the window's pixels a side.
    scale: f32,
    /// Of the grass, the reef and the leaves.
    detail: f32,
}

/// The least there is of everything.
const LEAST: Plenty = Plenty { scale: 0.5, detail: 0.22 };

/// What a card that is no card at all has to make do with.
const POOR: Plenty = Plenty { scale: 0.4, detail: 0.12 };

/// What a picture may take, in milliseconds.
const BUDGET: f32 = 7.0;
/// A card slower than this, with as little as there is, gets a picture that
/// stands still.
const TOO_SLOW: f32 = 45.0;
/// How often it is tried how long a picture takes. A card that was idle has
/// to wake up first.
const TRIES: u32 = 5;
/// The tallest a picture is drawn; past that it is drawn out.
const TALLEST: f32 = 1440.0;

enum Set {
    Meadow(meadow::Meadow),
    Lagoon(lagoon::Lagoon),
}

/// A scene on the card.
pub(super) struct World {
    set: Set,
    picture: Option<Canvas>,
    plenty: Plenty,
    tries: u32,
    best: f32,
    still: bool,
    /// The scene's own clock, which does not start over with the room's.
    secs: f32,
    /// What the picture there is was taken for, and when.
    taken: Option<(Moment, Instant)>,
}

/// What every part of a picture is drawn with.
struct Frame<'a> {
    gl: &'a Gl,
    eye: Eye,
    secs: f32,
    plenty: Plenty,
    size: (i32, i32),
}

impl World {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let set = match &built.0 {
            Parts::Meadow(b) => Set::Meadow(meadow::Meadow::new(gl, b)?),
            Parts::Lagoon(b) => Set::Lagoon(lagoon::Lagoon::new(gl, b)?),
        };
        Ok(Self {
            set,
            picture: None,
            plenty: Plenty { scale: 1.0, detail: 1.0 },
            tries: 0,
            best: f32::MAX,
            still: false,
            // Not from nothing, or the first clouds are all noise's zero.
            secs: 60.0,
            taken: None,
        })
    }

    /// Get the next part ready: the clouds, then how long it all takes.
    /// Whether that was the last.
    pub(super) fn ready_next(&mut self, gl: &Gl, moment: Moment) -> Result<bool, String> {
        let secs = self.secs;
        let sky = match &mut self.set {
            Set::Meadow(m) => m.sky(),
            Set::Lagoon(l) => l.sky(),
        };
        if sky.try_card(gl, secs)? {
            return Ok(false);
        }
        if !sky.full() {
            sky.work(gl, secs, 0.12);
            return Ok(false);
        }
        if sky.hopeless && self.tries < TRIES {
            tracing::info!(target: "hylki::holo", "the card is too slow for more than a still picture");
            (self.tries, self.still, self.plenty) = (TRIES, true, POOR);
        }
        if self.tries == TRIES {
            return Ok(true);
        }
        // SAFETY: plain calls on the current context.
        unsafe { gl.raw.finish() };
        let from = Instant::now();
        self.paint(gl, moment)?;
        // SAFETY: as above.
        unsafe { gl.raw.finish() };
        let ms = from.elapsed().as_secs_f32() * 1000.0;
        self.best = self.best.min(ms);
        self.tries += 1;
        // The first ones also stand for what the driver puts off.
        let settled = self.best < BUDGET || self.tries == TRIES;
        if settled && self.best > BUDGET {
            let over = BUDGET / self.best;
            self.plenty = Plenty { scale: over.sqrt().clamp(LEAST.scale, 1.0), detail: over.clamp(LEAST.detail, 1.0) };
            self.still = self.best * self.plenty.scale * self.plenty.scale > TOO_SLOW;
        }
        if settled {
            self.tries = TRIES;
            tracing::info!(target: "hylki::holo", "a picture takes {:.1} ms: {:?}{}", self.best, self.plenty, if self.still { ", standing still" } else { "" });
        }
        self.taken = None;
        Ok(settled)
    }

    /// Take the picture for `moment`, unless the one there is still does.
    pub(super) fn take(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        if let Some((last, at)) = self.taken {
            let gone = at.elapsed().as_millis();
            let same = last.size == moment.size;
            // Walking has every frame a quick card can give; the wind and
            // the waves do with fewer.
            let walking = last.travel != moment.travel;
            let rest = if walking && self.best < BUDGET { 0 } else { 26 };
            if same && (self.still || last == moment || gone < rest) {
                return Ok(());
            }
            self.secs += (moment.time - last.time).rem_euclid(1.0) * ROUND;
        }
        self.paint(gl, moment)?;
        self.taken = Some((moment, Instant::now()));
        Ok(())
    }

    fn paint(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        let (w, h) = (moment.size.0 as f32, moment.size.1 as f32);
        let scale = self.plenty.scale * (TALLEST / h).min(1.0);
        let size = (((w * scale) as i32).max(8), ((h * scale) as i32).max(8));
        fit(gl, &mut self.picture, size.0, size.1, 4)?;
        let Some(picture) = &self.picture else { return Ok(()) };
        let room = w / h;
        let (secs, travel) = (self.secs, moment.travel);
        let eye = match &self.set {
            Set::Meadow(_) => meadow::eye(secs, travel, room),
            Set::Lagoon(_) => lagoon::eye(secs, travel, room),
        };
        let frame = Frame { gl, eye, secs, plenty: self.plenty, size };
        match &mut self.set {
            Set::Meadow(m) => m.paint(&frame, picture)?,
            Set::Lagoon(l) => l.paint(&frame, picture)?,
        }
        gl.settle(picture);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.disable(glow::BLEND);
        }
        Ok(())
    }

    /// Hand the picture to the program that shows it.
    pub(super) fn show(&self, u: &Uniforms) {
        u.picture("uScene", 0, self.picture.as_ref().map(|c| &c.picture));
    }

    pub(super) fn close(self, gl: &Gl) {
        if let Some(picture) = self.picture {
            gl.drop_canvas(picture);
        }
        match self.set {
            Set::Meadow(m) => m.close(gl),
            Set::Lagoon(l) => l.close(gl),
        }
    }
}

/// `canvas` at this size, made anew when it is another.
pub(super) fn fit(gl: &Gl, canvas: &mut Option<Canvas>, w: i32, h: i32, samples: i32) -> Result<(), String> {
    if canvas.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == (w, h)) {
        return Ok(());
    }
    if let Some(old) = canvas.take() {
        gl.drop_canvas(old);
    }
    *canvas = Some(gl.canvas(w, h, samples)?);
    Ok(())
}
