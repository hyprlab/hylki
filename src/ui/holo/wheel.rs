//! The mouse wheel in Holo Mode. Beside the paper it walks the stack,
//! a notch a message. Over the paper it scrolls a message that is longer
//! than its sheet, and from the end of that it walks on, as it does at once
//! over one that shows whole. Pushed away it goes deeper, to the next
//! message, and pulled back to the one before.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use webkit6::prelude::*;

use super::{HoloEvent, HoloStage, State};

/// The least time between two steps.
const STEP_MS: u128 = 90;
/// Having scrolled to the end of a message, it takes this long before the
/// wheel goes on to the next, so that one swing does not run past it.
const HOLD_MS: u128 = 380;
/// What the page last said of its ends is good for this long.
const FRESH_MS: u128 = 350;
/// A touchpad counts in pixels: this many are a notch.
const NOTCH_PX: f64 = 90.0;

/// 1 at the top of the page, 2 at its end, 3 where it shows whole.
const ENDS: &str = "(function(){var e=document.scrollingElement||document.documentElement;\
return (e.scrollTop<=1?1:0)+(e.scrollTop+window.innerHeight>=e.scrollHeight-2?2:0);})()";

#[derive(Default)]
pub(super) struct Wheel {
    /// Notches not yet made up to a step, and when the last step was.
    turned: Cell<(f64, Option<Instant>)>,
    ends: Cell<i32>,
    asked: Cell<Option<Instant>>,
    /// When scrolling brought the page to an end it was not at before.
    arrived: Cell<Option<Instant>>,
    /// Bumped with every turn, so of two questions the later one counts.
    turn: Cell<u64>,
    /// The last turn was a touchpad's.
    pad: Cell<bool>,
    /// Where the pointer is on the paper.
    at: Cell<(f64, f64)>,
}

fn at_end(ends: i32, dy: f64) -> bool {
    ends & (if dy > 0.0 { 2 } else { 1 }) != 0
}

/// The way through the stack `turned` leads: into it where the wheel is
/// pushed away. A touchpad's fingers are read as they scroll a page, which
/// by the desktop's own setting is already so.
fn way(turned: f64, pad: bool) -> i32 {
    let down = turned.signum() as i32;
    if pad { down } else { -down }
}

impl Wheel {
    fn notches(&self, scroll: &gtk::EventControllerScroll, dy: f64) -> f64 {
        self.pad.set(scroll.unit() == gdk::ScrollUnit::Surface);
        if self.pad.get() { dy / NOTCH_PX } else { dy }
    }
}

