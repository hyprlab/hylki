//! The mouse wheel in Holo Mode. Beside the paper it walks the stack, a
//! notch a message: pushed away it goes deeper, to the next message, and
//! pulled back to the one before. Over the paper it is the message's own,
//! which scrolls and stops at its ends. With the wall of all messages or the
//! list of them up it scrolls that.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::{HoloEvent, HoloStage, State};

/// The least time between two steps.
const STEP_MS: u128 = 90;
/// A touchpad counts in pixels: this many are a notch.
const NOTCH_PX: f64 = 90.0;

#[derive(Default)]
pub(super) struct Wheel {
    /// Notches not yet made up to a step, and when the last step was.
    turned: Cell<(f64, Option<Instant>)>,
    /// The last turn was a touchpad's.
    pad: Cell<bool>,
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

/// Where the pointer was in `widget` when `scroll` was turned.
fn pointer(scroll: &gtk::EventControllerScroll, widget: &gtk::Widget) -> Option<(f32, f32)> {
    let (x, y) = scroll.current_event()?.position()?;
    let native = widget.native()?;
    let (dx, dy) = native.surface_transform();
    let at = native.compute_point(widget, &gtk::graphene::Point::new((x - dx) as f32, (y - dy) as f32))?;
    Some((at.x(), at.y()))
}

impl HoloStage {
    pub(super) fn wire_wheel(&self, area: &impl IsA<gtk::Widget>) {
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let weak = Rc::downgrade(&self.0);
        scroll.connect_scroll(move |scroll, _, dy| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else {
                return glib::Propagation::Proceed;
            };
            let turned = inner.wheel.notches(scroll, dy);
            let this = HoloStage(inner);
            let pad = this.0.wheel.pad.get();
            if this.scroll_wall(if pad { 0.0 } else { dy }, if pad { dy } else { 0.0 }) {
                return glib::Propagation::Stop;
            }
            // The paper lets events through while its message is coming up:
            // no less the message's for that.
            let on_paper = scroll
                .widget()
                .and_then(|w| pointer(scroll, &w))
                .is_some_and(|(x, y)| this.layout_to().paper.contains(x, y) && this.list_holds_place());
            if !on_paper && !this.scroll_list(if pad { 0.0 } else { dy }, if pad { dy } else { 0.0 }) {
                this.walk(turned);
            }
            glib::Propagation::Stop
        });
        area.add_controller(scroll);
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
}

#[cfg(test)]
mod tests {
    use super::way;

    #[test]
    fn the_wheel_pushed_away_goes_deeper() {
        assert_eq!((way(-1.0, false), way(1.0, false)), (1, -1));
        assert_eq!((way(-1.0, true), way(1.0, true)), (-1, 1));
    }
}
