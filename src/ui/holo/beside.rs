//! A pane that a view has beside its sheet where the others have the list:
//! the events of the days on it, for the calendar. It is always there, so such
//! a view has two icons and not three: the pane's and the wall's. In a window too narrow for both it lies over the
//! sheet.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::camera::{smooth, Layout};
use super::draw::Lay;
use super::film::to;
use super::{HoloStage, State};

/// How long it takes to come and to go, and to give way to the scene alone.
const COME_MS: f32 = 460.0;
const GO_MS: f32 = 300.0;
const YIELD_MS: f32 = 320.0;
/// How far from its place it comes from, and falls.
const OFF: f32 = 44.0;

/// What a view has there.
#[derive(Clone)]
pub(crate) struct Beside {
    pub(crate) pane: gtk::Widget,
    /// What the first of the three icons is called for it.
    pub(crate) name: String,
    /// The icon was clicked while the sheet says all the pane would: have
    /// something there that it does not.
    pub(crate) bring: Rc<dyn Fn()>,
}

/// Where it stands on the stage.
pub(super) struct Seat {
    pub(super) seat: gtk::Box,
    /// The view has something to say there.
    apt: Cell<bool>,
    up: Cell<bool>,
    at: Cell<f32>,
    /// How much of it is left with only the scene to be seen.
    kept: Cell<f32>,
    /// How far the icon of the stack has gone for it.
    pair: Cell<f32>,
}

impl Seat {
    pub(super) fn new() -> Self {
        let seat = gtk::Box::new(gtk::Orientation::Vertical, 0);
        seat.add_css_class("holo-beside");
        seat.set_overflow(gtk::Overflow::Hidden);
        seat.set_visible(false);
        Self { seat, apt: Cell::default(), up: Cell::default(), at: Cell::default(), kept: Cell::new(1.0), pair: Cell::default() }
    }

    pub(super) fn is_up(&self) -> bool {
        self.up.get()
    }

    /// How far the sheet has made room for it, 0 to 1.
    pub(super) fn shown(&self) -> f32 {
        smooth(0.0, 1.0, self.at.get())
    }

    pub(super) fn pair(&self) -> f32 {
        smooth(0.0, 1.0, self.pair.get())
    }

    pub(super) fn settle_pair(&self, gone: bool) {
        self.pair.set(f32::from(u8::from(gone)));
    }

    pub(super) fn flying(&self) -> bool {
        self.at.get() != f32::from(u8::from(self.up.get()))
    }

    pub(super) fn place(&self, layout: &Layout) -> gdk::Rectangle {
        let r = &layout.list;
        let x = r.x - OFF * (1.0 - self.shown());
        let y = r.y + OFF * (1.0 - self.kept.get());
        gdk::Rectangle::new(x.round() as i32, y.round() as i32, r.w.max(1.0) as i32, r.h.max(1.0) as i32)
    }

    /// Hold what the view on the stage has, or nothing.
    pub(super) fn hold(&self, pane: Option<&gtk::Widget>) {
        if self.seat.first_child().as_ref() == pane {
            return;
        }
        while let Some(old) = self.seat.first_child() {
            self.seat.remove(&old);
        }
        if let Some(pane) = pane {
            pane.set_vexpand(true);
            self.seat.append(pane);
        }
        self.apt.set(false);
    }

    /// Gone at once, with the stage or with its view.
    pub(super) fn strike(&self) {
        self.up.set(false);
        self.at.set(0.0);
        self.kept.set(1.0);
        self.seat.set_visible(false);
    }
}

impl HoloStage {
    /// Whether the view on the stage has a pane in the list's place.
    pub(super) fn has_pane(&self) -> bool {
        self.0.lives.borrow().beside.is_some()
    }

    /// Whether there is anything to say in it that the sheet does not.
    pub(crate) fn set_beside(&self, apt: bool) {
        if self.0.beside.apt.replace(apt) != apt {
            self.wake();
        }
    }

