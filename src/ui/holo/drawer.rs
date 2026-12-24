//! A drawer of dark glass at an edge of the window: its handle turns into it
//! when the pointer is on that, and it into the handle once the pointer has
//! left it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::morph::Morph;

/// How long the pointer may be off the drawer before it goes.
const LEAVE_MS: u64 = 320;
/// The least room above and below it, which keeps it clear of the button
/// that ends the mode however low the window.
pub(super) const EDGE: i32 = 60;

struct Inner {
    slot: Morph,
    pointer: gtk::EventControllerMotion,
    waits: Cell<bool>,
}

/// Cheap to clone.
#[derive(Clone)]
pub(super) struct Drawer(Rc<Inner>);

impl Drawer {
    /// `glass` comes out of the edge `at`: a side, or the top.
    pub(super) fn new(glass: &impl IsA<gtk::Widget>, at: gtk::PositionType) -> Self {
        let slot = Morph::new(glass, at);
        slot.add_css_class("holo-glass");
        frost(&slot.display());
        if at == gtk::PositionType::Right {
            // The others' places are worked out in full, see `place_children`.
            slot.set_halign(gtk::Align::End);
            slot.set_valign(gtk::Align::Center);
            slot.set_margin_top(EDGE);
            slot.set_margin_bottom(EDGE);
        }
        let pointer = gtk::EventControllerMotion::new();
        slot.add_controller(pointer.clone());
        let this = Self(Rc::new(Inner { slot, pointer, waits: Cell::new(false) }));
        let weak = Rc::downgrade(&this.0);
        this.0.pointer.connect_leave(move |_| {
            if let Some(inner) = weak.upgrade() {
                Self(inner).wait_to_close();
            }
        });
        this
    }

    pub(super) fn widget(&self) -> &Morph {
        &self.0.slot
    }

    pub(super) fn is_open(&self) -> bool {
        self.0.slot.is_open()
    }

    pub(super) fn open(&self) {
        self.0.slot.set_open(true);
    }

    /// Come out and `then` put the keyboard somewhere in it, which takes
    /// until its contents are on screen.
    pub(super) fn open_for_keys(&self, then: impl Fn() + 'static) {
        self.open();
        let glass = self.0.slot.content().filter(|g| !g.is_mapped()).cloned();
        let Some(glass) = glass else {
            then();
            return;
        };
        let then = Rc::new(then);
        let waits: Rc<Cell<Option<glib::SignalHandlerId>>> = Rc::default();
        let once = waits.clone();
        waits.set(Some(glass.connect_map(move |glass| {
            if let Some(id) = once.take() {
                glass.disconnect(id);
            }
            let then = then.clone();
            glib::idle_add_local_once(move || then());
        })));
    }

    pub(super) fn close(&self) {
        self.0.slot.set_open(false);
    }

    /// Go by the pointer on `handle` too: gone from there without having come
    /// to the drawer, it does not hold that, and back on a drawer that is
    /// going, it calls it out again.
    pub(super) fn hang_on(&self, handle: &gtk::Button) {
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        motion.connect_leave(move |_| {
            if let Some(inner) = weak.upgrade() {
                Self(inner).wait_to_close();
            }
        });
        handle.add_controller(motion);
        let (weak, handle) = (Rc::downgrade(&self.0), handle.downgrade());
        self.0.pointer.connect_enter(move |_, _, _| {
            if let (Some(inner), Some(handle)) = (weak.upgrade(), handle.upgrade()) {
                if !Self(inner).is_open() {
                    handle.emit_clicked();
                }
            }
        });
    }

    /// Whether `focus`, the widget with the keyboard, is in the drawer.
    pub(super) fn has(&self, focus: Option<&gtk::Widget>) -> bool {
        focus.is_some_and(|f| f.is_ancestor(&self.0.slot))
    }

    /// Whether the pointer is on the drawer. After a menu closes the
    /// controller only knows once the pointer moves, so where it stands is
    /// asked for too.
    fn under_pointer(&self) -> bool {
        let slot = &self.0.slot;
        let at = || {
            let native = slot.native()?;
            let pointer = slot.display().default_seat()?.pointer()?;
            let (x, y, _) = native.surface()?.device_position(&pointer)?;
            let (dx, dy) = native.surface_transform();
            let bounds = slot.compute_bounds(&native)?;
            Some(bounds.contains_point(&gtk::graphene::Point::new((x - dx) as f32, (y - dy) as f32)))
        };
        self.0.pointer.contains_pointer() || at().unwrap_or(false)
    }

    /// Go once the pointer has stayed away, unless a menu of the drawer's is
    /// open: the pointer is in that.
    fn wait_to_close(&self) {
        if self.0.waits.replace(true) {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        glib::timeout_add_local(Duration::from_millis(LEAVE_MS), move || {
            let Some(inner) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let this = Self(inner);
            if this.is_open() && !this.under_pointer() {
                if crate::ui::has_open_popover(this.0.slot.upcast_ref()) {
                    return glib::ControlFlow::Continue;
                }
                this.close();
            }
            this.0.waits.set(false);
            glib::ControlFlow::Break
        });
    }
}

/// Blur what is seen through the glass, where this GTK can. One that cannot
/// calls the property an error, which the handler keeps out of the log.
fn frost(display: &gdk::Display) {
    thread_local! {
        static DONE: Cell<bool> = const { Cell::new(false) };
    }
    if DONE.replace(true) {
        return;
    }
    let css = gtk::CssProvider::new();
    css.connect_parsing_error(|_, _, _| {});
    css.load_from_string(".holo-plate { backdrop-filter: blur(18px); }");
    gtk::style_context_add_provider_for_display(display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}
