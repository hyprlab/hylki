//! Which place the stack stands in, and going from one to another: the new
//! one is built, put on the card part by part, and only then does the one
//! turn into the other.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::graphene;

use crate::config::{HoloQuality, HoloSettings, HoloTheme};

use super::live::{self, Hues, Moment, Wants};
use super::place::{Made, Place};
use super::{HoloEvent, HoloStage, State};

/// How long the window is kept as it is on the way in for the place to be
/// built. Past that it comes up behind the sheets, out of the black, which is
/// worse than a start that comes later: this is for when something is wrong,
/// not for a scene that takes its time.
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

/// Where a place comes up from that was not picked on the stage: out of the
/// depth, over the stack.
const FROM: (f32, f32) = (0.5, 0.04);

/// The place wanted, and what it is built of on its way to the card.
#[derive(Default)]
pub(super) struct Scenery {
    wanted: std::cell::Cell<Place>,
    /// What Settings had when that was made up.
    picked: std::cell::Cell<Option<(HoloTheme, HoloQuality)>>,
    /// Automatic makes do with less, as the card is known to be slow.
    makes_do: std::cell::Cell<bool>,
    /// How finely, and how much of it.
    pub(super) wants: std::cell::Cell<Wants>,
    /// Being built, or refused by the card.
    asked: std::cell::Cell<Option<Place>>,
    /// When it was, for the log.
    since: std::cell::Cell<Option<Instant>>,
    built: std::cell::RefCell<Option<(Place, Option<Made>)>>,
    /// Where in the window it was asked for, as a part of its width and
    /// height.
    from: std::cell::Cell<Option<(f32, f32)>>,
}

impl Scenery {
    /// Whether the place wanted is built.
    pub(super) fn is_built(&self) -> bool {
        self.built.borrow().as_ref().is_some_and(|(place, _)| *place == self.wanted.get())
    }
}

impl HoloStage {
    /// The theme, and whether it shows at all.
    pub(crate) fn set_settings(&self, settings: &HoloSettings) {
        let scenery = &self.0.scenery;
        let picked = Some((settings.theme, settings.quality));
        // Not for anything else in Settings: the place would change by itself.
        if scenery.picked.replace(picked) != picked {
            scenery.makes_do.set(settings.quality == HoloQuality::Auto && live::is_slow());
        }
        let place = Place::of(settings);
        scenery.wanted.set(if scenery.makes_do.get() { place.lighter() } else { place });
        scenery.wants.set(Wants { resolution: settings.resolution, quality: settings.quality, rays: settings.ray_tracing });
        self.set_relax(settings);
        self.want_list(settings.list);
        // Drawn anew at once, not when the next picture is due.
        self.0.drawn.set(0);
        self.0.gallery.follow(settings);
        if self.0.state.get() != State::Off {
            self.build_place();
            self.wake();
        }
    }

    /// The theme on `card` was picked: it comes up from there.
    pub(super) fn pick_theme(&self, theme: HoloTheme, card: &gtk::ToggleButton) {
        let stage = &self.0.stage;
        let middle = graphene::Point::new(card.width() as f32 / 2.0, card.height() as f32 / 2.0);
        let at = card.compute_point(stage, &middle);
        let (w, h) = (stage.width().max(1) as f32, stage.height().max(1) as f32);
        self.0.scenery.from.set(at.map(|p| (p.x() / w, p.y() / h)));
        // GTK took the mark off a card clicked again.
        self.0.gallery.mark(theme);
        self.emit(HoloEvent::Theme(theme));
    }

