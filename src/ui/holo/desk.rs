//! Writing in Holo Mode: the composer on a sheet of its own, beside
//! the message it answers, or in front of it in a narrow window. It rises
//! from below; sent, it flies off into the depth, and put away, it drops
//! back down.

use std::time::Instant;

use gtk::prelude::*;

use super::camera::Rect;
use super::draw::{Lay, DESK};
use super::film::{to, COME_UP_MS, UNSEEN};
use super::scene::{DeskEnd, Phase};
use super::{page, HoloEvent, HoloStage, State};

/// When the composer, drawn by then, is photographed for its sheet, which is
/// still on its way.
const FACE_AT_MS: u128 = 220;
/// Before this it is not shown itself, however soon the sheet lies.
const READY_AT_MS: u128 = 420;

impl HoloStage {
    /// Whether a message is being written on the stage.
    pub(crate) fn writing(&self) -> bool {
        self.0.desk.first_child().is_some()
    }

    /// Put `composer` on a sheet of its own. Before the room is up it waits
    /// for that.
    pub(crate) fn open_desk(&self, composer: &gtk::Widget) {
        let inner = &self.0;
        self.empty_desk();
        composer.set_hexpand(true);
        composer.set_vexpand(true);
        inner.desk.append(composer);
        self.begin_desk();
    }

    pub(super) fn begin_desk(&self) {
        let inner = &self.0;
        if inner.state.get() != State::On || !self.writing() {
            return;
        }
        self.touch();
        self.with_painter(|p| p.keep_pages(|k| k != DESK));
        inner.panel.close();
        inner.desk_shown.set(0.0);
        inner.desk_since.set(Instant::now());
        inner.desk.set_opacity(UNSEEN);
        inner.desk.set_can_target(false);
        inner.desk.set_visible(true);
        self.make_room(|scene| scene.open_desk());
    }

    /// Take the composer off its sheet, which goes the way `end` says.
    pub(crate) fn end_desk(&self, end: DeskEnd) -> Option<gtk::Widget> {
        let inner = &self.0;
        if inner.desk_shown.get() > 0.5 {
            self.keep_desk(Lay::Now);
        }
        let composer = self.empty_desk()?;
        if inner.state.get() == State::On {
            self.make_room(|scene| scene.end_desk(end));
        }
        Some(composer)
    }

    fn empty_desk(&self) -> Option<gtk::Widget> {
        let composer = self.0.desk.first_child()?;
        self.0.desk.remove(&composer);
        self.0.desk.set_visible(false);
        Some(composer)
    }

    /// The stack goes aside for the sheet to write on, or comes back.
    fn make_room(&self, change: impl FnOnce(&mut super::Scene)) {
        let inner = &self.0;
        let front = inner.scene.borrow().front();
        if let Some(front) = front {
            self.keep_face(front, false, Lay::Now);
        }
        self.hide_face();
        {
            let mut scene = inner.scene.borrow_mut();
            change(&mut scene);
            if self.still_life() {
                scene.finish();
            }
        }
        self.sync_list();
        self.paper_changed(front);
    }

    /// The sheets have another size where they go now.
    pub(super) fn paper_changed(&self, front: Option<super::Key>) {
        let inner = &self.0;
        // What is on them is set again
        // once they lie still, rather than taken off them meanwhile.
        let paper = self.layout_to().paper;
        if inner.set_for.replace((paper.w, paper.h)) != (paper.w, paper.h) {
            let mut stale = inner.stale.borrow_mut();
            stale.extend(inner.scene.borrow().by_distance());
            stale.extend(front);
            inner.reface.set(Some(Instant::now()));
        }
        inner.stage.queue_allocate();
        self.show_controls();
        self.wake();
    }

    /// The composer as it looks now, for its sheet.
    pub(super) fn keep_desk(&self, how: Lay) -> bool {
        let inner = &self.0;
        let Some(composer) = inner.desk.first_child().filter(|c| c.is_mapped()) else {
            return false;
        };
        let Ok(still) = crate::ui::reader_swap::still_of(&inner.desk, &composer) else {
            return false;
        };
        let desk = self.layout_to().desk;
        self.lay_page(DESK, (desk.w, desk.h), how, |inks, size, scale| {
            let live = Rect::new(0.0, 0.0, size.0, size.1);
            page::frame(&still, &live, &inks.paper, size, scale)
        });
        true
    }

    /// The writing's part of a frame of the clock: whether there is
    /// something new to draw, and whether something is still to come.
    pub(super) fn tick_desk(&self, ms: f32) -> (bool, bool) {
        let inner = &self.0;
        if !self.writing() || inner.state.get() != State::On || inner.desk_shown.get() >= 1.0 || self.relaxed() {
            return (false, false);
        }
        let since = inner.desk_since.get().elapsed().as_millis();
        let faced = inner.painter.borrow().as_ref().is_some_and(|p| p.has_page(DESK));
        let mut draw = false;
        if !faced && since > FACE_AT_MS {
            draw = self.keep_desk(Lay::Soon);
        }
        let ready = {
            let scene = inner.scene.borrow();
            scene.phase == Phase::Rest && scene.desk_ready()
        };
        if ready && since > READY_AT_MS {
            let by = if self.still_life() { 1.0 } else { ms / COME_UP_MS };
            to(&inner.desk_shown, 1.0, by);
            let shown = inner.desk_shown.get();
            inner.desk.set_opacity(f64::from(shown).max(UNSEEN));
            inner.desk.set_can_target(shown > 0.5);
            if shown >= 1.0 && !inner.relax.takes_kept_desk() {
                self.emit(HoloEvent::DeskReady);
            }
        }
        (draw, true)
    }
}
