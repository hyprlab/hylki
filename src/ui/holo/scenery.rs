//! Which place the stack stands in, and going from one to another: its
//! plates are unpacked, put on the card a frame apart, and only then does
//! the one turn into the other.

use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, graphene};

use crate::config::{HoloSettings, HoloTheme};

use super::place::Place;
use super::{HoloEvent, HoloStage, State};

/// How long the window is kept as it is on the way in for the plates to be
/// ready. Past that they come up behind the sheets.
pub(super) const PATIENCE: Duration = Duration::from_millis(350);

/// Where a place comes up from that was not picked on the stage: out of the
/// depth, over the stack.
const FROM: (f32, f32) = (0.5, 0.04);

/// The place wanted, and its plates on their way to the card.
#[derive(Default)]
pub(super) struct Scenery {
    wanted: std::cell::Cell<Place>,
    /// Being unpacked, or refused by the card.
    asked: std::cell::Cell<Option<Place>>,
    plates: std::cell::RefCell<Option<(Place, Vec<gdk::Texture>)>>,
    /// Where in the window it was asked for, as a part of its width and
    /// height.
    from: std::cell::Cell<Option<(f32, f32)>>,
}

impl Scenery {
    /// Whether the plates of the place wanted are unpacked.
    pub(super) fn unpacked(&self) -> bool {
        self.plates.borrow().as_ref().is_some_and(|(place, _)| *place == self.wanted.get())
    }
}

impl HoloStage {
    /// The theme, and whether it shows at all.
    pub(crate) fn set_settings(&self, settings: &HoloSettings) {
        self.0.scenery.wanted.set(Place::of(settings));
        self.0.gallery.mark(Some(settings.theme).filter(|_| settings.background));
        if self.0.state.get() != State::Off {
            self.unpack_place();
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
        self.0.gallery.mark(Some(theme));
        self.emit(HoloEvent::Theme(theme));
    }

    /// Get the plates of the place wanted, unless they are on their way.
    pub(super) fn unpack_place(&self) {
        let scenery = &self.0.scenery;
        let place = scenery.wanted.get();
        if scenery.unpacked() || scenery.asked.replace(Some(place)) == Some(place) {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        place.unpack(move |plates| {
            let Some(inner) = weak.upgrade() else { return };
            let scenery = &inner.scenery;
            // Another may have been chosen meanwhile, or the mode left.
            if scenery.asked.get() == Some(place) && inner.state.get() != State::Off {
                scenery.asked.set(None);
                scenery.plates.replace(Some((place, plates)));
                HoloStage(inner).wake();
            }
        });
    }

    pub(super) fn drop_plates(&self) {
        self.0.scenery.asked.set(None);
        self.0.scenery.plates.replace(None);
    }

    /// Start in the place wanted, if its plates are here.
    pub(super) fn first_place(&self) {
        let scenery = &self.0.scenery;
        if scenery.unpacked() {
            self.0.scene.borrow_mut().stand_in(scenery.wanted.get());
        }
        self.dress_for_place();
    }

    /// The widgets over the room by how bright it is.
    fn dress_for_place(&self) {
        let stage = &self.0.stage;
        if self.0.scene.borrow().stands_in().bright() {
            stage.add_css_class("bright");
        } else {
            stage.remove_css_class("bright");
        }
    }

    /// Put the place on the card that the first frame shows, whole.
    pub(super) fn hang_first(&self, painter: &mut super::draw::Painter) -> Result<(), String> {
        let place = self.0.scene.borrow().stands_in();
        let mut kept = self.0.scenery.plates.borrow_mut();
        let plates = kept.take_if(|(p, _)| *p == place).map(|(_, plates)| plates).unwrap_or_default();
        while !painter.furnish(place, &plates)? {}
        Ok(())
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
        if !scenery.unpacked() {
            // It comes with a call of its own, or was refused.
            self.unpack_place();
            return false;
        }
        let hung = {
            let plates = scenery.plates.borrow();
            let plates = plates.as_ref().map(|(_, plates)| plates.as_slice()).unwrap_or_default();
            self.with_painter(|p| p.furnish(wanted, plates))
        };
        match hung {
            None | Some(Ok(false)) => {}
            Some(Ok(true)) => {
                scenery.plates.replace(None);
                self.0.scene.borrow_mut().turn_to(wanted, scenery.from.take().unwrap_or(FROM), self.still_life());
                self.dress_for_place();
            }
            Some(Err(why)) => {
                // Where it is now is good enough to read in.
                tracing::warn!(target: "hylki::holo", "cannot show {wanted:?}: {why}");
                scenery.asked.set(Some(wanted));
                scenery.plates.replace(None);
                return false;
            }
        }
        true
    }
}
