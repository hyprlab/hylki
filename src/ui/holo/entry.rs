//! Before the way into the mode: the place is built, and put on the card
//! by an area that lies over the window without showing yet. A part at a
//! time, so that the window goes on underneath and the rail's icon, which
//! says that something is under way, keeps moving. What holds the window up
//! waits until that is between two rounds. The film (see `film`) only starts
//! once all of it is there.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::glib;

use super::camera::Rect;
use super::draw::Painter;
use super::film::UNSEEN;
use super::page::Drawing;
use super::pane::Pane;
use super::scene::{Key, Scene};
use super::scenery::PATIENCE;
use super::{Accounts, HoloStage, State};
use crate::ui::sidebar::holo_icon_pauses;

/// How long a message just opened may take to show, so that it is in the
/// window's picture.
const READER_WAIT: Duration = Duration::from_millis(1500);

/// The longest wait for the icon, which may not be in the window at all.
const ICON_WAIT: Duration = Duration::from_millis(500);

/// Parts that take next to no time come this many a frame, and no more once
/// one did take some.
const PARTS: usize = 4;
const QUICK: Duration = Duration::from_millis(2);

/// Whether the window may be held up now, or has waited since `since` for
/// long enough.
fn may_hold_up(since: Instant) -> bool {
    holo_icon_pauses() || since.elapsed() > ICON_WAIT
}

impl HoloStage {
    /// Put the stage up. `stack` is the open conversation (place 0) and
    /// those around it.
    pub(crate) fn enter(&self, stack: Vec<(Key, i32)>, accounts: Accounts) {
        let inner = &self.0;
        if inner.state.get() != State::Off {
            return;
        }
        inner.state.set(State::Loading);
        inner.accounts.replace(accounts);
        inner.stack.replace(stack);
        inner.browse.seen.replace(0..0);
        inner.shown.set(0.0);
        inner.controls.set(0.0);
        inner.paused.set(false);
        let now = Instant::now();
        inner.entered.set(now);
        self.build_place();
        self.foresee_wall();
        self.await_place(now, None);
    }

    /// Whether it is still on the way in that began at `since`: it may have
    /// been left, and entered again.
    fn enters(&self, since: Instant) -> bool {
        self.0.state.get() == State::Loading && self.0.entered.get() == since
    }