    /// The pane up or gone, by all there is to it.
    pub(super) fn sync_beside(&self) {
        let inner = &self.0;
        let pane = &inner.beside;
        if inner.state.get() == State::Closing && inner.paused.get() {
            return;
        }
        let to = inner.state.get() == State::On
            && self.has_pane()
            && pane.apt.get()
            && !inner.scene.borrow().writing
            && (self.has_room_beside() || !inner.listing.is_stowed());
        if to == pane.is_up() {
            return;
        }
        let was = self.layout_to().paper;
        let on = inner.state.get() == State::On;
        let front = inner.scene.borrow().front();
        // What it wears is taken before anything moves.
        let moves = on && self.has_room_beside();
        if let Some(front) = front.filter(|_| moves) {
            self.keep_face(front, false, Lay::Now);
        }
        pane.up.set(to);
        if self.still_life() {
            pane.at.set(f32::from(u8::from(to)));
        }
        if to {
            pane.seat.set_visible(true);
        }
        self.show_beside();
        self.tell_view();
        if moves && self.layout_to().paper != was {
            self.hide_face();
            self.paper_changed(front);
        } else {
            self.show_controls();
            self.wake();
        }
    }

    /// Whether it stands beside the sheet and not over it.
    pub(super) fn has_room_beside(&self) -> bool {
        let stage = &self.0.stage;
        let most = self.0.lives.borrow().most;
        Layout::cut(stage.width().max(1) as f32, stage.height().max(1) as f32, most).before_pane(1.0).split
    }

    /// The view has a pane, with room for it: that is how it stands while the
    /// wall is down.
    pub(super) fn pane_leads(&self) -> bool {
        self.has_pane() && self.has_room_beside()
    }

    /// The first icon, for a view that has a pane.
    pub(super) fn toggle_beside(&self) {
        let inner = &self.0;
        if !self.wall_up() && inner.beside.is_up() {
            self.stow_beside();
            return;
        }
        self.lower_wall();
        self.pick_wall(false);
        inner.listing.stow(false);
        if !inner.beside.apt.get() {
            let bring = inner.lives.borrow().beside.as_ref().map(|b| b.bring.clone());
            if let Some(bring) = bring {
                bring();
            }
        }
        self.wake();
    }

    /// Off the sheet it lies over. `false` if it lies over none.
    pub(super) fn stow_beside(&self) -> bool {
        if !self.0.beside.is_up() || self.has_room_beside() {
            return false;
        }
        self.0.listing.stow(true);
        self.wake();
        true
    }

    /// Whether the keyboard is in it.
    pub(super) fn beside_has(&self, focus: Option<&gtk::Widget>) -> bool {
        focus.is_some_and(|f| f.is_ancestor(&self.0.beside.seat))
    }

    /// Its part of a frame of the clock: whether something moved.
    pub(super) fn tick_beside(&self, ms: f32) -> bool {
        let inner = &self.0;
        self.sync_beside();
        let pane = &inner.beside;
        if inner.paused.get() {
            return false;
        }
        let still = self.still_life();
        let closed = to(&pane.pair, f32::from(u8::from(self.has_pane())), if still { 1.0 } else { ms / GO_MS });
        if !pane.up.get() && pane.at.get() == 0.0 {
            return closed;
        }
        let up = pane.up.get();
        let kept = f32::from(u8::from(!self.relaxed()));
        let part = |over: f32| if still { 1.0 } else { ms / over };
        let moved = to(&pane.at, f32::from(u8::from(up)), part(if up { COME_MS } else { GO_MS }))
            | to(&pane.kept, kept, part(YIELD_MS));
        if moved {
            inner.stage.queue_allocate();
        }
        // The wall comes up over it at a pace of its own.
        self.show_beside();
        if !up && pane.at.get() == 0.0 {
            pane.seat.set_visible(false);
        }
        moved | closed
    }

    pub(super) fn show_beside(&self) {
        let pane = &self.0.beside;
        let walled = self.0.wall.borrow().shown();
        let shown = smooth(0.25, 1.0, pane.at.get()) * pane.kept.get() * (1.0 - walled);
        pane.seat.set_opacity(f64::from(shown));
        pane.seat.set_can_target(pane.up.get() && shown > 0.5);
    }

    /// What the first icon is called.
    pub(super) fn list_name(&self) -> String {
        let named = self.0.lives.borrow().beside.as_ref().map(|b| b.name.clone());
        named.unwrap_or_else(|| super::listing::views()[0].clone())
    }

    /// The arrows and what else leads through a list are its own while the
    /// keyboard is in it.
    pub(super) fn is_for_beside(&self, focus: Option<&gtk::Widget>, key: gdk::Key) -> bool {
        use gdk::Key as K;
        self.beside_has(focus) && matches!(key, K::Up | K::Down | K::KP_Up | K::KP_Down)
    }
}

/// Keeps a wheel turned over `pane` its own at the ends of it too.
pub(super) fn keep_wheel(pane: &gtk::Box) {
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    scroll.connect_scroll(|_, _, _| glib::Propagation::Stop);
    pane.add_controller(scroll);
}