    /// The card among the themes that leads to Settings, and the settings
    /// under them.
    pub(super) fn wire_gallery(&self) {
        let weak = Rc::downgrade(&self.0);
        self.0.gallery.connect_tuned(move |tuned| {
            if let Some(inner) = weak.upgrade() {
                (inner.emit)(HoloEvent::Tune(tuned));
            }
        });
        let weak = Rc::downgrade(&self.0);
        self.0.gallery.settings.connect_clicked(move |_| {
            if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                inner.gallery.drawer().close();
                (inner.emit)(HoloEvent::Settings);
            }
        });
    }

    /// `place` is ready, or what the card can do of it, which is then what
    /// Automatic wants.
    fn settle_for(&self, place: Place, painter: &mut super::draw::Painter) -> Place {
        let is = painter.turned_out(place);
        let scenery = &self.0.scenery;
        if is != place && scenery.wanted.get() == place {
            scenery.wanted.set(is);
            scenery.makes_do.set(true);
        }
        is
    }

    /// Have the place wanted built, unless it is under way.
    pub(super) fn build_place(&self) {
        let scenery = &self.0.scenery;
        let place = scenery.wanted.get();
        if scenery.is_built() || scenery.asked.replace(Some(place)) == Some(place) {
            return;
        }
        scenery.since.set(Some(Instant::now()));
        let weak = Rc::downgrade(&self.0);
        place.build(move |built| {
            let Some(inner) = weak.upgrade() else { return };
            let scenery = &inner.scenery;
            // Another may have been chosen meanwhile, or the mode left.
            if scenery.asked.get() == Some(place) && inner.state.get() != State::Off {
                scenery.asked.set(None);
                tracing::debug!(target: "hylki::holo", "{place:?} built in {:?}", scenery.since.get().map(|t| t.elapsed()).unwrap_or_default());
                scenery.built.replace(Some((place, built)));
                HoloStage(inner).wake();
            }
        });
    }

    pub(super) fn drop_built(&self) {
        self.0.scenery.asked.set(None);
        self.0.scenery.built.replace(None);
    }

    /// Start in the place wanted, if it is built.
    pub(super) fn first_place(&self) {
        let scenery = &self.0.scenery;
        if scenery.is_built() {
            self.0.scene.borrow_mut().stand_in(scenery.wanted.get());
        }
        self.dress_for_place();
    }

    /// The widgets over the room by how much goes on in it.
    fn dress_for_place(&self) {
        let stage = &self.0.stage;
        if self.0.scene.borrow().stands_in().lives() {
            stage.add_css_class("busy");
        } else {
            stage.remove_css_class("busy");
        }
    }

    /// What a picture of a place is taken for now.
    fn moment(&self) -> Moment {
        let scene = self.0.scene.borrow();
        let look = self.0.look.borrow();
        let hues = look.as_ref().map_or(Hues::new(&[]), |(look, _)| look.hues());
        Moment { size: self.0.buffer.get(), time: scene.time(), travel: scene.travel, rush: scene.rush(), hues, wants: self.0.scenery.wants.get() }
    }

    /// Whether the place is a picture on which nothing goes on.
    pub(super) fn is_photo(&self) -> bool {
        let (place, moment) = (self.0.scene.borrow().stands_in(), self.moment());
        self.with_painter(|p| p.stands_still(place, moment)).unwrap_or(false)
    }

    /// Whether there is time for about 60 pictures of the place a second.
    pub(super) fn is_quick(&self) -> bool {
        let (place, moment) = (self.0.scene.borrow().stands_in(), self.moment());
        self.with_painter(|p| p.is_quick(place, moment)).unwrap_or(false)
    }

    /// Put the next part of the place on the card that the first frame
    /// shows, or none if that takes too long: `change_place` goes on with it
    /// then. Whether it is all there.
    pub(super) fn hang_first(&self, painter: &mut super::draw::Painter) -> Result<bool, String> {
        let place = self.0.scene.borrow().stands_in();
        let moment = self.moment();
        let mut kept = self.0.scenery.built.borrow_mut();
        let built = kept.as_ref().filter(|(p, _)| *p == place).and_then(|(_, built)| built.as_ref());
        if painter.furnish(place, built, moment)? {
            kept.take();
            let is = self.settle_for(place, painter);
            self.0.scene.borrow_mut().stand_in(is);
            return Ok(true);
        }
        if self.0.raised.get().elapsed() > PATIENCE {
            self.0.scene.borrow_mut().stand_in(Place::Plain);
            return painter.furnish(Place::Plain, None, moment);
        }
        Ok(false)
    }

    /// Move on to the place wanted, a step a frame. Whether one is on its
    /// way.
    pub(super) fn change_place(&self) -> bool {
        let scenery = &self.0.scenery;
        let wanted = scenery.wanted.get();
        let (now, turning) = {
            let scene = self.0.scene.borrow();
            (scene.stands_in(), scene.turning())
        };
        if turning {
            if now != wanted {
                self.0.scene.borrow_mut().hurry();
            }
            return true;
        }
        if now == wanted {
            self.with_painter(|p| p.keep_room(now));
            return false;
        }
        if !scenery.is_built() {
            // It comes with a call of its own, or was refused.
            self.build_place();
            return false;
        }
        let hung = {
            let built = scenery.built.borrow();
            let built = built.as_ref().and_then(|(_, built)| built.as_ref());
            let moment = self.moment();
            self.with_painter(|p| p.furnish(wanted, built, moment))
        };
        match hung {
            None | Some(Ok(false)) => {}
            Some(Ok(true)) => {
                tracing::debug!(target: "hylki::holo", "{wanted:?} ready after {:?}", scenery.since.take().map(|t| t.elapsed()).unwrap_or_default());
                scenery.built.replace(None);
                let wanted = self.with_painter(|p| self.settle_for(wanted, p)).unwrap_or(wanted);
                if wanted == now {
                    return false;
                }
                self.0.scene.borrow_mut().turn_to(wanted, scenery.from.take().unwrap_or(FROM), self.still_life());
                self.dress_for_place();
                // Without a wave to follow it this is the only frame that has
                // the new place, so it must not count as one too many.
                self.0.drawn.set(0);
            }
            Some(Err(why)) => {
                // Where it is now is good enough to read in.
                tracing::warn!(target: "hylki::holo", "cannot show {wanted:?}: {why}");
                scenery.asked.set(Some(wanted));
                scenery.built.replace(None);
                return false;
            }
        }
        true
    }
}