impl HoloStage {
    pub(super) fn wire_wheel_beside(&self, area: &gtk::GLArea) {
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let weak = Rc::downgrade(&self.0);
        scroll.connect_scroll(move |scroll, _, dy| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else {
                return glib::Propagation::Proceed;
            };
            let turned = inner.wheel.notches(scroll, dy);
            HoloStage(inner).walk(turned);
            glib::Propagation::Stop
        });
        area.add_controller(scroll);
    }

    pub(super) fn wire_wheel_over(&self, face: &gtk::Box) {
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        motion.connect_motion(move |_, x, y| {
            if let Some(inner) = weak.upgrade() {
                inner.wheel.at.set((x, y));
            }
        });
        face.add_controller(motion);
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        // Ahead of the page, which keeps every turn to itself.
        scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&self.0);
        scroll.connect_scroll(move |scroll, _, dy| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else {
                return glib::Propagation::Proceed;
            };
            // Ctrl zooms, and a menu open over the paper scrolls itself.
            let elsewhere = scroll.current_event().and_then(|e| e.surface()) != inner.face.native().and_then(|n| n.surface());
            if elsewhere || dy == 0.0 || !scroll.current_event_state().difference(gdk::ModifierType::LOCK_MASK).is_empty() {
                return glib::Propagation::Proceed;
            }
            let turned = inner.wheel.notches(scroll, dy);
            HoloStage(inner).over_paper(turned)
        });
        face.add_controller(scroll);
    }

    /// `turned` notches of the wheel, as steps through the stack.
    fn walk(&self, turned: f64) {
        let wheel = &self.0.wheel;
        // What is being written is not left by a turn of the wheel.
        if self.writing() {
            return;
        }
        let (sum, last) = wheel.turned.get();
        let sum = if sum * turned < 0.0 { turned } else { sum + turned };
        let rested = last.is_none_or(|at| at.elapsed().as_millis() > STEP_MS);
        if sum.abs() >= 1.0 && rested {
            wheel.turned.set((0.0, Some(Instant::now())));
            self.emit(HoloEvent::Step(way(sum, wheel.pad.get())));
        } else {
            wheel.turned.set((sum.clamp(-1.5, 1.5), last));
        }
    }

    fn over_paper(&self, turned: f64) -> glib::Propagation {
        let inner = &self.0;
        let (x, y) = inner.wheel.at.get();
        let mut under = inner.face.pick(x, y, gtk::PickFlags::DEFAULT);
        while let Some(w) = under.filter(|w| *w != inner.face) {
            if let Some(page) = w.downcast_ref::<webkit6::WebView>() {
                return self.over_page(page, turned);
            }
            if let Some(list) = w.downcast_ref::<gtk::ScrolledWindow>() {
                let at = list.vadjustment();
                let room = if turned > 0.0 { at.upper() - at.page_size() - at.value() } else { at.value() - at.lower() };
                if room > 1.0 {
                    return glib::Propagation::Proceed;
                }
            }
            under = w.parent();
        }
        self.walk(turned);
        glib::Propagation::Stop
    }

    fn over_page(&self, page: &webkit6::WebView, turned: f64) -> glib::Propagation {
        let wheel = &self.0.wheel;
        // With a reply beside it the message only scrolls.
        if self.writing() {
            return glib::Propagation::Proceed;
        }
        let turn = wheel.turn.get() + 1;
        wheel.turn.set(turn);
        if !at_end(wheel.ends.get(), turned) {
            // The page glides on after the wheel: asked twice.
            for ms in [90, 320] {
                let (this, page) = (Rc::downgrade(&self.0), page.clone());
                glib::timeout_add_local_once(Duration::from_millis(ms), move || {
                    if let Some(inner) = this.upgrade().filter(|i| i.wheel.turn.get() == turn) {
                        HoloStage(inner).ask_ends(&page, |_, _| ());
                    }
                });
            }
            return glib::Propagation::Proceed;
        }
        if wheel.asked.get().is_some_and(|at| at.elapsed().as_millis() < FRESH_MS) {
            self.past_end(turned);
        } else {
            // It may have grown since, by a picture that came late.
            self.ask_ends(page, move |this, page| {
                if at_end(this.0.wheel.ends.get(), turned) {
                    this.past_end(turned);
                } else {
                    let js = format!("window.scrollBy({{top:{},behavior:'smooth'}})", turned * 60.0);
                    page.evaluate_javascript(&js, None, None, gio::Cancellable::NONE, |_| {});
                }
            });
        }
        glib::Propagation::Stop
    }

    fn past_end(&self, turned: f64) {
        let held = self.0.wheel.arrived.get().is_some_and(|at| at.elapsed().as_millis() < HOLD_MS);
        if !held {
            self.walk(turned);
        }
    }

    fn ask_ends(&self, page: &webkit6::WebView, then: impl FnOnce(&Self, &webkit6::WebView) + 'static) {
        let weak = Rc::downgrade(&self.0);
        let view = page.clone();
        page.evaluate_javascript(ENDS, None, None, gio::Cancellable::NONE, move |said| {
            let (Some(inner), Ok(said)) = (weak.upgrade(), said) else { return };
            let (was, now) = (inner.wheel.ends.replace(said.to_int32()), said.to_int32());
            inner.wheel.asked.set(Some(Instant::now()));
            if now & !was != 0 {
                inner.wheel.arrived.set(Some(Instant::now()));
            }
            then(&Self(inner), &view);
        });
    }

    /// Another message has come to rest in front: where its page stands.
    pub(super) fn meet_page(&self) {
        fn find(w: &gtk::Widget) -> Option<webkit6::WebView> {
            if let Some(page) = w.downcast_ref::<webkit6::WebView>() {
                return Some(page.clone());
            }
            let mut child = w.first_child();
            while let Some(c) = child {
                if let Some(page) = find(&c) {
                    return Some(page);
                }
                child = c.next_sibling();
            }
            None
        }
        self.0.wheel.ends.set(0);
        if let Some(page) = find(self.0.face.upcast_ref()) {
            self.ask_ends(&page, |this, _| this.0.wheel.arrived.set(None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{at_end, way};

    #[test]
    fn the_wheel_pushed_away_goes_deeper() {
        assert_eq!((way(-1.0, false), way(1.0, false)), (1, -1));
        assert_eq!((way(-1.0, true), way(1.0, true)), (-1, 1));
    }

    #[test]
    fn a_page_that_shows_whole_is_at_both_ends() {
        assert!(at_end(3, 1.0) && at_end(3, -1.0));
        assert!(at_end(1, -1.0) && !at_end(1, 1.0));
        assert!(at_end(2, 1.0) && !at_end(2, -1.0));
        assert!(!at_end(0, 1.0) && !at_end(0, -1.0));
    }
}
