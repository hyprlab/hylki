//! The places that are scenes: built of meshes, lit and moved on the card
//! anew for every picture. x goes to the right, y into the depth and z up, in
//! meters.

mod arms;
mod bare;
mod beach;
mod birds;
mod bliss;
mod boles;
mod casts;
mod chain;
mod clouds;
mod colony;
mod conifers;
mod crabs;
mod drops;
mod eels;
mod eye;
mod firs;
mod flock;
mod flutter;
mod forest;
mod gait;
mod garden;
mod glade;
mod ground;
mod guests;
mod hopper;
mod island;
mod islet;
mod joints;
mod kept;
mod jungle;
mod lagoon;
mod lawn;
mod leaves;
mod limbs;
mod marble;
mod meadow;
mod morays;
mod mountains;
mod octopus;
mod pasture;
mod perches;
mod plants;
mod plumed;
mod plenty;
mod rain;
mod reef;
mod sea;
mod seahorses;
mod shape;
mod shoal;
mod sights;
mod sky;
mod space;
mod squids;
mod stand;
mod stroll;
mod swimmers;
mod thin;
mod treads;
mod ultra;
mod vapor;
mod watcher;
mod wings;
mod winter;
mod woods;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use glow::HasContext;

use super::gl::{Canvas, Gl, Uniforms};
use crate::config::HoloQuality;
use eye::Eye;
pub(super) use plenty::{Pace, Wants};
use plenty::{Cost, Plenty, BUDGET, POOR, TOO_HEAVY};
pub(in crate::ui) use ultra::able as traces_rays;

/// What a scene is built of, put together off the main thread.
pub(super) struct Built(Parts);