    /// `built` is when the place was found to be ready.
    fn await_place(&self, since: Instant, built: Option<Instant>) {
        if !self.enters(since) {
            return;
        }
        let built = built.or_else(|| (self.0.scenery.is_built() || since.elapsed() > PATIENCE).then(Instant::now));
        if built.is_some_and(may_hold_up) {
            self.raise();
            return;
        }
        let this = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(8), move || this.await_place(since, built));
    }

    /// Lay the area over the window, for the card to be given what it needs.
    fn raise(&self) {
        let inner = &self.0;
        inner.loaded.set(false);
        inner.raised.set(Instant::now());
        *inner.scene.borrow_mut() = Scene::of(inner.lives.borrow().most);
        self.first_place();
        self.dress();

        let area = Pane::new();
        area.set_auto_render(false);
        area.set_has_depth_buffer(false);
        area.set_has_stencil_buffer(false);
        area.set_required_version(3, 2);
        let weak = Rc::downgrade(inner);
        area.connect_resize(move |area, w, h| {
            let Some(inner) = weak.upgrade() else { return };
            inner.buffer.set((w, h));
            inner.resized.set(Some(Instant::now()));
            area.queue_render();
            HoloStage(inner).wake();
        });
        let weak = Rc::downgrade(inner);
        area.connect_render(move |area, _| {
            if let (Some(inner), Some(area)) = (weak.upgrade(), area.downcast_ref()) {
                HoloStage(inner).render(area);
            }
            glib::Propagation::Stop
        });
        let weak = Rc::downgrade(inner);
        area.connect_realize(move |area| {
            // Without a context there is never a frame to draw.
            if let (Some(e), Some(inner)) = (area.error(), weak.upgrade()) {
                HoloStage(inner).fail(e.to_string());
            }
        });
        let weak = Rc::downgrade(inner);
        area.connect_unrealize(move |area| {
            // The card's memory goes with the context.
            area.make_current();
            if let Some(painter) = weak.upgrade().and_then(|i| i.painter.take()) {
                painter.close();
            }
        });
        area.add_tick_callback({
            let weak = Rc::downgrade(inner);
            move |area, _| {
                let loads = weak.upgrade().is_some_and(|i| i.state.get() == State::Loading && !i.loaded.get());
                if loads {
                    area.queue_render();
                    glib::ControlFlow::Continue
                } else {
                    glib::ControlFlow::Break
                }
            }
        });
        self.wire_area(&area);
        inner.stage.set_child(Some(&area));
        inner.area.replace(Some(area));
        inner.face.set_opacity(UNSEEN);
        self.show_controls();
        // The pointer is still in the window: on the icon, say, which would
        // take its name away.
        inner.stage.set_can_target(false);
        inner.stage.set_visible(true);
    }

    /// Give the card the next parts, and show nothing.
    pub(super) fn load(&self, area: &Pane) {
        let inner = &self.0;
        let done = inner.loaded.get() || match self.load_next() {
            Ok(done) => done,
            Err(why) => return self.fail(why),
        };
        if let Some(painter) = inner.painter.borrow().as_ref() {
            area.attach();
            painter.show_nothing();
        }
        if done && !inner.loaded.replace(true) {
            let (this, since) = (self.clone(), inner.entered.get());
            glib::idle_add_local_once(move || this.photograph(since));
        }
    }

    /// Whether that was all of it.
    fn load_next(&self) -> Result<bool, String> {
        let mut painter = self.0.painter.borrow_mut();
        let place = self.0.scene.borrow().stands_in();
        // The programs and what the place is made of are by far the most.
        let is_much = !painter.as_ref().is_some_and(|p| p.has_room(place));
        if is_much && !may_hold_up(self.0.raised.get()) {
            return Ok(false);
        }
        match painter.as_mut() {
            Some(painter) if !is_much => {
                let from = Instant::now();
                for _ in 1..PARTS {
                    if self.hang_first(painter)? {
                        return Ok(true);
                    }
                    if from.elapsed() > QUICK {
                        return Ok(false);
                    }
                }
                self.hang_first(painter)
            }
            Some(painter) => self.hang_first(painter),
            None => {
                *painter = Some(Painter::new()?);
                Ok(false)
            }
        }
    }

    /// Take the window's picture, once a message just opened shows in it.
    fn photograph(&self, since: Instant) {
        if !self.enters(since) {
            return;
        }
        let this = self.clone();
        if self.0.swap().held() && since.elapsed() < READER_WAIT {
            glib::timeout_add_local_once(Duration::from_millis(30), move || this.photograph(since));
            return;
        }
        crate::ui::send_morph::drawing_next_frame(&self.0.panes, move |still| {
            if this.enters(since) {
                this.carry_still(still.map(|(node, view, _)| Drawing { node, view }), Self::open);
            }
        });
    }

    /// Everything is there: the film starts from the window's picture, if
    /// that is.
    fn open(&self, there: bool) {
        let inner = &self.0;
        let stack = inner.stack.borrow().clone();
        let front = stack.iter().find(|(_, p)| *p == 0).map(|(k, _)| *k);
        let keys: Vec<Key> = stack.iter().map(|(k, _)| *k).collect();
        let (cuts, places) = self.cut_up(front, &keys);
        {
            let mut scene = inner.scene.borrow_mut();
            let place = scene.stands_in();
            *scene = Scene::of(inner.lives.borrow().most);
            scene.stand_in(place);
            scene.slowly = inner.slowly.take();
            let from: Vec<(Key, i32, Option<Rect>)> =
                stack.iter().zip(&places).map(|((k, p), (_, r))| (*k, *p, *r)).collect();
            scene.turn_in(cuts, &from);
            if !there || self.still_life() {
                scene.finish();
            }
        }
        inner.changed.set(Instant::now());
        inner.stage.set_can_target(true);
        inner.state.set(State::Opening);
        if let Some(area) = inner.area.borrow().as_ref() {
            area.queue_render();
        }
    }
}
