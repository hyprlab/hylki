//! The places that are scenes: built of meshes, lit and moved on the card
//! anew for every picture. x goes to the right, y into the depth and z up, in
//! meters.

mod bare;
mod beach;
mod bliss;
mod clouds;
mod conifers;
mod drops;
mod eye;
mod forest;
mod garden;
mod guests;
mod lagoon;
mod leaves;
mod marble;
mod meadow;
mod mountains;
mod plants;
mod rain;
mod reef;
mod rocks;
mod sea;
mod shape;
mod sky;
mod space;
mod stand;
mod swimmers;
mod vapor;
mod wildflowers;
mod winter;
mod woods;

use std::time::Instant;

use glow::HasContext;

use super::gl::{Canvas, Gl, Uniforms};
use eye::Eye;

/// What a scene is built of, put together off the main thread.
pub(super) struct Built(Parts);

enum Parts {
    Space(space::Built),
    Meadow(meadow::Built),
    Bliss(bliss::Built),
    Lagoon(lagoon::Built),
    Vapor(vapor::Built),
    Rain(rain::Built),
    Forest(forest::Built),
    Reef(reef::Built),
    Winter(winter::Built),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Site {
    Space,
    Meadow,
    Bliss,
    Lagoon,
    Snowfall,
    Vaporwave,
    Rain,
    Forest,
    Reef,
}

impl Site {
    /// Takes a while.
    pub(super) fn build(self) -> Built {
        Built(match self {
            Site::Space => Parts::Space(space::Built::new()),
            Site::Meadow => Parts::Meadow(meadow::Built::new()),
            Site::Bliss => Parts::Bliss(bliss::Built::new()),
            Site::Lagoon => Parts::Lagoon(lagoon::Built::new()),
            Site::Snowfall => Parts::Winter(winter::Built::new()),
            Site::Vaporwave => Parts::Vapor(vapor::Built::new()),
            Site::Rain => Parts::Rain(rain::Built::new()),
            Site::Forest => Parts::Forest(forest::Built::new()),
            Site::Reef => Parts::Reef(reef::Built::new()),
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
    /// How many sheets have been walked past, and how fast that goes, 0 to
    /// 1. Only space goes by.
    pub(super) travel: f32,
    pub(super) rush: f32,
    pub(super) hues: Hues,
}

/// The accounts' colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hues {
    all: [[f32; 3]; 8],
    count: usize,
}

impl Hues {
    /// At least one, and no more than the shaders take.
    pub(super) fn new(colors: &[[f32; 3]]) -> Self {
        let mut all = [[0.36, 0.52, 0.86]; 8];
        let count = colors.len().min(all.len());
        all[..count].copy_from_slice(&colors[..count]);
        Self { all, count: count.max(1) }
    }

    fn show(&self, u: &Uniforms) {
        u.i("uCount", self.count as i32).v3s("uColors", &self.all[..self.count]);
    }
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
/// A picture is good for this long.
const REST_MS: u128 = 26;
/// How often it is tried how long a picture takes. A card that was idle has
/// to wake up first.
const TRIES: u32 = 5;
/// The tallest a picture is drawn; past that it is drawn out.
const TALLEST: f32 = 1440.0;

/// How far getting a scene ready has come.
enum Ready {
    More,
    Done,
    /// It can be shown, but the card is too slow for more than one picture.
    Hopeless,
}

/// A scene on the card, as the world sees it.
trait Set {
    /// Where it is seen from, in a window `room` as wide as it is high.
    fn eye(&self, room: f32) -> Eye;

    /// Get the next part ready, which may take a few milliseconds.
    fn ready(&mut self, frame: &Frame) -> Result<Ready, String>;

    /// Whether it has work of its own to go on with, even on a card that
    /// only shows a still picture.
    fn busy(&self) -> bool {
        false
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String>;

    fn close(self: Box<Self>, gl: &Gl);
}

/// A scene on the card.
pub(super) struct World {
    set: Box<dyn Set>,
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
    /// The picture's pixels.
    size: (i32, i32),
    travel: f32,
    rush: f32,
    hues: Hues,
}

impl World {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let set: Box<dyn Set> = match &built.0 {
            Parts::Space(b) => Box::new(space::Space::new(gl, b)?),
            Parts::Meadow(b) => Box::new(meadow::Meadow::new(gl, b)?),
            Parts::Bliss(b) => Box::new(bliss::Bliss::new(gl, b)?),
            Parts::Lagoon(b) => Box::new(lagoon::Lagoon::new(gl, b)?),
            Parts::Rain(b) => Box::new(rain::Rain::new(gl, b)?),
            Parts::Forest(b) => Box::new(forest::Forest::new(gl, b)?),
            Parts::Reef(b) => Box::new(reef::Reef::new(gl, b)?),
            Parts::Winter(b) => Box::new(winter::Winter::new(gl, b)?),
            Parts::Vapor(b) => Box::new(vapor::Vapor::new(gl, b)?),
        };
        Ok(Self {
            set,
            picture: None,
            // Without a card one picture is all there is time for.
            plenty: if gl.software { POOR } else { Plenty { scale: 1.0, detail: 1.0 } },
            tries: if gl.software { TRIES - 1 } else { 0 },
            best: f32::MAX,
            still: gl.software,
            // Not from nothing, or the first clouds are all noise's zero.
            secs: 60.0,
            taken: None,
        })
    }

    /// Get the next part ready: the clouds, then how long it all takes.
    /// Whether that was the last.
    pub(super) fn ready_next(&mut self, gl: &Gl, moment: Moment) -> Result<bool, String> {
        let frame = self.frame(gl, moment);
        match self.set.ready(&frame)? {
            Ready::More => return Ok(false),
            Ready::Hopeless if self.tries < TRIES => {
                tracing::info!(target: "hylki::holo", "the card is too slow for more than a still picture");
                (self.tries, self.still, self.plenty) = (TRIES, true, POOR);
            }
            _ => {}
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
        if settled && self.best > BUDGET && !gl.software {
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
            // The wind and the waves do with fewer pictures than frames, what
            // flies past does not.
            let rests = self.still && !self.set.busy();
            let slow = gone < REST_MS && last.travel == moment.travel;
            if same && (rests || last == moment || slow) {
                return Ok(());
            }
            self.secs += (moment.time - last.time).rem_euclid(1.0) * ROUND;
        }
        self.paint(gl, moment)?;
        self.taken = Some((moment, Instant::now()));
        Ok(())
    }

    fn frame<'a>(&self, gl: &'a Gl, moment: Moment) -> Frame<'a> {
        let (w, h) = (moment.size.0 as f32, moment.size.1 as f32);
        let sized = |scale: f32| {
            let scale = scale * (TALLEST / h).min(1.0);
            (((w * scale) as i32).max(8), ((h * scale) as i32).max(8))
        };
        Frame { gl, eye: self.set.eye(w / h), secs: self.secs, plenty: self.plenty, size: sized(self.plenty.scale), travel: moment.travel, rush: moment.rush, hues: moment.hues }
    }

    fn paint(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        let frame = self.frame(gl, moment);
        fit(gl, &mut self.picture, frame.size.0, frame.size.1, if gl.software { 1 } else { 4 })?;
        let Some(picture) = &self.picture else { return Ok(()) };
        self.set.paint(&frame, picture)?;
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
        self.set.close(gl);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_a_color_and_never_too_many() {
        assert_eq!(Hues::new(&[]).count, 1);
        assert_eq!(Hues::new(&[[1.0, 0.0, 0.0]]).all[0], [1.0, 0.0, 0.0]);
        assert_eq!(Hues::new(&[[0.5; 3]; 12]).count, 8);
    }
}