enum Parts {
    Space(space::Built),
    Meadow(Arc<meadow::Built>),
    FineMeadow(Arc<pasture::Built>),
    UltraMeadow(Arc<pasture::Built>),
    Bliss(bliss::Built),
    Lagoon(Arc<lagoon::Built>),
    FineIsland(Arc<island::Built>),
    UltraIsland(Arc<island::Built>),
    Vapor(vapor::Built),
    Rain(rain::Built),
    Forest(Arc<forest::Built>),
    FineForest(Arc<jungle::Built>),
    UltraForest(Arc<jungle::Built>),
    Reef(Arc<reef::Built>),
    FineReef(Arc<ultra::Built>),
    UltraReef(Arc<ultra::Built>),
    Winter(Arc<winter::Built>),
    FineWinter(Arc<firs::Built>),
    UltraWinter(Arc<firs::Built>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Site {
    Space,
    Meadow,
    FineMeadow,
    UltraMeadow,
    Bliss,
    Lagoon,
    FineIsland,
    UltraIsland,
    Snowfall,
    FineSnowfall,
    UltraSnowfall,
    Vaporwave,
    Rain,
    Forest,
    FineForest,
    UltraForest,
    Reef,
    FineReef,
    UltraReef,
}

impl Site {
    /// Takes a while.
    pub(super) fn build(self) -> Built {
        Built(match self {
            Site::Space => Parts::Space(space::Built::new()),
            Site::Meadow => Parts::Meadow(Arc::new(meadow::Built::new())),
            Site::FineMeadow => Parts::FineMeadow(Arc::new(pasture::Built::new())),
            Site::UltraMeadow => Parts::UltraMeadow(Arc::new(pasture::Built::new())),
            Site::Bliss => Parts::Bliss(bliss::Built::new()),
            Site::Lagoon => Parts::Lagoon(Arc::new(lagoon::Built::new())),
            Site::FineIsland => Parts::FineIsland(Arc::new(island::Built::new())),
            Site::UltraIsland => Parts::UltraIsland(Arc::new(island::Built::new())),
            Site::Snowfall => Parts::Winter(Arc::new(winter::Built::new())),
            Site::FineSnowfall => Parts::FineWinter(Arc::new(firs::Built::new())),
            Site::UltraSnowfall => Parts::UltraWinter(Arc::new(firs::Built::new())),
            Site::Vaporwave => Parts::Vapor(vapor::Built::new()),
            Site::Rain => Parts::Rain(rain::Built::new()),
            Site::Forest => Parts::Forest(Arc::new(forest::Built::new())),
            Site::FineForest => Parts::FineForest(Arc::new(jungle::Built::new())),
            Site::UltraForest => Parts::UltraForest(Arc::new(jungle::Built::new())),
            Site::Reef => Parts::Reef(Arc::new(reef::Built::new())),
            Site::FineReef => Parts::FineReef(Arc::new(ultra::Built::new())),
            Site::UltraReef => Parts::UltraReef(Arc::new(ultra::Built::new())),
        })
    }

    /// The same, from the disk if it was built before. If not it is kept for
    /// the next time, unless it takes no time anyway.
    pub(super) fn fetch(self) -> Built {
        let from = Instant::now();
        let kept = self.kept();
        let is_kept = kept.is_some();
        let built = kept.map_or_else(|| self.build(), Built);
        tracing::debug!(target: "hylki::holo", "{self:?} {} in {:.2} s", if is_kept { "read" } else { "built" }, from.elapsed().as_secs_f32());
        if !is_kept {
            built.keep();
        }
        built
    }

    fn kept(self) -> Option<Parts> {
        Some(match self {
            Site::Meadow => Parts::Meadow(kept::fetch("meadow")?),
            Site::FineMeadow => Parts::FineMeadow(kept::fetch("pasture")?),
            Site::UltraMeadow => Parts::UltraMeadow(kept::fetch("pasture")?),
            Site::Lagoon => Parts::Lagoon(kept::fetch("lagoon")?),
            Site::FineIsland => Parts::FineIsland(kept::fetch("island")?),
            Site::UltraIsland => Parts::UltraIsland(kept::fetch("island")?),
            Site::Snowfall => {
                let mut wood: winter::Built = kept::fetch("winter")?;
                wood.let_birds_in();
                Parts::Winter(Arc::new(wood))
            }
            Site::FineSnowfall | Site::UltraSnowfall => {
                let mut wood: firs::Built = kept::fetch("firs")?;
                wood.let_birds_in();
                let wood = Arc::new(wood);
                if self == Site::FineSnowfall { Parts::FineWinter(wood) } else { Parts::UltraWinter(wood) }
            }
            Site::Forest => Parts::Forest(kept::fetch("forest")?),
            Site::FineForest => Parts::FineForest(kept::fetch("jungle")?),
            Site::UltraForest => Parts::UltraForest(kept::fetch("jungle")?),
            Site::Reef => Parts::Reef(kept::fetch("reef")?),
            Site::FineReef => Parts::FineReef(kept::fetch("garden")?),
            Site::UltraReef => Parts::UltraReef(kept::fetch("garden")?),
            Site::Space | Site::Bliss | Site::Vaporwave | Site::Rain => return None,
        })
    }
}

impl Built {
    /// Under the names `Site::kept` has.
    fn keep(&self) {
        match &self.0 {
            Parts::Meadow(b) => kept::keep("meadow", b.clone()),
            Parts::FineMeadow(b) | Parts::UltraMeadow(b) => kept::keep("pasture", b.clone()),
            Parts::Lagoon(b) => kept::keep("lagoon", b.clone()),
            Parts::FineIsland(b) | Parts::UltraIsland(b) => kept::keep("island", b.clone()),
            Parts::Winter(b) => kept::keep("winter", b.clone()),
            Parts::FineWinter(b) | Parts::UltraWinter(b) => kept::keep("firs", b.clone()),
            Parts::Forest(b) => kept::keep("forest", b.clone()),
            Parts::FineForest(b) | Parts::UltraForest(b) => kept::keep("jungle", b.clone()),
            Parts::Reef(b) => kept::keep("reef", b.clone()),
            Parts::FineReef(b) | Parts::UltraReef(b) => kept::keep("garden", b.clone()),
            Parts::Space(_) | Parts::Bliss(_) | Parts::Vapor(_) | Parts::Rain(_) => {}
        }
    }
}

/// Clear away the scenes on disk that are of no more use, off this thread.
pub(crate) fn tidy_scenes() {
    std::thread::spawn(kept::tidy);
}

/// Let the window go first from now on, on this thread and those it starts: a
/// place is built on every core there is, and the window would hardly get a
/// frame drawn meanwhile.
pub(super) fn step_back() {
    // SAFETY: a plain call. 0 is the calling thread, as Linux has it.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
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
    pub(super) wants: Wants,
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

/// A picture is good for this long.
const REST_MS: u128 = 26;
const FINE_REST_MS: u128 = 12;
/// And where there is time for 60 a second. It is less than a frame of such a
/// screen, or one that comes a little early would go without.
const QUICK_REST_MS: u128 = 10;
/// How often it is tried how long a picture takes, and for how long at least.
/// A card that was idle has to wake up first, which it does by and by.
const TRIES: u32 = 5;
const WAKES_MS: u128 = 220;

/// Whether the card has shown that it has time to spare, in any scene since
/// Hylki was started. One that is busy with something else when the next is
/// tried does not get a still picture for that.
static ABLE: AtomicBool = AtomicBool::new(false);

fn is_able() -> bool {
    ABLE.load(Ordering::Relaxed)
}

/// Whether the card takes too long for High, which Automatic then does
/// without. It holds for every scene until one shows otherwise.
static SLOW: AtomicBool = AtomicBool::new(false);

pub(super) fn is_slow() -> bool {
    SLOW.load(Ordering::Relaxed)
}

/// There is no card, or none worth the name.
pub(super) fn found_slow() {
    SLOW.store(true, Ordering::Relaxed);
}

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

    /// Do its share of what it only does now and then, or in flight, so that
    /// trying the card takes that into account.
    fn strain(&mut self, _: &Frame) {}

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String>;

    /// How many times as long as now a picture will take once all is there
    /// that is still on its way.
    fn heavier(&self) -> f32 {
        1.0
    }

    /// Whether it sees to its edges by itself, over the pictures that follow
    /// each other, and wants one for every frame.
    fn is_fine(&self) -> bool {
        false
    }

    /// How often each pixel is looked at along an edge.
    fn samples(&self, plenty: &Plenty) -> i32 {
        plenty.samples()
    }

    /// The lighter scene that can stand in for it. What this one is made of
    /// takes a slow card long however few pixels it has.
    fn lighter(&self) -> Option<Site> {
        None
    }

    fn close(self: Box<Self>, gl: &Gl);
}

/// A scene on the card.
pub(super) struct World {
    set: Box<dyn Set>,
    /// The lighter scene that is to take its place, being built.
    lighter: Option<std::thread::JoinHandle<Built>>,
    /// It has taken it.
    lightened: bool,
    picture: Option<Canvas>,
    samples: i32,
    tries: u32,
    /// When the first of them was.
    tried: Option<Instant>,
    /// The quickest try so far.
    cost: Cost,
    /// The card can do no more than the least, and only once.
    poor: bool,
    /// What the log last had of how it is drawn.
    told: Option<(Plenty, (i32, i32))>,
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
    /// Rays may be traced, if it knows how.
    rays: bool,
}

fn on_the_card(gl: &Gl, built: &Built) -> Result<Box<dyn Set>, String> {
    Ok(match &built.0 {
        Parts::Space(b) => Box::new(space::Space::new(gl, b)?),
        Parts::Meadow(b) => Box::new(meadow::Meadow::new(gl, b)?),
        Parts::FineMeadow(b) | Parts::UltraMeadow(b) => match pasture::Pasture::new(gl, b, matches!(built.0, Parts::FineMeadow(_))) {
            Ok(meadow) => Box::new(meadow),
            Err(e) => {
                tracing::warn!(target: "hylki::holo", "the meadow as Medium has it: {e}");
                Box::new(meadow::Meadow::new(gl, &meadow::Built::new())?)
            }
        },
        Parts::Bliss(b) => Box::new(bliss::Bliss::new(gl, b)?),
        Parts::Lagoon(b) => Box::new(lagoon::Lagoon::new(gl, b)?),
        Parts::FineIsland(b) | Parts::UltraIsland(b) => match island::Island::new(gl, b, matches!(built.0, Parts::FineIsland(_))) {
            Ok(island) => Box::new(island),
            Err(e) => {
                tracing::warn!(target: "hylki::holo", "the island as Medium has it: {e}");
                Box::new(lagoon::Lagoon::new(gl, &lagoon::Built::new())?)
            }
        },
        Parts::Rain(b) => Box::new(rain::Rain::new(gl, b)?),
        Parts::Forest(b) => Box::new(forest::Forest::new(gl, b)?),
        Parts::FineForest(b) | Parts::UltraForest(b) => match jungle::Jungle::new(gl, b, matches!(built.0, Parts::FineForest(_))) {
            Ok(forest) => Box::new(forest),
            Err(e) => {
                tracing::warn!(target: "hylki::holo", "the forest as Medium has it: {e}");
                Box::new(forest::Forest::new(gl, &forest::Built::new())?)
            }
        },
        Parts::Reef(b) => Box::new(reef::Reef::new(gl, b)?),
        Parts::FineReef(b) | Parts::UltraReef(b) => match ultra::Reef::new(gl, b, matches!(built.0, Parts::FineReef(_))) {
            Ok(reef) => Box::new(reef),
            Err(e) => {
                tracing::warn!(target: "hylki::holo", "the reef as Medium has it: {e}");
                Box::new(reef::Reef::new(gl, &reef::Built::new())?)
            }
        },
        Parts::Winter(b) => Box::new(winter::Winter::new(gl, b)?),
        Parts::FineWinter(b) | Parts::UltraWinter(b) => match firs::Firs::new(gl, b, matches!(built.0, Parts::FineWinter(_))) {
            Ok(firs) => Box::new(firs),
            Err(e) => {
                tracing::warn!(target: "hylki::holo", "the winter wood as Medium has it: {e}");
                Box::new(winter::Winter::new(gl, &winter::Built::new())?)
            }
        },
        Parts::Vapor(b) => Box::new(vapor::Vapor::new(gl, b)?),
    })
}

impl World {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let set = on_the_card(gl, built)?;
        Ok(Self {
            set,
            lighter: None,
            lightened: false,
            picture: None,
            samples: 0,
            // Without a card one picture is all there is time for.
            tries: if gl.software { TRIES - 1 } else { 0 },
            tried: None,
            cost: Cost { ms: f32::MAX, pixels: 1.0, slow: false },
            poor: gl.software,
            told: None,
            // Not from nothing, or the first clouds are all noise's zero.
            secs: 60.0,
            taken: None,
        })
    }

    /// Get the next part ready: the clouds, then how long it all takes.
    /// Whether that was the last.
    pub(super) fn ready_next(&mut self, gl: &Gl, moment: Moment) -> Result<bool, String> {
        if let Some(lighter) = self.lighter.take_if(|l| l.is_finished()) {
            let built = lighter.join().map_err(|_| "the lighter scene broke off")?;
            std::mem::replace(&mut self.set, on_the_card(gl, &built)?).close(gl);
            (self.tries, self.cost.ms, self.lightened) = (0, f32::MAX, true);
        }
        if self.lighter.is_some() {
            return Ok(false);
        }
        let frame = self.frame(gl, moment);
        match self.set.ready(&frame)? {
            Ready::More => return Ok(false),
            Ready::Hopeless if self.tries < TRIES => {
                tracing::info!(target: "hylki::holo", "the card is too slow for more than a still picture");
                (self.tries, self.poor) = (TRIES, true);
                found_slow();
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
        let frame = self.frame(gl, moment);
        self.set.strain(&frame);
        // SAFETY: as above.
        unsafe { gl.raw.finish() };
        let ms = from.elapsed().as_secs_f32() * 1000.0 * self.set.heavier();
        self.cost = Cost { ms: self.cost.ms.min(ms), pixels: frame.size.0 as f32 * frame.size.1 as f32, ..self.cost };
        let awake = gl.software || self.tried.get_or_insert(from).elapsed().as_millis() >= WAKES_MS;
        if self.tries + 1 < TRIES || awake {
            self.tries += 1;
        }
        // The first ones also stand for what the driver puts off.
        let settled = self.cost.ms < BUDGET || self.tries == TRIES;
        self.taken = None;
        // Once slow, it is still slow for what is lighter.
        self.cost.slow |= settled && self.cost.ms > TOO_HEAVY;
        // What Ultra takes says nothing about High.
        if settled && moment.wants.quality != HoloQuality::Ultra && (self.cost.slow || self.set.is_fine()) {
            SLOW.store(self.cost.slow, Ordering::Relaxed);
        }
        if let Some(site) = self.set.lighter().filter(|_| settled && self.cost.slow && moment.wants.quality == HoloQuality::Auto) {
            tracing::info!(target: "hylki::holo", "a picture takes {:.1} ms, a lighter scene takes its place", self.cost.ms);
            self.lighter = Some(std::thread::spawn(move || {
                step_back();
                site.fetch()
            }));
            return Ok(false);
        }
        if settled {
            self.tries = TRIES;
            if !gl.software && self.cost.ms < BUDGET {
                ABLE.store(true, Ordering::Relaxed);
            }
            let how = if self.stands_still(moment) { "stands still" } else { "is drawn live" };
            tracing::info!(target: "hylki::holo", "a picture of {}x{} takes {:.1} ms, the scene {how}", frame.size.0, frame.size.1, self.cost.ms);
        }
        Ok(settled)
    }

    /// Whether the lighter scene stands here, for want of a quicker card.
    pub(super) fn is_lightened(&self) -> bool {
        self.lightened
    }

    /// Take the picture for `moment`, unless the one there is still does.
    pub(super) fn take(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        if let Some((last, at)) = self.taken {
            let gone = at.elapsed().as_millis();
            let same = last.size == moment.size && last.wants == moment.wants;
            // The wind and the waves do with fewer pictures than frames, what
            // flies past does not.
            let rests = self.stands_still(moment);
            let rest = match self.pace(moment) {
                Pace::Free => 0,
                _ if self.set.is_fine() => FINE_REST_MS,
                Pace::Sixty => QUICK_REST_MS,
                Pace::Thirty => REST_MS,
            };
            let slow = gone < rest && last.travel == moment.travel;
            if same && (rests || last == moment || slow) {
                return Ok(());
            }
            self.secs += (moment.time - last.time).rem_euclid(1.0) * ROUND;
        }
        self.paint(gl, moment)?;
        self.taken = Some((moment, Instant::now()));
        Ok(())
    }

    /// Whether one picture is all there is time for, now that the card has
    /// been tried.
    pub(super) fn stands_still(&self, moment: Moment) -> bool {
        self.tries == TRIES && (self.poor || (self.plenty(moment).still && !is_able()))
    }

    /// How many pictures a second it is for, now that the card has been
    /// tried.
    pub(super) fn pace(&self, moment: Moment) -> Pace {
        if self.tries == TRIES { self.plenty(moment).pace } else { Pace::default() }
    }

    fn plenty(&self, moment: Moment) -> Plenty {
        if self.poor {
            Plenty::poor(moment.size)
        } else if self.tries < TRIES {
            Plenty::all(moment.size)
        } else {
            Plenty::of(moment.wants, self.cost, moment.size)
        }
    }

    fn frame<'a>(&self, gl: &'a Gl, moment: Moment) -> Frame<'a> {
        let (w, h) = (moment.size.0 as f32, moment.size.1 as f32);
        let plenty = self.plenty(moment);
        let size = ((w * plenty.scale).round().max(8.0) as i32, (h * plenty.scale).round().max(8.0) as i32);
        Frame { gl, eye: self.set.eye(w / h), secs: self.secs, plenty, size, travel: moment.travel, rush: moment.rush, hues: moment.hues, rays: moment.wants.rays }
    }

    fn paint(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        let frame = self.frame(gl, moment);
        if self.tries == TRIES && self.told != Some((frame.plenty, frame.size)) {
            self.told = Some((frame.plenty, frame.size));
            tracing::debug!(target: "hylki::holo", "drawn at {:?}: {:?}", frame.size, frame.plenty);
        }
        let samples = if self.set.is_fine() {
            0
        } else if gl.software {
            1
        } else {
            self.set.samples(&frame.plenty)
        };
        if std::mem::replace(&mut self.samples, samples) != samples {
            if let Some(old) = self.picture.take() {
                gl.drop_canvas(old);
            }
        }
        fit(gl, &mut self.picture, frame.size.0, frame.size.1, samples)?;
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
        u.picture("uScene", 0, self.picture.as_ref().map(|c| &c.picture)).v4("uCut", [0.0, 0.0, 1.0, 1.0]);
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
