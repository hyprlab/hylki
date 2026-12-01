//! The sidebar button's hover (Settings → Sidebar): resting the pointer on
//! the button while the sidebar is folded floats the full sidebar out, so
//! a look at the folders needs no click.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;

/// How long the pointer rests on the button before the sidebar floats out:
/// time to click it first, for the sidebar beside the panes, and
/// crossing it on the way somewhere else opens nothing.
const REST_MS: u64 = 500;

/// Call `on_rest` once the pointer has rested on `button`, with its bounds
/// across its window (x, y, width, height): the floating sidebar carries a
/// button of its own at the same distance from its edge.
pub(crate) fn on_sidebar_button_rest(button: &gtk::Button, on_rest: impl Fn([f32; 4]) + 'static) {
    let motion = gtk::EventControllerMotion::new();
    // Only a pointer that moved onto the button counts. GTK also reports an
    // enter when the button reappears under a resting pointer as the
    // floating sidebar slides away, and opening on that would float the
    // sidebar out again the moment it was dismissed.
    let armed = Rc::new(Cell::new(false));
    let pending: Rc<RefCell<Option<gtk::glib::SourceId>>> = Rc::default();
    {
        let armed = armed.clone();
        motion.connect_enter(move |_, _, _| armed.set(true));
    }
    {
        let armed = armed.clone();
        let pending = pending.clone();
        motion.connect_leave(move |_| {
            armed.set(false);
            if let Some(id) = pending.take() {
                id.remove();
            }
        });
    }
    let on_rest = Rc::new(on_rest);
    let weak = button.downgrade();
    motion.connect_motion(move |_, _, _| {
        if !armed.replace(false) {
            return;
        }
        let on_rest = on_rest.clone();
        let weak = weak.clone();
        let done = pending.clone();
        let id = gtk::glib::timeout_add_local_once(
            std::time::Duration::from_millis(REST_MS),
            move || {
                done.take();
                let Some(button) = weak.upgrade() else {
                    return;
                };
                let bounds = button.root().and_then(|root| button.compute_bounds(&root));
                if let Some(b) = bounds {
                    on_rest([b.x(), b.y(), b.width(), b.height()]);
                }
            },
        );
        if let Some(old) = pending.replace(Some(id)) {
            old.remove();
        }
    });
    button.add_controller(motion);
}
